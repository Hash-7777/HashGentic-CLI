//! Pictures of every screen at several widths. A change to how anything is
//! drawn shows up here as a changed picture, to be looked at before it is
//! accepted.

use hashgentic::agent::{Choice, DiffLine, PlanItem, PlanState, StepKind};
use hashgentic::app::{App, Overlay};
use hashgentic::settings::{Screen, Settings};
use hashgentic::transcript::{Kind, StepState};
use hashgentic::ui;
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use std::path::PathBuf;
use std::sync::Once;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::unbounded_channel;

static HOME: Once = Once::new();

fn app() -> App {
    // Settings and past messages are read from a scratch folder, never the real one.
    HOME.call_once(|| {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test-home");
        let _ = std::fs::remove_dir_all(&dir);
        std::env::set_var("HASHGENTIC_HOME", &dir);
        std::env::set_var("COLORTERM", "truecolor");
    });
    let (tx, _rx) = unbounded_channel();
    let mut a = App::new(Settings::default(), PathBuf::from("/work/shop"), tx);
    a.used = 18_200;
    a
}

fn shot(app: &mut App, w: u16, h: u16) -> String {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| ui::draw(f, app)).unwrap();
    format!("{}", t.backend())
}

#[test]
fn the_version_is_visible_in_the_live_inline_header() {
    let mut app = app();
    let mut terminal = Terminal::new(TestBackend::new(38, 10)).unwrap();
    terminal.draw(|frame| ui::draw_inline(frame, &mut app)).unwrap();
    assert!(terminal
        .backend()
        .to_string()
        .contains(concat!("HashGentic v", env!("CARGO_PKG_VERSION"))));
}

fn plan() -> Vec<PlanItem> {
    vec![
        PlanItem {
            text: "Read the settings page and its tests".into(),
            state: PlanState::Done,
        },
        PlanItem {
            text: "Add the switch and save the choice".into(),
            state: PlanState::Working,
        },
        PlanItem {
            text: "Run the tests".into(),
            state: PlanState::Waiting,
        },
    ]
}

fn working(a: &mut App) {
    let tr = &mut a.transcript;
    tr.push(Kind::User {
        text: "add a dark mode switch to the settings page and make the tests pass".into(),
        queued: false,
    });
    tr.push(Kind::Thinking {
        text: "The theme is fixed to 'light' on line 41. The app already saves other choices in store, so I will reuse that.".into(),
        started: Instant::now(),
        took: Some(Duration::from_secs(6)),
    });
    tr.push(Kind::Plan(plan()));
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
    tr.push(Kind::Diff {
        path: "src/settings.js".into(),
        added: 2,
        removed: 1,
        lines: vec![
            DiffLine::Removed(41, "  const theme = 'light';".into()),
            DiffLine::Added(41, "  const theme = store.get('theme') ?? 'light';".into()),
            DiffLine::Added(42, "  row('Dark mode', toggle(theme === 'dark', save));".into()),
        ],
    });
    tr.push(Kind::Permission {
        id: 3,
        action: "Change this file?".into(),
        target: "src/settings.js".into(),
        answer: None,
        selected: 0,
    });
}

#[test]
fn welcome() {
    let mut a = app();
    insta::assert_snapshot!(shot(&mut a, 100, 20));
}

#[test]
fn working_wide() {
    let mut a = app();
    working(&mut a);
    insta::assert_snapshot!(shot(&mut a, 110, 40));
}

#[test]
fn working_medium() {
    let mut a = app();
    working(&mut a);
    insta::assert_snapshot!(shot(&mut a, 72, 44));
}

#[test]
fn working_narrow() {
    let mut a = app();
    working(&mut a);
    insta::assert_snapshot!(shot(&mut a, 46, 50));
}

#[test]
fn thinking_open() {
    let mut a = app();
    working(&mut a);
    a.expand_thinking = true;
    insta::assert_snapshot!(shot(&mut a, 100, 44));
}

#[test]
fn finished_run() {
    let mut a = app();
    let tr = &mut a.transcript;
    tr.push(Kind::User {
        text: "how are settings kept?".into(),
        queued: false,
    });
    tr.push(Kind::Step {
        id: 1,
        kind: StepKind::Search,
        target: "store.set".into(),
        state: StepState::Done("3 places".into()),
    });
    tr.push(Kind::Answer {
        text: "Settings are kept by **store**.\n\n- `store.get(key)` reads a value.\n- `store.set(key, value)` writes it.\n\n```js\nconst theme = store.get('theme');\n```\n\nWant me to show where the file lives?".into(),
        done: true,
    });
    tr.push(Kind::Proven("npm test passed after the change".into()));
    tr.push(Kind::Done {
        took: Duration::from_secs(7),
    });
    insta::assert_snapshot!(shot(&mut a, 90, 34));
}

#[test]
fn question() {
    let mut a = app();
    a.transcript.push(Kind::Question {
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
    insta::assert_snapshot!(shot(&mut a, 90, 22));
}

#[test]
fn settings_wide() {
    let mut a = app();
    a.overlay = Overlay::Settings(Screen::open_at("Thinking"));
    insta::assert_snapshot!(shot(&mut a, 110, 30));
}

#[test]
fn settings_narrow() {
    let mut a = app();
    a.overlay = Overlay::Settings(Screen::open_at("Look"));
    insta::assert_snapshot!(shot(&mut a, 64, 34));
}

#[test]
fn command_list() {
    let mut a = app();
    a.composer.set("/s");
    insta::assert_snapshot!(shot(&mut a, 90, 24));
}

#[test]
fn prediction_shows_faint_after_the_caret() {
    let mut a = app();
    a.past = vec!["add a dark mode switch to the settings page".into()];
    a.composer.set("add a dark");
    a.composer.ghost = hashgentic::predict::complete(&a.past, "add a dark");
    let s = shot(&mut a, 90, 16);
    assert!(s.contains("add a dark mode switch to the"), "{s}");
}

#[test]
fn the_welcome_screen_wraps_at_every_width() {
    for w in [30u16, 44, 60, 84, 120] {
        let mut a = app();
        a.cwd = hashgentic::ui::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let s = shot(&mut a, w, 60);
        for line in s.lines() {
            let inner = line.trim_start_matches('"').trim_end_matches('"');
            assert!(
                unicode_width::UnicodeWidthStr::width(inner) <= w as usize,
                "width {w}: {line}"
            );
            // No word may be cut at the right edge: the last cell of a row is blank.
            assert!(
                inner.ends_with(' ') || inner.chars().count() < w as usize,
                "width {w}: {line}"
            );
        }
        assert!(s.contains("/model"), "{s}");
    }
}

#[test]
fn never_wider_than_the_window() {
    for w in [30u16, 40, 52, 64, 80, 100, 140] {
        let mut a = app();
        working(&mut a);
        let s = shot(&mut a, w, 40);
        for line in s.lines() {
            let inner = line.trim_start_matches('"').trim_end_matches('"');
            assert!(
                unicode_width::UnicodeWidthStr::width(inner) <= w as usize,
                "width {w}: {line}"
            );
        }
    }
}

#[test]
fn any_model_id_can_be_typed_into_the_list() {
    let a = app();
    let found = vec![("ollama/qwen2.5-coder:7b".to_string(), true)];
    let c = a.model_choices(&found, "openrouter/some-lab/new-model");
    assert_eq!(c[0].0, "openrouter/some-lab/new-model");
    assert_eq!(c[0].1, "use this model id");
    // A provider HashGentic does not know is not offered.
    assert!(a.model_choices(&found, "nowhere/model").is_empty());
    // Narrowing by text keeps what matches.
    assert_eq!(a.model_choices(&found, "qwen")[0].0, "ollama/qwen2.5-coder:7b");
}

#[test]
fn the_model_list_offers_a_key_for_every_provider() {
    let mut a = app();
    a.overlay = Overlay::Models {
        list: Some(vec![]),
        query: String::new(),
        selected: 0,
        for_backup: false,
    };
    let s = shot(&mut a, 100, 40);
    assert!(s.contains("OpenAI") && s.contains("add your key"), "{s}");
    assert!(s.contains("Anthropic"), "{s}");
    assert!(s.contains("start Ollama or LM Studio"), "{s}");
    insta::assert_snapshot!(s);
}

#[test]
fn a_key_is_never_shown_while_typed() {
    let mut a = app();
    a.overlay = Overlay::KeyEntry {
        provider: "openai".into(),
        input: "sk-secret-value".into(),
        for_backup: false,
    };
    let s = shot(&mut a, 100, 24);
    assert!(!s.contains("secret"), "{s}");
    assert!(s.contains("***************"), "{s}");
    assert!(s.contains("OpenAI key"), "{s}");
}

#[test]
fn a_long_run_of_steps_reads_as_one_quiet_list() {
    let mut a = app();
    let tr = &mut a.transcript;
    tr.push(Kind::User {
        text: "sum the sales sheet by region".into(),
        queued: false,
    });
    let script = "python3 -c \"import openpyxl\nwb = openpyxl.load_workbook('sales.xlsx')\nfor ws in wb.worksheets:\n    print(ws.title, ws.max_row)\"";
    for (i, took) in [0u64, 1, 6, 0].into_iter().enumerate() {
        tr.push(Kind::Thinking {
            text: "Look at the sheets first.".into(),
            started: Instant::now(),
            took: Some(Duration::from_secs(took)),
        });
        tr.push(Kind::Step {
            id: i as u64,
            kind: StepKind::Run,
            target: script.into(),
            state: StepState::Done("done".into()),
        });
    }
    let s = shot(&mut a, 100, 18);
    assert!(!s.contains("thought    0s") && !s.contains("thought    1s"), "{s}");
    assert!(s.contains("thought    6s"), "{s}");
    assert!(s.contains("ran        python3 -c \"import openpyxl  +3 lines"), "{s}");
    insta::assert_snapshot!(s);
}

#[test]
fn the_wheel_glides_the_view_and_settles_on_the_line() {
    let mut a = app();
    a.scroll_by(30);
    assert_eq!(a.scroll, 0, "the view starts where it was and glides");
    assert!(a.scrolling());
    let mut frames = 0;
    let mut last = 0;
    while a.scrolling() {
        a.glide();
        assert!(a.scroll > last, "every frame moves on");
        last = a.scroll;
        frames += 1;
        assert!(frames < 40, "the glide ends");
    }
    assert_eq!(a.scroll, 30);
    a.scroll_by(-30);
    while a.scrolling() {
        a.glide();
    }
    assert_eq!(a.scroll, 0);
}

#[test]
fn the_gentle_wheel_moves_one_line_a_turn() {
    use crossterm::event::{KeyModifiers, MouseEvent, MouseEventKind};
    let mut a = app();
    a.on_mouse(MouseEvent {
        kind: MouseEventKind::ScrollUp,
        column: 0,
        row: 0,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(a.scroll_goal, 1);
}

#[test]
fn a_long_scrolled_conversation_shows_the_lines_at_its_place() {
    let mut a = app();
    for i in 0..300 {
        a.transcript.push(Kind::User {
            text: format!("message number {i:03}"),
            queued: false,
        });
    }
    let bottom = shot(&mut a, 80, 24);
    assert!(bottom.contains("message number 299"), "{bottom}");
    // Each message is a line with a blank line after it: ten messages up.
    a.scroll = 20;
    a.scroll_goal = 20;
    let up = shot(&mut a, 80, 24);
    assert!(up.contains("message number 289"), "{up}");
    assert!(!up.contains("message number 290"), "{up}");
    // Past the top, the view stops at the first message.
    a.scroll = 100_000;
    a.scroll_goal = 100_000;
    let top = shot(&mut a, 80, 24);
    assert!(top.contains("message number 000"), "{top}");
    assert_eq!(a.scroll, a.scroll_goal);
}

#[test]
fn the_scroll_bar_shows_while_scrolling_and_drags_to_a_place() {
    let mut a = app();
    for i in 0..300 {
        a.transcript.push(Kind::User {
            text: format!("message number {i:03}"),
            queued: false,
        });
    }
    let at_rest = shot(&mut a, 80, 24);
    assert!(!at_rest.contains('┃'), "no bar at rest:\n{at_rest}");
    a.scroll_by(40);
    a.scroll = 40;
    let moving = shot(&mut a, 80, 24);
    assert!(moving.contains('┃'), "a bar while scrolling:\n{moving}");
    assert!(moving.contains("40 lines below"), "{moving}");
    // Dragging on the right edge, at its top, goes to the first message.
    let (x, y, w, _) = a.conv_area;
    a.scroll_to_row(x + w - 1, y, true);
    let top = shot(&mut a, 80, 24);
    assert!(top.contains("message number 000"), "{top}");
}

#[test]
fn a_command_answer_is_a_titled_block_whose_long_values_wrap() {
    let mut a = app();
    a.card(
        "Memory",
        vec![(
            "2  seif".into(),
            "a long fact about the person that will not fit on one line of a narrow window".into(),
        )],
        Some("forget one: /memory forget 2"),
    );
    a.card(
        "Memory",
        vec![("3  a name much longer than its column".into(), "its value".into())],
        None,
    );
    let s = shot(&mut a, 60, 20);
    assert!(s.contains("Memory"), "{s}");
    assert!(!s.contains("columnits"), "a long name keeps clear of its value:\n{s}");
    assert!(s.contains("────────"), "{s}");
    let rows: Vec<&str> = s
        .lines()
        .filter(|l| l.contains("fact") || l.contains("narrow"))
        .collect();
    assert!(rows.len() >= 2, "the value wraps:\n{s}");
    let col = |l: &str| l.find(|c: char| c.is_alphabetic()).unwrap_or(0);
    assert_eq!(
        col(rows[1]),
        s.lines()
            .find(|l| l.contains("a long fact"))
            .map(|l| l.find("a long").unwrap())
            .unwrap(),
        "wraps under itself:\n{s}"
    );
}

#[test]
fn compacting_shows_three_steps_then_before_and_after() {
    let mut a = app();
    let i = a.transcript.push(Kind::Compact {
        shrank: Some(18_100),
        summed: None,
        kept: false,
        done: None,
        nothing: None,
        started: Instant::now(),
    });
    let mid = shot(&mut a, 90, 16);
    assert!(mid.contains("compacting the conversation"), "{mid}");
    let k = hashgentic::app::short_count;
    // The tick is the theme's: a plain one on the old Windows console.
    let tick = a.theme.tick();
    assert!(
        mid.contains(&format!("{tick}  shrank old command output")) && mid.contains(&format!("-{}", k(18_100))),
        "{mid}"
    );
    assert!(
        mid.contains("summing up older turns") && mid.contains("·  keeping your last request whole"),
        "{mid}"
    );
    if let Kind::Compact { summed, kept, done, .. } = &mut a.transcript.cells[i].kind {
        *summed = Some((3, 21_400));
        *kept = true;
        *done = Some((52_400, 12_900));
    }
    a.transcript.cells[i].touch();
    let end = shot(&mut a, 90, 16);
    assert!(end.contains("compacted the conversation"), "{end}");
    assert!(
        end.contains("summed up 3 older turns") && end.contains("kept your last request whole"),
        "{end}"
    );
    assert!(
        end.contains(&k(52_400))
            && end.contains(&format!("{} tokens", k(12_900)))
            && end.contains("75% of the room back"),
        "{end}"
    );
}

#[test]
fn long_windows_paths_and_all_edit_choices_fit_before_answering() {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    let path = r"C:\Work\Film Projects\International\Narration\opening scene.txt";
    for width in [32, 38, 80, 120] {
        let mut a = app();
        a.transcript.push(Kind::Permission {
            id: 9,
            action: "Change this file?".into(),
            target: path.into(),
            selected: 0,
            answer: None,
        });
        let screen = shot(&mut a, width, 32);
        let compact: String = screen
            .lines()
            .flat_map(|s| s.trim_matches('"').split_whitespace())
            .collect();
        for part in [
            path,
            "Yes, and don't ask again for this",
            "No, and tell it what to do instead",
        ] {
            assert!(compact.contains(&part.replace(' ', "")), "{screen}");
        }
        a.on_key(KeyEvent::new_with_kind(
            KeyCode::Enter,
            KeyModifiers::NONE,
            KeyEventKind::Release,
        ));
        assert!(a.waiting_permission().is_some());
        a.on_key(KeyEvent::new(KeyCode::Char('3'), KeyModifiers::NONE));
        assert!(a.placeholder().contains("why not"));
        a.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(shot(&mut a, width, 32).contains("not allowed"));
    }
}

#[test]
fn quoted_project_paths_enable_file_completion_until_reset() {
    let mut a = app();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("Film Studio");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("scene.txt"), "Scene").unwrap();
    a.composer.set("@scene");
    assert!(a.popup().is_none());
    a.submit_text(format!(r#"/project "{}""#, root.display()));
    assert_eq!(a.cwd, root.canonicalize().unwrap());
    assert!(shot(&mut a, 38, 24).contains("folder available"));
    assert!(a.popup().unwrap().1.iter().any(|(path, _)| path == "scene.txt"));
    assert!(!root.join("HashGentic tracker.md").exists());
    a.submit_text("/new".into());
    a.composer.set("@scene");
    assert!(a.popup().is_none());
}

#[test]
fn long_answer_choices_wrap_instead_of_being_cut() {
    let hint = "write the file fresh with write_file, add the function, and run a quick check of all six tests";
    for width in [100u16, 56] {
        let mut a = app();
        a.transcript.push(Kind::Question {
            id: 8,
            question: "How should I go on?".into(),
            choices: vec![Choice {
                label: "Create textutil.py here".into(),
                hint: hint.into(),
            }],
            selected: 0,
            answer: None,
        });
        let s = shot(&mut a, width, 24);
        let joined: String = s
            .lines()
            .map(|l| l.trim_matches('"').trim())
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            joined.contains("all six tests"),
            "the whole hint shows at {width}:\n{s}"
        );
        assert!(joined.contains("Type my own answer"), "{s}");
    }
}

#[test]
fn render_progress() {
    let mut a = app();
    a.theme.plain_glyphs = false;
    a.transcript.push(Kind::Render {
        done: 940,
        total: 1800,
        eta: Some(Duration::from_secs(173)),
        format: "landscape-4k".into(),
    });
    insta::assert_snapshot!("film_progress", shot(&mut a, 88, 16));
    a.theme = hashgentic::theme::Theme::new("gold", "plain ascii");
    insta::assert_snapshot!("film_progress_plain", shot(&mut a, 38, 18));
}

#[test]
fn checklist_stays_above_input_when_the_conversation_scrolls() {
    let mut a = app();
    a.checklist = plan();
    for i in 0..60 {
        a.notice(format!("Earlier step {i}"));
    }
    for width in [38, 100] {
        for scroll in [0, 20] {
            a.scroll = scroll;
            let screen = shot(&mut a, width, 24);
            let lines: Vec<_> = screen.lines().collect();
            let at = lines.iter().position(|s| s.contains("Plan  1/3")).unwrap();
            assert!(lines[at + 1].contains("[x]  Read"));
            assert!(lines[at + 2].contains("[>]  Add"));
            assert!(lines[at + 3].contains("[ ]  Run"));
            assert_eq!(lines.len() - at, 9);
        }
    }
    a.checklist[1].state = PlanState::Done;
    a.checklist[2].state = PlanState::Done;
    assert!(shot(&mut a, 38, 24).contains("Plan  3/3"));
}

#[test]
fn inline_checklist_keeps_the_working_item_in_view() {
    let mut a = app();
    a.checklist = vec![plan()[0].clone(); 20];
    a.checklist[17] = plan()[1].clone();
    let mut t = Terminal::new(TestBackend::new(38, 16)).unwrap();
    t.draw(|f| ui::draw_inline(f, &mut a)).unwrap();
    let picture = t.backend().to_string();
    assert!(picture.contains("[>]  Add"));
    assert!(picture.contains("Plan  19/20"));
}
