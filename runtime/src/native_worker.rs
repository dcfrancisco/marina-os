//! Private, point-to-point protocol for an opt-in native model child.

mod backend;
mod process;

pub(crate) use backend::SupervisedBackend;

use crate::backends::{
    Backend, EmbeddingsRequest, EmbeddingsResult, GenerationRequest, LoadedModel, ToolSupport,
};
use crate::{GenerationStatistics, LlamaCppAdapter, ModelMetadata, ModelProfile, RuntimeError};
use oid_model_runner::{execution_config::ExecutionSettings, PlacementRequest};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

const VERSION: u16 = 1;
const MAX_FRAME: usize = 64 * 1024 * 1024;
pub(crate) const WORKER_ARG: &str = "--native-worker-v1";

#[derive(Serialize, Deserialize)]
enum Command {
    Hello { versions: Vec<u16>, model: String },
    Load(Box<Load>),
    Generate(Box<GenerationRequest>),
    Reset,
    Tokenize(String),
    EmbeddingTokens(EmbeddingsRequest),
    Embed(EmbeddingsRequest),
    Shutdown,
    Cancel,
}

#[derive(Serialize, Deserialize)]
struct Load {
    model: ModelMetadata,
    placement: PlacementRequest,
    settings: LoadSettings,
    device: Option<String>,
    minimum_free_vram: Option<u64>,
}

#[derive(Serialize, Deserialize)]
struct LoadSettings {
    threads: u32,
    prompt_batch_limit: u32,
}

impl From<ExecutionSettings> for LoadSettings {
    fn from(settings: ExecutionSettings) -> Self {
        Self {
            threads: settings.workers.threads,
            prompt_batch_limit: settings.prompt_batch_limit,
        }
    }
}

impl From<LoadSettings> for ExecutionSettings {
    fn from(settings: LoadSettings) -> Self {
        Self {
            workers: oid_model_runner::execution_config::ThreadPlan {
                threads: settings.threads.clamp(1, i32::MAX.unsigned_abs()),
                process_parallelism: None,
                requested_threads: None,
                ceiling: None,
                reason: "parent_admission",
            },
            prompt_batch_limit: settings.prompt_batch_limit,
            batch_reason: "parent_admission",
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Frame<T> {
    // The socket is scoped to one worker and model, so sequence numbers need
    // only be unique on this connection.
    sequence: u64,
    body: T,
}

#[derive(Serialize, Deserialize)]
enum Reply {
    Ready {
        version: u16,
        pid: u32,
        model: String,
    },
    Loaded {
        model: LoadedModel,
        profile: Option<ModelProfile>,
        tools: ToolSupport,
    },
    Token(String),
    Completed(GenerationStatistics),
    TokenCount(usize),
    EmbeddingTokens(Option<u32>),
    Embedding(EmbeddingsResult),
    Ack,
    Error(WorkerError),
}

#[derive(Serialize, Deserialize)]
enum WorkerError {
    InvalidRequest(String),
    InvalidModel(String),
    MissingModel(String),
    Admission { message: String, retryable: bool },
    Unsupported,
    NativeUnavailable(String),
    Cancelled,
    Backend,
}

impl From<RuntimeError> for WorkerError {
    fn from(error: RuntimeError) -> Self {
        match error {
            RuntimeError::InvalidRequest(message) => Self::InvalidRequest(message),
            RuntimeError::InvalidModel(message) => Self::InvalidModel(message),
            RuntimeError::ModelNotFound(id) => Self::MissingModel(id),
            RuntimeError::ResourceAdmission { message, retryable } => {
                Self::Admission { message, retryable }
            }
            RuntimeError::NotImplemented(_) => Self::Unsupported,
            RuntimeError::NativeBackendUnavailable(message) => Self::NativeUnavailable(message),
            RuntimeError::ModelLifecycle(message) if message == "generation cancelled" => {
                Self::Cancelled
            }
            // Backend errors can contain paths, prompt fragments or native
            // stderr. Report a fault category across the boundary.
            _ => Self::Backend,
        }
    }
}

impl From<WorkerError> for RuntimeError {
    fn from(error: WorkerError) -> Self {
        match error {
            WorkerError::InvalidRequest(message) => Self::InvalidRequest(message),
            WorkerError::InvalidModel(message) => Self::InvalidModel(message),
            WorkerError::MissingModel(id) => Self::ModelNotFound(id),
            WorkerError::Admission { message, retryable } => {
                Self::ResourceAdmission { message, retryable }
            }
            WorkerError::Unsupported => Self::NotImplemented("requested native worker operation"),
            WorkerError::NativeUnavailable(message) => Self::NativeBackendUnavailable(message),
            WorkerError::Cancelled => Self::ModelLifecycle("generation cancelled".to_owned()),
            WorkerError::Backend => {
                Self::NativeBackend("operation failed in supervised native worker".to_owned())
            }
        }
    }
}

fn protocol_error(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn read_frame<T: DeserializeOwned>(mut reader: impl Read) -> io::Result<Frame<T>> {
    let mut header = [0; 4];
    reader.read_exact(&mut header)?;
    let length = u32::from_be_bytes(header) as usize;
    if length == 0 || length > MAX_FRAME {
        return Err(protocol_error("invalid worker frame length"));
    }
    let mut bytes = vec![0; length];
    reader.read_exact(&mut bytes)?;
    serde_json::from_slice(&bytes).map_err(|_| protocol_error("malformed worker frame"))
}

fn encode<T: Serialize>(frame: &Frame<T>) -> io::Result<Vec<u8>> {
    struct BoundedFrame(Vec<u8>);

    impl Write for BoundedFrame {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if bytes.len() > (MAX_FRAME + 4).saturating_sub(self.0.len()) {
                return Err(protocol_error("worker frame exceeds size limit"));
            }
            self.0.extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let mut buffer = BoundedFrame(vec![0; 4]);
    serde_json::to_writer(&mut buffer, frame).map_err(io::Error::other)?;
    let length = u32::try_from(buffer.0.len() - 4).map_err(io::Error::other)?;
    buffer.0[..4].copy_from_slice(&length.to_be_bytes());
    Ok(buffer.0)
}

fn write_reply(writer: &mut impl Write, sequence: u64, body: Reply) -> io::Result<()> {
    writer.write_all(&encode(&Frame { sequence, body })?)?;
    writer.flush()
}

type Cancellation = Arc<Mutex<Option<(u64, Arc<AtomicBool>)>>>;

fn read_commands(
    input: &mut impl Read,
    sender: &mpsc::SyncSender<Frame<Command>>,
    pending: &Cancellation,
) -> io::Result<()> {
    let mut previous = 0;
    loop {
        let frame = read_frame(input.by_ref())?;
        if matches!(frame.body, Command::Cancel) {
            let active = pending
                .lock()
                .map_err(|_| protocol_error("worker cancellation state unavailable"))?;
            // Cancellation can arrive just after a terminal reply is
            // prepared. It must never cancel the next request.
            if let Some((seq, token)) = active.as_ref().filter(|(seq, _)| *seq == frame.sequence) {
                debug_assert_eq!(*seq, frame.sequence);
                token.store(true, Ordering::SeqCst);
            }
            continue;
        }
        if frame.sequence <= previous {
            return Err(protocol_error("out-of-order worker command"));
        }
        previous = frame.sequence;
        if matches!(frame.body, Command::Generate(_)) {
            let mut active = pending
                .lock()
                .map_err(|_| protocol_error("worker cancellation state unavailable"))?;
            if active.is_some() {
                return Err(protocol_error("concurrent command on a worker"));
            }
            *active = Some((frame.sequence, Arc::new(AtomicBool::new(false))));
        }
        let shutdown = matches!(frame.body, Command::Shutdown);
        sender.send(frame).map_err(io::Error::other)?;
        if shutdown {
            return Ok(());
        }
    }
}

pub(crate) fn serve() -> io::Result<()> {
    let mut output = io::stdout().lock();
    let hello = read_frame(io::stdin().lock())?;
    let Frame {
        sequence: 0,
        body: Command::Hello { versions, model },
    } = hello
    else {
        return Err(protocol_error("expected worker Hello"));
    };
    if !versions.contains(&VERSION) || model.is_empty() || model.len() > 4096 {
        return Err(protocol_error(
            "unsupported worker version or model identity",
        ));
    }
    let backend = LlamaCppAdapter::new();
    if let Err(error) = backend.initialize() {
        return write_reply(&mut output, 0, Reply::Error(error.into()));
    }
    write_reply(
        &mut output,
        0,
        Reply::Ready {
            version: VERSION,
            pid: std::process::id(),
            model: model.clone(),
        },
    )?;
    let (send, receive) = mpsc::sync_channel(1);
    let pending = Cancellation::default();
    let reader_pending = pending.clone();
    thread::Builder::new()
        .name("talvik-worker-control".to_owned())
        .spawn(move || {
            if read_commands(&mut io::stdin().lock(), &send, &reader_pending).is_err() {
                // This entry point exists only in the disposable child. Exit
                // even if a native call cannot cooperate with disconnect.
                std::process::exit(2);
            }
        })?;

    let mut loaded = false;
    for Frame { sequence, body } in receive {
        let result = match body {
            Command::Shutdown => {
                let result = if loaded {
                    backend.unload_model(&model)
                } else {
                    Ok(())
                };
                write_reply(
                    &mut output,
                    sequence,
                    result.map_or_else(|error| Reply::Error(error.into()), |()| Reply::Ack),
                )?;
                return Ok(());
            }
            Command::Load(load) if !loaded && load.model.id == model => backend
                .load_configured(
                    &load.model,
                    &load.placement,
                    load.settings.into(),
                    load.device.as_deref(),
                    load.minimum_free_vram,
                )
                .map(|info| {
                    loaded = true;
                    Reply::Loaded {
                        model: info,
                        profile: backend.model_profile(&model),
                        tools: backend.tool_support(&model),
                    }
                }),
            Command::Generate(request) if loaded && request.model_id == model => {
                stream_generation(&backend, &request, sequence, &pending, &mut output)?
            }
            Command::Reset if loaded => backend.reset_context(&model).map(|()| Reply::Ack),
            Command::Tokenize(input) if loaded => backend.tokenize(&input).map(Reply::TokenCount),
            Command::EmbeddingTokens(request) if loaded && request.model_id == model => backend
                .embedding_token_count(&request)
                .map(Reply::EmbeddingTokens),
            Command::Embed(request) if loaded && request.model_id == model => {
                backend.embeddings(&request).map(Reply::Embedding)
            }
            _ => {
                return Err(protocol_error(
                    "worker command does not match model ownership or state",
                ))
            }
        };
        write_reply(
            &mut output,
            sequence,
            result.unwrap_or_else(|error| Reply::Error(error.into())),
        )?;
    }
    Ok(())
}

fn stream_generation(
    backend: &impl Backend,
    request: &GenerationRequest,
    sequence: u64,
    pending: &Cancellation,
    output: &mut impl Write,
) -> io::Result<Result<Reply, RuntimeError>> {
    let cancellation = pending
        .lock()
        .map_err(|_| protocol_error("worker cancellation state unavailable"))?
        .as_ref()
        .and_then(|(seq, token)| (*seq == sequence).then(|| token.clone()))
        .ok_or_else(|| protocol_error("generation has no worker owner"))?;
    let mut write_error = None;
    let result = backend.generate_streaming(
        request,
        &mut |text| {
            if cancellation.load(Ordering::SeqCst) {
                return false;
            }
            if let Err(error) = write_reply(output, sequence, Reply::Token(text.to_owned())) {
                write_error = Some(error);
                return false;
            }
            true
        },
        &cancellation,
    );
    *pending
        .lock()
        .map_err(|_| protocol_error("worker cancellation state unavailable"))? = None;
    if let Some(error) = write_error {
        return Err(error);
    }
    Ok(result.map(Reply::Completed))
}
