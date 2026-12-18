//! When a run should be told to change course, and when it should stop.
//!
//! A run used to end at a fixed step count with nothing said, whether the
//! agent had nearly finished, was still making progress, or had been going in
//! circles for thirty steps. This watches each step and says one of three
//! things:
//!
//! - go on;
//! - go on, with a note to the model: it has made the same call with the same
//!   arguments again and again, or changed the same file many times without a
//!   passing test;
//! - stop, with the reason: it keeps repeating itself after being told, every
//!   call of its last steps has failed, or it reached the step limit without
//!   progress. The limit gives way while the run is still making progress, up
//!   to a hard ceiling.
//!
//! When a run stops, the model is asked once more, without tools, to say what
//! is done and what is not, so a run never ends in silence.

use std::collections::{HashMap, VecDeque};

/// Steps before the limit is looked at.
pub const SOFT_LIMIT: usize = 60;
/// Steps no run goes past.
pub const HARD_LIMIT: usize = 100;
/// Steps counted back when asking whether a run is still making progress.
const RECENT: usize = 10;
/// A call made this many times among the recent ones gets a note; more, a stop.
const REPEAT_NOTE: usize = 3;
const REPEAT_STOP: usize = 5;
/// Steps in a row where every call failed.
const FAILED_STOP: usize = 6;
/// Changes to one file before the run is asked to step back.
const EDITS_NOTE: usize = 8;

/// One tool call as the watcher sees it.
pub struct Seen {
    /// The call's name and arguments, the same text for the same call.
    pub signature: String,
    /// A few words for it, for a note.
    pub label: String,
    pub ok: bool,
    /// The file it changed, when it changed one.
    pub changed: Option<String>,
    /// It moved the work on: a change made, a check that passed, something new read.
    pub progress: bool,
    /// A test or build run that passed.
    pub passed: bool,
}

#[derive(Debug, PartialEq)]
pub enum Verdict {
    Go,
    /// Go on, and tell the model this.
    Note(String),
    /// Stop, for this reason.
    Stop(String),
    /// Go on past the soft limit: the run is making progress.
    Extend,
}

#[derive(Default)]
pub struct Watch {
    steps: usize,
    implementing: bool,
    revision: usize,
    checked: Option<usize>,
    recent: VecDeque<String>,
    failed_in_row: usize,
    last_progress: usize,
    edits: HashMap<String, usize>,
    told_repeat: HashMap<String, bool>,
    told_edits: HashMap<String, bool>,
    extended: bool,
    ever: std::collections::HashSet<String>,
}

impl Watch {
    pub fn expect_change(&mut self) {
        self.implementing = true;
    }

    /// A command can return a different result after a file changes. Keep
    /// repeat detection for edits themselves, including alternating edits.
    pub fn revision(&self) -> usize {
        self.revision
    }

    pub fn file_changed(&mut self) {
        self.revision += 1;
        self.implementing = true;
    }

    pub fn command_signature(&self, signature: String) -> String {
        format!("{}:{signature}", self.revision)
    }

    /// A check earns progress only once per revision. Exploration can sustain
    /// a research run, but cannot indefinitely extend an implementation.
    pub fn progress(&mut self, signature: &str, changed: bool, passed: bool) -> bool {
        if passed && self.checked != Some(self.revision) {
            self.checked = Some(self.revision);
            return true;
        }
        changed || (!self.implementing && self.ever.insert(signature.to_string()))
    }

    /// After a step that called tools.
    pub fn step(&mut self, calls: &[Seen]) -> Verdict {
        self.steps += 1;
        if calls.iter().any(|c| c.progress) {
            self.last_progress = self.steps;
        }
        if calls.iter().any(|c| c.passed) {
            self.edits.clear();
        }
        self.failed_in_row = if !calls.is_empty() && calls.iter().all(|c| !c.ok) {
            self.failed_in_row + 1
        } else {
            0
        };
        if self.failed_in_row >= FAILED_STOP {
            return Verdict::Stop(format!("every call of its last {FAILED_STOP} steps failed"));
        }
        let mut note = None;
        for c in calls {
            self.recent.push_back(c.signature.clone());
            while self.recent.len() > 2 * RECENT {
                self.recent.pop_front();
            }
            let times = self.recent.iter().filter(|s| **s == c.signature).count();
            if times >= REPEAT_STOP && self.told_repeat.get(&c.signature).copied().unwrap_or(false) {
                return Verdict::Stop(format!("it kept repeating {} after being told", c.label));
            }
            if times >= REPEAT_NOTE && !self.told_repeat.get(&c.signature).copied().unwrap_or(false) {
                self.told_repeat.insert(c.signature.clone(), true);
                note = Some(format!(
                    "{} has now been called {times} times with the same arguments, without a new approach. \
                     Use what you already have, try a different way, or finish and say what is left.",
                    c.label
                ));
            }
            if let Some(f) = &c.changed {
                let n = self.edits.entry(f.clone()).or_insert(0);
                *n += 1;
                if *n >= EDITS_NOTE && !self.told_edits.get(f).copied().unwrap_or(false) {
                    self.told_edits.insert(f.clone(), true);
                    note = Some(format!(
                        "{f} has been changed {n} times without a passing check. Step back: read it whole, \
                         find the cause, and make one change that fixes it."
                    ));
                }
            }
        }
        if self.steps >= HARD_LIMIT {
            return Verdict::Stop(format!("it reached the most steps a run may take ({HARD_LIMIT})"));
        }
        if self.steps >= SOFT_LIMIT && !self.extended {
            if self.steps - self.last_progress <= RECENT {
                self.extended = true;
                return Verdict::Extend;
            }
            return Verdict::Stop(format!(
                "it reached {SOFT_LIMIT} steps without progress in its last {RECENT}"
            ));
        }
        if self.extended && self.steps - self.last_progress > RECENT {
            return Verdict::Stop(format!("it made no progress in its last {RECENT} steps"));
        }
        match note {
            Some(n) => Verdict::Note(n),
            None => Verdict::Go,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(sig: &str, ok: bool, progress: bool) -> Seen {
        Seen {
            signature: sig.into(),
            label: sig.into(),
            ok,
            changed: None,
            progress,
            passed: false,
        }
    }

    #[test]
    fn a_repeated_call_gets_a_note_then_a_stop() {
        let mut w = Watch::default();
        assert_eq!(w.step(&[seen("read a", true, true)]), Verdict::Go);
        assert_eq!(w.step(&[seen("read a", true, false)]), Verdict::Go);
        assert!(matches!(w.step(&[seen("read a", true, false)]), Verdict::Note(n) if n.contains("3 times")));
        assert_eq!(w.step(&[seen("read a", true, false)]), Verdict::Go);
        assert!(matches!(w.step(&[seen("read a", true, false)]), Verdict::Stop(r) if r.contains("repeating")));
    }

    #[test]
    fn steps_that_all_fail_stop_the_run() {
        let mut w = Watch::default();
        for _ in 0..5 {
            assert_eq!(w.step(&[seen(&format!("x{}", w.steps), false, false)]), Verdict::Go);
        }
        assert!(matches!(w.step(&[seen("y", false, false)]), Verdict::Stop(r) if r.contains("failed")));
    }

    #[test]
    fn the_limit_gives_way_to_progress_and_stops_without_it() {
        let mut w = Watch::default();
        for i in 0..SOFT_LIMIT - 1 {
            w.step(&[seen(&format!("s{i}"), true, true)]);
        }
        assert_eq!(w.step(&[seen("last", true, true)]), Verdict::Extend);
        for i in 0..RECENT {
            assert_eq!(w.step(&[seen(&format!("t{i}"), true, false)]), Verdict::Go, "{i}");
        }
        assert!(matches!(w.step(&[seen("u", true, false)]), Verdict::Stop(r) if r.contains("no progress")));

        let mut idle = Watch::default();
        idle.step(&[seen("first", true, true)]);
        let mut v = Verdict::Go;
        for i in 1..SOFT_LIMIT {
            v = idle.step(&[seen(&format!("r{i}"), true, false)]);
        }
        assert!(matches!(v, Verdict::Stop(r) if r.contains("without progress")));
    }

    #[test]
    fn many_changes_to_one_file_get_a_note_until_a_check_passes() {
        let mut w = Watch::default();
        let edit = |i: usize| Seen {
            signature: format!("edit {i}"),
            label: "edit".into(),
            ok: true,
            changed: Some("a.rs".into()),
            progress: true,
            passed: false,
        };
        for i in 0..EDITS_NOTE - 1 {
            assert_eq!(w.step(&[edit(i)]), Verdict::Go);
        }
        assert!(matches!(w.step(&[edit(99)]), Verdict::Note(n) if n.contains("a.rs")));
    }

    #[test]
    fn exploration_extends_research_but_not_a_requested_change() {
        for implementing in [false, true] {
            let mut w = Watch::default();
            if implementing {
                w.expect_change();
            }
            for i in 1..=SOFT_LIMIT {
                let sig = format!("read {i}");
                let progress = w.progress(&sig, false, false);
                let verdict = w.step(&[seen(&sig, true, progress)]);
                if i == SOFT_LIMIT {
                    assert!(matches!(verdict, Verdict::Stop(_)) == implementing);
                    assert_eq!(verdict == Verdict::Extend, !implementing);
                }
            }
        }
    }

    #[test]
    fn checks_after_edits_are_fresh_but_repeating_on_unchanged_files_stops() {
        let mut w = Watch::default();
        for i in 0..8 {
            let before = w.revision();
            w.file_changed();
            assert_ne!(before, w.revision());
            assert_eq!(w.step(&[seen(&format!("edit {i}"), true, true)]), Verdict::Go);
            let sig = w.command_signature("test".into());
            assert!(w.progress(&sig, false, true));
            assert_eq!(w.step(&[seen(&sig, true, true)]), Verdict::Go);
            assert!(!w.progress("another check", false, true));
        }
        let sig = w.command_signature("test".into());
        for n in 2..=REPEAT_STOP {
            let v = w.step(&[seen(&sig, true, false)]);
            assert_eq!(matches!(v, Verdict::Stop(_)), n == REPEAT_STOP);
        }
    }

    #[test]
    fn productive_runs_reach_the_ceiling_and_still_stop() {
        let mut watch = Watch::default();
        watch.expect_change();
        for i in 1..=HARD_LIMIT {
            let sig = format!("write {i}");
            watch.file_changed();
            let progress = watch.progress(&sig, true, false);
            let verdict = watch.step(&[seen(&sig, true, progress)]);
            match i {
                SOFT_LIMIT => assert_eq!(verdict, Verdict::Extend),
                HARD_LIMIT => assert!(matches!(verdict, Verdict::Stop(_))),
                _ => assert_eq!(verdict, Verdict::Go),
            }
        }
    }
}
