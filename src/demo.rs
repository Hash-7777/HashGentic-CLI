//! The pretend model.
//!
//! It plays a scripted run so the whole screen can be built, tried and tested
//! before a real model is connected: it thinks, plans, reads, asks for a yes,
//! changes a file, runs the tests and answers, streaming word by word. It
//! touches nothing on disk. The header says "pretend model" while it is in use.

use crate::agent::{AgentEvent, Choice, Decision, DiffLine, PlanItem, PlanState, Reply, StepKind};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::time::sleep;

pub const NAME: &str = "pretend model";
pub const WINDOW: u64 = 128_000;

/// How quickly the pretend model writes: a delay per word.
#[derive(Clone, Copy)]
pub struct Pace {
    pub word: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Pace {
            word: Duration::from_millis(28),
        }
    }
}

struct Run {
    tx: UnboundedSender<AgentEvent>,
    rx: UnboundedReceiver<Reply>,
    pace: Pace,
    used: u64,
}

impl Run {
    fn send(&self, e: AgentEvent) -> bool {
        self.tx.send(e).is_ok()
    }

    async fn pause(&self, ms: u64) {
        sleep(Duration::from_millis(ms)).await;
    }

    async fn stream_thinking(&mut self, text: &str) {
        self.send(AgentEvent::ThinkingStart);
        for word in text.split_inclusive(' ') {
            self.send(AgentEvent::ThinkingDelta(word.to_string()));
            self.used += 2;
            sleep(self.pace.word).await;
        }
        self.send(AgentEvent::ThinkingEnd);
        self.usage();
    }

    async fn stream_text(&mut self, text: &str) {
        // Split keeping spaces and line breaks with the words they follow.
        let mut word = String::new();
        for ch in text.chars() {
            word.push(ch);
            if ch == ' ' || ch == '\n' {
                self.send(AgentEvent::TextDelta(std::mem::take(&mut word)));
                self.used += 2;
                sleep(self.pace.word).await;
            }
        }
        if !word.is_empty() {
            self.send(AgentEvent::TextDelta(word));
        }
        self.send(AgentEvent::TextEnd);
        self.usage();
    }

    fn usage(&self) {
        self.send(AgentEvent::Usage {
            used: self.used,
            window: WINDOW,
        });
    }

    async fn step(&mut self, id: u64, kind: StepKind, target: &str, detail: &str, ms: u64) {
        self.send(AgentEvent::StepStart {
            id,
            kind,
            target: target.to_string(),
        });
        self.pause(ms).await;
        self.used += 900;
        self.send(AgentEvent::StepEnd {
            id,
            detail: detail.to_string(),
            ok: true,
        });
        self.usage();
    }

    async fn wait_permission(&mut self, id: u64) -> Option<Decision> {
        while let Some(r) = self.rx.recv().await {
            if let Reply::Permission(rid, d) = r {
                if rid == id {
                    return Some(d);
                }
            }
        }
        None
    }

    async fn wait_answer(&mut self, id: u64) -> Option<String> {
        while let Some(r) = self.rx.recv().await {
            if let Reply::Answer(rid, a) = r {
                if rid == id {
                    return Some(a);
                }
            }
        }
        None
    }
}

fn plan(states: [PlanState; 3]) -> Vec<PlanItem> {
    let texts = [
        "Read the settings page and its tests",
        "Add the switch and save the choice",
        "Run the tests",
    ];
    texts
        .iter()
        .zip(states)
        .map(|(t, s)| PlanItem {
            text: t.to_string(),
            state: s,
        })
        .collect()
}

/// Plays one run for `prompt`, sending events until it is done or stopped.
pub async fn run(prompt: String, tx: UnboundedSender<AgentEvent>, rx: UnboundedReceiver<Reply>, pace: Pace, used: u64) {
    let started = Instant::now();
    let mut r = Run {
        tx,
        rx,
        pace,
        used: used + 1200 + prompt.len() as u64,
    };
    r.usage();
    let low = prompt.to_lowercase();
    let is_question = low.trim_end().ends_with('?')
        || ["how ", "what ", "why ", "explain", "where "]
            .iter()
            .any(|w| low.starts_with(w));
    let wants_question = low.contains("ask me") || low.contains("choose") || low.contains("which");

    if wants_question {
        ask_scenario(&mut r).await;
    } else if is_question {
        answer_scenario(&mut r).await;
    } else {
        change_scenario(&mut r).await;
    }
    r.send(AgentEvent::Done {
        elapsed: started.elapsed(),
    });
}

async fn answer_scenario(r: &mut Run) {
    r.stream_thinking(
        "The question is about how the settings are kept. I will look at where the store is written before I answer, so the answer points at real lines.",
    )
    .await;
    r.step(1, StepKind::Search, "store.set", "3 places", 500).await;
    r.step(2, StepKind::Read, "src/store.js", "64 lines", 400).await;
    r.stream_text(
        "Settings are kept by **store**, a small wrapper around a file in the app's own folder.\n\n\
         - `store.get(key)` reads a value, or nothing when it was never set.\n\
         - `store.set(key, value)` writes it and saves the file at once.\n\n\
         ```js\nconst theme = store.get('theme') ?? 'light';\n```\n\n\
         Each choice survives a restart, because the file is written on every change. Want me to show where the file lives?",
    )
    .await;
}

async fn ask_scenario(r: &mut Run) {
    r.stream_thinking(
        "There are two sensible places to keep the choice, and they behave differently for someone with two computers. This is a choice for the person, so I will ask before I start.",
    )
    .await;
    r.send(AgentEvent::AskQuestion {
        id: 7,
        question: "Where should the dark mode choice be kept?".into(),
        choices: vec![
            Choice {
                label: "On this computer only".into(),
                hint: "simple, nothing to sign in to".into(),
            },
            Choice {
                label: "In the person's account".into(),
                hint: "the same choice on every device".into(),
            },
        ],
    });
    let Some(answer) = r.wait_answer(7).await else { return };
    r.stream_text(&format!(
        "Understood: **{answer}**. I will keep the choice there and leave everything else as it is. Want me to start?"
    ))
    .await;
}

async fn change_scenario(r: &mut Run) {
    r.stream_thinking(
        "The theme is fixed to 'light' on line 41 of settings.js. The app already saves other choices in store, so I will reuse that instead of adding a new way to save. Then I run npm test to prove the switch works.",
    )
    .await;
    r.send(AgentEvent::Plan(plan([
        PlanState::Working,
        PlanState::Waiting,
        PlanState::Waiting,
    ])));
    r.step(1, StepKind::Read, "src/settings.js", "142 lines", 450).await;
    r.step(2, StepKind::Read, "test/settings.test.js", "58 lines", 350)
        .await;
    r.send(AgentEvent::Plan(plan([
        PlanState::Done,
        PlanState::Working,
        PlanState::Waiting,
    ])));
    r.pause(200).await;
    r.send(AgentEvent::Diff {
        path: "src/settings.js".into(),
        added: 3,
        removed: 1,
        lines: vec![
            DiffLine::Context(40, "export function settingsPage(store) {".into()),
            DiffLine::Removed(41, "  const theme = 'light';".into()),
            DiffLine::Added(41, "  const theme = store.get('theme') ?? 'light';".into()),
            DiffLine::Added(42, "  row('Dark mode', toggle(theme === 'dark', (on) =>".into()),
            DiffLine::Added(43, "    store.set('theme', on ? 'dark' : 'light')));".into()),
            DiffLine::Context(44, "  return page;".into()),
        ],
    });
    r.send(AgentEvent::AskPermission {
        id: 3,
        action: "Change this file?".into(),
        target: "src/settings.js".into(),
    });
    let Some(decision) = r.wait_permission(3).await else {
        return;
    };
    if let Decision::No(why) = decision {
        r.stream_thinking(
            "The change was turned down. I will not touch the file, and I will say what I would do instead.",
        )
        .await;
        let why = if why.trim().is_empty() {
            String::from("no reason given")
        } else {
            why
        };
        r.stream_text(&format!(
            "I left **src/settings.js** as it was ({why}). Tell me how you would like the switch to work and I will plan it again."
        ))
        .await;
        return;
    }
    r.step(3, StepKind::Change, "src/settings.js", "+3 -1", 300).await;
    r.send(AgentEvent::Plan(plan([
        PlanState::Done,
        PlanState::Done,
        PlanState::Working,
    ])));
    r.step(4, StepKind::Run, "npm test", "14 passed", 1100).await;
    r.send(AgentEvent::Plan(plan([
        PlanState::Done,
        PlanState::Done,
        PlanState::Done,
    ])));
    r.send(AgentEvent::Proven("npm test passed after the change".into()));
    r.stream_text(
        "The settings page now has a **Dark mode** switch. The choice is saved with the other settings in `store`, so it survives a restart. I changed only `src/settings.js`, and `npm test` passed, 14 of 14.\n\nWant me to add a test for the switch itself?",
    )
    .await;
}
