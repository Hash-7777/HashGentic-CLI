//! Live checks of the sandbox where one exists: the network closes, writes
//! stay in the project, private places stay closed, and build tools still run.
//! On Linux they run only when bubblewrap works on the machine.
#![cfg(any(target_os = "macos", target_os = "linux"))]

use hashgentic::sandbox::{available, command, Net};
use std::path::PathBuf;

fn root(name: &str) -> PathBuf {
    let r = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("target/sandbox-live-{name}"));
    let _ = std::fs::remove_dir_all(&r);
    std::fs::create_dir_all(&r).unwrap();
    r.canonicalize().unwrap()
}

async fn run(name: &str, line: &str, net: Net) -> Option<(i32, String)> {
    if !available() {
        eprintln!("no working sandbox on this machine; skipped");
        return None;
    }
    let r = root(name);
    let out = command(line, std::slice::from_ref(&r), &r, net)
        .unwrap()
        .output()
        .await
        .unwrap();
    Some((
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).to_string(),
    ))
}

#[tokio::test]
async fn the_network_is_closed_when_off() {
    if let Some((code, _)) = run("net", "curl -s --max-time 5 -o /dev/null https://example.com", Net::Off).await {
        assert_ne!(code, 0);
    }
}

#[tokio::test]
async fn build_tools_still_run() {
    if let Some((code, out)) = run("tools", "cargo --version && git --version", Net::Off).await {
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("cargo"));
    }
}

#[tokio::test]
async fn writes_stay_in_the_project() {
    let outside = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/sandbox-live-outside.txt");
    let _ = std::fs::remove_file(&outside);
    let line = format!("echo ok > inside.txt && echo no > '{}'", outside.display());
    if let Some((code, _)) = run("write", &line, Net::Off).await {
        assert_ne!(code, 0);
        assert!(!outside.exists());
        assert!(root_exists("write", "inside.txt"));
    }
}

fn root_exists(name: &str, file: &str) -> bool {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("target/sandbox-live-{name}"))
        .join(file)
        .exists()
}

#[tokio::test]
async fn git_hooks_stay_closed() {
    let r = root("hooks");
    std::fs::create_dir_all(r.join(".git/hooks")).unwrap();
    if !available() {
        return;
    }
    let out = command("echo x > .git/hooks/pre-commit", std::slice::from_ref(&r), &r, Net::Off)
        .unwrap()
        .status()
        .await
        .unwrap();
    assert!(!out.success());
    assert!(!r.join(".git/hooks/pre-commit").exists());
}
