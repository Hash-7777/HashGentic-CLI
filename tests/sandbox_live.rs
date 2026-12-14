//! Live checks of the sandbox on macOS: the network closes, and ordinary
//! build tools still work inside it.
#![cfg(target_os = "macos")]

use hashgentic::sandbox::{command, Net};
use std::path::PathBuf;

async fn run(line: &str, net: Net) -> (i32, String) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/sandbox-live");
    std::fs::create_dir_all(&root).unwrap();
    let out = command(line, &root, net).unwrap().output().await.unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).to_string(),
    )
}

#[tokio::test]
async fn the_network_is_closed_when_off() {
    let (code, _) = run("curl -s --max-time 5 -o /dev/null https://example.com", Net::Off).await;
    assert_ne!(code, 0);
}

#[tokio::test]
async fn build_tools_still_run() {
    let (code, out) = run("cargo --version && git --version", Net::Off).await;
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("cargo"));
}
