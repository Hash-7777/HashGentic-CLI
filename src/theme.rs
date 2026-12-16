//! Themes and mark styles.
//!
//! A theme is one accent colour with greys; green and red only for added and
//! removed lines and for passed and failed checks. A terminal tool cannot
//! change the font (the terminal draws every letter in the font chosen in its
//! own settings), so the second choice is the style of the lines and marks.

use ratatui::style::{Color, Modifier, Style};

pub const THEMES: &[&str] = &["gold", "ivory", "slate", "forest", "plain"];
pub const MARKS: &[&str] = &["thin lines", "double lines", "plain ascii"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    /// 24-bit colour.
    True,
    /// 256 colours: each colour is mapped to the nearest one.
    Indexed,
    /// The terminal's own colours only.
    Mono,
}

type Rgb = (u8, u8, u8);

/// The colours of one theme, by role.
#[derive(Clone, Copy, Debug)]
pub struct Colours {
    text: Rgb,
    dim: Rgb,
    faint: Rgb,
    accent: Rgb,
    accent_bright: Rgb,
    thinking: Rgb,
    ok: Rgb,
    bad: Rgb,
    add: (Rgb, Rgb),
    del: (Rgb, Rgb),
    selected: Rgb,
    code: Rgb,
}

const GOLD: Colours = Colours {
    text: (233, 230, 223),
    dim: (139, 135, 126),
    faint: (85, 82, 76),
    accent: (201, 169, 110),
    accent_bright: (240, 207, 142),
    thinking: (169, 164, 152),
    ok: (140, 194, 154),
    bad: (224, 138, 126),
    add: ((185, 226, 195), (22, 39, 28)),
    del: ((240, 178, 169), (44, 24, 23)),
    selected: (29, 27, 23),
    code: (214, 196, 160),
};

/// For terminals with a light background.
const IVORY: Colours = Colours {
    text: (40, 38, 34),
    dim: (105, 100, 92),
    faint: (160, 155, 146),
    accent: (150, 108, 38),
    accent_bright: (122, 84, 16),
    thinking: (115, 110, 100),
    ok: (36, 124, 66),
    bad: (172, 58, 46),
    add: ((24, 92, 46), (221, 242, 226)),
    del: ((140, 44, 34), (250, 226, 222)),
    selected: (238, 233, 222),
    code: (120, 84, 36),
};

const SLATE: Colours = Colours {
    accent: (122, 162, 214),
    accent_bright: (164, 198, 242),
    code: (172, 192, 216),
    selected: (24, 28, 34),
    ..GOLD
};

const FOREST: Colours = Colours {
    accent: (132, 180, 128),
    accent_bright: (170, 216, 160),
    code: (184, 206, 172),
    selected: (24, 30, 24),
    ..GOLD
};

/// The characters lines and marks are drawn with. Each is one cell wide on
/// every terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marks {
    pub rule: char,
    pub bar: char,
    pub meter_on: char,
    pub meter_off: char,
    pub prompt: char,
}

const THIN: Marks = Marks {
    rule: '─',
    bar: '│',
    meter_on: '━',
    meter_off: '─',
    prompt: '›',
};
const DOUBLE: Marks = Marks {
    rule: '═',
    bar: '║',
    meter_on: '█',
    meter_off: '░',
    prompt: '»',
};
const PLAIN: Marks = Marks {
    rule: '-',
    bar: '|',
    meter_on: '#',
    meter_off: '-',
    prompt: '>',
};

/// The colours of answers: each kind of word its own, so an answer reads at a
/// glance (headings, code, file paths, numbers, links, and code blocks by meaning).
#[derive(Clone, Copy, Debug)]
pub struct Spectrum {
    head: Rgb,
    bold: Rgb,
    code: Rgb,
    code_bg: Rgb,
    path: Rgb,
    num: Rgb,
    bullet: Rgb,
    kw: Rgb,
    string: Rgb,
    func: Rgb,
    comment: Rgb,
    link: Rgb,
    proof: Rgb,
}

const SPECTRUM_DARK: Spectrum = Spectrum {
    head: (255, 210, 122),
    bold: (255, 255, 255),
    code: (124, 199, 255),
    code_bg: (20, 32, 43),
    path: (126, 224, 168),
    num: (255, 154, 122),
    bullet: (255, 210, 122),
    kw: (199, 155, 255),
    string: (166, 227, 161),
    func: (124, 199, 255),
    comment: (107, 103, 95),
    link: (124, 199, 255),
    proof: (126, 224, 168),
};

/// The same roles, dark enough to read on a light background.
const SPECTRUM_LIGHT: Spectrum = Spectrum {
    head: (150, 95, 0),
    bold: (16, 16, 16),
    code: (0, 92, 168),
    code_bg: (226, 238, 248),
    path: (16, 118, 70),
    num: (186, 66, 36),
    bullet: (150, 95, 0),
    kw: (118, 58, 186),
    string: (48, 118, 38),
    func: (0, 92, 168),
    comment: (140, 135, 125),
    link: (0, 92, 168),
    proof: (16, 118, 70),
};

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub depth: Depth,
    pub colours: Colours,
    pub marks: Marks,
    pub spectrum: Spectrum,
    /// Draw only characters every console font has (the old Windows console,
    /// or plain marks chosen).
    pub plain_glyphs: bool,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            depth: Depth::True,
            colours: GOLD,
            marks: THIN,
            spectrum: SPECTRUM_DARK,
            plain_glyphs: false,
        }
    }
}

impl Theme {
    /// The theme and marks chosen by name, at the colour depth this terminal can show.
    pub fn new(theme: &str, marks: &str) -> Self {
        let colours = match theme {
            "ivory" => IVORY,
            "slate" => SLATE,
            "forest" => FOREST,
            _ => GOLD,
        };
        let marks = match marks {
            "double lines" => DOUBLE,
            "plain ascii" => PLAIN,
            _ => THIN,
        };
        let depth = if theme == "plain" || std::env::var_os("NO_COLOR").is_some() {
            Depth::Mono
        } else if std::env::var("COLORTERM").is_ok_and(|v| v.contains("truecolor") || v.contains("24bit"))
            // Windows consoles draw full colour since Windows 10 (1703), and say nothing about it.
            || cfg!(windows)
        {
            Depth::True
        } else {
            Depth::Indexed
        };
        let spectrum = if theme == "ivory" {
            SPECTRUM_LIGHT
        } else {
            SPECTRUM_DARK
        };
        Theme {
            depth,
            colours,
            marks,
            spectrum,
            plain_glyphs: marks.rule == '-' || legacy_console(),
        }
    }

    /// Plain colours, for tests that compare text only.
    pub fn mono() -> Self {
        Theme {
            depth: Depth::Mono,
            ..Theme::default()
        }
    }

    fn c(&self, rgb: Rgb, mono: Color) -> Color {
        match self.depth {
            Depth::True => Color::Rgb(rgb.0, rgb.1, rgb.2),
            Depth::Indexed => Color::Indexed(nearest_256(rgb)),
            Depth::Mono => mono,
        }
    }

    fn is_mono(&self) -> bool {
        self.depth == Depth::Mono
    }

    pub fn text(&self) -> Style {
        Style::default().fg(self.c(self.colours.text, Color::Reset))
    }
    pub fn strong(&self) -> Style {
        self.text().add_modifier(Modifier::BOLD)
    }
    pub fn dim(&self) -> Style {
        Style::default().fg(self.c(self.colours.dim, Color::Reset))
    }
    pub fn faint(&self) -> Style {
        if self.is_mono() {
            return Style::default().add_modifier(Modifier::DIM);
        }
        Style::default().fg(self.c(self.colours.faint, Color::Reset))
    }
    /// The accent colour.
    pub fn gold(&self) -> Style {
        if self.is_mono() {
            return Style::default().add_modifier(Modifier::BOLD);
        }
        Style::default().fg(self.c(self.colours.accent, Color::Reset))
    }
    /// The accent, brighter and bold: what needs the person now.
    pub fn gold_bright(&self) -> Style {
        if self.is_mono() {
            return Style::default().add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
        }
        Style::default()
            .fg(self.c(self.colours.accent_bright, Color::Reset))
            .add_modifier(Modifier::BOLD)
    }
    pub fn thinking(&self) -> Style {
        Style::default()
            .fg(self.c(self.colours.thinking, Color::Reset))
            .add_modifier(Modifier::ITALIC)
    }
    pub fn ok(&self) -> Style {
        Style::default().fg(self.c(self.colours.ok, Color::Green))
    }
    pub fn bad(&self) -> Style {
        Style::default().fg(self.c(self.colours.bad, Color::Red))
    }
    pub fn added(&self) -> Style {
        if self.is_mono() {
            return Style::default().fg(Color::Green);
        }
        let (fg, bg) = self.colours.add;
        Style::default()
            .fg(self.c(fg, Color::Green))
            .bg(self.c(bg, Color::Reset))
    }
    pub fn removed(&self) -> Style {
        if self.is_mono() {
            return Style::default().fg(Color::Red);
        }
        let (fg, bg) = self.colours.del;
        Style::default().fg(self.c(fg, Color::Red)).bg(self.c(bg, Color::Reset))
    }
    pub fn selected_row(&self) -> Style {
        if self.is_mono() {
            return Style::default().add_modifier(Modifier::REVERSED);
        }
        Style::default().bg(self.c(self.colours.selected, Color::Reset))
    }
    pub fn code(&self) -> Style {
        Style::default().fg(self.c(self.colours.code, Color::Reset))
    }
    /// A code block: the code colour on a quiet shade, so the block reads as one.
    pub fn code_block(&self) -> Style {
        if self.is_mono() {
            return self.code();
        }
        self.code().bg(self.c(self.colours.selected, Color::Reset))
    }

    fn vivid(&self, rgb: Rgb, mono: Style) -> Style {
        if self.is_mono() {
            return mono;
        }
        Style::default().fg(self.c(rgb, Color::Reset))
    }
    /// A heading in an answer.
    pub fn heading(&self) -> Style {
        self.vivid(self.spectrum.head, Style::default())
            .add_modifier(Modifier::BOLD)
    }
    /// Bold words in an answer.
    pub fn vivid_strong(&self) -> Style {
        self.vivid(self.spectrum.bold, Style::default())
            .add_modifier(Modifier::BOLD)
    }
    /// A chip of inline code: its own colour on a faint shade.
    pub fn inline_code(&self) -> Style {
        if self.is_mono() {
            return self.code();
        }
        self.vivid(self.spectrum.code, Style::default())
            .bg(self.c(self.spectrum.code_bg, Color::Reset))
    }
    /// A file or folder name.
    pub fn path(&self) -> Style {
        self.vivid(self.spectrum.path, Style::default())
    }
    /// A file or folder name written as code.
    pub fn path_chip(&self) -> Style {
        if self.is_mono() {
            return self.code();
        }
        self.path().bg(self.c(self.spectrum.code_bg, Color::Reset))
    }
    pub fn number(&self) -> Style {
        self.vivid(self.spectrum.num, Style::default())
            .add_modifier(Modifier::BOLD)
    }
    pub fn bullet(&self) -> Style {
        self.vivid(self.spectrum.bullet, self.dim())
    }
    pub fn link(&self) -> Style {
        self.vivid(self.spectrum.link, Style::default())
            .add_modifier(Modifier::UNDERLINED)
    }
    /// The proven mark.
    pub fn proof(&self) -> Style {
        self.vivid(self.spectrum.proof, self.gold())
            .add_modifier(Modifier::BOLD)
    }
    /// Words inside a code block, by what they are.
    pub fn code_word(&self, kind: CodeWord) -> Style {
        let base = self.code_block();
        if self.is_mono() {
            return base;
        }
        let rgb = match kind {
            CodeWord::Plain => return base,
            CodeWord::Keyword => self.spectrum.kw,
            CodeWord::Str => self.spectrum.string,
            CodeWord::Func => self.spectrum.func,
            CodeWord::Number => self.spectrum.num,
            CodeWord::Comment => self.spectrum.comment,
        };
        base.fg(self.c(rgb, Color::Reset))
    }

    /// One frame of the working spinner.
    pub fn spinner(&self, frame: usize) -> &'static str {
        const FINE: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
        const PLAIN: [&str; 4] = ["|", "/", "-", "\\"];
        if self.plain_glyphs {
            PLAIN[frame % PLAIN.len()]
        } else {
            FINE[frame % FINE.len()]
        }
    }
    /// The mark of a step done.
    pub fn tick(&self) -> &'static str {
        if self.plain_glyphs {
            "+"
        } else {
            "✓"
        }
    }

    /// A rule of `n` cells.
    pub fn rule(&self, n: usize) -> String {
        std::iter::repeat_n(self.marks.rule, n).collect()
    }
}

/// The old Windows console, whose font has no braille or check marks:
/// Windows without Windows Terminal or an editor's terminal around it.
pub fn legacy_console() -> bool {
    cfg!(windows) && std::env::var_os("WT_SESSION").is_none() && std::env::var_os("TERM_PROGRAM").is_none()
}

/// What a piece of a code block is, for its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeWord {
    Plain,
    Keyword,
    Str,
    Func,
    Number,
    Comment,
}

/// The nearest colour in the standard 256-colour set (the 6x6x6 cube or the grey ramp).
pub fn nearest_256(rgb: Rgb) -> u8 {
    const STEPS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let level = |v: u8| -> usize {
        (0..6)
            .min_by_key(|&i| (i32::from(STEPS[i]) - i32::from(v)).abs())
            .unwrap_or(0)
    };
    let dist = |a: Rgb, b: Rgb| {
        let d = |x: u8, y: u8| (i32::from(x) - i32::from(y)).pow(2);
        d(a.0, b.0) + d(a.1, b.1) + d(a.2, b.2)
    };
    let (r, g, b) = (level(rgb.0), level(rgb.1), level(rgb.2));
    let cube = (STEPS[r], STEPS[g], STEPS[b]);
    let avg = (u16::from(rgb.0) + u16::from(rgb.1) + u16::from(rgb.2)) / 3;
    let gi = (avg.saturating_sub(3) / 10).min(23) as u8;
    let grey = 8 + 10 * gi;
    if dist(rgb, (grey, grey, grey)) < dist(rgb, cube) {
        232 + gi
    } else {
        (16 + 36 * r + 6 * g + b) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_marks_draw_only_characters_every_console_has() {
        let t = Theme::new("gold", "plain ascii");
        assert!(t.plain_glyphs);
        assert!((0..8).all(|i| t.spinner(i).is_ascii()));
        assert_eq!(t.tick(), "+");
        assert_eq!(Theme::new("gold", "thin lines").plain_glyphs, legacy_console());
    }

    #[test]
    fn maps_to_the_nearest_of_256() {
        assert_eq!(nearest_256((255, 0, 0)), 196);
        assert_eq!(nearest_256((128, 128, 128)), 244);
    }

    #[test]
    fn every_theme_and_mark_style_has_a_name_it_answers_to() {
        for t in THEMES {
            for m in MARKS {
                let th = Theme::new(t, m);
                assert_eq!(th.rule(3).chars().count(), 3);
            }
        }
        assert_eq!(Theme::new("gold", "plain ascii").marks.prompt, '>');
    }
}
