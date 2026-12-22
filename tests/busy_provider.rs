//! A provider that is briefly busy does not end the task; an empty balance does.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// Answers the first chat request with `first`, and later ones with a reply.
fn provider(first: &'static str, message: &'static str) -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let (mut line, mut length, mut chat) = (String::new(), 0, false);
            while reader.read_line(&mut line).unwrap_or(0) > 2 {
                chat |= line.starts_with("POST");
                if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
                line.clear();
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let (status, kind, text) = if !chat {
                (
                    "200 OK",
                    "application/json",
                    r#"{"data":[{"id":"stand-in"}]}"#.to_string(),
                )
            } else if count.fetch_add(1, Ordering::SeqCst) == 0 {
                (
                    first,
                    "application/json",
                    format!(r#"{{"error":{{"message":"{message}"}}}}"#),
                )
            } else {
                let reply = r#"{"choices":[{"index":0,"delta":{"content":"All good now."},"finish_reason":"stop"}]}"#;
                (
                    "200 OK",
                    "text/event-stream",
                    format!("data: {reply}\n\ndata: [DONE]\n\n"),
                )
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\ncontent-type: {kind}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{text}",
                text.len()
            );
        }
    });
    (url, asked)
}

fn run(name: &str, url: &str) -> std::process::Output {
    ask(name, url, "Say how it is.")
}

fn ask(name: &str, url: &str, task: &str) -> std::process::Output {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("project")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_hashgentic"))
        .args(["-v", "-m", "lmstudio/stand-in", "-p", task, "-C"])
        .arg(root.join("project"))
        .env("HASHGENTIC_HOME", root.join("home"))
        .env("LMSTUDIO_URL", url)
        .output()
        .unwrap()
}

#[test]
fn a_busy_provider_is_asked_again() {
    let (url, asked) = provider("429 Too Many Requests", "Too many requests");
    let out = run("busy", &url);
    let text = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{text}");
    assert!(text.contains("All good now."), "{text}");
    assert!(text.contains("Trying again in 2 seconds"), "{text}");
    assert_eq!(asked.load(Ordering::SeqCst), 2);
}

#[test]
fn an_empty_balance_ends_the_task_at_once() {
    let (url, asked) = provider("402 Payment Required", "Insufficient Balance");
    let out = run("empty", &url);
    let text = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{text}");
    assert!(text.contains("Insufficient Balance"), "{text}");
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

#[test]
fn a_task_may_begin_with_a_dash() {
    for (name, task) in [("list", "- say how it is\n- and stop"), ("output", "-----\nError: x")] {
        let (url, _) = provider("503 Service Unavailable", "Busy");
        let out = ask(name, &url, task);
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }
    let out = ask("option", "http://127.0.0.1:9/v1", "--json");
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("right after -p"));
}
