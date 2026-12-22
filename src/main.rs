//! The `hashgentic` command: sets up the terminal, runs the loop that turns
//! keys and agent events into frames, and puts the terminal back as it was on
//! every way out, a crash included.
#![forbid(unsafe_code)]

use clap::Parser;
use crossterm::event::{
    DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture, Event, EventStream,
    KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use crossterm::terminal::{
    self, BeginSynchronizedUpdate, EndSynchronizedUpdate, EnterAlternateScreen, LeaveAlternateScreen,
};
use crossterm::{execute, queue};
use futures::StreamExt;
use hashgentic::app::{App, Msg};
use hashgentic::settings::Settings;
use hashgentic::transcript::View;
use hashgentic::ui;
use ratatui::backend::CrosstermBackend;
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Widget};
use ratatui::{Terminal, TerminalOptions, Viewport};
use std::io::{stdout, Stdout, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::unbounded_channel;

/// A task may begin with a dash, as a list or pasted output does. A lone word
/// with one is an option written in the wrong place.
fn task_text(text: &str) -> Result<String, String> {
    if text.starts_with('-') && !text.trim().contains(char::is_whitespace) {
        return Err(format!("give the task right after -p, before {text}"));
    }
    Ok(text.to_string())
}

#[derive(Parser)]
#[command(
    name = "hashgentic",
    version,
    about = "A local-first coding agent for your terminal."
)]
struct Args {
    /// A first message to send as soon as it starts.
    prompt: Option<String>,
    /// The project folder to work in (launch directory by default, required for local --print work).
    #[arg(short = 'C', long = "cd")]
    folder: Option<PathBuf>,
    /// Keep the conversation in the terminal's own scroll history.
    #[arg(long, conflicts_with = "full_screen")]
    inline: bool,
    /// Use the whole window, scrolling inside it.
    #[arg(long)]
    full_screen: bool,
    /// Use the terminal's own colours only.
    #[arg(long)]
    no_color: bool,
    /// Run one task without the screen and print the answer (headless).
    #[arg(short = 'p', long = "print", value_name = "TASK", allow_hyphen_values = true, value_parser = task_text)]
    print: Option<String>,
    /// The model for this run, like ollama/qwen2.5-coder:7b.
    #[arg(short = 'm', long)]
    model: Option<String>,
    /// Headless: print every event as a JSON line.
    #[arg(long, requires = "print")]
    json: bool,
    /// Headless: let it change project files without asking.
    #[arg(long, requires = "print")]
    allow_edits: bool,
    /// Headless: let it change files and run commands in the project without asking.
    #[arg(long, requires = "print")]
    auto: bool,
    /// Headless: run in god mode. The blocklist and required approvals still apply.
    #[arg(long, requires = "print")]
    god: bool,
    /// Read a script and generate an offline narration audition.
    #[arg(long, value_name = "SCRIPT", requires = "voice_output", conflicts_with_all = ["prompt", "print"])]
    voice_sample: Option<PathBuf>,
    /// New PCM WAV to write.
    #[arg(long, value_name = "WAV", requires = "voice_sample")]
    voice_output: Option<PathBuf>,
    /// Show which local media features are ready without contacting a provider.
    #[arg(long, exclusive = true)]
    capabilities: bool,
    /// Show narration attribution and license notices.
    #[arg(long, exclusive = true)]
    voice_credits: bool,
    /// Optional narrator data override.
    #[arg(long, value_name = "FOLDER", requires = "voice_sample")]
    voice_pack: Option<PathBuf>,
    /// Narrator locale: en-us, en-gb, es-es or it-it.
    #[arg(long, requires = "voice_sample")]
    voice: Option<hashgentic::motion::voice::Voice>,
    /// Speaking speed relative to the voice's natural pace (0.80–1.20).
    #[arg(long, requires = "voice_sample")]
    voice_pace: Option<f32>,
    /// Headless: also print the thinking and every step.
    #[arg(short = 'v', long, requires = "print")]
    verbose: bool,
}

/// Restores the terminal. Safe to call more than once.
fn restore(full: bool) {
    let mut out = stdout();
    let _ = execute!(
        out,
        PopKeyboardEnhancementFlags,
        DisableBracketedPaste,
        DisableMouseCapture
    );
    if full {
        let _ = execute!(out, LeaveAlternateScreen);
    }
    let _ = terminal::disable_raw_mode();
    let _ = execute!(out, crossterm::cursor::Show);
    let _ = out.flush();
}

#[tokio::main]
async fn main() {
    #[cfg(windows)]
    hashgentic::sandbox::windows::broker_if_requested();
    let args = Args::parse();
    let closed_notes = hashgentic::denylist::close_folders().unwrap_or_else(|e| {
        eprintln!("hashgentic: {e}");
        std::process::exit(2);
    });
    if args.capabilities {
        let browser = hashgentic::motion::browser::executable().is_some();
        let encoder = hashgentic::media::ffmpeg().is_some();
        println!(
            "Offline narration  {}",
            if cfg!(bundled_voices) {
                "en-us, en-gb, es-es, it-it"
            } else {
                "external data only"
            }
        );
        println!(
            "Stills, GIF, PNG   {}",
            if browser { "ready" } else { "needs a Chromium browser" }
        );
        println!(
            "Movie export       {}",
            match (browser, encoder) {
                (true, true) => "browser and FFmpeg found",
                (false, true) => "needs a Chromium browser",
                (true, false) => "needs FFmpeg",
                _ => "needs a Chromium browser and FFmpeg",
            }
        );
        println!("Chat and coding    use /model to choose a provider");
        #[cfg(windows)]
        println!("Project commands   {}", hashgentic::sandbox::windows::probe());
        return;
    }
    if args.voice_credits {
        println!("{}", hashgentic::motion::voice::credits());
        return;
    }
    let launch_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let cwd = match args.folder.as_ref().map(|p| p.canonicalize()) {
        Some(Ok(p)) if !p.is_dir() => {
            eprintln!("hashgentic: {} is not a folder", p.display());
            std::process::exit(2);
        }
        Some(Ok(p)) => p,
        Some(Err(e)) => {
            eprintln!("hashgentic: cannot open that folder: {e}");
            std::process::exit(2);
        }
        None => launch_dir,
    };
    if let (Some(script), Some(output)) = (&args.voice_sample, &args.voice_output) {
        use hashgentic::motion::voice;
        let options = voice::Options {
            voice: args.voice.unwrap_or_else(|| {
                eprintln!("Choose a language and accent with --voice en-us, en-gb, es-es or it-it.");
                std::process::exit(2)
            }),
            pace: args.voice_pace.unwrap_or(1.),
        };
        let pack = args.voice_pack.as_ref().map(|p| cwd.join(p));
        let output = cwd.join(output);
        let result = voice::read_script(&cwd.join(script))
            .and_then(|script| voice::write_voice(pack.as_deref(), &output, &script, options, || false));
        match result {
            Ok(levels) => println!(
                "{} · {:.1} LUFS · {:.1} dBTP",
                output.display(),
                levels.lufs,
                levels.peak
            ),
            Err(error) => {
                eprintln!("hashgentic: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log_crash(info);
        // Only a failure of the main thread outside the guard ends the program,
        // and the screen, when it is up, is put back first. A failure in a run
        // or in one key's handling is caught and reported where it happened.
        let main = std::thread::current().name() == Some("main");
        if main && !GUARDED.load(Ordering::Relaxed) {
            if SCREEN_ON.load(Ordering::Relaxed) {
                restore(FULL_NOW.load(Ordering::Relaxed));
            }
            hook(info);
        }
    }));
    let mut settings = Settings::load();
    if let Some(task) = args.print.clone() {
        for note in &closed_notes {
            eprintln!("hashgentic: {note}");
        }
        if task.trim().is_empty() {
            eprintln!("hashgentic: the task is empty");
            std::process::exit(2);
        }
        if args.folder.is_some() && !hashgentic::harness::project_allowed(&cwd) {
            eprintln!("hashgentic: {} stays closed; choose a project folder", cwd.display());
            std::process::exit(2);
        }
        if args.folder.is_some() && hashgentic::harness::web_request(&task) {
            eprintln!("hashgentic: this reads as a web request, so the project stays closed for it");
        }
        let opts = hashgentic::headless::Options {
            project: args.folder.is_some(),
            prompt: task,
            model: args.model.clone(),
            json: args.json,
            allow_edits: args.allow_edits,
            auto: args.auto,
            god: args.god,
            verbose: args.verbose,
        };
        let code = tokio::select! {
            code = hashgentic::headless::run(opts, settings, cwd) => code,
            _ = async { let _ = tokio::signal::ctrl_c().await; } => 130,
            _ = terminal_shutdown() => 143,
        };
        hashgentic::shell::end_all();
        std::process::exit(code);
    }
    settings.unknown.extend(closed_notes);
    if let Some(m) = &args.model {
        settings.model = m.clone();
    }
    if args.no_color {
        settings.set_index("look.theme", 4);
    }
    let full = if args.inline {
        false
    } else if args.full_screen {
        true
    } else {
        settings.full_screen()
    };

    FULL_NOW.store(full, Ordering::Relaxed);
    SCREEN_ON.store(true, Ordering::Relaxed);

    let code = match run(args, settings, cwd, full).await {
        Ok(()) => 0,
        Err(e) => {
            restore(FULL_NOW.load(Ordering::Relaxed));
            eprintln!("hashgentic: {e}");
            1
        }
    };
    hashgentic::shell::end_all();
    std::process::exit(code);
}

async fn run(args: Args, settings: Settings, cwd: PathBuf, full: bool) -> std::io::Result<()> {
    terminal::enable_raw_mode()?;
    let mut out = stdout();
    if full {
        execute!(out, EnterAlternateScreen)?;
    }
    execute!(out, EnableBracketedPaste)?;
    if settings.on("look.mouse") && full {
        execute!(out, EnableMouseCapture)?;
    }
    if terminal::supports_keyboard_enhancement().unwrap_or(false) {
        // Lets shift+enter be told apart from enter where the terminal can say so.
        let _ = execute!(
            out,
            PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
        );
    }

    let (tx, mut rx) = unbounded_channel::<Msg>();
    let mut app = App::new(settings, cwd, tx);
    if args.folder.is_some() {
        app.select_project(".");
    }
    let mut full = full;
    let mut term = if full {
        Terminal::new(CrosstermBackend::new(stdout()))?
    } else {
        let (_, h) = terminal::size()?;
        match Terminal::with_options(
            CrosstermBackend::new(stdout()),
            TerminalOptions {
                viewport: Viewport::Inline(h.clamp(8, 16)),
            },
        ) {
            Ok(t) => t,
            Err(_) => {
                // This terminal cannot say where its cursor is, which terminal
                // scroll needs. Full screen works everywhere.
                full = true;
                FULL_NOW.store(true, Ordering::Relaxed);
                execute!(stdout(), EnterAlternateScreen)?;
                if app.settings.on("look.mouse") {
                    execute!(stdout(), EnableMouseCapture)?;
                }
                app.say("this terminal cannot keep the conversation in its history, so full screen is used");
                Terminal::new(CrosstermBackend::new(stdout()))?
            }
        }
    };
    if !full {
        let header = ui::header_lines(&app, term.size()?.width);
        insert_lines(&mut term, header)?;
    }
    frame(&mut term, &mut app, full)?;

    if app.model.is_empty() && args.prompt.is_none() {
        app.startup_models();
    }
    if let Some(p) = args.prompt {
        app.submit_text(p);
    }

    let mut events = EventStream::new();
    let mut last_frame = Instant::now() - Duration::from_secs(1);
    let mut last_glide = Instant::now() - Duration::from_secs(1);
    let mut failed_frames = 0u32;
    let shutdown = terminal_shutdown();
    tokio::pin!(shutdown);
    let result = 'terminal: loop {
        // Live parts (the timer, the beat) need a frame a few times a second;
        // everything else is drawn only when something changed.
        // A gliding view takes a step every 16 ms, about 60 a second, on its
        // own clock: other frames drawn meanwhile never hold it back.
        if app.scrolling() && last_glide.elapsed() >= Duration::from_millis(16) {
            app.glide();
            last_glide = Instant::now();
        }
        let due = app.dirty || (app.animating() && last_frame.elapsed() >= Duration::from_millis(100));
        if due {
            if !full {
                if let Err(err) = flush_finished(&mut term, &mut app) {
                    break Err(err);
                }
            }
            // A frame that fails is reported; one that keeps failing ends the program.
            let mut drawn = Ok(());
            let ok = guarded(&mut app, |a| drawn = frame(&mut term, a, full));
            if let Err(err) = drawn {
                break Err(err);
            }
            if ok {
                failed_frames = 0;
                app.dirty = false;
            } else {
                failed_frames += 1;
                if failed_frames >= 3 {
                    break Err(std::io::Error::other("the screen could not be drawn"));
                }
            }
            last_frame = Instant::now();
        }
        if app.quit {
            break Ok(());
        }
        tokio::select! {
            _ = &mut shutdown => break Ok(()),
            ev = events.next() => match ev {
                Some(Ok(Event::Key(k))) => {
                    guarded(&mut app, |a| a.on_key(k));
                }
                Some(Ok(Event::Paste(s))) => {
                    guarded(&mut app, |a| a.on_paste(&s));
                }
                Some(Ok(Event::Mouse(m))) => {
                    guarded(&mut app, |a| a.on_mouse(m));
                }
                Some(Ok(Event::Resize(_, _))) => {
                    if !full {
                        if let Err(err) = term.autoresize() {
                            break 'terminal Err(err);
                        }
                    }
                    app.dirty = true;
                }
                Some(Ok(_)) => {}
                Some(Err(e)) => break Err(e),
                None => break Ok(()),
            },
            Some(m) = rx.recv() => {
                guarded(&mut app, |a| a.on_msg(m));
                // Take everything already waiting, so a fast stream costs one frame.
                while let Ok(m) = rx.try_recv() {
                    guarded(&mut app, |a| a.on_msg(m));
                }
            }
            _ = tokio::time::sleep(if app.scrolling() {
                Duration::from_millis(16).saturating_sub(last_glide.elapsed())
            } else {
                Duration::from_millis(33)
            }) => {}
        }
    };
    app.stop("closing");
    restore(full);
    if !full {
        let _ = writeln!(stdout());
    }
    // The local model is freed when HashGentic closes, unless the person keeps it.
    if app.free_model_on_exit() {
        if let Some((p, m)) = hashgentic::model::split(&app.model).filter(|(p, _)| p.local) {
            if p.wire == hashgentic::model::Wire::Ollama {
                let _ = tokio::time::timeout(Duration::from_secs(3), hashgentic::model::drop_model(&p, &m)).await;
            }
        }
    }
    result
}

/// A closed terminal sends a hangup on Unix. Treat it like a normal quit.
async fn terminal_shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        if let (Ok(mut hangup), Ok(mut terminate)) = (signal(SignalKind::hangup()), signal(SignalKind::terminate())) {
            tokio::select! {
                _ = hangup.recv() => {},
                _ = terminate.recv() => {},
            }
            return;
        }
    }
    #[cfg(windows)]
    if let Ok(mut close) = tokio::signal::windows::ctrl_close() {
        close.recv().await;
        return;
    }
    std::future::pending::<()>().await;
}

/// Whether the screen is in full screen now, for the crash handler.
static FULL_NOW: AtomicBool = AtomicBool::new(true);
/// The screen is inside a guarded step: a failure there is caught.
static GUARDED: AtomicBool = AtomicBool::new(false);
/// The full-screen or terminal-scroll screen is up.
static SCREEN_ON: AtomicBool = AtomicBool::new(false);

/// One line in ~/.hashgentic/crash.log for each unexpected failure: when,
/// where in the code, and what it said (keys hidden). Nothing else.
fn log_crash(info: &std::panic::PanicHookInfo) {
    let what = info
        .payload()
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| info.payload().downcast_ref::<String>().cloned())
        .unwrap_or_default();
    let place = info
        .location()
        .map(|l| format!("{}:{}", l.file(), l.line()))
        .unwrap_or_default();
    let when = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let line = format!(
        "{when} {} v{} {place} {}\n",
        std::thread::current().name().unwrap_or("worker"),
        env!("CARGO_PKG_VERSION"),
        hashgentic::secrets::redact(&what).replace('\n', " ")
    );
    let path = hashgentic::settings::home().join("crash.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(line.as_bytes());
    }
}

/// Runs one step of the screen so that a failure in it is reported and the
/// program goes on. Returns false when it failed.
fn guarded(app: &mut App, step: impl FnOnce(&mut App)) -> bool {
    GUARDED.store(true, Ordering::Relaxed);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| step(app)));
    GUARDED.store(false, Ordering::Relaxed);
    if let Err(p) = r {
        app.notice(format!(
            "Something went wrong ({}), and HashGentic kept going. Details are in ~/.hashgentic/crash.log",
            hashgentic::harness::panic_text(&*p)
        ));
        app.dirty = true;
        return false;
    }
    true
}

/// One frame, sent to the terminal as a single update so it never flickers.
fn frame(term: &mut Terminal<CrosstermBackend<Stdout>>, app: &mut App, full: bool) -> std::io::Result<()> {
    queue!(term.backend_mut(), BeginSynchronizedUpdate)?;
    if full {
        term.draw(|f| ui::draw(f, app))?;
    } else {
        term.draw(|f| ui::draw_inline(f, app))?;
    }
    execute!(term.backend_mut(), EndSynchronizedUpdate)?;
    Ok(())
}

/// Terminal scroll mode: cells that will not change again are printed into
/// the terminal's own history, above the live area, once each.
fn flush_finished(term: &mut Terminal<CrosstermBackend<Stdout>>, app: &mut App) -> std::io::Result<()> {
    let width = term.size()?.width;
    let first_live = app
        .transcript
        .cells
        .iter()
        .position(|c| c.is_live())
        .unwrap_or(app.transcript.cells.len());
    if app.flushed >= first_live {
        return Ok(());
    }
    let key = ui::view_key(app, width);
    let view = View {
        key,
        theme: &app.theme,
        now: Instant::now(),
        beat: false,
    };
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut prev = app.transcript.cells[..app.flushed]
        .iter()
        .rev()
        .find(|c| !c.lines(&view).is_empty())
        .map(|c| &c.kind);
    for c in &app.transcript.cells[app.flushed..first_live] {
        let cell = c.lines(&view);
        if cell.is_empty() {
            continue;
        }
        if hashgentic::transcript::gap_between(prev, &c.kind, &view) {
            lines.push(Line::default());
        }
        lines.extend(cell.iter().cloned());
        prev = Some(&c.kind);
    }
    app.flushed = first_live;
    insert_lines(term, lines)
}

fn insert_lines(term: &mut Terminal<CrosstermBackend<Stdout>>, lines: Vec<Line<'static>>) -> std::io::Result<()> {
    let n = lines.len() as u16;
    if n == 0 {
        return Ok(());
    }
    term.insert_before(n, |buf| {
        Paragraph::new(lines).render(buf.area, buf);
    })
}
