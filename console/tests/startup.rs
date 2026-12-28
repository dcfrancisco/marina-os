#![allow(missing_docs)]

use std::process::Command;

mod support;

#[test]
fn console_binary_starts_with_runtime_prompt() {
    let state_root = std::env::temp_dir().join(format!(
        "talvik-console-startup-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    std::fs::create_dir_all(&state_root).expect("startup test state");
    let daemon = support::MockTalvik::start(&state_root);
    let mut command = Command::new(env!("CARGO_BIN_EXE_console"));
    daemon.configure(&mut command);
    let output = command
        .env("OID_RUNTIME_BACKEND", "talvik-ipc")
        .output()
        .expect("console binary should run");
    drop(daemon);
    std::fs::remove_dir_all(&state_root).expect("cleanup startup test state");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("startup output is UTF-8");
    assert!(stdout.contains("MarinaOS Console"));
    assert!(stdout.contains("Type :help to begin."));
    assert!(!stdout.contains("Available models:"));
    assert!(!stdout.contains("Intelligent Runtime"));
    assert!(!stdout.contains('\x1b'));
    assert!(!stdout.contains("No models installed."));
    assert!(stdout.contains(". "));
}

#[test]
fn local_console_fails_clearly_when_talvik_ipc_is_unavailable() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_console"));
    command.env("OID_RUNTIME_BACKEND", "talvik-ipc");
    #[cfg(unix)]
    {
        let unavailable_endpoint = std::env::temp_dir().join(format!(
            "talvik-console-unavailable-{}-{}.sock",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        command.env("TALVIK_SOCKET", unavailable_endpoint);
    }
    #[cfg(windows)]
    command.env("TALVIK_TCP_ADDR", "127.0.0.1:0");

    let output = command
        .output()
        .expect("console binary should report startup failure");

    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).expect("startup error is UTF-8");
    assert!(stderr.contains("Talvik daemon is required for the MarinaOS console"));
}

#[test]
fn local_console_rejects_http_backend_selection() {
    let output = Command::new(env!("CARGO_BIN_EXE_console"))
        .env("OID_RUNTIME_BACKEND", "marina-http")
        .output()
        .expect("console binary should report unsupported remote mode");

    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).expect("startup error is UTF-8");
    assert!(stderr.contains("console is a local MarinaOS client"));
    assert!(stderr.contains("only supports Talvik IPC"));
}

#[test]
fn daemon_rejects_an_occupied_http_port_before_starting_the_runtime() {
    let occupied = std::net::TcpListener::bind("127.0.0.1:0").expect("occupied port");
    let root = std::env::temp_dir().join(format!("talvik-duplicate-{}", std::process::id()));
    let output = Command::new(env!("CARGO_BIN_EXE_talvikd"))
        .env(
            "TALVIK_HTTP_ADDR",
            occupied.local_addr().expect("address").to_string(),
        )
        .env("TALVIK_HOME", &root)
        .env("TALVIK_CONFIG", root.join("config.yaml"))
        .env("TALVIK_SOCKET", root.join("daemon.sock"))
        .output()
        .expect("duplicate daemon should exit");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("cannot bind Talvik HTTP listener"),
        "{stderr}"
    );
    assert!(
        !stderr.contains("loaded meta data"),
        "model loading must not start"
    );
    if root.exists() {
        std::fs::remove_dir_all(root).expect("cleanup");
    }
}

#[cfg(unix)]
#[test]
fn private_worker_negotiates_and_shuts_down_without_loading_a_model() {
    use std::io::{Read, Write};
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    fn write_frame(output: &mut impl Write, value: &serde_json::Value) {
        let payload = serde_json::to_vec(value).unwrap();
        output
            .write_all(&u32::try_from(payload.len()).unwrap().to_be_bytes())
            .unwrap();
        output.write_all(&payload).unwrap();
    }

    fn read_frame(input: &mut impl Read) -> serde_json::Value {
        let mut length = [0; 4];
        input.read_exact(&mut length).unwrap();
        let length = u32::from_be_bytes(length) as usize;
        assert!(length <= 1024);
        let mut payload = vec![0; length];
        input.read_exact(&mut payload).unwrap();
        serde_json::from_slice(&payload).unwrap()
    }

    let mut child = Command::new(env!("CARGO_BIN_EXE_talvikd"))
        .arg("--native-worker-v1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut commands = child.stdin.take().unwrap();
    write_frame(
        &mut commands,
        &serde_json::json!({
            "sequence": 0, "body": {"Hello": {"versions": [1], "model": "startup-only"}}
        }),
    );
    if oid_runtime::LlamaCppAdapter::native_available() {
        write_frame(
            &mut commands,
            &serde_json::json!({"sequence": 1, "body": "Shutdown"}),
        );
    }
    drop(commands);
    let deadline = Instant::now() + Duration::from_secs(5);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("private worker did not exit");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(status.success(), "{status}");
    let mut output = child.stdout.take().unwrap();
    let ready = read_frame(&mut output);
    if oid_runtime::LlamaCppAdapter::native_available() {
        assert_eq!(
            ready,
            serde_json::json!({
                "sequence": 0, "body": {"Ready": {"version": 1, "pid": child.id(), "model": "startup-only"}}
            })
        );
        assert_eq!(
            read_frame(&mut output),
            serde_json::json!({"sequence": 1, "body": "Ack"})
        );
    } else {
        assert_eq!(ready["sequence"], 0);
        assert!(ready["body"]["Error"]["NativeUnavailable"].is_string());
    }
    assert_eq!(output.read(&mut [0; 1]).unwrap(), 0);
}
