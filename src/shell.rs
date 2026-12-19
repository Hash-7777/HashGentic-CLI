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

/// A stop changes the generation so only operations already running observe it.
static STOP_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Ends an active command or film export while keeping the conversation running.
pub fn stop_command() {
    STOP_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) struct StopSignal(u64);

impl StopSignal {
    pub(crate) fn current() -> Self {
        Self(STOP_GENERATION.load(std::sync::atomic::Ordering::Relaxed))
    }

    pub(crate) async fn wait(&self) {
        while STOP_GENERATION.load(std::sync::atomic::Ordering::Relaxed) == self.0 {
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
    }
}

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

pub enum Prepared {
    Process(Command),
    #[cfg(windows)]
    Container(crate::sandbox::windows::Request),
}

impl From<Command> for Prepared {
    fn from(cmd: Command) -> Self {
        Self::Process(cmd)
    }
}

#[cfg(windows)]
impl From<crate::sandbox::windows::Request> for Prepared {
    fn from(request: crate::sandbox::windows::Request) -> Self {
        Self::Container(request)
    }
}

/// Runs a prepared command (the sandbox's, for one) the same way.
pub async fn run_prepared(cmd: impl Into<Prepared>, limit: Duration) -> (String, i32) {
    run_watched(cmd, limit, None).await
}

/// The same, keeping the last line the command printed in `last` as it runs,
/// for a live view of a long command.
pub async fn run_watched(
    cmd: impl Into<Prepared>,
    limit: Duration,
    last: Option<std::sync::Arc<std::sync::Mutex<String>>>,
) -> (String, i32) {
    let stop = StopSignal::current();
    match cmd.into() {
        Prepared::Process(mut cmd) => run_process(&mut cmd, limit, last, stop).await,
        #[cfg(windows)]
        Prepared::Container(request) => request.run(limit, last, stop).await,
    }
}

pub(crate) async fn run_process(
    cmd: &mut Command,
    limit: Duration,
    last: Option<std::sync::Arc<std::sync::Mutex<String>>>,
    stop: StopSignal,
) -> (String, i32) {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let started = std::time::Instant::now();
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
    let last_line = || {
        last.as_ref()
            .and_then(|l| l.lock().ok().map(|g| g.clone()))
            .unwrap_or_default()
    };
    tokio::select! {
        r = tokio::time::timeout(limit, work) => match r {
            Ok(r) => r,
            Err(_) => (format!("ended after {} seconds; the last line it printed: {}", limit.as_secs(), last_line()), -1),
        },
        // The command is ended when its work is dropped (kill on drop).
        _ = stop.wait() => {
            (format!("stopped by the person after {} seconds; the last line it printed: {}", started.elapsed().as_secs(), last_line()), -1)
        }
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
    async fn the_person_can_stop_just_the_running_command() {
        if cfg!(windows) {
            return;
        }
        let stopper = tokio::spawn(async {
            tokio::time::sleep(Duration::from_millis(400)).await;
            stop_command();
        });
        let last = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let t = std::time::Instant::now();
        let (out, code) = run_watched(
            command_for("echo working; sleep 20"),
            Duration::from_secs(30),
            Some(last),
        )
        .await;
        stopper.await.unwrap();
        assert_eq!(code, -1);
        assert!(
            out.starts_with("stopped by the person") && out.contains("working"),
            "{out}"
        );
        assert!(t.elapsed() < Duration::from_secs(5));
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
