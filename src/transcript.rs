//! The conversation as a list of cells, each drawn into lines for the current
//! width. Finished cells keep their lines until the width or the view changes,
//! so scrolling a long conversation only copies lines that are already made.

use crate::agent::{Choice, DiffLine, PlanItem, PlanState, StepKind};
use crate::md;
use crate::settings::ThinkingShow;
use crate::theme::Theme;
use crate::wrap::{self, width as w};
use ratatui::text::{Line, Span};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub enum StepState {
    /// Working; what it has shown so far (time, its last line), if anything.
    Running(String),
    Done(String),
    Failed(String),
}

#[derive(Clone, Debug)]
pub enum Kind {
    User {
        text: String,
        queued: bool,
    },
    Thinking {
        text: String,
        started: Instant,
        took: Option<Duration>,
    },
    Answer {
        text: String,
        done: bool,
    },
    Plan(Vec<PlanItem>),
    Step {
        id: u64,
        kind: StepKind,
        target: String,
        state: StepState,
    },
    Diff {
        path: String,
        added: usize,
        removed: usize,
        lines: Vec<DiffLine>,
    },
    Permission {
        id: u64,
        action: String,
        target: String,
        answer: Option<String>,
        /// The choice the arrows are on: 0 yes, 1 always, 2 no.
        selected: usize,
    },
    Question {
        id: u64,
        question: String,
        choices: Vec<Choice>,
        selected: usize,
        answer: Option<String>,
    },
    Proven(String),
    Shell {
        cmd: String,
        output: String,
        code: Option<i32>,
    },
    Notice(String),
    Render {
        done: u32,
        total: u32,
        eta: Option<Duration>,
        format: String,
    },
    /// /compact at work: three steps that tick off, then before and after.
    Compact {
        shrank: Option<u64>,
        summed: Option<(usize, u64)>,
        kept: bool,
        done: Option<(u64, u64)>,
        nothing: Option<String>,
        started: Instant,
    },
    /// A command's answer: a title, a thin rule, aligned rows that wrap
    /// under themselves, and an optional quiet note.
    Card {
        title: String,
        rows: Vec<(String, String)>,
        note: Option<String>,
    },
    Done {
        took: Duration,
    },
}

pub struct Cell {
    pub kind: Kind,
    version: u64,
    cache: RefCell<Option<(ViewKey, u64, Block)>>,
}

/// A cell's drawn lines, shared with its store so a frame copies only what it shows.
pub type Block = Rc<Vec<Line<'static>>>;

/// Everything besides the cell itself that changes how it is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ViewKey {
    pub width: u16,
    pub show: ThinkingShow,
    pub fold: bool,
    pub expand: bool,
}

pub struct View<'a> {
    pub key: ViewKey,
    pub theme: &'a Theme,
    pub now: Instant,
    /// A slow beat (on, off) used to breathe what is working, when motion is on.
    pub beat: bool,
}

impl Cell {
    pub fn new(kind: Kind) -> Self {
        Cell {
            kind,
            version: 0,
            cache: RefCell::new(None),
        }
    }

    /// Call after changing `kind` so the cell is drawn again.
    pub fn touch(&mut self) {
        self.version += 1;
    }

    /// Whether this cell is still changing over time and must not be cached.
    pub fn is_live(&self) -> bool {
        match &self.kind {
            Kind::Thinking { took, .. } => took.is_none(),
            Kind::Answer { done, .. } => !done,
            Kind::Step {
                state: StepState::Running(_),
                ..
            } => true,
            Kind::Permission { answer, .. } => answer.is_none(),
            Kind::Question { answer, .. } => answer.is_none(),
            Kind::Shell { code, .. } => code.is_none(),
            Kind::Render { done, total, .. } => done < total,
            Kind::Compact { done, nothing, .. } => done.is_none() && nothing.is_none(),
            _ => false,
        }
    }

    pub fn lines(&self, v: &View) -> Block {
        if !self.is_live() {
            if let Some((key, ver, lines)) = &*self.cache.borrow() {
                if *key == v.key && *ver == self.version {
                    return Rc::clone(lines);
                }
            }
        }
        let lines = Rc::new(draw(&self.kind, v));
        if !self.is_live() {
            *self.cache.borrow_mut() = Some((v.key, self.version, Rc::clone(&lines)));
        }
        lines
    }
}

/// The left margin of the conversation for a width.
pub fn indent(width: u16) -> usize {
    if width < 60 {
        2
    } else {
        5
    }
}

fn secs(d: Duration) -> String {
    let s = d.as_secs();
    if s < 60 {
        format!("{s}s")
    } else {
        format!("{}m {}s", s / 60, s % 60)
    }
}

/// `left` and `right` on one row, `right` pushed to the end when it fits.
fn row_lr(mut left: Vec<Span<'static>>, right: Vec<Span<'static>>, width: usize) -> Line<'static> {
    let lw: usize = left.iter().map(|s| w(&s.content)).sum();
    let rw: usize = right.iter().map(|s| w(&s.content)).sum();
    if lw + rw + 3 <= width {
        left.push(Span::raw(" ".repeat(width - lw - rw)));
        left.extend(right);
    }
    Line::from(left)
}

fn draw(kind: &Kind, v: &View) -> Vec<Line<'static>> {
    let t = v.theme;
    let width = v.key.width as usize;
    let ind = indent(v.key.width);
    let pad = || Span::raw(" ".repeat(ind));
    let right_edge = width.saturating_sub(2);
    match kind {
        Kind::User { text, queued } => {
            let mut style = t.strong();
            if *queued {
                style = t.dim();
            }
            let mut out = wrap::wrap_spans(&[Span::styled(text.clone(), style)], width.saturating_sub(2), None, ind);
            if *queued {
                out.push(Line::from(vec![
                    pad(),
                    Span::styled("queued, sent when this run ends", t.faint()),
                ]));
            }
            out
        }
        Kind::Thinking { text, started, took } => {
            let live = took.is_none();
            let elapsed = took.unwrap_or_else(|| v.now.saturating_duration_since(*started));
            let show = v.key.show;
            let folded = !live && v.key.fold && !v.key.expand;
            if folded || show == ThinkingShow::Hidden && !v.key.expand {
                if !live && elapsed < QUIET_THOUGHT {
                    // A moment's thought between two steps is not worth a row;
                    // ctrl+o still opens it.
                    return vec![];
                }
                let label = if live { "thinking" } else { "thought" };
                let st = if live && !v.beat { t.gold() } else { t.faint() };
                return vec![Line::from(vec![
                    pad(),
                    Span::styled(format!("{label:<11}"), st),
                    Span::styled(secs(elapsed), t.faint()),
                ])];
            }
            let head = if live {
                let st = if v.beat { t.dim() } else { t.gold() };
                Span::styled("thinking  ", st)
            } else {
                Span::styled("thought for ", t.dim())
            };
            let hint = if v.key.expand {
                "ctrl+o  fold"
            } else {
                "ctrl+o  read it all"
            };
            let mut out = vec![row_lr(
                vec![pad(), head, Span::styled(secs(elapsed), t.dim())],
                vec![Span::styled(hint, t.faint())],
                right_edge,
            )];
            if text.trim().is_empty() {
                return out;
            }
            out.push(Line::default());
            // A reading column, not the whole width: long lines of thought are hard to follow.
            let mut body = wrap::wrap_spans(
                &[Span::styled(text.trim().to_string(), t.thinking())],
                width.saturating_sub(4).min(ind + 2 + THOUGHT_COLUMN),
                None,
                ind + 2,
            );
            let limit = match (show, v.key.expand) {
                (_, true) | (ThinkingShow::Full, _) => usize::MAX,
                (ThinkingShow::Short, _) => 2,
                _ => 5,
            };
            if body.len() > limit {
                let cut = body.len() - limit;
                body.drain(..cut);
            }
            if live {
                if let Some(last) = body.last_mut() {
                    last.spans
                        .push(Span::styled(if v.beat { " " } else { "_" }, t.gold_bright()));
                }
            }
            out.extend(body);
            out
        }
        Kind::Answer { text, .. } => md::render(text, width.saturating_sub(2), ind, t),
        Kind::Plan(items) => {
            let mut out = vec![Line::from(vec![pad(), Span::styled("plan", t.dim())])];
            for it in items {
                let (mark, mark_style, text_style) = match it.state {
                    PlanState::Done => ("[x]", t.ok(), t.text()),
                    PlanState::Working => ("[>]", t.gold_bright(), t.strong()),
                    PlanState::Waiting => ("[ ]", t.faint(), t.faint()),
                };
                let mut row = wrap::wrap_spans(
                    &[Span::styled(it.text.clone(), text_style)],
                    width.saturating_sub(2),
                    Some(vec![
                        pad(),
                        Span::raw("  "),
                        Span::styled(mark, mark_style),
                        Span::raw("  "),
                    ]),
                    ind + 7,
                );
                out.append(&mut row);
            }
            out
        }
        Kind::Step {
            kind, target, state, ..
        } => {
            let (verb, vs, detail, ds) = match state {
                StepState::Running(p) => (
                    kind.verb(false),
                    if v.beat { t.dim() } else { t.gold() },
                    wrap::truncate(p, (width / 3).max(16)),
                    t.faint(),
                ),
                StepState::Done(d) => (kind.verb(true), t.dim(), d.clone(), detail_style(t, d)),
                StepState::Failed(d) => (kind.verb(true), t.bad(), d.clone(), t.bad()),
            };
            let target_style = if matches!(kind, StepKind::Change | StepKind::Create) {
                t.strong()
            } else {
                t.text()
            };
            let col = ind + 11;
            let avail = width.saturating_sub(col + 2 + w(&detail) + 3).max(10);
            let mut spans = vec![pad(), Span::styled(format!("{verb:<11}"), vs)];
            let shown = if *kind == StepKind::Run {
                // A command reads from its start; a long script shows its first
                // line and how many more there are.
                let (first, more) = command_head(target);
                let more = if more > 0 {
                    format!("  +{more} lines")
                } else {
                    String::new()
                };
                let head = wrap::truncate(&first, avail.saturating_sub(w(&more)).max(10));
                spans.push(Span::styled(head.clone(), target_style));
                spans.push(Span::styled(more.clone(), t.faint()));
                format!("{head}{more}")
            } else {
                // A path keeps its end (the name); a search or a web address its start.
                let tgt = if *kind == StepKind::Search || target.starts_with("http") || target.starts_with("web:") {
                    wrap::truncate(target, avail)
                } else {
                    wrap::truncate_left(target, avail)
                };
                spans.push(Span::styled(tgt.clone(), target_style));
                tgt
            };
            if !detail.is_empty() {
                let used = col + w(&shown);
                let at = (ind + 60).min(right_edge).max(used + 2);
                let gap = at.saturating_sub(used + w(&detail));
                spans.push(Span::raw(" ".repeat(gap.max(2))));
                spans.extend(detail_spans(t, &detail, ds));
            }
            vec![Line::from(spans)]
        }
        Kind::Diff { lines, .. } => {
            let din = if width < 60 { ind } else { ind + 4 };
            let block = width.saturating_sub(din + 2).clamp(20, 96);
            let mut out = Vec::new();
            for l in lines {
                let (n, sign, text, style) = match l {
                    DiffLine::Context(n, s) => (*n, ' ', s.as_str(), t.dim()),
                    DiffLine::Added(n, s) => (*n, '+', s.as_str(), t.added()),
                    DiffLine::Removed(n, s) => (*n, '-', s.as_str(), t.removed()),
                    DiffLine::Gap(k) => {
                        out.push(Line::from(vec![
                            Span::raw(" ".repeat(din)),
                            Span::styled(format!("   ...  {k} lines"), t.faint()),
                        ]));
                        continue;
                    }
                };
                let head = if width < 60 {
                    format!("{n:>4} {sign} ")
                } else {
                    format!(" {n:>4}  {sign}  ")
                };
                let rows = wrap::wrap_str(text, block.saturating_sub(w(&head)).max(8));
                for (i, r) in rows.iter().enumerate() {
                    let lead = if i == 0 { head.clone() } else { " ".repeat(w(&head)) };
                    let body = format!("{lead}{r}");
                    let fill = block.saturating_sub(w(&body));
                    out.push(Line::from(vec![
                        Span::raw(" ".repeat(din)),
                        Span::styled(format!("{body}{}", " ".repeat(fill)), style),
                    ]));
                }
            }
            out
        }
        Kind::Permission {
            action,
            target,
            answer,
            selected,
            ..
        } => match answer {
            None => {
                let mut out = wrap::wrap_spans(
                    &[Span::styled(action.clone(), t.gold_bright())],
                    width.saturating_sub(2),
                    None,
                    ind,
                );
                out.extend(wrap::wrap_spans(
                    &[Span::styled(target.clone(), t.text())],
                    width.saturating_sub(2),
                    None,
                    ind + 2,
                ));
                out.push(Line::default());
                let options = [
                    "Yes",
                    "Yes, and don't ask again for this",
                    "No, and tell it what to do instead",
                ];
                for (i, o) in options.iter().enumerate() {
                    let on = i == *selected;
                    let lead = vec![
                        pad(),
                        Span::styled(
                            format!("{} {}  ", if on { t.marks.prompt } else { ' ' }, i + 1),
                            if on { t.gold_bright() } else { t.dim() },
                        ),
                    ];
                    out.extend(wrap::wrap_spans(
                        &[Span::styled(o.to_string(), if on { t.gold_bright() } else { t.text() })],
                        width.saturating_sub(2),
                        Some(lead),
                        ind + 5,
                    ));
                }
                out
            }
            // Answered: one short line. A command is shown by the step that
            // runs it, so it is not repeated here.
            Some(a) => vec![Line::from(vec![
                pad(),
                Span::styled(a.clone(), t.dim()),
                Span::raw("  "),
                Span::styled(
                    wrap::truncate(
                        &answered_what(action, target),
                        width.saturating_sub(ind + w(a) + 4).max(10),
                    ),
                    t.faint(),
                ),
            ])],
        },
        Kind::Question {
            question,
            choices,
            selected,
            answer,
            ..
        } => match answer {
            None => {
                let mut out = wrap::wrap_spans(
                    &[Span::styled(question.clone(), t.gold_bright())],
                    width.saturating_sub(2),
                    None,
                    ind,
                );
                out.push(Line::default());
                let n = choices.len() + 1;
                for i in 0..n {
                    let (label, hint) = if i < choices.len() {
                        (choices[i].label.clone(), choices[i].hint.clone())
                    } else {
                        ("Type my own answer".to_string(), String::new())
                    };
                    let on = i == *selected;
                    let mark = if on { t.marks.prompt } else { ' ' };
                    let mut lead = vec![
                        pad(),
                        Span::styled(
                            format!("{mark} {}  ", i + 1),
                            if on { t.gold_bright() } else { t.dim() },
                        ),
                    ];
                    let label_style = if on { t.gold_bright() } else { t.text() };
                    let num_w = 3 + (i + 1).to_string().len();
                    // Wide: the hint in a column of its own, wrapping under itself.
                    // Narrow, or a long label: the hint wraps under the label.
                    let col = 26;
                    let wide = width >= 70 && w(&label) < col;
                    let mut body = Vec::new();
                    if wide {
                        lead.push(Span::styled(format!("{label:<col$}"), label_style));
                    } else {
                        body.push(Span::styled(label.clone(), label_style));
                        if !hint.is_empty() {
                            body.push(Span::raw("  "));
                        }
                    }
                    if !hint.is_empty() {
                        body.push(Span::styled(hint, t.dim()));
                    }
                    let hang = ind + num_w + if wide { col } else { 0 };
                    out.extend(wrap::wrap_spans(&body, width.saturating_sub(2), Some(lead), hang));
                }
                out.push(Line::default());
                out.push(Line::from(vec![
                    pad(),
                    Span::styled(format!("1-{n} pick    enter go    esc let it decide"), t.faint()),
                ]));
                out
            }
            Some(a) => vec![
                Line::from(vec![pad(), Span::styled(question.clone(), t.dim())]),
                Line::from(vec![
                    pad(),
                    Span::styled(format!("{} ", t.marks.prompt), t.faint()),
                    Span::styled(a.clone(), t.text()),
                ]),
            ],
        },
        Kind::Proven(text) => vec![Line::from(vec![
            pad(),
            Span::styled("[ proven ]", t.proof()),
            Span::raw("   "),
            Span::styled(text.clone(), t.dim()),
        ])],
        Kind::Shell { cmd, output, code } => {
            let mut out = vec![Line::from(vec![
                pad(),
                Span::styled("! ", t.gold()),
                Span::styled(cmd.clone(), t.text()),
            ])];
            let rows: Vec<&str> = output.trim_end().lines().collect();
            let keep = 14;
            let shown = rows.len().min(keep);
            for r in &rows[..shown] {
                for piece in wrap::wrap_str(r, width.saturating_sub(ind + 4).max(8)) {
                    out.push(Line::from(vec![
                        Span::raw(" ".repeat(ind + 2)),
                        Span::styled(piece, t.dim()),
                    ]));
                }
            }
            if rows.len() > keep {
                out.push(Line::from(vec![
                    Span::raw(" ".repeat(ind + 2)),
                    Span::styled(format!("... {} more lines", rows.len() - keep), t.faint()),
                ]));
            }
            match code {
                None => out.push(Line::from(vec![
                    Span::raw(" ".repeat(ind + 2)),
                    Span::styled("running", t.gold()),
                ])),
                Some(0) => {}
                Some(c) => out.push(Line::from(vec![
                    Span::raw(" ".repeat(ind + 2)),
                    Span::styled(format!("ended with code {c}"), t.bad()),
                ])),
            }
            out
        }
        Kind::Notice(text) => wrap::wrap_spans(
            &[Span::styled(text.clone(), t.dim())],
            width.saturating_sub(2),
            None,
            ind,
        ),
        Kind::Render {
            done,
            total,
            eta,
            format,
        } => {
            let n = width.saturating_sub(ind + 2).min(40);
            let filled = (*done).min(*total) as usize * n / (*total).max(1) as usize;
            let (bar, gap) = if t.plain_glyphs { ("#", "-") } else { ("━", "─") };
            let time = match eta {
                Some(d) if done < total && d.as_secs() >= 60 => format!("  {} min left", d.as_secs().div_ceil(60)),
                Some(d) if done < total => format!("  {} s left", d.as_secs()),
                _ => String::new(),
            };
            let mut count = format!("  frame {done} of {total}");
            if ind + w(format) + w(&count) + w(&time) > right_edge {
                count = format!("  {done}/{total}");
            }
            let mut lines = wrap::wrap_spans(
                &[
                    Span::styled(format.clone(), t.heading()),
                    Span::styled(format!("{count}{time}"), t.dim()),
                ],
                right_edge,
                None,
                ind,
            );
            lines.push(Line::from(vec![
                pad(),
                Span::styled(bar.repeat(filled), t.gold()),
                Span::styled(gap.repeat(n - filled), t.faint()),
            ]));
            lines
        }
        Kind::Compact {
            shrank,
            summed,
            kept,
            done,
            nothing,
            started,
        } => {
            if let Some(n) = nothing {
                return vec![
                    Line::from(vec![pad(), Span::styled("Compact", t.heading())]),
                    Line::from(vec![pad(), Span::styled(n.clone(), t.dim())]),
                ];
            }
            let title = if done.is_some() {
                "compacted the conversation"
            } else {
                "compacting the conversation"
            };
            let mut out = vec![Line::from(vec![pad(), Span::styled(title, t.gold())])];
            // One step at a time: the first not yet done spins; later ones wait.
            let frame = t.spinner((v.now.duration_since(*started).as_millis() / 90) as usize);
            let saved = |n: u64| {
                if n > 0 {
                    format!("-{}", crate::app::short_count(n))
                } else {
                    String::new()
                }
            };
            let steps: [(bool, String, String, String); 3] = [
                (
                    shrank.is_some(),
                    "shrinking old command output".into(),
                    "shrank old command output".into(),
                    shrank.map(saved).unwrap_or_default(),
                ),
                (
                    summed.is_some(),
                    "summing up older turns".into(),
                    match summed {
                        Some((0, _)) => "summed up the older steps".into(),
                        Some((1, _)) => "summed up 1 older turn".into(),
                        Some((n, _)) => format!("summed up {n} older turns"),
                        None => String::new(),
                    },
                    summed.map(|(_, s)| saved(s)).unwrap_or_default(),
                ),
                (
                    *kept,
                    "keeping your last request whole".into(),
                    "kept your last request whole".into(),
                    String::new(),
                ),
            ];
            let mut waiting = false;
            for (is_done, doing, did, amount) in steps {
                let (mark, mark_style, words, words_style) = if is_done {
                    (t.tick(), t.ok(), did, t.text())
                } else if !waiting {
                    waiting = true;
                    (frame, t.gold(), doing, t.text())
                } else {
                    ("·", t.faint(), doing, t.faint())
                };
                let words_w = w(&words);
                out.push(Line::from(vec![
                    pad(),
                    Span::raw("  "),
                    Span::styled(mark, mark_style),
                    Span::raw("  "),
                    Span::styled(words, words_style),
                    Span::raw(" ".repeat(34usize.saturating_sub(words_w))),
                    Span::styled(amount, t.dim()),
                ]));
            }
            if let Some((before, after)) = done {
                let back = if *before > 0 {
                    (before.saturating_sub(*after)) * 100 / before
                } else {
                    0
                };
                out.push(Line::default());
                out.push(Line::from(vec![
                    pad(),
                    Span::raw("  "),
                    Span::styled(crate::app::short_count(*before), t.dim()),
                    Span::styled("  →  ", t.faint()),
                    Span::styled(format!("{} tokens", crate::app::short_count(*after)), t.gold_bright()),
                    Span::styled(format!("   {back}% of the room back"), t.dim()),
                ]));
            }
            out
        }
        Kind::Card { title, rows, note } => {
            let mut out = vec![
                Line::from(vec![pad(), Span::styled(title.clone(), t.heading())]),
                Line::from(vec![
                    pad(),
                    Span::styled(t.rule(width.saturating_sub(ind * 2).clamp(8, 44)), t.faint()),
                ]),
            ];
            let kw = rows.iter().map(|(k, _)| w(k)).max().unwrap_or(0).min(20) + 3;
            for (k, d) in rows {
                if k.is_empty() && d.is_empty() {
                    out.push(Line::default());
                    continue;
                }
                // A name too long for its column gets a line of its own.
                let first = if w(k) + 2 > kw {
                    out.push(Line::from(vec![
                        Span::raw(" ".repeat(ind + 2)),
                        Span::styled(k.clone(), t.gold()),
                    ]));
                    vec![Span::raw(" ".repeat(ind + 2 + kw))]
                } else {
                    vec![
                        Span::raw(" ".repeat(ind + 2)),
                        Span::styled(format!("{k:<kw$}"), t.gold()),
                    ]
                };
                out.extend(wrap::wrap_spans(
                    &[Span::styled(d.clone(), t.text())],
                    width.saturating_sub(2),
                    Some(first),
                    ind + 2 + kw,
                ));
            }
            if let Some(n) = note {
                out.extend(wrap::wrap_spans(
                    &[Span::styled(n.clone(), t.dim())],
                    width.saturating_sub(2),
                    None,
                    ind + 2,
                ));
            }
            out
        }
        Kind::Done { took } => vec![Line::from(vec![
            pad(),
            Span::styled(format!("done in {}", secs(*took)), t.faint()),
        ])],
    }
}

/// Finished thoughts shorter than this get no row when thinking is folded.
const QUIET_THOUGHT: Duration = Duration::from_secs(2);
/// The widest line of live thinking, in cells.
const THOUGHT_COLUMN: usize = 92;

/// A command's first line with something in it, and how many more lines follow.
fn command_head(cmd: &str) -> (String, usize) {
    let mut lines = cmd.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines.next().unwrap_or("").to_string();
    (first, lines.count())
}

/// Steps and folded thoughts form one list, so no blank line between them.
fn is_list_row(kind: &Kind, v: &View) -> bool {
    match kind {
        Kind::Step { .. } => true,
        Kind::Thinking { took: Some(_), .. } => (v.key.show == ThinkingShow::Hidden || v.key.fold) && !v.key.expand,
        _ => false,
    }
}

/// Whether a blank line goes between the cell drawn last and the next one.
pub fn gap_between(prev: Option<&Kind>, next: &Kind, v: &View) -> bool {
    match prev {
        Some(p) => !(is_list_row(p, v) && is_list_row(next, v)),
        None => true,
    }
}

/// What an answered question was about, in a few words: a file by its path,
/// a command by what was asked of it.
fn answered_what(action: &str, target: &str) -> String {
    if !target.contains(char::is_whitespace) && target.len() <= 80 {
        return target.to_string();
    }
    let a = action.trim_end_matches('?');
    let a = a.rsplit(". ").next().unwrap_or(a);
    let a = a.strip_prefix("Allow ").unwrap_or(a);
    let mut c = a.chars();
    match c.next() {
        Some(f) => f.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

fn detail_style(t: &Theme, d: &str) -> ratatui::style::Style {
    if d.contains("passed") {
        t.ok()
    } else if d.contains("failed") {
        t.bad()
    } else {
        t.dim()
    }
}

/// A step's detail; "+3 -1" is drawn in green and red.
fn detail_spans(t: &Theme, d: &str, style: ratatui::style::Style) -> Vec<Span<'static>> {
    let parts: Vec<&str> = d.split(' ').collect();
    if parts.len() == 2 && parts[0].starts_with('+') && parts[1].starts_with('-') {
        return vec![
            Span::styled(parts[0].to_string(), t.ok()),
            Span::raw("  "),
            Span::styled(parts[1].to_string(), t.bad()),
        ];
    }
    vec![Span::styled(d.to_string(), style)]
}

/// The whole conversation.
#[derive(Default)]
pub struct Transcript {
    pub cells: Vec<Cell>,
}

impl Transcript {
    pub fn push(&mut self, kind: Kind) -> usize {
        self.cells.push(Cell::new(kind));
        self.cells.len() - 1
    }

    /// The cells from `from` on as blocks of lines, a blank line between
    /// cells. The blocks are shared with the cells, so nothing is copied.
    pub fn blocks_from(&self, from: usize, v: &View) -> Vec<Block> {
        let gap: Block = Rc::new(vec![Line::default()]);
        let mut out = Vec::new();
        let mut prev: Option<&Kind> = None;
        for c in self.cells.iter().skip(from) {
            let lines = c.lines(v);
            if lines.is_empty() {
                continue;
            }
            if prev.is_some() && gap_between(prev, &c.kind, v) {
                out.push(Rc::clone(&gap));
            }
            out.push(lines);
            prev = Some(&c.kind);
        }
        out
    }

    /// The last cell of a kind that is still waiting or running, if any.
    pub fn find_last<F: Fn(&Kind) -> bool>(&self, f: F) -> Option<usize> {
        self.cells.iter().rposition(|c| f(&c.kind))
    }
}
