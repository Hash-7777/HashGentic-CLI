//! What a local model costs this computer, read while it works.
//!
//! The model server is found by the port it answers on: the program
//! listening there, and every program it started (Ollama, for one, runs each
//! model in a program of its own). Their processor use and memory are added
//! up; the computer's memory and, from Ollama, how much of each loaded model
//! sits in the graphics chip's memory, are read beside them.
//!
//! Nothing is installed for this: on macOS `lsof` and `ps`, on Linux the
//! system's own process files, on Windows `netstat` and PowerShell. Readings
//! are taken only while a local model is at work, about once a second, and
//! stop when it stops. Where a reading cannot be had it is left out.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// One reading.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sample {
    /// Processor use of the model's programs, in percent of one core
    /// (400 is four cores' worth).
    pub cpu: f64,
    /// Memory the model's programs hold, in bytes.
    pub memory: u64,
    /// The computer's memory, in bytes.
    pub total: u64,
    /// Of the loaded models, the bytes in the graphics chip's memory and in all.
    pub gpu: Option<(u64, u64)>,
}

/// A program as the system lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct Proc {
    pub pid: u32,
    pub parent: u32,
    /// Percent of one core, where the system says it directly (macOS).
    pub cpu: Option<f64>,
    /// Processor time used so far, in seconds, where the system gives that instead.
    pub cpu_time: Option<f64>,
    pub memory: u64,
}

/// `pid` and every program it started, at any depth.
pub fn family(procs: &[Proc], pid: u32) -> Vec<&Proc> {
    let mut out: Vec<&Proc> = procs.iter().filter(|p| p.pid == pid).collect();
    let mut i = 0;
    while i < out.len() {
        let parent = out[i].pid;
        for p in procs.iter().filter(|p| p.parent == parent && p.pid != parent) {
            if !out.iter().any(|q| q.pid == p.pid) {
                out.push(p);
            }
        }
        i += 1;
    }
    out
}

/// `ps -A -o pid=,ppid=,time=,rss=` (rss in KiB). The processor time used so
/// far is read, not the system's own percent, which is an average that fades
/// over many seconds and lags behind what is happening now.
pub fn read_ps(text: &str) -> Vec<Proc> {
    text.lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            Some(Proc {
                pid: w.next()?.parse().ok()?,
                parent: w.next()?.parse().ok()?,
                cpu: None,
                cpu_time: Some(cpu_seconds(w.next()?)?),
                memory: w.next()?.parse::<u64>().ok()? * 1024,
            })
        })
        .collect()
}

/// `[[dd-]hh:]mm:ss[.ss]` as seconds.
pub fn cpu_seconds(t: &str) -> Option<f64> {
    let (days, rest) = match t.split_once('-') {
        Some((d, r)) => (d.parse::<f64>().ok()?, r),
        None => (0.0, t),
    };
    let mut secs = 0.0;
    for part in rest.split(':') {
        secs = secs * 60.0 + part.replace(',', ".").parse::<f64>().ok()?;
    }
    Some(days * 86400.0 + secs)
}

/// `/proc/<pid>/stat` of Linux: parent, user and system time in clock ticks,
/// resident pages.
pub fn read_proc_stat(pid: u32, text: &str, page: u64, ticks: f64) -> Option<Proc> {
    // The name is in brackets and may hold spaces: read after the last one.
    let rest = &text[text.rfind(')')? + 1..];
    let f: Vec<&str> = rest.split_whitespace().collect();
    // After the name: state(0) ppid(1) ... utime(11) stime(12) ... rss(21)
    let parent = f.get(1)?.parse().ok()?;
    let used = f.get(11)?.parse::<f64>().ok()? + f.get(12)?.parse::<f64>().ok()?;
    let rss = f.get(21)?.parse::<u64>().ok()?;
    Some(Proc {
        pid,
        parent,
        cpu: None,
        cpu_time: Some(used / ticks),
        memory: rss * page,
    })
}

/// The process listening on `port`, from `lsof -t` or `netstat -ano` output.
pub fn listener_from(text: &str, port: u16) -> Option<u32> {
    let wanted = format!(":{port}");
    for l in text.lines() {
        let t = l.trim();
        if let Ok(pid) = t.parse::<u32>() {
            return Some(pid);
        }
        // netstat -ano:  TCP  127.0.0.1:11434  0.0.0.0:0  LISTENING  4321
        let w: Vec<&str> = t.split_whitespace().collect();
        if w.len() >= 5 && w[3].eq_ignore_ascii_case("LISTENING") && w[1].ends_with(&wanted) {
            return w[4].parse().ok();
        }
    }
    None
}

/// Ollama's list of loaded models: bytes in graphics memory, and in all.
pub fn read_ollama_ps(v: &serde_json::Value) -> Option<(u64, u64)> {
    let models = v["models"].as_array()?;
    if models.is_empty() {
        return None;
    }
    let vram = models.iter().filter_map(|m| m["size_vram"].as_u64()).sum();
    let all = models.iter().filter_map(|m| m["size"].as_u64()).sum();
    Some((vram, all))
}

async fn output(program: &str, args: &[&str]) -> Option<String> {
    // The meter reads in the background, so it can wait: PowerShell's first
    // start on a cold Windows machine, and netstat on a busy one, take seconds.
    let limit = match program {
        "powershell" => 20,
        "netstat" => 10,
        _ => 3,
    };
    let out = tokio::time::timeout(
        Duration::from_secs(limit),
        tokio::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The port a model server's address uses.
pub fn port_of(base: &str) -> Option<u16> {
    let host = base.split("://").nth(1).unwrap_or(base);
    let host = host.split('/').next()?;
    host.rsplit_once(':')?.1.parse().ok()
}

/// Takes readings of one local model server, once a second when asked.
pub struct Meter {
    port: u16,
    ollama: Option<String>,
    root: Option<(u32, Instant)>,
    total: Option<u64>,
    /// Processor time each program had at the last reading, and when.
    last: HashMap<u32, f64>,
    last_at: Option<Instant>,
}

impl Meter {
    /// A meter for the server at `base`; `ollama` when it is Ollama, for its
    /// graphics memory figures.
    pub fn new(base: &str, ollama: bool) -> Option<Meter> {
        Some(Meter {
            port: port_of(base)?,
            ollama: ollama.then(|| base.trim_end_matches('/').to_string()),
            root: None,
            total: None,
            last: HashMap::new(),
            last_at: None,
        })
    }

    async fn root(&mut self) -> Option<u32> {
        // Looked up again now and then: a server may be restarted.
        if let Some((pid, at)) = self.root {
            if at.elapsed() < Duration::from_secs(15) {
                return Some(pid);
            }
        }
        let port = self.port.to_string();
        let text = if cfg!(windows) {
            output("netstat", &["-ano", "-p", "TCP"]).await.unwrap_or_default()
        } else {
            output("lsof", &["-nP", &format!("-iTCP:{port}"), "-sTCP:LISTEN", "-t"])
                .await
                .unwrap_or_default()
        };
        let pid = match listener_from(&text, self.port) {
            Some(p) => p,
            // Linux without lsof: ss names the listening program as pid=N.
            None if cfg!(target_os = "linux") => {
                let ss = output("ss", &["-ltnpH", &format!("sport = :{port}")]).await?;
                ss.split("pid=")
                    .nth(1)?
                    .split(|c: char| !c.is_ascii_digit())
                    .next()?
                    .parse()
                    .ok()?
            }
            None => return None,
        };
        self.root = Some((pid, Instant::now()));
        Some(pid)
    }

    async fn total(&mut self) -> u64 {
        if let Some(t) = self.total {
            return t;
        }
        let t = if cfg!(target_os = "macos") {
            output("sysctl", &["-n", "hw.memsize"])
                .await
                .and_then(|s| s.trim().parse().ok())
        } else if cfg!(windows) {
            output(
                "powershell",
                &[
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "(Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory",
                ],
            )
            .await
            .and_then(|s| s.trim().parse().ok())
        } else {
            std::fs::read_to_string("/proc/meminfo").ok().and_then(|m| {
                m.lines()
                    .find(|l| l.starts_with("MemTotal:"))
                    .and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
                    .map(|k| k * 1024)
            })
        }
        .unwrap_or(0);
        // A reading that failed is tried again next time, never kept as zero.
        if t > 0 {
            self.total = Some(t);
        }
        t
    }

    async fn procs(&self) -> Vec<Proc> {
        if cfg!(windows) {
            let script = "Get-CimInstance Win32_Process | ForEach-Object { \"$($_.ProcessId) $($_.ParentProcessId) $([double]($_.KernelModeTime + $_.UserModeTime) / 1e7) $($_.WorkingSetSize)\" }";
            let text = output("powershell", &["-NoProfile", "-NonInteractive", "-Command", script])
                .await
                .unwrap_or_default();
            text.lines()
                .filter_map(|l| {
                    let mut w = l.split_whitespace();
                    Some(Proc {
                        pid: w.next()?.parse().ok()?,
                        parent: w.next()?.parse().ok()?,
                        cpu: None,
                        cpu_time: Some(w.next()?.replace(',', ".").parse().ok()?),
                        memory: w.next()?.parse().ok()?,
                    })
                })
                .collect()
        } else if cfg!(target_os = "linux") {
            let mut out = Vec::new();
            let Ok(dir) = std::fs::read_dir("/proc") else {
                return out;
            };
            for e in dir.flatten() {
                let Some(pid) = e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else {
                    continue;
                };
                if let Ok(t) = std::fs::read_to_string(e.path().join("stat")) {
                    if let Some(p) = read_proc_stat(pid, &t, 4096, 100.0) {
                        out.push(p);
                    }
                }
            }
            out
        } else {
            read_ps(
                &output("ps", &["-A", "-o", "pid=,ppid=,time=,rss="])
                    .await
                    .unwrap_or_default(),
            )
        }
    }

    /// A reading, or `None` when the server's programs cannot be found.
    pub async fn read(&mut self) -> Option<Sample> {
        let root = self.root().await?;
        let total = self.total().await;
        let procs = self.procs().await;
        let fam = family(&procs, root);
        if fam.is_empty() {
            self.root = None;
            return None;
        }
        let now = Instant::now();
        let secs = self.last_at.map(|t| now.duration_since(t).as_secs_f64()).unwrap_or(0.0);
        let mut cpu = 0.0;
        let mut seen = HashMap::new();
        for p in &fam {
            match (p.cpu, p.cpu_time) {
                (Some(c), _) => cpu += c,
                (None, Some(t)) => {
                    if let Some(before) = self.last.get(&p.pid) {
                        if secs > 0.0 {
                            cpu += ((t - before) / secs * 100.0).max(0.0);
                        }
                    }
                    seen.insert(p.pid, t);
                }
                _ => {}
            }
        }
        self.last = seen;
        self.last_at = Some(now);
        let gpu = match &self.ollama {
            Some(base) => {
                let got = crate::model::client()
                    .get(format!("{base}/api/ps"))
                    .timeout(Duration::from_secs(2))
                    .send()
                    .await
                    .ok();
                match got {
                    Some(r) if r.status().is_success() => r
                        .json::<serde_json::Value>()
                        .await
                        .ok()
                        .as_ref()
                        .and_then(read_ollama_ps),
                    _ => None,
                }
            }
            None => None,
        };
        Some(Sample {
            cpu,
            memory: fam.iter().map(|p| p.memory).sum(),
            total,
            gpu,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_and_every_program_it_started_are_counted() {
        let ps = "  1     0   0:00.10   100\n 500     1   0:12.50  2048\n 501   500  1:02:03.25 4096000\n 502   501   0:03.00  10\n 900     1  2-01:00:00 999\n";
        let procs = read_ps(ps);
        assert_eq!(procs.len(), 5);
        let fam = family(&procs, 500);
        assert_eq!(fam.iter().map(|p| p.pid).collect::<Vec<_>>(), vec![500, 501, 502]);
        let t: f64 = fam.iter().filter_map(|p| p.cpu_time).sum();
        assert!((t - (12.5 + 3723.25 + 3.0)).abs() < 1e-6, "{t}");
        assert_eq!(cpu_seconds("2-01:00:00"), Some(176_400.0));
        assert_eq!(fam.iter().map(|p| p.memory).sum::<u64>(), (2048 + 4096000 + 10) * 1024);
    }

    #[test]
    fn reads_linux_process_files() {
        let stat = "4321 (ollama runner) S 4000 4321 4321 0 -1 4194560 100 0 0 0 250 50 0 0 20 0 9 0 1000 900000000 51200 18446744073709551615";
        let p = read_proc_stat(4321, stat, 4096, 100.0).unwrap();
        assert_eq!((p.parent, p.memory), (4000, 51200 * 4096));
        assert!((p.cpu_time.unwrap() - 3.0).abs() < 1e-9);
    }

    #[test]
    fn finds_the_listener_on_each_system() {
        assert_eq!(listener_from("4321\n", 11434), Some(4321));
        let netstat = "  Proto  Local Address          Foreign Address        State           PID\n  TCP    127.0.0.1:11434        0.0.0.0:0              LISTENING       7788\n";
        assert_eq!(listener_from(netstat, 11434), Some(7788));
        assert_eq!(listener_from(netstat, 1234), None);
        assert_eq!(port_of("http://localhost:11434"), Some(11434));
        assert_eq!(port_of("http://127.0.0.1:1234/v1"), Some(1234));
        assert_eq!(port_of("https://models.example.com/v1"), None);
    }

    #[test]
    fn reads_how_much_of_a_model_is_in_graphics_memory() {
        let v = serde_json::json!({ "models": [{ "size": 6_000_000_000u64, "size_vram": 4_500_000_000u64 }] });
        assert_eq!(read_ollama_ps(&v), Some((4_500_000_000, 6_000_000_000)));
        assert_eq!(read_ollama_ps(&serde_json::json!({ "models": [] })), None);
    }

    /// The meter finds and reads a program listening on a port: here, the
    /// test itself. Runs on every system the checks run on.
    #[tokio::test]
    async fn reads_the_program_listening_on_a_port() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut m = Meter::new(&format!("http://127.0.0.1:{port}"), false).unwrap();
        // A cold machine can be slow to answer the first time: up to three tries.
        let mut first = None;
        for _ in 0..3 {
            first = m.read().await;
            if first.is_some() {
                break;
            }
        }
        let busy = std::thread::spawn(|| {
            let t = std::time::Instant::now();
            let mut x = 0u64;
            while t.elapsed() < Duration::from_millis(1200) {
                x = x.wrapping_add(1);
            }
            x
        });
        let _ = busy.join();
        let second = m.read().await;
        drop(listener);
        let (Some(_), Some(s)) = (first, second) else {
            panic!("no reading of the listening program on this system");
        };
        assert!(s.memory > 0 && s.total > s.memory, "{s:?}");
        assert!(s.cpu > 10.0, "one busy thread should show: {s:?}");
    }

    /// Reads a real server: `HASHGENTIC_METER_PORT=<port> cargo test --lib reads_a_live_server -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn reads_a_live_server() {
        let port = std::env::var("HASHGENTIC_METER_PORT").expect("a port to read");
        let mut m = Meter::new(&format!("http://127.0.0.1:{port}"), false).unwrap();
        let first = m.read().await.expect("a reading");
        tokio::time::sleep(Duration::from_millis(1200)).await;
        let second = m.read().await.expect("a reading");
        println!("first {first:?}\nsecond {second:?}");
        assert!(second.memory > 1_000_000 && second.total > second.memory);
    }
}
