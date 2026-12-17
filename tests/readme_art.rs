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
    a.model = "ollama/qwen2.5-coder:7b".into();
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
    window_in(buf, title, x, y, false)
}

/// A window, light (for the Ivory theme) or dark.
fn window_in(buf: &Buffer, title: &str, x: f64, y: f64, light: bool) -> (String, f64, f64) {
    let (bg, chrome, edge, rule, label) = if light {
        ("#faf7f0", "#efeae0", "#d8d2c6", "#e2dccf", "#7d776c")
    } else {
        (BG, "#161614", "#33312d", "#26251f", "#8b877e")
    };
    let a = buf.area;
    let pad = 16.0;
    let bar = 34.0;
    let w = a.width as f64 * CW + pad * 2.0;
    let h = a.height as f64 * CH + pad * 2.0 + bar;
    let mut s = String::new();
    let _ = write!(
        s,
        r##"<g transform="translate({x},{y})"><rect width="{w}" height="{h}" rx="12" fill="{bg}" stroke="{edge}"/><rect width="{w}" height="{bar}" rx="12" fill="{chrome}"/><rect y="{}" width="{w}" height="12" fill="{chrome}"/><line x1="0" y1="{bar}" x2="{w}" y2="{bar}" stroke="{rule}"/><circle cx="20" cy="17" r="6" fill="#ff5f57"/><circle cx="40" cy="17" r="6" fill="#febc2e"/><circle cx="60" cy="17" r="6" fill="#28c840"/><text x="{}" y="21.5" fill="{label}" font-size="12" text-anchor="middle">{}</text>"##,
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
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}" font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, 'Liberation Mono', monospace" font-size="14"><defs><filter id="soft" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="22"/></filter></defs>{body}</svg>"##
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
        selected: 0,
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

// Both terminal bodies come from the production UI with example project data.
#[test]
#[ignore]
fn draw_readme_hero() {
    std::env::remove_var("NO_COLOR");
    let mut code = app();
    code.model = "ollama/qwen3:8b".into();
    code.transcript.push(Kind::User {
        text: "Keep the total from going below zero.".into(),
        queued: false,
    });
    code.transcript.push(Kind::Diff {
        path: "src/cart.rs".into(),
        added: 1,
        removed: 1,
        lines: vec![
            DiffLine::Context(18, "fn total(price: u32, discount: u32) -> u32 {".into()),
            DiffLine::Removed(19, "    price - discount".into()),
            DiffLine::Added(19, "    price.saturating_sub(discount)".into()),
            DiffLine::Context(20, "}".into()),
        ],
    });
    code.transcript.push(Kind::Permission {
        id: 1,
        action: "Change this file?".into(),
        target: "src/cart.rs".into(),
        answer: None,
        selected: 0,
    });
    let mut film = app();
    film.model = code.model.clone();
    film.cwd = PathBuf::from("/home/you/projects/film");
    film.settings.set_index("look.theme", 1);
    film.theme = hashgentic::theme::Theme::new("ivory", "thin lines");
    film.transcript.push(Kind::User {
        text: "Make a 15-second motion graphic with a warm voiceover.".into(),
        queued: false,
    });
    film.transcript.push(Kind::Question {
        id: 1,
        question: "Which language and accent should I use for this narration?".into(),
        choices: [
            ("US English", "en-us"),
            ("British English", "en-gb"),
            ("Spanish (Spain)", "es-es"),
            ("Italian (Italy)", "it-it"),
        ]
        .into_iter()
        .map(|(label, hint)| Choice {
            label: label.into(),
            hint: hint.into(),
        })
        .collect(),
        selected: 0,
        answer: None,
    });
    let (cols, rows) = (72, 22);
    let (left, w, h) = window(&buffer(&mut code, cols, rows), "hashgentic  ~/projects/shop", 1., 1.);
    let (right, _, _) = window_in(
        &buffer(&mut film, cols, rows),
        "hashgentic  ~/projects/film",
        w + 19.,
        1.,
        true,
    );
    save("hero.svg", svg(2. * w + 20., h + 2., &format!("{left}{right}")));
}

#[test]
fn readme_hero_shows_two_terminal_buffers() {
    let hero = include_str!("../docs/assets/hero.svg");
    assert_eq!(hero.matches("<g transform=").count(), 2);
    assert!(hero.contains("language and accent") && hero.contains("src/cart.rs"));
}

#[test]
#[ignore]
fn draw_readme_pictures() {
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

/// Pictures of the screens a change touched, for looking at before it is
/// accepted. Written to target/samples, never committed.
///   cargo test --test readme_art draw_review_samples -- --ignored
#[test]
#[ignore]
fn draw_review_samples() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/samples");
    std::fs::create_dir_all(&dir).unwrap();
    let steps = || {
        let mut a = app();
        a.transcript.push(Kind::User {
            text: "sum the sales sheet by region".into(),
            queued: false,
        });
        let script = "python3 -c \"import openpyxl\nwb = openpyxl.load_workbook('sales.xlsx')\nfor ws in wb.worksheets:\n    print(ws.title, ws.max_row)\"";
        a.transcript.push(Kind::Step {
            id: 0,
            kind: StepKind::Read,
            target: "sales.xlsx".into(),
            state: StepState::Done("714 lines".into()),
        });
        for (i, took) in [0u64, 6, 1].into_iter().enumerate() {
            a.transcript.push(Kind::Thinking {
                text: "Group rows by region, then check the sums.".into(),
                started: Instant::now(),
                took: Some(Duration::from_secs(took)),
            });
            a.transcript.push(Kind::Step {
                id: i as u64 + 1,
                kind: StepKind::Run,
                target: script.into(),
                state: StepState::Done("done".into()),
            });
        }
        a.transcript.push(Kind::Thinking {
            text: "Rows with no address are group headers, so each region's total is the sum of the rows under it until the next header.\n\nSome leaf rows may have no address too. Check the sums against the sheet's own totals before writing the answer.".into(),
            started: Instant::now(),
            took: None,
        });
        a
    };
    for (w, h) in [(110u16, 26u16), (64, 30)] {
        let (g, ww, wh) = window(&buffer(&mut steps(), w, h), "steps and thinking", 28.0, 28.0);
        std::fs::write(dir.join(format!("steps-{w}.svg")), svg(ww + 56.0, wh + 56.0, &g)).unwrap();
        let (g, ww, wh) = window(&buffer(&mut working(), w, 34), "permission question", 28.0, 28.0);
        std::fs::write(dir.join(format!("permission-{w}.svg")), svg(ww + 56.0, wh + 56.0, &g)).unwrap();
    }
}

/// Layout options for the local model's processor and memory graphs, drawn
/// over the real screen for choosing. Written to target/samples.
///   cargo test --test readme_art draw_graph_options -- --ignored
#[test]
#[ignore]
fn draw_graph_options() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/samples");
    std::fs::create_dir_all(&dir).unwrap();
    let bars = |v: &[u32]| -> String {
        const B: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
        v.iter().map(|x| B[(*x as usize).min(7)]).collect()
    };
    let cpu = [
        1, 1, 2, 4, 6, 7, 7, 6, 5, 6, 7, 7, 6, 5, 6, 7, 7, 7, 6, 6, 7, 7, 6, 5, 6, 7, 7, 6,
    ];
    let mem = [
        5, 5, 5, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6,
    ];
    let draw = |name: &str, h: u16, paint: &dyn Fn(&mut Buffer, &hashgentic::theme::Theme, u16, u16)| {
        let mut a = working();
        a.model = "ollama/qwen2.5-coder:7b".into();
        let w = 110u16;
        let mut buf = buffer(&mut a, w, h);
        let t = a.theme;
        // The rule above the message box.
        let rule = (0..h)
            .rev()
            .find(|&y| buf[(2, y)].symbol() == "─" && y > 4)
            .unwrap_or(h - 5);
        paint(&mut buf, &t, w, rule);
        let (g, ww, wh) = window(&buf, name, 28.0, 28.0);
        std::fs::write(dir.join(format!("graphs-{name}.svg")), svg(ww + 56.0, wh + 56.0, &g)).unwrap();
    };
    let c = bars(&cpu[..16]);
    let m = bars(&mem[..16]);
    draw("A-top-line", 34, &|b, t, w, _| {
        let s = format!("cpu {c} 312%    memory {m} 5.1 of 8 GB    ");
        let x = w.saturating_sub(2 + s.chars().count() as u16 + 8);
        b.set_string(x, 1, &s, t.faint());
    });
    draw("B-bottom-line", 34, &|b, t, w, _| {
        let s = format!("cpu {c} 312%   memory 5.1 of 8 GB   38.4 tok/s");
        let x = w.saturating_sub(2 + s.chars().count() as u16);
        b.set_string(x, 33, " ".repeat(60), t.faint());
        b.set_string(x, 33, &s, t.faint());
    });
    let c2 = bars(&cpu);
    let m2 = bars(&mem);
    draw("C-panel", 34, &|b, t, _, rule| {
        b.set_string(5, rule - 3, "processor", t.dim());
        b.set_string(17, rule - 3, &c2, t.gold());
        b.set_string(17 + 29, rule - 3, "312%  of 8 cores", t.faint());
        b.set_string(5, rule - 2, "memory", t.dim());
        b.set_string(17, rule - 2, &m2, t.gold());
        b.set_string(
            17 + 29,
            rule - 2,
            "5.1 of 8 GB   graphics chip 4.2 GB   38.4 tok/s",
            t.faint(),
        );
    });
    draw("D-window", 34, &|b, t, w, _| {
        let (x0, y0, ww, hh) = (16u16, 8u16, w - 32, 14u16);
        for y in y0..y0 + hh {
            b.set_string(x0, y, " ".repeat(ww as usize), t.text());
        }
        b.set_string(x0 + 2, y0 + 1, "qwen2.5-coder:7b on this computer", t.dim());
        b.set_string(x0 + ww - 22, y0 + 1, "ctrl+g  close", t.faint());
        let tall = |v: &[u32], row: u16| -> String {
            v.iter()
                .map(|x| {
                    let lvl = (*x as i32) - (row as i32) * 4;
                    ['▁', '▂', '▃', '▄', '█'][lvl.clamp(0, 4) as usize]
                })
                .collect()
        };
        for r in 0..2u16 {
            b.set_string(x0 + 4, y0 + 4 - r, tall(&cpu, r), t.gold());
            b.set_string(x0 + 4, y0 + 9 - r, tall(&mem, r), t.gold());
        }
        b.set_string(x0 + 4, y0 + 5, "processor  312% of 8 cores", t.faint());
        b.set_string(x0 + 4, y0 + 10, "memory  5.1 of 8 GB   graphics chip 4.2 GB", t.faint());
        b.set_string(x0 + 4, y0 + 12, "speed  38.4 tok/s", t.faint());
    });
}

/// The model graphs as built, at three widths, for review.
///   cargo test --test readme_art draw_graphs_built -- --ignored
#[test]
#[ignore]
fn draw_graphs_built() {
    use hashgentic::monitor::Sample;
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/samples");
    std::fs::create_dir_all(&dir).unwrap();
    for w in [130u16, 109, 80] {
        let mut a = working();
        a.model = "ollama/qwen2.5-coder:7b-instruct-q4_K_M".into();
        a.transcript.push(Kind::Permission {
            id: 90,
            action: "Allow the internet for curl?".into(),
            target: "date; echo x; curl -s https://example.org/repos | jq -r '.[] | .name'".into(),
            answer: Some("allowed".into()),
            selected: 0,
        });
        a.transcript.push(Kind::Step {
            id: 91,
            kind: StepKind::Run,
            target: "node shot.js".into(),
            state: StepState::Running("37s   Downloading browser 54%".into()),
        });
        let cpu = [
            40.0, 120.0, 260.0, 310.0, 330.0, 290.0, 315.0, 340.0, 300.0, 280.0, 320.0, 335.0, 310.0, 290.0, 305.0,
            312.0,
        ];
        for c in cpu {
            a.graph.push_back((
                Instant::now(),
                Sample {
                    cpu: c,
                    memory: 5_480_000_000,
                    total: 8_589_934_592,
                    gpu: Some((4_500_000_000, 5_480_000_000)),
                },
            ));
        }
        a.speed = Some(38.4);
        let (g, ww, wh) = window(&buffer(&mut a, w, 34), "model graphs", 28.0, 28.0);
        std::fs::write(dir.join(format!("graphs-built-{w}.svg")), svg(ww + 56.0, wh + 56.0, &g)).unwrap();
    }
}
