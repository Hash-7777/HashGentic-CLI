//! Colours. One accent (gold) and greys; green and red only for added and
//! removed lines and for passed and failed checks.

use ratatui::style::{Color, Modifier, Style};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Palette {
    /// 24-bit colour, the designed look.
    Gold,
    /// 256-colour terminals: the nearest indexed colours.
    Gold256,
    /// The terminal's own colours only.
    Mono,
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub palette: Palette,
}

impl Theme {
    /// The palette this terminal can show, unless the person chose plain colours.
    pub fn detect(mono: bool) -> Self {
        if mono || std::env::var_os("NO_COLOR").is_some() {
            return Theme { palette: Palette::Mono };
        }
        let truecolor = std::env::var("COLORTERM")
            .map(|v| v.contains("truecolor") || v.contains("24bit"))
            .unwrap_or(false);
        Theme {
            palette: if truecolor { Palette::Gold } else { Palette::Gold256 },
        }
    }

    fn pick(&self, rgb: (u8, u8, u8), indexed: u8, mono: Color) -> Color {
        match self.palette {
            Palette::Gold => Color::Rgb(rgb.0, rgb.1, rgb.2),
            Palette::Gold256 => Color::Indexed(indexed),
            Palette::Mono => mono,
        }
    }

    pub fn text(&self) -> Style {
        Style::default().fg(self.pick((233, 230, 223), 254, Color::Reset))
    }
    pub fn strong(&self) -> Style {
        self.text().add_modifier(Modifier::BOLD)
    }
    pub fn dim(&self) -> Style {
        Style::default().fg(self.pick((139, 135, 126), 245, Color::Reset))
    }
    pub fn faint(&self) -> Style {
        match self.palette {
            Palette::Mono => Style::default().add_modifier(Modifier::DIM),
            _ => Style::default().fg(self.pick((85, 82, 76), 240, Color::Reset)),
        }
    }
    pub fn gold(&self) -> Style {
        match self.palette {
            Palette::Mono => Style::default().add_modifier(Modifier::BOLD),
            _ => Style::default().fg(self.pick((201, 169, 110), 179, Color::Reset)),
        }
    }
    pub fn gold_bright(&self) -> Style {
        match self.palette {
            Palette::Mono => Style::default().add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            _ => Style::default()
                .fg(self.pick((240, 207, 142), 222, Color::Reset))
                .add_modifier(Modifier::BOLD),
        }
    }
    pub fn thinking(&self) -> Style {
        Style::default()
            .fg(self.pick((169, 164, 152), 248, Color::Reset))
            .add_modifier(Modifier::ITALIC)
    }
    pub fn ok(&self) -> Style {
        Style::default().fg(self.pick((140, 194, 154), 114, Color::Green))
    }
    pub fn bad(&self) -> Style {
        Style::default().fg(self.pick((224, 138, 126), 174, Color::Red))
    }
    pub fn added(&self) -> Style {
        match self.palette {
            Palette::Gold => Style::default()
                .fg(Color::Rgb(185, 226, 195))
                .bg(Color::Rgb(22, 39, 28)),
            Palette::Gold256 => Style::default().fg(Color::Indexed(151)).bg(Color::Indexed(22)),
            Palette::Mono => Style::default().fg(Color::Green),
        }
    }
    pub fn removed(&self) -> Style {
        match self.palette {
            Palette::Gold => Style::default()
                .fg(Color::Rgb(240, 178, 169))
                .bg(Color::Rgb(44, 24, 23)),
            Palette::Gold256 => Style::default().fg(Color::Indexed(217)).bg(Color::Indexed(52)),
            Palette::Mono => Style::default().fg(Color::Red),
        }
    }
    pub fn selected_row(&self) -> Style {
        match self.palette {
            Palette::Gold => Style::default().bg(Color::Rgb(29, 27, 23)),
            Palette::Gold256 => Style::default().bg(Color::Indexed(235)),
            Palette::Mono => Style::default().add_modifier(Modifier::REVERSED),
        }
    }
    pub fn code(&self) -> Style {
        Style::default().fg(self.pick((214, 196, 160), 187, Color::Reset))
    }
}
