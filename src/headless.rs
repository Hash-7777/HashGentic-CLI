//! Headless runs: `hashgentic -p "task"` does the task without the screen,
//! for scripts and other tools.
//!
//! The answer goes to standard output; steps and thinking go to standard
//! error. With `--json`, every event is one JSON line on standard output.
//! Nobody is there to answer a question, so the permission level is fixed by
//! flags: by default every change and command that would be asked about is
//! refused and the agent is told why; `--auto` lets it change files and run
//! commands in the project (`--allow-edits` is the same); `--god` never holds
//! it back. The blocklist always applies.
//!
//! Exit codes: 0 done, 1 the run stopped on an error, 2 it could not start.

use crate::agent::{AgentEvent, Decision, Reply};
use crate::harness::{self, Grants};
use crate::keys::Keys;
use crate::settings::{Permission, Settings};
use crate::tools::{Undo, Workspace};
use serde_json::json;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::unbounded_channel;

pub struct Options {
    pub prompt: String,
    pub project: bool,
    pub model: Option<String>,
    pub json: bool,
    pub allow_edits: bool,
    pub auto: bool,
    pub god: bool,
    pub verbose: bool,
}

fn event_json(e: &AgentEvent) -> serde_json::Value {
    match e {
        AgentEvent::Compact(step) => json!({ "type": "compact", "step": format!("{step:?}") }),
        AgentEvent::ThinkingStart => json!({ "type": "thinking_start" }),
        AgentEvent::ThinkingDelta(t) => json!({ "type": "thinking", "text": t }),
        AgentEvent::ThinkingEnd => json!({ "type": "thinking_end" }),
        AgentEvent::TextDelta(t) => json!({ "type": "text", "text": t }),
        AgentEvent::TextEnd => json!({ "type": "text_end" }),
        AgentEvent::Steered(_)
        | AgentEvent::Superseded(_)
        | AgentEvent::TrackedPath(_)
        | AgentEvent::ProjectOpened(_)
        | AgentEvent::EnableTracker => {
            unreachable!("tracking is interactive only")
        }
        AgentEvent::Plan(items) => {
            json!({ "type": "plan", "items": items.iter().map(|i| json!({ "text": i.text, "state": format!("{:?}", i.state).to_lowercase() })).collect::<Vec<_>>() })
        }
        AgentEvent::StepStart { id, kind, target } => {
            json!({ "type": "step_start", "id": id, "kind": kind.verb(false), "target": target })
        }
        AgentEvent::StepEnd { id, detail, ok } => json!({ "type": "step_end", "id": id, "detail": detail, "ok": ok }),
        AgentEvent::Diff {
            path, added, removed, ..
        } => json!({ "type": "diff", "path": path, "added": added, "removed": removed }),
        AgentEvent::AskPermission { action, target, .. } => {
            json!({ "type": "permission", "action": action, "target": target })
        }
        AgentEvent::AskQuestion { question, .. } => json!({ "type": "question", "question": question }),
        AgentEvent::Usage { used, window } => json!({ "type": "usage", "used": used, "window": window }),
        AgentEvent::Speed(s) => json!({ "type": "speed", "tokens_per_second": (s * 10.0).round() / 10.0 }),
        AgentEvent::StepProgress { id, detail } => json!({ "type": "step_progress", "id": id, "detail": detail }),
        AgentEvent::Proven(t) => json!({ "type": "proven", "text": t }),
        AgentEvent::History(_) => json!({ "type": "history" }),
        AgentEvent::Note(t) => json!({ "type": "note", "text": t }),
        AgentEvent::Done { elapsed } => json!({ "type": "done", "seconds": elapsed.as_secs_f64() }),
        AgentEvent::Error(e) => json!({ "type": "error", "message": e }),
    }
}

pub async fn run(opts: Options, settings: Settings, cwd: PathBuf) -> i32 {
    let mut settings = settings;
    settings.set_permission(if opts.god {
        Permission::God
    } else if opts.auto || opts.allow_edits {
        Permission::Auto
    } else {
        Permission::Manual
    });
    let model = opts.model.clone().unwrap_or_else(|| settings.model.clone());
    if model.is_empty() {
        eprintln!("hashgentic: no model picked. Pass --model provider/model, or pick one with /model in the screen.");
        return 2;
    }
    let keys = Keys::load();
    let mut cfg = harness::Config::from_settings(&settings, &model, &keys);
    cfg.project = opts.project && harness::project_allowed(&cwd) && !harness::web_request(&opts.prompt);
    let undo: Arc<Mutex<Undo>> = Arc::default();
    let ws = Arc::new(Mutex::new(Workspace::new(cwd, undo)));
    let (tx, mut rx) = unbounded_channel::<AgentEvent>();
    let (reply_tx, reply_rx) = unbounded_channel::<Reply>();
    let run = match harness::Run::new(
        tx,
        reply_rx,
        cfg,
        ws,
        Arc::new(Mutex::new(Grants::default())),
        Vec::new(),
    ) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("hashgentic: {e}");
            return 2;
        }
    };
    let task = tokio::spawn(run.go_guarded(opts.prompt));
    let mut code = 0;
    let mut out = std::io::stdout();
    let mut err = std::io::stderr();
    while let Some(e) = rx.recv().await {
        if opts.json {
            let _ = writeln!(out, "{}", event_json(&e));
        }
        match &e {
            AgentEvent::TextDelta(t) if !opts.json => {
                let _ = write!(out, "{t}");
                let _ = out.flush();
            }
            AgentEvent::TextEnd if !opts.json => {
                let _ = writeln!(out);
            }
            AgentEvent::ThinkingStart if opts.verbose && !opts.json => {
                let _ = write!(err, "thinking: ");
            }
            AgentEvent::ThinkingDelta(t) if opts.verbose && !opts.json => {
                let _ = write!(err, "{t}");
            }
            AgentEvent::ThinkingEnd if opts.verbose && !opts.json => {
                let _ = writeln!(err, "\n");
            }
            AgentEvent::StepStart { kind, target, .. } if !opts.json => {
                let _ = writeln!(err, "{} {target}", kind.verb(false));
            }
            AgentEvent::StepEnd { detail, ok, .. } if !opts.json && !ok => {
                let _ = writeln!(err, "  {detail}");
            }
            AgentEvent::Note(t) if !opts.json => {
                let _ = writeln!(err, "{t}");
            }
            AgentEvent::Speed(sp) if opts.verbose && !opts.json => {
                let _ = writeln!(err, "speed: {sp:.1} tokens a second");
            }
            AgentEvent::Proven(t) if !opts.json => {
                let _ = writeln!(err, "[ proven ] {t}");
            }
            AgentEvent::AskPermission { id, action, target } => {
                // Nobody to ask: what the flags did not allow is refused, with the reason.
                if !opts.json {
                    let _ = writeln!(err, "refused without asking: {action} {target}");
                }
                let _ = reply_tx.send(Reply::Permission(
                    *id,
                    Decision::No(
                        "this is a headless run with nobody to ask; it was started without permission for this".into(),
                    ),
                ));
            }
            AgentEvent::AskQuestion { id, .. } => {
                let _ = reply_tx.send(Reply::Answer(
                    *id,
                    "Nobody is there to answer: choose the most sensible option yourself and say which.".into(),
                ));
            }
            AgentEvent::Error(m) => {
                code = 1;
                if !opts.json {
                    let _ = writeln!(err, "hashgentic: {m}");
                }
            }
            AgentEvent::Done { .. } => break,
            _ => {}
        }
    }
    let _ = task.await;
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_become_json_lines() {
        let v = event_json(&AgentEvent::TextDelta("hi".into()));
        assert_eq!(v["type"], "text");
        assert_eq!(v["text"], "hi");
        assert_eq!(event_json(&AgentEvent::Error("x".into()))["type"], "error");
    }
}
