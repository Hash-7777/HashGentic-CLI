//! What a finished or ended command leaves behind.
#![cfg(unix)]

use hashgentic::shell::run;
use std::path::Path;
use std::time::Duration;

#[tokio::test]
async fn a_background_program_does_not_hold_the_answer() {
    let t = std::time::Instant::now();
    let (out, code) = run(
        "echo first; sleep 20 & echo last",
        Path::new("."),
        Duration::from_secs(15),
    )
    .await;
    assert!(out.contains("first") && out.contains("last"), "{out}");
    assert_eq!(code, 0, "{out}");
    assert!(t.elapsed() < Duration::from_secs(8), "{:?}", t.elapsed());
}

#[tokio::test]
async fn a_command_past_its_time_ends_with_everything_it_started() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/shell-leftovers");
    std::fs::create_dir_all(&dir).unwrap();
    let late = dir.join("late.txt");
    let _ = std::fs::remove_file(&late);
    let line = "(sleep 4; echo late > late.txt) & sleep 30";
    let (out, code) = run(line, &dir, Duration::from_secs(1)).await;
    assert_eq!(code, -1);
    assert!(out.contains("ended after 1 seconds"), "{out}");
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(!late.exists());
}

#[tokio::test]
async fn a_program_left_running_can_keep_printing() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/shell-printing");
    std::fs::create_dir_all(&dir).unwrap();
    let alive = dir.join("alive.txt");
    let _ = std::fs::remove_file(&alive);
    let line = "(sleep 3; echo log line && echo log line >&2 && echo yes > alive.txt) & echo started";
    let (out, code) = run(line, &dir, Duration::from_secs(10)).await;
    assert!(code == 0 && out.contains("still running"), "{out}");
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(alive.exists());
}
