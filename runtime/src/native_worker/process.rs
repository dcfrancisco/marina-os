use super::{encode, read_frame, Command, Frame, Reply, VERSION};
use crate::RuntimeError;
use std::fs::File;
use std::io::{self, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Child, Command as Process, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(20);
const CANCEL_GRACE: Duration = Duration::from_millis(500);
const REAP_TIMEOUT: Duration = Duration::from_secs(1);
const WRITE_LIMIT: Duration = Duration::from_secs(5);

pub(super) struct Worker {
    child: Child,
    input: Option<File>,
    replies: Receiver<io::Result<Frame<Reply>>>,
    sequence: u64,
    closed: bool,
    status: Option<ExitStatus>,
}

impl Worker {
    pub(super) fn spawn(
        mut process: Process,
        model: &str,
        startup: Duration,
    ) -> Result<Self, RuntimeError> {
        let (socket, peer) = UnixStream::pair().map_err(|error| startup_error(&error))?;
        socket
            .set_nonblocking(true)
            .map_err(|error| startup_error(&error))?;
        let (input, output) = UnixStream::pair().map_err(|error| startup_error(&error))?;
        let peer: OwnedFd = peer.into();
        let output: OwnedFd = output.into();
        let mut input = File::from(OwnedFd::from(input));
        let (send, replies) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("talvik-worker-replies".to_owned())
            .spawn(move || loop {
                let reply = read_frame(&mut input);
                let broken = reply.is_err();
                if send.send(reply).is_err() || broken {
                    break;
                }
            })
            .map_err(|error| startup_error(&error))?;
        let child = process
            .stdin(Stdio::from(peer))
            .stdout(Stdio::from(output))
            .stderr(Stdio::null())
            .spawn();
        drop(process);
        let child = match child {
            Ok(child) => child,
            Err(error) => {
                return Err(startup_error(&error));
            }
        };
        let mut worker = Self {
            child,
            input: Some(File::from(OwnedFd::from(socket))),
            replies,
            sequence: 0,
            closed: false,
            status: None,
        };
        let deadline = Instant::now() + startup;
        worker.send(
            0,
            Command::Hello {
                versions: vec![VERSION],
                model: model.to_owned(),
            },
            deadline,
        )?;
        match worker.receive(0, deadline)? {
            Reply::Ready {
                version: VERSION,
                pid,
                model: owned,
            } if pid == worker.child.id() && owned == model => Ok(worker),
            Reply::Error(error) => Err(error.into()),
            _ => Err(worker.fail("invalid readiness identity or protocol version")),
        }
    }

    fn send(
        &mut self,
        sequence: u64,
        body: Command,
        deadline: Instant,
    ) -> Result<(), RuntimeError> {
        let frame = encode(&Frame { sequence, body }).map_err(|_| {
            RuntimeError::InvalidRequest(
                "request exceeds worker framing limits or cannot be serialized".to_owned(),
            )
        })?;
        let deadline = deadline.min(Instant::now() + WRITE_LIMIT);
        let mut bytes = frame.as_slice();
        while !bytes.is_empty() {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(self.fail("write deadline or IPC error"));
            }
            let Some(input) = self.input.as_mut() else {
                return Err(self.fail("worker input already closed"));
            };
            match input.write(bytes) {
                Ok(0) => return Err(self.fail("worker input closed")),
                Ok(count) => bytes = &bytes[count..],
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(POLL.min(remaining));
                }
                Err(error) => {
                    return Err(self.fail(&format!("worker write failed ({})", error.kind())))
                }
            }
        }
        Ok(())
    }

    fn receive_until(
        &mut self,
        sequence: u64,
        deadline: Instant,
    ) -> Result<Option<Reply>, RuntimeError> {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Ok(None);
        }
        match self.replies.recv_timeout(POLL.min(remaining)) {
            Ok(Ok(frame)) if frame.sequence == sequence => Ok(Some(frame.body)),
            Ok(Ok(_)) => Err(self.fail("reply belongs to a different worker request")),
            Ok(Err(error)) if error.kind() == io::ErrorKind::InvalidData => {
                Err(self.fail("invalid worker reply framing"))
            }
            Ok(Err(_)) | Err(RecvTimeoutError::Disconnected) => Err(self.fail("worker IPC closed")),
            Err(RecvTimeoutError::Timeout) if self.reaped() => Err(self.fail("worker exited")),
            Err(RecvTimeoutError::Timeout) => Ok(None),
        }
    }

    fn receive(&mut self, sequence: u64, deadline: Instant) -> Result<Reply, RuntimeError> {
        while Instant::now() < deadline {
            if let Some(reply) = self.receive_until(sequence, deadline)? {
                return Ok(reply);
            }
        }
        Err(self.fail("worker reply deadline exceeded"))
    }

    fn begin(&mut self, command: Command, deadline: Instant) -> Result<u64, RuntimeError> {
        if self.closed || self.reaped() {
            return Err(self.fail("worker is no longer available"));
        }
        self.sequence = self
            .sequence
            .checked_add(1)
            .ok_or_else(|| self.fail("worker sequence exhausted"))?;
        self.send(self.sequence, command, deadline)?;
        Ok(self.sequence)
    }

    pub(super) fn call(
        &mut self,
        command: Command,
        timeout: Duration,
    ) -> Result<Reply, RuntimeError> {
        let deadline = Instant::now() + timeout;
        let sequence = self.begin(command, deadline)?;
        match self.receive(sequence, deadline)? {
            Reply::Error(error) => Err(error.into()),
            reply => Ok(reply),
        }
    }

    pub(super) fn generate(
        &mut self,
        request: crate::backends::GenerationRequest,
        callback: &mut dyn FnMut(&str) -> bool,
        cancellation: &AtomicBool,
        timeout: Duration,
    ) -> Result<crate::GenerationStatistics, RuntimeError> {
        let deadline = Instant::now() + timeout;
        let sequence = self.begin(Command::Generate(Box::new(request)), deadline)?;
        let mut cancellation_deadline = None;
        loop {
            let now = Instant::now();
            if cancellation_deadline.is_none()
                && (now >= deadline || cancellation.load(Ordering::SeqCst))
            {
                let until = now + CANCEL_GRACE;
                self.send(sequence, Command::Cancel, until)?;
                cancellation_deadline = Some(until);
            }
            let until = cancellation_deadline.unwrap_or(deadline);
            if cancellation_deadline.is_some_and(|until| now >= until) {
                return Err(self.fail("worker exceeded cancellation grace period"));
            }
            match self.receive_until(sequence, until)? {
                Some(Reply::Token(token)) if cancellation_deadline.is_none() => {
                    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        callback(&token)
                    })) {
                        Ok(true) => {}
                        Ok(false) => cancellation.store(true, Ordering::SeqCst),
                        Err(_) => return Err(self.fail("stream consumer unwound")),
                    }
                }
                Some(Reply::Token(_)) | None => {}
                Some(Reply::Completed(stats)) if cancellation_deadline.is_none() => {
                    return Ok(stats)
                }
                Some(Reply::Error(error)) if cancellation_deadline.is_none() => {
                    return Err(error.into())
                }
                Some(Reply::Completed(_) | Reply::Error(_))
                    if cancellation.load(Ordering::SeqCst) =>
                {
                    return Err(RuntimeError::ModelLifecycle(
                        "generation cancelled".to_owned(),
                    ));
                }
                Some(Reply::Completed(_) | Reply::Error(_)) => {
                    return Err(RuntimeError::NativeBackend(
                        "native worker request deadline exceeded".to_owned(),
                    ));
                }
                Some(_) => return Err(self.fail("unexpected worker generation reply")),
            }
        }
    }

    pub(super) fn reaped(&mut self) -> bool {
        if self.status.is_none() {
            self.status = self.child.try_wait().ok().flatten();
        }
        self.status.is_some()
    }

    fn wait_until(&mut self, deadline: Instant) {
        while !self.reaped() && Instant::now() < deadline {
            thread::sleep(POLL);
        }
    }

    pub(super) fn finish(&mut self) {
        self.closed = true;
        drop(self.input.take());
        if !self.reaped() {
            let _ = self.child.kill();
            self.wait_until(Instant::now() + REAP_TIMEOUT);
        }
    }

    pub(super) fn shutdown(&mut self) -> Result<(), RuntimeError> {
        if self.reaped() {
            return Ok(());
        }
        if !matches!(self.call(Command::Shutdown, CANCEL_GRACE)?, Reply::Ack) {
            return Err(self.fail("unexpected worker shutdown reply"));
        }
        self.wait_until(Instant::now() + CANCEL_GRACE);
        if self.reaped() {
            Ok(())
        } else {
            Err(self.fail("worker did not exit after shutdown"))
        }
    }

    pub(super) fn fail(&mut self, message: &str) -> RuntimeError {
        self.finish();
        let status = self.status.map_or_else(
            || "exit unconfirmed".to_owned(),
            |status| status.to_string(),
        );
        RuntimeError::NativeBackend(format!(
            "native worker {}: {message} ({status})",
            self.child.id()
        ))
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.finish();
    }
}

fn startup_error(error: &io::Error) -> RuntimeError {
    RuntimeError::NativeBackendUnavailable(format!("cannot start native worker: {}", error.kind()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::GenerationRequest;
    use crate::GenerationOptions;

    fn worker(behavior: &str, startup: Duration) -> Result<Worker, RuntimeError> {
        let mut process = Process::new("python3");
        process.args(["-c", include_str!("fixture.py"), behavior]);
        Worker::spawn(process, "test-model", startup)
    }

    fn request() -> GenerationRequest {
        GenerationRequest {
            request_id: "req".to_owned(),
            model_id: "test-model".to_owned(),
            input: "synthetic".to_owned(),
            content: Vec::new(),
            options: GenerationOptions::default(),
            structured_output: None,
        }
    }

    #[test]
    fn worker_startup_rejects_bad_version_framing_and_timeouts() {
        for (behavior, expected) in [
            ("startup-wrong-version", "readiness identity"),
            ("startup-malformed", "invalid worker reply"),
            ("startup-oversized", "invalid worker reply"),
            ("startup-truncated", "IPC closed"),
            ("startup-timeout", "reply deadline"),
        ] {
            let startup = if behavior == "startup-timeout" {
                Duration::from_millis(70)
            } else {
                Duration::from_secs(2)
            };
            let error = worker(behavior, startup)
                .err()
                .expect("bad child fails startup");
            assert!(error.to_string().contains(expected), "{behavior}: {error}");
        }
    }

    #[test]
    fn worker_shutdown_and_cooperative_cancellation_preserve_request_ownership() {
        let mut worker = worker("cancel", Duration::from_secs(2)).unwrap();
        let mut chunks = Vec::new();
        let cancellation = AtomicBool::new(false);
        assert!(matches!(worker.generate(request(), &mut |chunk| {
            chunks.push(chunk.to_owned());
            false
        }, &cancellation, Duration::from_secs(2)), Err(RuntimeError::ModelLifecycle(message)) if message == "generation cancelled"));
        assert_eq!(chunks, ["owned chunk"]);
        assert!(
            !worker.reaped(),
            "cooperative cancellation retains the worker"
        );
        assert!(matches!(
            worker.call(Command::Reset, Duration::from_secs(2)).unwrap(),
            Reply::Ack
        ));
        worker.shutdown().unwrap();
        assert!(worker.reaped());
        assert!(worker.status.unwrap().success());
    }

    #[test]
    fn worker_interruption_faults_and_uncooperative_deadlines_reap_children() {
        for behavior in ["exit", "panic", "abort", "foreign", "ignore"] {
            let mut worker = worker(behavior, Duration::from_secs(2)).unwrap();
            let mut chunks = Vec::new();
            let wait = if behavior == "ignore" {
                Duration::from_millis(150)
            } else {
                Duration::from_secs(2)
            };
            let error = worker
                .generate(
                    request(),
                    &mut |text| {
                        chunks.push(text.to_owned());
                        true
                    },
                    &AtomicBool::new(false),
                    wait,
                )
                .expect_err(behavior);
            assert_eq!(chunks, ["owned chunk"]);
            assert!(worker.reaped(), "{behavior}: {error}");
            assert!(!worker.status.unwrap().success());
            if behavior == "ignore" {
                assert!(error.to_string().contains("cancellation grace"), "{error}");
            }
            if behavior == "foreign" {
                assert!(
                    error.to_string().contains("different worker request"),
                    "{error}"
                );
            }
        }
    }
}
