//! What the agent tells the screen, and what the screen tells the agent.
//!
//! The screen only ever reads these events, so whatever drives a run
//! and test the screen and the real harness that follows speak the same
//! language.

use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepKind {
    Read,
    Search,
    Change,
    Create,
    Run,
    Check,
    /// A fact kept for future conversations.
    Remember,
}

impl StepKind {
    /// The word shown in front of the step while it runs and after.
    pub fn verb(&self, done: bool) -> &'static str {
        match (self, done) {
            (StepKind::Read, false) => "reading",
            (StepKind::Read, true) => "read",
            (StepKind::Search, false) => "searching",
            (StepKind::Search, true) => "searched",
            (StepKind::Change, false) => "changing",
            (StepKind::Change, true) => "changed",
            (StepKind::Create, false) => "creating",
            (StepKind::Create, true) => "created",
            (StepKind::Run, false) => "running",
            (StepKind::Run, true) => "ran",
            (StepKind::Check, false) => "checking",
            (StepKind::Check, true) => "checked",
            (StepKind::Remember, false) => "remembering",
            (StepKind::Remember, true) => "remembered",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffLine {
    Context(usize, String),
    Added(usize, String),
    Removed(usize, String),
    /// Lines left out between two parts of a change.
    Gap(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanState {
    Waiting,
    Working,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanItem {
    pub text: String,
    pub state: PlanState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    pub hint: String,
}

/// The steps of /compact as they happen, with the tokens each saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompactStep {
    Shrank(u64),
    Summed { turns: usize, saved: u64 },
    Kept,
    Done { before: u64, after: u64 },
    Nothing(String),
}

#[derive(Clone, Debug)]
pub enum AgentEvent {
    /// Directions incorporated into conversation history.
    Steered(usize),
    /// A pending question or approval is no longer applicable.
    Superseded(u64),
    ThinkingStart,
    ThinkingDelta(String),
    ThinkingEnd,
    TextDelta(String),
    TextEnd,
    Plan(Vec<PlanItem>),
    TrackedPath(String),
    /// First approved folder becomes the base for relative paths in this chat.
    ProjectOpened(std::path::PathBuf),
    EnableTracker,
    StepStart {
        id: u64,
        kind: StepKind,
        target: String,
    },
    StepEnd {
        id: u64,
        detail: String,
        ok: bool,
    },
    Diff {
        path: String,
        added: usize,
        removed: usize,
        lines: Vec<DiffLine>,
    },
    /// The agent waits for a yes before it changes something.
    AskPermission {
        id: u64,
        action: String,
        target: String,
    },
    /// The agent waits for an answer to a question.
    AskQuestion {
        id: u64,
        question: String,
        choices: Vec<Choice>,
    },
    Usage {
        used: u64,
        window: u64,
    },
    /// How fast the model wrote its last reply, in tokens a second.
    Speed(f64),
    /// A running step's progress: time so far and the last line it printed.
    StepProgress {
        id: u64,
        detail: String,
    },
    /// The run proved its change: the checks that ran and passed.
    Proven(String),
    /// A step of /compact.
    Compact(CompactStep),
    /// Something the person should know that is not part of the answer.
    Note(String),
    /// The conversation as the model now knows it, to carry into the next run.
    History(Vec<crate::model::Msg>),
    Done {
        elapsed: Duration,
    },
    Error(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Yes,
    /// Yes, and do not ask again for this kind of change in this folder.
    Always,
    /// No, with what to do instead.
    No(String),
}

#[derive(Clone, Debug)]
pub enum Reply {
    Permission(u64, Decision),
    Answer(u64, String),
    /// A message the person sent now, to steer the current run.
    Add(String),
}
