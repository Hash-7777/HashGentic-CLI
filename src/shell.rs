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

/// How long the output of a finished command is waited for. A program it left
/// running in the background keeps the output open.
const LEFT_RUNNING: Duration = Duration::from_secs(2);

/// The process groups of the commands running now.
#[cfg(unix)]
static RUNNING: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

/// Ends every command still running, with everything it started.
pub fn end_all() {
    #[cfg(unix)]
    for group in std::mem::take(&mut *RUNNING.lock().unwrap_or_else(|e| e.into_inner())) {
        end_group(group);
    }
}

#[cfg(unix)]
fn end_group(group: u32) {
    let _ = std::process::Command::new("/bin/kill")
        .args(["-KILL", "--", &format!("-{group}")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Ends a command's whole group when it is dropped before it finished.
#[cfg(unix)]
struct Group {
    id: Option<u32>,
    finished: bool,
}

#[cfg(unix)]
impl Group {
    fn new(id: Option<u32>) -> Self {
        RUNNING.lock().unwrap_or_else(|e| e.into_inner()).extend(id);
        Self { id, finished: false }
    }
}

#[cfg(unix)]
impl Drop for Group {
    fn drop(&mut self) {
        let Some(id) = self.id else { return };
        let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
        let known = running.iter().position(|g| *g == id).map(|i| running.swap_remove(i));
        drop(running);
        if known.is_some() && !self.finished {
            end_group(id);
        }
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
    // A group of its own, so what the command starts can be ended with it.
    #[cfg(unix)]
    cmd.process_group(0);
    let started = std::time::Instant::now();
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return (format!("could not start: {e}"), -1),
    };
    #[cfg(unix)]
    let mut group = Group::new(child.id());
    let out = child.stdout.take().expect("piped");
    let err = child.stderr.take().expect("piped");
    let (a, b) = (Kept::default(), Kept::default());
    // Read apart from the wait, and to the very end: a server left running
    // would fail on its next line of log if nobody took its output.
    let readers = (
        tokio::spawn(read_capped(out, last.clone(), a.clone())),
        tokio::spawn(read_capped(err, last.clone(), b.clone())),
    );
    let work = async {
        let reading = async { tokio::join!(readers.0, readers.1) };
        tokio::pin!(reading);
        let (status, open) = tokio::select! {
            _ = &mut reading => (child.wait().await, false),
            status = child.wait() => {
                let open = tokio::time::timeout(LEFT_RUNNING, &mut reading).await.is_err();
                (status, open)
            }
        };
        let taken = |m: &Kept| std::mem::take(&mut *m.lock().unwrap_or_else(|e| e.into_inner()));
        let (a, b) = (taken(&a), taken(&b));
        let mut text = String::from_utf8_lossy(&a).to_string();
        if !b.is_empty() {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&String::from_utf8_lossy(&b));
        }
        if open {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str("[A program it started is still running in the background.]");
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
            Ok(r) => {
                #[cfg(unix)]
                {
                    group.finished = true;
                }
                r
            }
            Err(_) => (format!("ended after {} seconds; the last line it printed: {}", limit.as_secs(), last_line()), -1),
        },
        // The command is ended when its work is dropped (kill on drop).
        _ = stop.wait() => {
            (format!("stopped by the person after {} seconds; the last line it printed: {}", started.elapsed().as_secs(), last_line()), -1)
        }
    }
}

type Kept = std::sync::Arc<std::sync::Mutex<Vec<u8>>>;

/// Reads a stream to its end, keeping at most [`MOST_OUTPUT`] bytes. The rest
/// is read and dropped, so a chatty command never stalls on a full pipe.
async fn read_capped<R: tokio::io::AsyncRead + Unpin>(
    mut r: R,
    last: Option<std::sync::Arc<std::sync::Mutex<String>>>,
    kept: Kept,
) {
    let mut buf = [0u8; 8192];
    loop {
        match r.read(&mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if let Ok(mut kept) = kept.lock() {
                    let room = MOST_OUTPUT.saturating_sub(kept.len());
                    kept.extend_from_slice(&buf[..n.min(room)]);
                }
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
