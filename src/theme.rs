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

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub depth: Depth,
    pub colours: Colours,
    pub marks: Marks,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            depth: Depth::True,
            colours: GOLD,
            marks: THIN,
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
        } else if std::env::var("COLORTERM").is_ok_and(|v| v.contains("truecolor") || v.contains("24bit")) {
            Depth::True
        } else {
            Depth::Indexed
        };
        Theme { depth, colours, marks }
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

    /// A rule of `n` cells.
    pub fn rule(&self, n: usize) -> String {
        std::iter::repeat_n(self.marks.rule, n).collect()
    }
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
