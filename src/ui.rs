//! Drawing. Reads the state in `App` and puts it on the screen; changes
//! nothing but the scroll position it has to keep in range.

use crate::app::{short_count, App, Overlay};
use crate::settings::{self, Settings, SECTIONS};
use crate::theme::Theme;
use crate::transcript::{indent, View, ViewKey};
use crate::wrap::{self, width as w};
use ratatui::layout::{Position, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};
use ratatui::Frame;
use std::time::Instant;

/// The person's home folder on every system (HOME, or USERPROFILE on Windows).
pub fn home_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(std::path::PathBuf::from)
}

/// The view settings for drawing the conversation at `width`.
pub fn view_key(app: &App, width: u16) -> ViewKey {
    ViewKey {
        width,
        show: app.settings.thinking_show(),
        fold: app.settings.on("thinking.fold"),
        expand: app.expand_thinking,
    }
}

pub fn beat(app: &App) -> bool {
    app.motion() && app.is_running() && (Instant::now().duration_since(app.started).as_millis() / 700) % 2 == 1
}

fn rule(t: &Theme, width: u16) -> Line<'static> {
    Line::from(vec![
        Span::raw("  "),
        Span::styled(t.rule((width as usize).saturating_sub(4)), t.faint()),
    ])
}

/// A row with `left` at the start and `right` ending two cells from the edge,
/// dropping `right` when the two would touch.
fn lr(mut left: Vec<Span<'static>>, right: Vec<Span<'static>>, width: u16) -> Line<'static> {
    let lw: usize = left.iter().map(|s| w(&s.content)).sum();
    let rw: usize = right.iter().map(|s| w(&s.content)).sum();
    let width = width as usize;
    if lw + rw + 4 <= width {
        left.push(Span::raw(" ".repeat(width - lw - rw - 2)));
        left.extend(right);
    }
    Line::from(left)
}

fn meter(t: &Theme, used: u64, window: u64, cells: usize) -> Vec<Span<'static>> {
    let frac = (used as f64 / window.max(1) as f64).clamp(0.0, 1.0);
    let k = (frac * cells as f64).round() as usize;
    let style = if frac >= 0.8 { t.bad() } else { t.gold() };
    vec![
        Span::styled(t.marks.meter_on.to_string().repeat(k), style),
        Span::styled(t.marks.meter_off.to_string().repeat(cells - k), t.faint()),
        Span::raw("  "),
        Span::styled(format!("{:>3}%", (frac * 100.0).round() as u64), t.dim()),
    ]
}

/// The two header rows and the rule under them.
fn brand(t: &crate::theme::Theme) -> Vec<Span<'static>> {
    vec![
        Span::raw("  "),
        Span::styled("#", t.gold_bright()),
        Span::raw("  "),
        Span::styled("HashGentic", t.strong()),
        Span::styled(concat!(" v", env!("CARGO_PKG_VERSION")), t.dim()),
    ]
}

pub fn header_lines(app: &App, width: u16) -> Vec<Line<'static>> {
    let t = &app.theme;
    let left = brand(t);
    // The right side gives way piece by piece rather than all at once: the
    // place word first, then a shorter context bar, then the model's name is
    // cut from its start (its end tells models apart).
    let lw: usize = left.iter().map(|s| w(&s.content)).sum();
    let room = (width as usize).saturating_sub(lw + 4);
    let build = |place: bool, cells: usize, name_room: Option<usize>| -> Vec<Span<'static>> {
        let mut right: Vec<Span<'static>> = Vec::new();
        if width >= 64 {
            if app.model.is_empty() {
                right.push(Span::styled("no model yet: /model", t.gold()));
            } else {
                let name = match name_room {
                    Some(n) => wrap::truncate_left(&app.model, n.max(8)),
                    None => app.model.clone(),
                };
                right.push(Span::styled(name, t.dim()));
            }
        }
        if place && !app.model.is_empty() {
            let local = crate::model::split(&app.model).is_some_and(|(p, _)| p.local);
            right.push(Span::styled(
                if local { "   on this computer" } else { "   cloud" },
                t.faint(),
            ));
        }
        if app.settings.on("context.bar") {
            if width >= 64 {
                right.push(Span::raw("      "));
                right.push(Span::styled("context  ", t.dim()));
            } else {
                right.push(Span::raw("  "));
            }
            right.extend(meter(t, app.used_shown(), app.window(), cells));
        }
        right
    };
    let fits = |r: &[Span<'static>]| r.iter().map(|s| w(&s.content)).sum::<usize>() <= room;
    let wide = width >= 96;
    let mut right = build(wide, if wide { 16 } else { 8 }, None);
    for (place, cells) in [(false, 16), (false, 8)] {
        if fits(&right) {
            break;
        }
        right = build(place, cells, None);
    }
    if !fits(&right) && width >= 64 {
        let others: usize = build(false, 8, Some(0)).iter().skip(1).map(|s| w(&s.content)).sum();
        right = build(false, 8, Some(room.saturating_sub(others)));
    }
    if !fits(&right) {
        right.clear();
    }
    let cwd = crate::tools::display_path(&app.cwd);
    let folder = home_dir()
        .filter(|home| !home.as_os_str().is_empty())
        .and_then(|home| cwd.strip_prefix(crate::tools::display_path(&home)).ok())
        .map(|rest| {
            if rest.as_os_str().is_empty() {
                "~".to_owned()
            } else {
                std::path::Path::new("~").join(rest).display().to_string()
            }
        })
        .unwrap_or_else(|| cwd.display().to_string());
    let perm = app.active_permission();
    let perm_style = if perm == settings::Permission::God {
        t.bad()
    } else if perm == settings::Permission::Manual {
        t.dim()
    } else {
        t.gold()
    };
    let mut second = graphs(app, width);
    second.push(Span::styled(perm.label().to_string(), perm_style));
    let room = (width as usize).saturating_sub(second.iter().map(|s| w(&s.content)).sum::<usize>() + 12);
    vec![
        lr(left, right, width),
        lr(
            vec![
                Span::raw("     "),
                Span::styled(wrap::truncate_left(&folder, room.max(8)), t.dim()),
            ],
            second,
            width,
        ),
        rule(t, width),
    ]
}

/// The local model's processor use as a small graph, and its memory as a bar
/// like the context bar, while readings are fresh. Narrower windows keep the
/// figures and drop the graph.
fn graphs(app: &App, width: u16) -> Vec<Span<'static>> {
    let t = &app.theme;
    let Some((at, last)) = app.graph.back() else {
        return vec![];
    };
    if at.elapsed() > std::time::Duration::from_secs(5) || width < 72 {
        return vec![];
    }
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    // The system counts each core as 100%; shown here is the share of the
    // whole processor, 0 to 100, which is what "how busy is my computer" means.
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
    let share = |c: f64| (c / cores).clamp(0.0, 100.0);
    let n = if width >= 120 {
        16
    } else if width >= 100 {
        10
    } else {
        0
    };
    let mut out = vec![Span::styled("cpu ", t.dim())];
    if n > 0 {
        let pts: Vec<f64> = app.graph.iter().rev().take(n).map(|(_, s)| share(s.cpu)).collect();
        let mut spark: String = " ".repeat(n - pts.len());
        spark.extend(
            pts.iter()
                .rev()
                .map(|c| BARS[((c / 100.0) * 7.0).round().clamp(0.0, 7.0) as usize]),
        );
        out.push(Span::styled(spark, t.gold()));
        out.push(Span::raw(" "));
    }
    out.push(Span::styled(format!("{:.0}%", share(last.cpu)), t.faint()));
    let gb = |b: u64| b as f64 / 1_073_741_824.0;
    // The model's memory: what its programs hold, or what Ollama says it loaded.
    let held = last.gpu.map_or(last.memory, |(_, all)| all.max(last.memory));
    out.push(Span::styled("    memory ", t.dim()));
    if n > 0 && last.total > 0 {
        // The bar alone; red from 80% of the computer's memory, as the context bar.
        out.extend(meter(t, held, last.total, n / 2 + 4).into_iter().take(2));
        out.push(Span::raw(" "));
    }
    out.push(Span::styled(
        {
            // Under a gigabyte, megabytes say more than "0.0".
            let amount = if gb(held) < 1.0 {
                format!("{:.0} MB", held as f64 / 1_048_576.0)
            } else {
                format!("{:.1}", gb(held))
            };
            match (last.total > 0, gb(held) < 1.0) {
                (true, _) => format!("{amount} of {:.0} GB", gb(last.total)),
                (false, true) => amount,
                (false, false) => format!("{amount} GB"),
            }
        },
        t.faint(),
    ));
    if let Some((vram, _)) = last.gpu.filter(|(v, _)| *v > 0) {
        if width >= 120 {
            out.push(Span::styled(format!("   graphics chip {:.1} GB", gb(vram)), t.faint()));
        }
    }
    out.push(Span::raw("      "));
    out
}

/// Full screen: the header, the conversation, the message box.
pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    if area.width < 20 || area.height < 8 {
        f.render_widget(
            Paragraph::new(vec![
                Line::from(brand(&app.theme)),
                Line::from("Enlarge the terminal to use the agent."),
            ]),
            area,
        );
        return;
    }
    let header = header_lines(app, area.width);
    let header_h = header.len() as u16 + 1;
    f.render_widget(
        Paragraph::new(header),
        Rect {
            height: header_h,
            ..area
        },
    );
    draw_body(f, app, area, header_h, 0);
}

/// Terminal scroll: what is still changing, and the message box. Finished
/// parts are already in the terminal's own history above this area.
pub fn draw_inline(f: &mut Frame, app: &mut App) {
    let area = f.area();
    if area.width < 20 || area.height < 6 {
        return;
    }
    f.render_widget(
        Paragraph::new(Line::from(brand(&app.theme))),
        Rect { height: 1, ..area },
    );
    draw_body(f, app, area, 1, app.flushed);
}

fn draw_body(f: &mut Frame, app: &mut App, area: Rect, header_h: u16, from: usize) {
    let t = app.theme;

    if let Overlay::Settings(_) = app.overlay {
        let body = Rect {
            y: area.y + header_h,
            height: area.height - header_h,
            ..area
        };
        draw_settings(f, app, body);
        return;
    }

    // Bottom: rule, message box, keys line.
    let text_w = (area.width as usize).saturating_sub(9).max(8);
    let (rows, caret) = app.composer.layout(text_w);
    let box_h = rows.len().clamp(1, 8) as u16;
    let bottom_h = box_h + 4;
    let available = area.height.saturating_sub(header_h + bottom_h);
    let plan_h = app.active_plan().map_or(0, |items| {
        let max = (available / 2).min(7);
        (items.len().saturating_add(1).min(max as usize)) as u16
    });
    let mid = Rect {
        y: area.y + header_h,
        height: available.saturating_sub(plan_h),
        ..area
    };
    let bottom = Rect {
        y: mid.y + mid.height + plan_h,
        height: bottom_h,
        ..area
    };
    if let Some(items) = app.active_plan().filter(|_| plan_h > 0) {
        use crate::agent::PlanState;
        let done = items.iter().filter(|i| i.state == PlanState::Done).count();
        let focus = items
            .iter()
            .position(|i| i.state == PlanState::Working)
            .or_else(|| items.iter().position(|i| i.state == PlanState::Waiting))
            .unwrap_or(items.len() - 1);
        let visible = plan_h.saturating_sub(1) as usize;
        let first = focus
            .saturating_sub(visible / 2)
            .min(items.len().saturating_sub(visible));
        let mut title = format!("  Plan  {done}/{}", items.len());
        if visible == 0 {
            title.push_str(&format!("  {}", items[focus].text));
        } else if visible < items.len() {
            title.push_str(&format!("    {}-{} of {}", first + 1, first + visible, items.len()));
        }
        let width = area.width as usize;
        let mut lines = vec![Line::from(Span::styled(wrap::truncate(&title, width), t.gold_bright()))];
        for item in items.iter().skip(first).take(visible) {
            let (mark, color, text) = match item.state {
                PlanState::Done => ("[x]", t.ok(), t.dim()),
                PlanState::Working => ("[>]", t.gold_bright(), t.strong()),
                PlanState::Waiting => ("[ ]", t.faint(), t.text()),
            };
            lines.push(Line::from(vec![
                Span::styled(format!("  {mark}  "), color),
                Span::styled(
                    wrap::truncate(&crate::tracker::clean(&item.text), width.saturating_sub(8)),
                    text,
                ),
            ]));
        }
        f.render_widget(
            Paragraph::new(lines),
            Rect {
                y: mid.y + mid.height,
                height: plan_h,
                ..area
            },
        );
    }

    draw_conversation(f, app, mid, from);
    let caret_pos = draw_bottom(f, app, bottom, &rows, caret, box_h);
    let popup = if matches!(app.overlay, Overlay::None) {
        app.popup()
    } else {
        None
    };

    match &app.overlay {
        Overlay::Rewind { selected } => {
            let msgs = app.user_messages();
            let items: Vec<(String, String)> = msgs
                .iter()
                .map(|(_, s)| (s.lines().next().unwrap_or("").to_string(), String::new()))
                .collect();
            draw_list(
                f,
                &t,
                mid,
                "go back to",
                &items,
                *selected,
                "enter go back here    esc stay",
            );
        }
        Overlay::History { query, selected } => {
            let found = app.history_matches(query);
            let items: Vec<(String, String)> = found.iter().map(|s| (s.clone(), String::new())).collect();
            let title = format!("search past messages: {query}");
            draw_list(
                f,
                &t,
                mid,
                &title,
                &items,
                (*selected).min(items.len().saturating_sub(1)),
                "type to search    enter use it    esc close",
            );
        }
        Overlay::Models {
            list,
            query,
            selected,
            for_backup,
        } => {
            let found = list.clone().unwrap_or_default();
            let mut items = app.model_choices(&found, query);
            if *for_backup {
                items.insert(0, ("none".into(), "no backup".into()));
            }
            let what = if *for_backup { "backup model" } else { "models" };
            let title = match list {
                None => format!("{what}: looking on this computer and with your keys ...  {query}"),
                Some(_) => format!("{what} ({} found): {query}", found.len()),
            };
            let shown: Vec<(String, String)> = items
                .iter()
                .map(|(id, label)| (App::row_name(id), label.clone()))
                .collect();
            draw_list(
                f,
                &t,
                mid,
                &title,
                &shown,
                (*selected).min(items.len().saturating_sub(1)),
                "type to narrow    enter select    ctrl+r refresh    esc close",
            );
        }
        Overlay::KeyEntry { provider, input, .. } => {
            let label = crate::model::CLOUD
                .iter()
                .find(|c| c.0 == provider)
                .map(|c| c.1)
                .unwrap_or(provider.as_str());
            let masked = if input.is_empty() {
                "paste or type it here".to_string()
            } else {
                "*".repeat(input.chars().count().min(48))
            };
            let items = vec![(masked, String::new())];
            draw_list(
                f,
                &t,
                mid,
                &format!("{label} key: kept only on this computer, never shown again"),
                &items,
                0,
                "enter save    esc back",
            );
        }
        _ => {
            if let Some((mark, items)) = popup {
                let title = if mark == '/' { "commands" } else { "files" };
                let sel = app.popup_selected.min(items.len() - 1);
                draw_list(f, &t, mid, title, &items, sel, "tab or enter take    esc close");
            }
            if let Some(p) = caret_pos {
                f.set_cursor_position(p);
            }
        }
    }
}

fn draw_conversation(f: &mut Frame, app: &mut App, area: Rect, from: usize) {
    let view = View {
        key: view_key(app, area.width),
        theme: &app.theme,
        now: Instant::now(),
        beat: beat(app),
    };
    let mut blocks = app.transcript.blocks_from(from, &view);
    // From sending until the first word: say what it is waiting for, with a timer.
    if let (Some(since), true) = (app.waiting_since, app.is_running()) {
        let t = &app.theme;
        let secs = since.elapsed().as_secs();
        let label = if view.beat { t.dim() } else { t.gold() };
        blocks.push(std::rc::Rc::new(vec![
            Line::default(),
            Line::from(vec![
                Span::raw(" ".repeat(indent(area.width))),
                Span::styled("waiting for ", label),
                Span::styled(app.model.clone(), t.dim()),
                Span::styled(format!("  {secs}s"), t.faint()),
            ]),
        ]));
    }
    if blocks.is_empty() && app.transcript.cells.is_empty() {
        blocks.push(std::rc::Rc::new(welcome(app, area.width)));
    }
    let total: usize = blocks.iter().map(|b| b.len()).sum();
    let h = area.height as usize;
    // Keep the view still while new lines arrive below a scrolled-up view.
    if app.scroll_goal > 0 && total > app.last_total {
        let more = total - app.last_total;
        app.scroll += more;
        app.scroll_goal += more;
        app.new_below = true;
    }
    app.last_total = total;
    let max_scroll = total.saturating_sub(h);
    app.scroll = app.scroll.min(max_scroll);
    app.scroll_goal = app.scroll_goal.min(max_scroll);
    let end = total - app.scroll;
    let start = end.saturating_sub(h);
    // Only the lines on screen are copied.
    let mut visible: Vec<Line> = Vec::with_capacity(end - start);
    let mut at = 0;
    for b in &blocks {
        let (from, to) = (start.max(at), end.min(at + b.len()));
        if from < to {
            visible.extend_from_slice(&b[from - at..to - at]);
        }
        at += b.len();
        if at >= end {
            break;
        }
    }
    // Bottom-anchored: a short conversation sits right above the message box.
    let pad = h.saturating_sub(visible.len()) as u16;
    let at = Rect {
        y: area.y + pad,
        height: area.height - pad,
        ..area
    };
    f.render_widget(Paragraph::new(visible), at);
    app.conv_area = (area.x, area.y, area.width, area.height);
    app.conv_total = total;
    // The scroll bar: a thumb at the right edge while the view moves and for a
    // moment after, bright and then dim, never there at rest.
    if let Some(since) = app.scrolled_at.map(|t| t.elapsed()) {
        if since < crate::app::SCROLL_BAR_FOR && total > h && area.width > 4 {
            let thumb = (h * h / total).clamp(1, h);
            let max_top = total - h;
            let top = start.min(max_top) * (h - thumb) / max_top.max(1);
            let style = if since < std::time::Duration::from_millis(900) {
                app.theme.gold()
            } else {
                app.theme.faint()
            };
            let mark = if app.theme.marks.rule == '-' { "|" } else { "┃" };
            let x = area.x + area.width - 1;
            for r in 0..thumb {
                let y = area.y + (top + r) as u16;
                if let Some(cell) = f.buffer_mut().cell_mut(Position::new(x, y)) {
                    cell.set_symbol(mark).set_style(style);
                }
            }
        }
    }
}

fn welcome(app: &App, width: u16) -> Vec<Line<'static>> {
    let t = &app.theme;
    let ind = indent(width);
    let max = (width as usize).saturating_sub(2);
    // Every line wraps to the window, so nothing is ever cut at the edge.
    let para = |spans: Vec<Span<'static>>| wrap::wrap_spans(&spans, max, None, ind);
    let mut out = Vec::new();
    if app.model.is_empty() {
        out.extend(para(vec![
            Span::styled("First, pick a model: ", t.text()),
            Span::styled("/model", t.gold_bright()),
            Span::styled(
                " lists the ones on this computer (Ollama, LM Studio and other local servers) and in the cloud (/key adds a key). /endpoint adds any other server.",
                t.text(),
            ),
        ]));
    } else {
        out.extend(para(vec![Span::styled(
            "Name a file or folder. I'll ask before looking elsewhere.",
            t.text(),
        )]));
    }
    out.push(Line::default());
    out.extend(para(vec![
        Span::styled("@", t.gold()),
        Span::styled(" adds a file    ", t.dim()),
        Span::styled("/", t.gold()),
        Span::styled(" commands    ", t.dim()),
        Span::styled("!", t.gold()),
        Span::styled(" runs your own command    ", t.dim()),
        Span::styled("?", t.gold()),
        Span::styled(" keys", t.dim()),
    ]));
    out
}

fn draw_bottom(
    f: &mut Frame,
    app: &App,
    area: Rect,
    rows: &[String],
    caret: (usize, usize),
    box_h: u16,
) -> Option<Position> {
    let t = &app.theme;
    let mut lines = vec![rule(t, area.width), Line::default()];
    // Show the rows around the caret when the message is taller than the box.
    let first = caret
        .0
        .saturating_sub(box_h as usize - 1)
        .min(rows.len().saturating_sub(box_h as usize));
    let shown = &rows[first..(first + box_h as usize).min(rows.len())];
    let prompt_style = if app.is_running() { t.dim() } else { t.gold() };
    let empty = app.composer.is_empty();
    for (i, r) in shown.iter().enumerate() {
        let lead = if i == 0 && first == 0 {
            Span::styled(format!("  {}  ", t.marks.prompt), prompt_style)
        } else {
            Span::raw("     ")
        };
        let mut spans = vec![lead];
        if empty {
            if app.composer.ghost.is_empty() {
                spans.push(Span::styled(app.placeholder(), t.faint()));
            } else {
                spans.push(Span::styled(app.composer.ghost.clone(), t.faint()));
                spans.push(Span::styled("   enter sends it", t.faint()));
            }
        } else {
            spans.push(Span::styled(r.clone(), t.text()));
            if first + i == caret.0 && !app.composer.ghost.is_empty() && app.composer.caret == app.composer.text.len() {
                spans.push(Span::styled(app.composer.ghost.clone(), t.faint()));
            }
        }
        lines.push(Line::from(spans));
    }
    lines.push(Line::default());
    lines.push(keys_line(app, area.width));
    f.render_widget(Paragraph::new(lines), area);
    let cy = area.y + 2 + (caret.0 - first) as u16;
    let cx = area.x + 5 + caret.1 as u16;
    if cx < area.x + area.width {
        Some(Position { x: cx, y: cy })
    } else {
        None
    }
}

fn keys_line(app: &App, width: u16) -> Line<'static> {
    let t = &app.theme;
    if !app.settings.on("look.hints") {
        return Line::default();
    }
    let left = if app.waiting_permission().is_some() {
        "↑↓  choose      enter  answer      or type what to do instead".to_string()
    } else if app.waiting_question().is_some() {
        "1-9  pick      enter  go      esc  let it decide".to_string()
    } else if app.queued() > 0 {
        if width < 70 {
            "ctrl+x cancel  ctrl+s now".to_owned()
        } else {
            "ctrl+x  cancel last    /queue  list    ctrl+s  send now".to_owned()
        }
    } else if app.is_running() {
        if app.command_running() {
            "esc  stop      enter  queue      ctrl+s  send now      ctrl+k  stop this command".to_string()
        } else {
            "esc  stop      enter  queue      ctrl+s  send now      ctrl+o  thinking".to_string()
        }
    } else if width < 70 {
        "?  keys    /  commands".to_string()
    } else {
        "shift+tab  ask less      /  commands      @  files      ?  keys".to_string()
    };
    let right = if let Some(n) = app.current_note() {
        Span::styled(n.to_string(), t.gold())
    } else if app.scroll_goal > 0 {
        let n = app.scroll_goal;
        Span::styled(
            format!(
                "{n} line{} below   esc to jump to the end",
                if n == 1 { "" } else { "s" }
            ),
            t.gold(),
        )
    } else if app.queued() > 0 {
        Span::styled(format!("{} queued", app.queued()), t.dim())
    } else if let Some(p) = &app.last_passed {
        Span::styled(format!("{p} last run"), t.faint())
    } else {
        Span::styled(
            // No count yet (the first reply of a conversation) is not "0 tokens".
            match (speed_now(app), app.used) {
                (Some(s), 0) => format!("{s} tok/s"),
                (Some(s), n) => format!("{} tokens   {s} tok/s", short_count(n)),
                (None, n) => format!("{} tokens", short_count(n)),
            },
            t.faint(),
        )
    };
    // Keep confirmations visible even when there is no room for shortcuts.
    if app.current_note().is_some() && w(&left) + w(&right.content) + 11 > width as usize {
        return Line::from(vec![
            Span::raw("  "),
            Span::styled(
                wrap::truncate(&right.content, (width as usize).saturating_sub(4)),
                t.gold(),
            ),
        ]);
    }
    let left = if app.scroll_goal > 0 && left.len() + right.content.len() + 12 > width as usize {
        String::new()
    } else {
        left
    };
    lr(
        vec![Span::raw("     "), Span::styled(left, t.faint())],
        vec![right],
        width,
    )
}

/// Tokens a second: live while a reply is being written (from what has
/// streamed so far), else the last reply's measured figure.
pub fn speed_now(app: &App) -> Option<String> {
    let live = app.live.and_then(|(chars, since)| {
        let secs = since.elapsed().as_secs_f64();
        (secs >= 1.0 && chars >= 64).then(|| crate::window::tokens(chars) as f64 / secs)
    });
    live.or(app.speed).map(|s| {
        if s >= 100.0 {
            format!("{s:.0}")
        } else {
            format!("{s:.1}")
        }
    })
}

/// A list drawn over the bottom of `area`, just above the message box.
fn draw_list(
    f: &mut Frame,
    t: &Theme,
    area: Rect,
    title: &str,
    items: &[(String, String)],
    selected: usize,
    hint: &str,
) {
    let shown = items.len().min((area.height as usize).saturating_sub(6).clamp(3, 24));
    let h = (shown as u16 + 4).min(area.height);
    let r = Rect {
        y: area.y + area.height - h,
        height: h,
        ..area
    };
    let first = selected.saturating_sub(shown.saturating_sub(1));
    let mut lines = vec![
        Line::from(vec![Span::raw("     "), Span::styled(title.to_string(), t.dim())]),
        Line::default(),
    ];
    let name_w = items.iter().map(|(a, _)| w(a)).max().unwrap_or(0).min(48) + 4;
    for (i, (a, b)) in items.iter().enumerate().skip(first).take(shown) {
        let on = i == selected;
        let mark = if on {
            format!("{}  ", t.marks.prompt)
        } else {
            "   ".to_string()
        };
        let name = wrap::truncate(a, (area.width as usize).saturating_sub(20).max(10));
        let mut spans = vec![
            Span::raw("   "),
            Span::styled(mark, t.gold_bright()),
            Span::styled(format!("{name:<name_w$}"), if on { t.gold_bright() } else { t.text() }),
        ];
        if !b.is_empty() && area.width > 60 {
            spans.push(Span::styled(b.clone(), t.dim()));
        }
        let line = Line::from(spans);
        lines.push(if on { line.style(t.selected_row()) } else { line });
    }
    if items.is_empty() {
        lines.push(Line::from(vec![
            Span::raw("     "),
            Span::styled("nothing found", t.faint()),
        ]));
    }
    lines.push(Line::from(vec![
        Span::raw("     "),
        Span::styled(hint.to_string(), t.faint()),
    ]));
    f.render_widget(Clear, r);
    f.render_widget(Paragraph::new(lines).style(ratatui::style::Style::default()), r);
}

/// The settings screen: sections on the left, one setting per line on the right.
fn draw_settings(f: &mut Frame, app: &App, area: Rect) {
    let Overlay::Settings(scr) = &app.overlay else { return };
    let t = &app.theme;
    let narrow = area.width < 84;
    let left_w = if narrow { 0 } else { 24 };
    let mut lines: Vec<Line<'static>> = Vec::new();
    let rows = scr.rows();
    let mut right: Vec<Line<'static>> = Vec::new();
    let title = if narrow {
        format!("‹ {} ›", SECTIONS[scr.section])
    } else {
        SECTIONS[scr.section].to_string()
    };
    right.push(Line::from(Span::styled(title, t.strong())));
    right.push(Line::default());
    let label_w = 24;
    let avail = (area.width as usize).saturating_sub(left_w + 5 + label_w + 4);
    for (i, r) in rows.iter().enumerate() {
        let on = scr.in_rows && i == scr.row;
        let mark = if on {
            Span::styled(format!("{} ", t.marks.prompt), t.gold_bright())
        } else {
            Span::raw("  ")
        };
        let label = Span::styled(format!("{:<label_w$}", r.label), if on { t.strong() } else { t.text() });
        let mut spans = vec![mark, label];
        spans.extend(choices(t, &app.settings, r, avail));
        right.push(Line::from(spans));
        if on {
            for h in wrap::wrap_str(r.help, avail.max(20)) {
                right.push(Line::from(vec![
                    Span::raw(" ".repeat(2 + label_w)),
                    Span::styled(h, t.faint()),
                ]));
            }
        }
        right.push(Line::default());
    }
    let mut left: Vec<Line<'static>> = vec![Line::from(Span::styled("SETTINGS", t.dim())), Line::default()];
    for (i, s) in SECTIONS.iter().enumerate() {
        let cur = i == scr.section;
        let style = if cur && !scr.in_rows {
            t.gold_bright()
        } else if cur {
            t.gold()
        } else {
            t.dim()
        };
        left.push(Line::from(vec![
            Span::styled(
                if cur {
                    format!("{}  ", t.marks.prompt)
                } else {
                    "   ".to_string()
                },
                t.gold_bright(),
            ),
            Span::styled(s.to_string(), style),
        ]));
        left.push(Line::default());
    }
    let body_h = (area.height as usize).saturating_sub(4);
    let n = left.len().max(right.len()).min(body_h);
    for i in 0..n {
        let mut spans = vec![Span::raw("     ")];
        if !narrow {
            let l = left.get(i).cloned().unwrap_or_default();
            let lw = l.width();
            spans.extend(l.spans);
            spans.push(Span::raw(" ".repeat(left_w.saturating_sub(lw))));
            spans.push(Span::styled(t.marks.bar.to_string(), t.faint()));
            spans.push(Span::raw("   "));
        }
        if let Some(r) = right.get(i) {
            spans.extend(r.spans.clone());
        }
        lines.push(Line::from(spans));
    }
    let used = lines.len() as u16;
    let footer = vec![
        rule(t, area.width),
        Line::default(),
        lr(
            vec![
                Span::raw("     "),
                Span::styled("↑↓ move    ←→ change    tab sections    esc back", t.faint()),
            ],
            vec![Span::styled(settings::file_shown(), t.faint())],
            area.width,
        ),
    ];
    f.render_widget(
        Paragraph::new(lines),
        Rect {
            height: used.min(area.height),
            ..area
        },
    );
    let fy = area.y + area.height.saturating_sub(3);
    f.render_widget(
        Paragraph::new(footer),
        Rect {
            y: fy,
            height: 3,
            ..area
        },
    );
}

fn choices(t: &Theme, s: &Settings, r: &settings::Row, avail: usize) -> Vec<Span<'static>> {
    if r.key == "model.name" || r.key == "model.backup" {
        let name = if r.key == "model.name" {
            s.model_name()
        } else if s.backup.is_empty() {
            "none".to_string()
        } else {
            s.backup.clone()
        };
        return vec![
            Span::styled(
                format!("[ {} ]", wrap::truncate(&name, avail.saturating_sub(18).max(12))),
                t.gold_bright(),
            ),
            Span::styled("   enter to pick", t.faint()),
        ];
    }
    let cur = s.index(r.key);
    let all_w: usize = r.choices.iter().map(|c| w(c) + 4).sum::<usize>() + 3 * r.choices.len().saturating_sub(1);
    if all_w > avail {
        // Too narrow for every choice: show the chosen one with arrows.
        return vec![
            Span::styled("‹ ", t.faint()),
            Span::styled(format!("[ {} ]", r.choices[cur]), t.gold_bright()),
            Span::styled(" ›", t.faint()),
        ];
    }
    let mut out = Vec::new();
    for (i, c) in r.choices.iter().enumerate() {
        if i == cur {
            out.push(Span::styled(format!("[ {c} ]"), t.gold_bright()));
        } else {
            out.push(Span::styled(format!("  {c}  "), t.dim()));
        }
        out.push(Span::raw("   "));
    }
    out
}
