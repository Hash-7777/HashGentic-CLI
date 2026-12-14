//! Draws the README pictures from the real screens: each picture is the exact
//! buffer HashGentic renders, colours included, set in a terminal window.
//!
//! Run on purpose, not with every test:
//!   cargo test --test readme_art -- --ignored

use hashgentic::agent::{Choice, DiffLine, PlanItem, PlanState, StepKind};
use hashgentic::app::{App, Overlay};
use hashgentic::settings::{Screen, Settings};
use hashgentic::transcript::{Kind, StepState};
use hashgentic::ui;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};
use ratatui::Terminal;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::unbounded_channel;

const CW: f64 = 8.4; // cell width
const CH: f64 = 18.0; // cell height
const BG: &str = "#0e0e0d";

fn app() -> App {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/art-home");
    let _ = std::fs::remove_dir_all(&dir);
    std::env::set_var("HASHGENTIC_HOME", &dir);
    std::env::set_var("COLORTERM", "truecolor");
    std::env::set_var("HOME", "/home/you");
    let (tx, _rx) = unbounded_channel();
    let mut a = App::new(Settings::default(), PathBuf::from("/home/you/projects/shop"), tx);
    a.used = 18_200;
    a
}

fn buffer(app: &mut App, w: u16, h: u16) -> Buffer {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| ui::draw(f, app)).unwrap();
    t.backend().buffer().clone()
}

fn hex(c: Color, fallback: &str) -> String {
    match c {
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        _ => fallback.to_string(),
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// One terminal window: title bar, then the buffer, as an SVG group at (x, y).
fn window(buf: &Buffer, title: &str, x: f64, y: f64) -> (String, f64, f64) {
    let a = buf.area;
    let pad = 16.0;
    let bar = 34.0;
    let w = a.width as f64 * CW + pad * 2.0;
    let h = a.height as f64 * CH + pad * 2.0 + bar;
    let mut s = String::new();
    let _ = write!(
        s,
        r##"<g transform="translate({x},{y})"><rect width="{w}" height="{h}" rx="12" fill="{BG}" stroke="#33312d"/><rect width="{w}" height="{bar}" rx="12" fill="#161614"/><rect y="{}" width="{w}" height="12" fill="#161614"/><line x1="0" y1="{bar}" x2="{w}" y2="{bar}" stroke="#26251f"/><circle cx="20" cy="17" r="6" fill="#ff5f57"/><circle cx="40" cy="17" r="6" fill="#febc2e"/><circle cx="60" cy="17" r="6" fill="#28c840"/><text x="{}" y="21.5" fill="#8b877e" font-size="12" text-anchor="middle">{}</text>"##,
        bar - 12.0,
        w / 2.0,
        esc(title)
    );
    let ox = pad;
    let oy = bar + pad;
    for row in 0..a.height {
        // Backgrounds first, then text runs of one style.
        let mut col = 0;
        while col < a.width {
            let c = &buf[(col, row)];
            if let Color::Rgb(..) = c.bg {
                let start = col;
                let bg = c.bg;
                while col < a.width && buf[(col, row)].bg == bg {
                    col += 1;
                }
                let _ = write!(
                    s,
                    r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{CH}" fill="{}"/>"#,
                    ox + start as f64 * CW,
                    oy + row as f64 * CH,
                    (col - start) as f64 * CW,
                    hex(bg, BG)
                );
            } else {
                col += 1;
            }
        }
        let mut col = 0;
        while col < a.width {
            let c = &buf[(col, row)];
            let (fg, m) = (c.fg, c.modifier);
            let start = col;
            let mut text = String::new();
            while col < a.width && buf[(col, row)].fg == fg && buf[(col, row)].modifier == m {
                text.push_str(buf[(col, row)].symbol());
                col += 1;
            }
            if text.trim().is_empty() {
                continue;
            }
            let weight = if m.contains(Modifier::BOLD) {
                r#" font-weight="700""#
            } else {
                ""
            };
            let style = if m.contains(Modifier::ITALIC) {
                r#" font-style="italic""#
            } else {
                ""
            };
            let _ = write!(
                s,
                r#"<text x="{:.1}" y="{:.1}" fill="{}"{weight}{style} xml:space="preserve" textLength="{:.1}" lengthAdjust="spacingAndGlyphs">{}</text>"#,
                ox + start as f64 * CW,
                oy + row as f64 * CH + 13.5,
                hex(fg, "#e9e6df"),
                text.chars().count() as f64 * CW,
                esc(&text)
            );
        }
    }
    s.push_str("</g>");
    (s, w, h)
}

fn svg(width: f64, height: f64, body: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}" font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, 'Liberation Mono', monospace" font-size="14"><rect width="{width}" height="{height}" rx="18" fill="#131311"/>{body}</svg>"##
    )
}

fn save(name: &str, content: String) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/assets");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(name), content).unwrap();
}

fn plan(states: [PlanState; 3]) -> Vec<PlanItem> {
    [
        "Read the settings page and its tests",
        "Add the switch and save the choice",
        "Run the tests",
    ]
    .iter()
    .zip(states)
    .map(|(t, s)| PlanItem {
        text: t.to_string(),
        state: s,
    })
    .collect()
}

fn diff() -> Kind {
    Kind::Diff {
        path: "src/settings.js".into(),
        added: 3,
        removed: 1,
        lines: vec![
            DiffLine::Context(40, "export function settingsPage(store) {".into()),
            DiffLine::Removed(41, "  const theme = 'light';".into()),
            DiffLine::Added(41, "  const theme = store.get('theme') ?? 'light';".into()),
            DiffLine::Added(42, "  row('Dark mode', toggle(theme === 'dark', (on) =>".into()),
            DiffLine::Added(43, "    store.set('theme', on ? 'dark' : 'light')));".into()),
        ],
    }
}

fn working() -> App {
    let mut a = app();
    let tr = &mut a.transcript;
    tr.push(Kind::User {
        text: "add a dark mode switch to the settings page and make the tests pass".into(),
        queued: false,
    });
    tr.push(Kind::Thinking {
        text: "The theme is fixed to 'light' on line 41 of settings.js. The app already saves other choices in store, so I will reuse that.".into(),
        started: Instant::now(),
        took: Some(Duration::from_secs(6)),
    });
    tr.push(Kind::Plan(plan([
        PlanState::Done,
        PlanState::Working,
        PlanState::Waiting,
    ])));
    tr.push(Kind::Step {
        id: 1,
        kind: StepKind::Read,
        target: "src/settings.js".into(),
        state: StepState::Done("142 lines".into()),
    });
    tr.push(Kind::Step {
        id: 2,
        kind: StepKind::Read,
        target: "test/settings.test.js".into(),
        state: StepState::Done("58 lines".into()),
    });
    tr.push(diff());
    tr.push(Kind::Permission {
        id: 3,
        action: "Change this file?".into(),
        target: "src/settings.js".into(),
        answer: None,
    });
    a
}

fn finished() -> App {
    let mut a = app();
    let tr = &mut a.transcript;
    tr.push(Kind::Step {
        id: 3,
        kind: StepKind::Change,
        target: "src/settings.js".into(),
        state: StepState::Done("+3 -1".into()),
    });
    tr.push(Kind::Step {
        id: 4,
        kind: StepKind::Run,
        target: "npm test".into(),
        state: StepState::Done("14 passed".into()),
    });
    tr.push(Kind::Plan(plan([PlanState::Done, PlanState::Done, PlanState::Done])));
    tr.push(Kind::Proven("npm test passed after the change".into()));
    tr.push(Kind::Answer {
        text: "The settings page now has a **Dark mode** switch. The choice is saved with the other settings in `store`, so it survives a restart. I changed only `src/settings.js`, and `npm test` passed, 14 of 14.\n\nWant me to add a test for the switch itself?".into(),
        done: true,
    });
    tr.push(Kind::Done {
        took: Duration::from_secs(19),
    });
    a.last_passed = Some("14 passed".into());
    a.composer.ghost = "Yes, go ahead".into();
    a
}

#[test]
#[ignore]
fn draw_readme_pictures() {
    // The hero: the run at work, the settings behind it, a narrow window in front.
    let mut s = app();
    s.overlay = Overlay::Settings(Screen::open_at("Thinking"));
    let (settings_win, _, _) = window(&buffer(&mut s, 104, 30), "hashgentic  /settings", 40.0, 40.0);
    let (work_win, ww, wh) = window(
        &buffer(&mut working(), 104, 34),
        "hashgentic  ~/projects/shop",
        200.0,
        150.0,
    );
    let mut n = finished();
    let (narrow_win, nw, nh) = window(&buffer(&mut n, 50, 36), "hashgentic", 200.0 + ww - 150.0, 250.0);
    let width = 200.0 + ww - 150.0 + nw + 40.0;
    let height = (150.0 + wh).max(250.0 + nh) + 40.0;
    save(
        "hero.svg",
        svg(width, height, &format!("{settings_win}{work_win}{narrow_win}")),
    );

    // Single screens for the sections below.
    let one = |a: &mut App, w: u16, h: u16, title: &str, file: &str| {
        let (g, ww, wh) = window(&buffer(a, w, h), title, 28.0, 28.0);
        save(file, svg(ww + 56.0, wh + 56.0, &g));
    };
    one(
        &mut working(),
        100,
        34,
        "a run: thinking, plan, steps, the change, your yes",
        "screen-run.svg",
    );
    one(
        &mut finished(),
        100,
        30,
        "proven by your own tests",
        "screen-proven.svg",
    );

    let mut q = app();
    q.transcript.push(Kind::User {
        text: "add a dark mode switch, and ask me where to keep it".into(),
        queued: false,
    });
    q.transcript.push(Kind::Question {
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
        selected: 0,
        answer: None,
    });
    one(&mut q, 100, 24, "questions with ready answers", "screen-question.svg");

    let mut st = app();
    st.overlay = Overlay::Settings(Screen::open_at("Thinking"));
    one(&mut st, 104, 30, "/settings", "screen-settings.svg");

    let mut c = app();
    c.composer.set("/");
    one(&mut c, 100, 26, "every command, one key away", "screen-commands.svg");

    let mut p = app();
    p.past = vec!["add a dark mode switch to the settings page".into()];
    p.composer.set("add a dark");
    p.composer.ghost = hashgentic::predict::complete(&p.past, "add a dark");
    one(&mut p, 100, 14, "it finishes what you type", "screen-predict.svg");
}
