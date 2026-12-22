//! Live checks of the sandbox where one exists: the network closes, writes
//! stay in the project, private places stay closed, and build tools still run.
//! On Linux they run only when bubblewrap works on the machine.
#![cfg(any(target_os = "macos", target_os = "linux"))]

use hashgentic::sandbox::{agent_command, available, command, missing_git_files, put_aside, Net};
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

#[tokio::test]
async fn what_git_runs_cannot_be_swapped() {
    if !available() {
        return;
    }
    let r = root("git-orders");
    let git = |at: &std::path::Path, args: &[&str]| {
        let done = std::process::Command::new("git")
            .args(args)
            .current_dir(at)
            .status()
            .unwrap();
        assert!(done.success(), "{args:?}");
    };
    let inner = r.join("packages/inner");
    std::fs::create_dir_all(&inner).unwrap();
    for at in [&r, &inner] {
        git(at, &["init", "-q"]);
        for (k, v) in [
            ("user.name", "Test"),
            ("user.email", "test@example.com"),
            ("commit.gpgsign", "false"),
        ] {
            git(at, &["config", k, v]);
        }
    }
    let agent = async |line: &str| {
        let out = agent_command(line, std::slice::from_ref(&r), &r, Net::Off)
            .unwrap()
            .output()
            .await
            .unwrap();
        let text = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).to_string();
        (out.status.success(), text)
    };
    for line in [
        "mv .git moved",
        "echo x >> .git/config",
        "echo x > .git/hooks/pre-commit",
        "echo x >> packages/inner/.git/config",
        "mv packages/inner packages/other",
        "mv packages other",
    ] {
        let (ok, out) = agent(line).await;
        assert!(!ok, "{line}: {out}");
    }
    let line = "echo a > a.txt && git add a.txt && git commit -q -m first && git checkout -q -b topic";
    let (ok, out) = agent(line).await;
    assert!(ok, "{out}");
    // Refused at once on macOS, put aside after the command on Linux.
    let missing = missing_git_files(std::slice::from_ref(&r));
    agent("echo elsewhere > .git/commondir").await;
    put_aside(&missing);
    assert!(!r.join(".git/commondir").exists());
    git(&r, &["status", "--short"]);
}

#[tokio::test]
async fn keys_in_the_environment_stay_out_of_agent_commands() {
    if !available() {
        return;
    }
    let r = root("keys");
    let c = agent_command("true", std::slice::from_ref(&r), &r, Net::Off).unwrap();
    let removed: Vec<_> = c
        .as_std()
        .get_envs()
        .filter(|(_, v)| v.is_none())
        .map(|(k, _)| k)
        .collect();
    for name in hashgentic::keys::env_names() {
        assert!(removed.iter().any(|k| **k == *name), "{name}");
    }
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn services_that_start_programs_are_closed() {
    use std::os::unix::fs::FileTypeExt;
    let users = std::fs::read_dir("/run/user")
        .into_iter()
        .flatten()
        .flatten()
        .map(|u| u.path().join("bus"));
    for socket in users.chain([PathBuf::from("/run/docker.sock")]) {
        if !socket.symlink_metadata().is_ok_and(|m| m.file_type().is_socket()) {
            continue;
        }
        let line = format!("test ! -S '{}' && echo closed", socket.display());
        if let Some((code, out)) = run("services", &line, Net::On).await {
            assert_eq!((code, out.trim()), (0, "closed"), "{}", socket.display());
            eprintln!("closed: {}", socket.display());
        }
    }
}
