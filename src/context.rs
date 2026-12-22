//! What the model is sent of a long conversation, within one chat.
//!
//! The instructions and the tool list are sent whole on every turn and are
//! never cut: they are what makes the model an agent. The conversation gives
//! way around them, in this order, and only as far as it must:
//!
//! 1. Output the agent has already acted on. A tool result from an earlier
//!    turn becomes one line saying what it was and that the tool can be run
//!    again; long text the agent already wrote into a file is not repeated in
//!    its call; an old picture is not sent again. The newest turns stay whole.
//! 2. Older turns roll into a record of what they left standing: every
//!    request the person made, the plan as last set, the files changed, the
//!    commands run and how they ended, what failed, the files read. It is
//!    worked out from the messages alone, so it cannot invent anything, and
//!    when it is too long the files read go first and the requests never.
//! 3. A hard limit: when the newest turn alone would overflow the window, its
//!    longest results keep their start and end. Nothing is ever sent past the
//!    window.
//!
//! Past conversations are not part of it: a chat starts empty, with only the
//! facts and project lessons the person asked to keep.

use crate::model::{Msg, ToolCall};
use serde_json::Value;

/// The first line of the record that stands for older turns.
pub const RECORD_HEAD: &str = "Record of the earlier part of this conversation";

/// A result longer than this, from a turn already acted on, gives way.
const OLD_RESULT: usize = 600;
/// A string in an old tool call longer than this is not sent again.
const OLD_ARG: usize = 400;

/// Tools that change files, and the word for what they did.
pub const CHANGES: &[(&str, &str)] = &[
    ("edit_file", "edited"),
    ("write_file", "written"),
    ("move_file", "moved"),
    ("delete_file", "deleted"),
    ("write_pdf", "written"),
    ("write_word", "written"),
    ("write_excel", "written"),
    ("edit_excel", "edited"),
    ("recalculate_excel", "recalculated"),
    ("write_powerpoint", "written"),
    ("convert_file", "converted"),
    ("generate_image", "made"),
];

/// A call in a few words: `read_file(src/a.rs)`.
pub fn describe(c: &ToolCall) -> String {
    let main = ["path", "command", "query", "url", "pattern", "name", "from", "save_as"]
        .iter()
        .find_map(|k| c.args.get(*k).and_then(Value::as_str))
        .unwrap_or("");
    let main: String = main.lines().next().unwrap_or("").chars().take(120).collect();
    format!("{}({main})", c.name)
}

/// Long strings inside old call arguments, replaced by their length.
fn shorten_args(v: &mut Value) -> usize {
    match v {
        Value::String(s) if s.len() > OLD_ARG => {
            let saved = s.len();
            *s = format!("({saved} characters, already sent)");
            saved.saturating_sub(s.len())
        }
        Value::Array(a) => a.iter_mut().map(shorten_args).sum(),
        Value::Object(o) => o.values_mut().map(shorten_args).sum(),
        _ => 0,
    }
}

/// The line an old result becomes.
fn stand_in(call: Option<&ToolCall>, content: &str) -> String {
    let what = call.map(describe).unwrap_or_else(|| "a tool".into());
    let lines = content.lines().count();
    let first = content.lines().next().unwrap_or("");
    if first.starts_with("Error:") {
        // Preserve failure status for any later roll-up.
        return first.chars().take(200).collect();
    }
    if first.starts_with("exit code") {
        let tail = crate::harness::passed_count(content)
            .map(|p| format!(", {p}"))
            .unwrap_or_default();
        return format!(
            "{}{tail}\n[Earlier result of {what}. Output omitted.]",
            first.chars().take(160).collect::<String>()
        );
    }
    format!("[Earlier result of {what}: {lines} lines. Left out to make room; run the tool again to see it.]")
}

/// Step 1: older output gives way, oldest first, until `over` characters are
/// saved or nothing before `keep_from` is left to shorten. Returns what was saved.
pub fn shrink_old(history: &mut [Msg], keep_from: usize, over: usize) -> usize {
    let saved = shrink(history, keep_from, over, false);
    // The guide a task follows goes last.
    if saved < over {
        return saved + shrink(history, keep_from, over - saved, true);
    }
    saved
}

fn shrink(history: &mut [Msg], keep_from: usize, over: usize, guides: bool) -> usize {
    // Local servers often restart call IDs at zero on every assistant turn.
    let mut pending: &[ToolCall] = &[];
    let mut saved = 0usize;
    for m in history.iter_mut().take(keep_from) {
        if saved >= over {
            break;
        }
        match m {
            Msg::Tool { name, .. } if name == "use_skill" && !guides => {}
            Msg::Tool { id, content, .. } if content.len() > OLD_RESULT && !content.starts_with("[Earlier result") => {
                let line = stand_in(pending.iter().find(|c| c.id == *id), content);
                saved += content.len().saturating_sub(line.len());
                *content = line;
            }
            Msg::Assistant { calls, .. } => {
                for c in calls.iter_mut() {
                    saved += shorten_args(&mut c.args);
                }
                pending = calls;
            }
            Msg::Images(pics) => {
                let notes: Vec<&str> = pics.iter().map(|p| p.note.as_str()).collect();
                saved += pics.len() * 6000;
                *m = Msg::User(format!(
                    "[Pictures shown earlier, left out to make room: {}]",
                    notes.join("; ")
                ));
            }
            _ => {}
        }
    }
    saved
}

/// Step 3: the newest results keep their start and end until the whole fits
/// `budget` characters. Returns whether it fits.
pub fn hard_fit(history: &mut [Msg], fixed: usize, budget: usize) -> bool {
    let size = |h: &[Msg]| fixed + h.iter().map(crate::window::msg_len).sum::<usize>();
    let mut keep = 4000usize;
    while size(history) > budget && keep >= 500 {
        for m in history.iter_mut() {
            if let Msg::Tool { content, .. } = m {
                if content.len() > keep + 200 {
                    let head: String = content.chars().take(keep * 3 / 4).collect();
                    let n = content.chars().count();
                    let tail: String = content.chars().skip(n.saturating_sub(keep / 4)).collect();
                    *content = format!("{head}\n... (the middle was left out to fit the model's window) ...\n{tail}");
                }
            }
        }
        keep /= 2;
    }
    size(history) <= budget
}

/// Step 2: the record of `msgs`, about `most` characters at most.
pub fn ledger(msgs: &[Msg], most: usize) -> String {
    let mut pending: &[ToolCall] = &[];
    let mut before = Vec::new();
    let mut requests = Vec::new();
    let mut changed: Vec<String> = Vec::new();
    let mut read: Vec<String> = Vec::new();
    let mut commands: Vec<String> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    let mut fetched: Vec<String> = Vec::new();
    let mut plan: Option<Vec<String>> = None;
    let push_once = |v: &mut Vec<String>, s: String| {
        v.retain(|x| *x != s);
        v.push(s);
    };
    for m in msgs {
        match m {
            Msg::User(t) if t.starts_with(RECORD_HEAD) => before.push(t.clone()),
            Msg::User(t) if !t.starts_with('[') => {
                requests.push(t.chars().take(400).collect::<String>().replace('\n', " "));
            }
            Msg::Assistant { calls, .. } => pending = calls,
            Msg::Tool { id, content, name } => {
                let Some(c) = pending.iter().find(|c| c.id == *id && c.name == *name) else {
                    continue;
                };
                let path = c.args["path"].as_str().unwrap_or("").to_string();
                if content.starts_with("Error:") {
                    let e: String = content.lines().next().unwrap_or("").chars().take(160).collect();
                    failed.push(format!("{} -> {e}", describe(c)));
                    continue;
                }
                if c.name == "update_plan" {
                    plan = Some(
                        c.args["items"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(|i| {
                                format!(
                                    "[{}] {}",
                                    i["state"].as_str().unwrap_or("waiting"),
                                    i["text"].as_str().unwrap_or("")
                                )
                            })
                            .collect(),
                    );
                } else if let Some((_, word)) = CHANGES.iter().find(|(n, _)| *n == c.name) {
                    let target = match c.name.as_str() {
                        "move_file" => format!(
                            "{} -> {}",
                            c.args["from"].as_str().unwrap_or(""),
                            c.args["to"].as_str().unwrap_or("")
                        ),
                        _ if path.is_empty() => describe(c),
                        _ => path.clone(),
                    };
                    push_once(&mut changed, format!("{target} ({word})"));
                } else if c.name == "run_command" {
                    let first = content.lines().next().unwrap_or("");
                    let passed = if first.contains(" passed") {
                        None
                    } else {
                        crate::harness::passed_count(content)
                    }
                    .map(|p| format!(", {p}"))
                    .unwrap_or_default();
                    let cmd: String = c.args["command"]
                        .as_str()
                        .unwrap_or("")
                        .lines()
                        .next()
                        .unwrap_or("")
                        .chars()
                        .take(120)
                        .collect();
                    commands.push(format!("{cmd} -> {first}{passed}"));
                } else if c.name == "read_file" && !path.is_empty() {
                    push_once(&mut read, path);
                } else if c.name == "fetch_url" {
                    push_once(&mut fetched, c.args["url"].as_str().unwrap_or("").to_string());
                }
            }
            _ => {}
        }
    }
    let section = |title: &str, items: &[String]| -> String {
        if items.is_empty() {
            return String::new();
        }
        let mut s = format!("\n{title}:\n");
        for i in items {
            s.push_str(&format!("- {i}\n"));
        }
        s
    };
    let newest = |v: &[String], n: usize| v[v.len().saturating_sub(n)..].to_vec();
    // Most to least kept: requests, plan, changes, then the rest.
    let build = |reads: usize, cmds: usize, fetches: usize, fails: usize| {
        let mut s =
            format!("{RECORD_HEAD} (older turns were left out to make room; this is what they left standing):\n");
        for b in &before {
            s.push_str(&format!("\nBefore that:\n{}\n", b.trim_start_matches(RECORD_HEAD)));
        }
        s.push_str(&section("Requests made, oldest first", &requests));
        s.push_str(&section("Plan as last set", plan.as_deref().unwrap_or(&[])));
        s.push_str(&section("Files changed", &changed));
        s.push_str(&section("Commands run, newest last", &newest(&commands, cmds)));
        s.push_str(&section("Failed", &newest(&failed, fails)));
        s.push_str(&section("Pages fetched", &newest(&fetched, fetches)));
        s.push_str(&section("Files read", &newest(&read, reads)));
        s
    };
    for (r, c, f, x) in [(20, 10, 5, 5), (8, 5, 3, 3), (0, 5, 0, 3), (0, 3, 0, 1), (0, 1, 0, 0)] {
        let s = build(r, c, f, x);
        if s.len() <= most {
            return s;
        }
    }
    // Requests are never dropped, even past the size asked for.
    build(0, 1, 0, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn call(id: &str, name: &str, args: Value) -> ToolCall {
        ToolCall {
            id: id.into(),
            name: name.into(),
            args,
        }
    }

    fn sample() -> Vec<Msg> {
        vec![
            Msg::User("add a dark mode switch".into()),
            Msg::Assistant {
                text: String::new(),
                calls: vec![
                    call("1", "read_file", json!({ "path": "src/settings.js" })),
                    call(
                        "2",
                        "update_plan",
                        json!({ "items": [{ "text": "Add the switch", "state": "done" }, { "text": "Run the tests", "state": "working" }] }),
                    ),
                ],
                thinking: vec![],
            },
            Msg::Tool {
                id: "1".into(),
                name: "read_file".into(),
                content: "line\n".repeat(400),
            },
            Msg::Tool {
                id: "2".into(),
                name: "update_plan".into(),
                content: "Plan shown (2 parts).".into(),
            },
            Msg::Assistant {
                text: String::new(),
                calls: vec![
                    call(
                        "3",
                        "edit_file",
                        json!({ "path": "src/settings.js", "new": "x".repeat(900) }),
                    ),
                    call("4", "run_command", json!({ "command": "npm test" })),
                    call("5", "write_file", json!({ "path": "/etc/hosts", "content": "y" })),
                ],
                thinking: vec![],
            },
            Msg::Tool {
                id: "3".into(),
                name: "edit_file".into(),
                content: "Changed.".into(),
            },
            Msg::Tool {
                id: "4".into(),
                name: "run_command".into(),
                content: format!("exit code 0\n{}Tests: 14 passed, 14 total", "ok\n".repeat(300)),
            },
            Msg::Tool {
                id: "5".into(),
                name: "write_file".into(),
                content: "Error: /etc/hosts is a private or system location".into(),
            },
            Msg::User("also make it remember the choice".into()),
        ]
    }

    #[test]
    fn old_output_gives_way_and_the_newest_turn_stays_whole() {
        let mut h = sample();
        h.push(Msg::Tool {
            id: "9".into(),
            name: "read_file".into(),
            content: "z".repeat(5000),
        });
        let before: usize = h.iter().map(crate::window::msg_len).sum();
        let saved = shrink_old(&mut h, 8, usize::MAX);
        let after: usize = h.iter().map(crate::window::msg_len).sum();
        assert!(saved > 1500 && after < before, "{saved} {before} {after}");
        let Msg::Tool { content, .. } = &h[2] else { panic!() };
        assert!(content.contains("read_file(src/settings.js): 400 lines"), "{content}");
        let Msg::Tool { content, .. } = &h[6] else { panic!() };
        assert!(content.contains("exit code 0, 14 passed"), "{content}");
        let Msg::Assistant { calls, .. } = &h[4] else { panic!() };
        assert!(calls[0].args["new"].as_str().unwrap().contains("900 characters"));
        // After keep_from: untouched.
        let Msg::Tool { content, .. } = &h[9] else { panic!() };
        assert_eq!(content.len(), 5000);
    }

    #[test]
    fn long_local_runs_reuse_ids_without_reassigning_results() {
        let mut history = Vec::new();
        let mut step = |name: &str, args, content: String| {
            history.push(Msg::Assistant {
                text: String::new(),
                calls: vec![call("call_0", name, args)],
                thinking: vec![],
            });
            history.push(Msg::Tool {
                id: "call_0".into(),
                name: name.into(),
                content,
            });
        };
        step(
            "update_plan",
            json!({"items":[{"text":"Run checks","state":"working"}]}),
            "Plan shown".into(),
        );
        for i in 0..80 {
            step(
                "read_file",
                json!({"path":format!("src/{i}.rs")}),
                "source\n".repeat(300),
            );
        }
        step("edit_file", json!({"path":"keep.rs"}), "Error: declined".repeat(80));
        step("edit_file", json!({"path":"fix.rs"}), "Changed fix.rs".into());
        step(
            "update_plan",
            json!({"items":[{"text":"False success","state":"done"}]}),
            "Error: check failed".into(),
        );
        step(
            "run_command",
            json!({"command":"cargo test"}),
            format!("exit code 1\n{}2 passed", "output\n".repeat(400)),
        );
        for compact in [false, true] {
            if compact {
                shrink_old(&mut history, usize::MAX, usize::MAX);
                let Msg::Tool { content, .. } = &history[3] else {
                    panic!()
                };
                assert!(content.contains("read_file(src/0.rs)"));
            }
            let record = ledger(&history, 6000);
            for text in [
                "[working] Run checks",
                "keep.rs) -> Error:",
                "fix.rs (edited)",
                "cargo test -> exit code 1, 2 passed",
                "src/79.rs",
            ] {
                assert!(record.contains(text), "{text} missing in {record}");
            }
            assert!(!record.contains("keep.rs (edited)") && !record.contains("False success"));
        }
    }

    #[test]
    fn a_loaded_guide_is_the_last_to_go() {
        let result = |name: &str| Msg::Tool {
            id: "1".into(),
            name: name.into(),
            content: "a line\n".repeat(1000),
        };
        let len = |m: &Msg| match m {
            Msg::Tool { content, .. } => content.len(),
            _ => 0,
        };
        let mut h = vec![result("use_skill"), result("read_file"), Msg::User("go on".into())];
        shrink_old(&mut h, 2, 1000);
        assert!(len(&h[0]) == 7000 && len(&h[1]) < 300);
        shrink_old(&mut h, 2, usize::MAX);
        assert!(len(&h[0]) < 300);
    }

    #[test]
    fn shrinking_stops_once_enough_is_saved() {
        let mut h = sample();
        shrink_old(&mut h, 8, 10);
        // The read result went first; the command output was not needed.
        let Msg::Tool { content, .. } = &h[6] else { panic!() };
        assert!(content.len() > 600);
    }

    #[test]
    fn the_record_keeps_what_was_left_standing() {
        let r = ledger(&sample(), 4000);
        assert!(r.starts_with(RECORD_HEAD));
        assert!(
            r.contains("- add a dark mode switch") && r.contains("- also make it remember the choice"),
            "{r}"
        );
        assert!(
            r.contains("[done] Add the switch") && r.contains("[working] Run the tests"),
            "{r}"
        );
        assert!(r.contains("src/settings.js (edited)"), "{r}");
        assert!(r.contains("npm test -> exit code 0, 14 passed"), "{r}");
        assert!(r.contains("write_file(/etc/hosts) -> Error:"), "{r}");
        assert!(r.contains("Files read:\n- src/settings.js"), "{r}");
        // A failed write is not a changed file.
        assert!(!r.contains("/etc/hosts (written)"), "{r}");
    }

    #[test]
    fn a_short_record_drops_what_was_read_before_any_request() {
        let r = ledger(&sample(), 330);
        assert!(!r.contains("Files read"), "{r}");
        assert!(r.contains("add a dark mode switch"), "{r}");
    }

    #[test]
    fn an_earlier_record_is_carried_into_the_next() {
        let first = ledger(&sample(), 4000);
        let msgs = vec![Msg::User(first), Msg::User("now add a test".into())];
        let r = ledger(&msgs, 8000);
        assert!(
            r.contains("Before that:") && r.contains("src/settings.js (edited)") && r.contains("now add a test"),
            "{r}"
        );
    }

    #[test]
    fn the_newest_results_keep_start_and_end_to_fit() {
        let mut h = vec![
            Msg::User("go".into()),
            Msg::Tool {
                id: "1".into(),
                name: "read_file".into(),
                content: format!("START{}END", "m".repeat(20000)),
            },
        ];
        assert!(hard_fit(&mut h, 1000, 6000));
        let Msg::Tool { content, .. } = &h[1] else { panic!() };
        assert!(
            content.starts_with("START") && content.ends_with("END") && content.contains("left out"),
            "{}",
            content.len()
        );
    }
}
