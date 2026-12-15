//! The person's own commands, typed after `!`.
//!
//! They run in the project folder with the system's own shell: `cmd /C` on
//! Windows, `sh -c` everywhere else. Input is closed, output is capped, and a
//! command that runs past its time is ended.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::process::Command;

const MOST_OUTPUT: usize = 256 * 1024;

pub fn command_for(line: &str) -> Command {
    if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(line);
        c
    } else {
        let mut c = Command::new("sh");
        c.arg("-c").arg(line);
        c
    }
}

/// Runs `line` in `cwd`; returns its output (both streams, in order of
/// arrival per stream) and its exit code. -1 means it could not start or was ended.
pub async fn run(line: &str, cwd: &Path, limit: Duration) -> (String, i32) {
    let mut cmd = command_for(line);
    cmd.current_dir(cwd);
    run_prepared(cmd, limit).await
}

/// Runs a prepared command (the sandbox's, for one) the same way.
pub async fn run_prepared(cmd: Command, limit: Duration) -> (String, i32) {
    run_watched(cmd, limit, None).await
}

/// The same, keeping the last line the command printed in `last` as it runs,
/// for a live view of a long command.
pub async fn run_watched(
    mut cmd: Command,
    limit: Duration,
    last: Option<std::sync::Arc<std::sync::Mutex<String>>>,
) -> (String, i32) {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return (format!("could not start: {e}"), -1),
    };
    let mut out = child.stdout.take().expect("piped");
    let mut err = child.stderr.take().expect("piped");
    let work = async {
        let (a, b, status) = tokio::join!(
            read_capped(&mut out, last.clone()),
            read_capped(&mut err, last.clone()),
            child.wait()
        );
        let mut text = String::from_utf8_lossy(&a).to_string();
        if !b.is_empty() {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&String::from_utf8_lossy(&b));
        }
        (text, status.ok().and_then(|s| s.code()).unwrap_or(-1))
    };
    match tokio::time::timeout(limit, work).await {
        Ok(r) => r,
        Err(_) => (format!("ended after {} seconds", limit.as_secs()), -1),
    }
}

/// Reads a stream to its end, keeping at most [`MOST_OUTPUT`] bytes. The rest
/// is read and dropped, so a chatty command never stalls on a full pipe.
async fn read_capped<R: tokio::io::AsyncRead + Unpin>(
    r: &mut R,
    last: Option<std::sync::Arc<std::sync::Mutex<String>>>,
) -> Vec<u8> {
    let mut kept = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        match r.read(&mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let room = MOST_OUTPUT.saturating_sub(kept.len());
                kept.extend_from_slice(&buf[..n.min(room)]);
                if let Some(l) = &last {
                    let chunk = String::from_utf8_lossy(&buf[..n]);
                    if let Some(line) = chunk.lines().rev().map(str::trim).find(|l| !l.is_empty()) {
                        if let Ok(mut g) = l.lock() {
                            *g = line.chars().take(160).collect();
                        }
                    }
                }
            }
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn runs_a_command_and_reports_its_code() {
        let (out, code) = run("echo hello", Path::new("."), Duration::from_secs(10)).await;
        assert_eq!(out.trim(), "hello");
        assert_eq!(code, 0);
    }

    #[tokio::test]
    async fn ends_a_command_that_runs_too_long() {
        let line = if cfg!(windows) {
            "ping -n 6 127.0.0.1"
        } else {
            "sleep 5"
        };
        let (out, code) = run(line, Path::new("."), Duration::from_millis(300)).await;
        assert_eq!(code, -1);
        assert!(out.starts_with("ended after"));
    }
}
