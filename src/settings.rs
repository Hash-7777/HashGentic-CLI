//! Every setting a person can tune, the screen that tunes them, and the file
//! that keeps them: `~/.hashgentic/settings.toml` (or `$HASHGENTIC_HOME`).
//!
//! Each setting is a row with a fixed list of choices. The file stores the
//! chosen word, so it stays readable and editable by hand; a word the app does
//! not know falls back to the default and is named in a notice.

use std::collections::BTreeMap;
use std::path::PathBuf;

pub struct Row {
    pub section: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub choices: &'static [&'static str],
    pub default: usize,
    pub help: &'static str,
}

pub const SECTIONS: &[&str] = &["Model", "Thinking", "How it works", "Permissions", "Context", "Look"];

/// The rows, in the order they are shown.
pub const ROWS: &[Row] = &[
    Row { section: "Model", key: "model.name", label: "Model", choices: &["none"], default: 0,
          help: "enter opens the list: models on this computer (Ollama, LM Studio) and cloud models you have a key for (/key)." },
    Row { section: "Model", key: "model.backup", label: "Backup model", choices: &["none"], default: 0,
          help: "enter picks a second model, used when the main one cannot be reached or is overloaded." },
    Row { section: "Model", key: "model.window", label: "Context size", choices: &["32k", "64k", "128k", "256k"], default: 2,
          help: "The most a local model is given to read (more takes more memory). A model that does not say its own size is treated as this size." },
    Row { section: "Model", key: "model.free", label: "Free local model on quit", choices: &["on", "off"], default: 0,
          help: "Asks Ollama to free the selected model on quit, including when its terminal closes. /drop does it any time." },
    Row { section: "Model", key: "model.care", label: "Speed or care", choices: &["fast", "balanced", "careful"], default: 1,
          help: "Careful reads more before it changes anything." },

    Row { section: "Thinking", key: "thinking.effort", label: "Thinking effort", choices: &["off", "low", "medium", "high", "max"], default: 3,
          help: "Higher thinks longer before it acts: slower, more careful." },
    Row { section: "Thinking", key: "thinking.show", label: "Show thinking", choices: &["hidden", "short", "live", "full"], default: 2,
          help: "How much of the thinking you see while it works. ctrl+o always opens all of it." },
    Row { section: "Thinking", key: "thinking.fold", label: "Fold when done", choices: &["on", "off"], default: 0,
          help: "Folds finished thinking to one line, so the conversation stays short." },
    Row { section: "Thinking", key: "thinking.plan", label: "Plan first", choices: &["never", "big asks", "always"], default: 1,
          help: "Writes a plan before a request with several parts." },
    Row { section: "Thinking", key: "thinking.questions", label: "Ask me questions", choices: &["rarely", "when unsure", "often"], default: 1,
          help: "Asks with ready answers when a choice is yours to make." },

    Row { section: "How it works", key: "harness.fit", label: "Fit to the model", choices: &["auto", "light", "focused", "full"], default: 0,
          help: "Auto: light below 4B, focused from 4B to below 15B, full from 15B." },
    Row { section: "How it works", key: "harness.prove", label: "Prove with tests", choices: &["on", "off"], default: 0,
          help: "Checks project changes that affect tests or runs the tests you request." },
    Row { section: "How it works", key: "harness.review", label: "Second look", choices: &["off", "big changes", "always"], default: 1,
          help: "Prompt a final review of tracked edits before finishing." },
    Row { section: "How it works", key: "harness.helpers", label: "Helpers", choices: &["off", "on"], default: 0,
          help: "Lets the model start up to 4 read-only helpers that research parts of a big task at the same time." },
    Row { section: "How it works", key: "harness.notes", label: "Project notes", choices: &["read AGENTS.md", "ignore"], default: 0,
          help: "Reads the project's notes for agents when a conversation starts." },

    Row { section: "Permissions", key: "permissions.level", label: "Permission level", choices: &["manual", "auto", "god mode", "plan only"], default: 0,
          help: "Manual asks before every change and command. Auto works on its own inside your folders and asks for anything new. God mode still asks for helper installs. shift+tab cycles." },
    Row { section: "Permissions", key: "permissions.sandbox", label: "Sandbox", choices: &["on", "off"], default: 0,
          help: "Fences the agent's commands: writes only in the project, private places closed, internet as set below. macOS sandbox, or bubblewrap on Linux; elsewhere each command is asked first." },
    Row { section: "Permissions", key: "permissions.network", label: "Network for commands", choices: &["off", "ask", "on"], default: 0,
          help: "Off closes it for agent commands. Ask asks when a command installs or fetches. On leaves it open." },
    Row { section: "Permissions", key: "permissions.audit", label: "Audit log", choices: &["on", "off"], default: 0,
          help: "Writes every decision to ~/.hashgentic/audit.log on this computer." },

    Row { section: "Context", key: "context.tidy", label: "Tidy up at", choices: &["60%", "70%", "80%", "90%"], default: 2,
          help: "When the context is this full, older output gives way, then older turns become a record of what they left standing." },
    Row { section: "Context", key: "context.keep", label: "Keep after tidy", choices: &["plan and files", "recent steps"], default: 0,
          help: "Plan and files keeps the newest request word for word and a record of the rest; recent steps keeps the newest three requests." },
    Row { section: "Context", key: "context.bar", label: "Context bar", choices: &["on", "off"], default: 0,
          help: "Shows how full the context is in the top line." },

    Row { section: "Look", key: "look.screen", label: "Screen", choices: &["full screen", "terminal scroll"], default: 0,
          help: "Full screen scrolls inside the app. Terminal scroll leaves the conversation in your terminal's history. Takes effect on the next start." },
    Row { section: "Look", key: "look.motion", label: "Motion", choices: &["on", "off"], default: 0,
          help: "The gentle beat on what is working, and the live caret. Off keeps everything still." },
    Row {
        section: "Look",
        key: "look.theme",
        label: "Theme",
        choices: crate::theme::THEMES,
        default: 0,
        help: "Gold, Ivory for light terminals, Slate, Forest, or Plain in your terminal's own colours.",
    },
    Row {
        section: "Look",
        key: "look.marks",
        label: "Lines and marks",
        choices: crate::theme::MARKS,
        default: 0,
        help: "How rules, bars and the prompt are drawn. The font itself is set in your terminal.",
    },
    Row {
        section: "Look",
        key: "look.notch",
        label: "Notch alerts",
        choices: &["on", "off"],
        default: 0,
        help: "On a Mac with a notch alert app: a short alert when a run finishes or needs you. Never what you wrote.",
    },
    Row { section: "Look", key: "look.predict", label: "Text prediction", choices: &["on", "off"], default: 0,
          help: "Finishes what you type from your own past messages. tab or right arrow takes it." },
    Row { section: "Look", key: "look.learn", label: "Learn from my messages", choices: &["on", "off"], default: 0,
          help: "Keeps your past messages on this computer for prediction and history. Never a message that holds a key." },
    Row { section: "Look", key: "look.graphs", label: "Model graphs", choices: &["on", "off"], default: 0,
          help: "While a model on this computer works, its processor and memory use in the top line." },
    Row { section: "Look", key: "look.hints", label: "Key hints", choices: &["on", "off"], default: 0,
          help: "The line of keys under the message box." },
    Row { section: "Look", key: "look.mouse", label: "Mouse wheel", choices: &["on", "off"], default: 0,
          help: "Scrolls with the wheel. Off leaves the mouse to your terminal for selecting text." },
    Row { section: "Look", key: "look.scroll", label: "Scroll speed", choices: &["gentle", "normal", "fast"], default: 0,
          help: "How far one turn of the wheel moves: one, two or three lines. The view glides there." },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThinkingShow {
    Hidden,
    Short,
    Live,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    /// Asks before every change and every command that does more than read.
    Manual,
    /// Works on its own inside the workspace; asks for new folders, unknown
    /// web addresses and changes outside.
    Auto,
    /// Never asks. The blocklist still holds.
    God,
    /// Reads and plans; changes nothing.
    PlanOnly,
}

impl Permission {
    pub fn label(&self) -> &'static str {
        match self {
            Permission::Manual => "manual",
            Permission::Auto => "auto",
            Permission::God => "god mode",
            Permission::PlanOnly => "plan only",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Settings {
    /// Chosen index per row key.
    values: BTreeMap<&'static str, usize>,
    /// Words in the file that are not a known choice, kept to report once.
    pub unknown: Vec<String>,
    /// The model, as `provider/model`, or empty when none is picked yet.
    pub model: String,
    /// The backup model, or empty for none.
    pub backup: String,
}

pub fn home() -> PathBuf {
    if let Some(h) = std::env::var_os("HASHGENTIC_HOME") {
        return PathBuf::from(h);
    }
    let base = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(".hashgentic")
}

pub fn file() -> PathBuf {
    home().join("settings.toml")
}

/// The settings file as it is shown: the same on every system and machine.
pub fn file_shown() -> String {
    if std::env::var_os("HASHGENTIC_HOME").is_some() {
        "$HASHGENTIC_HOME/settings.toml".to_string()
    } else {
        "~/.hashgentic/settings.toml".to_string()
    }
}

impl Settings {
    pub fn row(key: &str) -> &'static Row {
        ROWS.iter().find(|r| r.key == key).expect("known setting")
    }

    pub fn index(&self, key: &str) -> usize {
        let r = Self::row(key);
        self.values.get(r.key).copied().unwrap_or(r.default)
    }

    pub fn word(&self, key: &str) -> &'static str {
        let r = Self::row(key);
        r.choices[self.index(key).min(r.choices.len() - 1)]
    }

    pub fn set_index(&mut self, key: &str, i: usize) {
        let r = Self::row(key);
        self.values.insert(r.key, i.min(r.choices.len() - 1));
    }

    /// Moves a setting one choice left or right, stopping at the ends.
    pub fn step(&mut self, key: &str, dir: i32) {
        let r = Self::row(key);
        let i = self.index(key) as i32 + dir;
        self.set_index(key, i.clamp(0, r.choices.len() as i32 - 1) as usize);
    }

    pub fn on(&self, key: &str) -> bool {
        self.word(key) == "on"
    }

    pub fn thinking_show(&self) -> ThinkingShow {
        match self.word("thinking.show") {
            "hidden" => ThinkingShow::Hidden,
            "short" => ThinkingShow::Short,
            "full" => ThinkingShow::Full,
            _ => ThinkingShow::Live,
        }
    }

    pub fn permission(&self) -> Permission {
        match self.index("permissions.level") {
            1 => Permission::Auto,
            2 => Permission::God,
            3 => Permission::PlanOnly,
            _ => Permission::Manual,
        }
    }

    pub fn set_permission(&mut self, p: Permission) {
        let i = match p {
            Permission::Manual => 0,
            Permission::Auto => 1,
            Permission::God => 2,
            Permission::PlanOnly => 3,
        };
        self.set_index("permissions.level", i);
    }

    pub fn full_screen(&self) -> bool {
        self.index("look.screen") == 0
    }

    pub fn window(&self) -> u64 {
        match self.word("model.window") {
            "32k" => 32_000,
            "64k" => 64_000,
            "256k" => 256_000,
            _ => 128_000,
        }
    }

    /// Reads settings from TOML text. Unknown words fall back to the default.
    pub fn from_toml(text: &str) -> Settings {
        let mut s = Settings::default();
        let Ok(table) = text.parse::<toml::Table>() else {
            s.unknown
                .push("the settings file could not be read, so defaults are used".into());
            return s;
        };
        if let Some(m) = table.get("model").and_then(|t| t.get("name")).and_then(|v| v.as_str()) {
            // The pretend model of earlier versions is gone: no model is picked then.
            if m != "pretend model" && m != "none" {
                s.model = m.to_string();
            }
        }
        if let Some(b) = table
            .get("model")
            .and_then(|t| t.get("backup"))
            .and_then(|v| v.as_str())
        {
            if b != "none" {
                s.backup = b.to_string();
            }
        }
        for r in ROWS {
            if r.key == "model.name" || r.key == "model.backup" {
                continue;
            }
            let (sec, name) = r.key.split_once('.').expect("key has a section");
            let Some(v) = table.get(sec).and_then(|t| t.get(name)).and_then(|v| v.as_str()) else {
                continue;
            };
            // Words earlier versions wrote for the permission level.
            let v = match (r.key, v) {
                ("permissions.level", "ask before changes") => "manual",
                ("permissions.level", "accept edits") => "auto",
                _ => v,
            };
            match r.choices.iter().position(|c| *c == v) {
                Some(i) => {
                    s.values.insert(r.key, i);
                }
                None => s.unknown.push(format!(
                    "{} = \"{v}\" is not a choice, so \"{}\" is used",
                    r.key, r.choices[r.default]
                )),
            }
        }
        s
    }

    pub fn to_toml(&self) -> String {
        let mut out = String::from("# HashGentic settings. Change them here or with /settings.\n");
        let mut last = "";
        for r in ROWS {
            let (sec, name) = r.key.split_once('.').expect("key has a section");
            if sec != last {
                out.push_str(&format!("\n[{sec}]\n"));
                last = sec;
            }
            let value = match r.key {
                "model.name" => self.model_name(),
                "model.backup" if !self.backup.is_empty() => self.backup.clone(),
                _ => self.word(r.key).to_string(),
            };
            out.push_str(&format!("{name} = \"{}\"\n", value.replace('"', "")));
        }
        out
    }

    /// The model chosen, or "none".
    pub fn model_name(&self) -> String {
        if self.model.is_empty() {
            "none".to_string()
        } else {
            self.model.clone()
        }
    }

    pub fn load() -> Settings {
        match std::fs::read_to_string(file()) {
            Ok(t) => Settings::from_toml(&t),
            Err(_) => Settings::default(),
        }
    }

    /// Writes the file whole, through a temporary file, readable by its owner only.
    pub fn save(&self) -> std::io::Result<()> {
        let dir = home();
        std::fs::create_dir_all(&dir)?;
        let tmp = dir.join("settings.toml.tmp");
        std::fs::write(&tmp, self.to_toml())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
        }
        std::fs::rename(tmp, file())
    }
}

/// Where the settings screen is: which section, which row, and whether the
/// cursor is in the section list or the rows.
#[derive(Clone, Debug, Default)]
pub struct Screen {
    pub section: usize,
    pub row: usize,
    pub in_rows: bool,
}

impl Screen {
    pub fn open_at(section: &str) -> Screen {
        Screen {
            section: SECTIONS.iter().position(|s| *s == section).unwrap_or(0),
            row: 0,
            in_rows: true,
        }
    }

    pub fn rows(&self) -> Vec<&'static Row> {
        ROWS.iter().filter(|r| r.section == SECTIONS[self.section]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_reads_back_every_setting() {
        let mut s = Settings::default();
        s.set_index("thinking.effort", 4);
        s.set_index("look.screen", 1);
        let back = Settings::from_toml(&s.to_toml());
        assert_eq!(back.word("thinking.effort"), "max");
        assert!(!back.full_screen());
        assert!(back.unknown.is_empty());
    }

    #[test]
    fn the_model_and_its_backup_are_kept() {
        let s = Settings {
            model: "ollama/qwen2.5-coder:7b".into(),
            backup: "openai/some-model".into(),
            ..Default::default()
        };
        let back = Settings::from_toml(&s.to_toml());
        assert_eq!(back.model, "ollama/qwen2.5-coder:7b");
        assert_eq!(back.backup, "openai/some-model");
        assert!(Settings::from_toml("[model]\nbackup = \"none\"\n").backup.is_empty());
    }

    #[test]
    fn older_permission_words_still_read() {
        assert_eq!(
            Settings::from_toml("[permissions]\nlevel = \"ask before changes\"\n").permission(),
            Permission::Manual
        );
        assert_eq!(
            Settings::from_toml("[permissions]\nlevel = \"accept edits\"\n").permission(),
            Permission::Auto
        );
        assert_eq!(
            Settings::from_toml("[permissions]\nlevel = \"god mode\"\n").permission(),
            Permission::God
        );
    }

    #[test]
    fn an_unknown_word_falls_back_and_is_named() {
        let s = Settings::from_toml("[thinking]\neffort = \"extreme\"\n");
        assert_eq!(s.word("thinking.effort"), "high");
        assert_eq!(s.unknown.len(), 1);
    }

    #[test]
    fn stepping_stops_at_the_ends() {
        let mut s = Settings::default();
        s.step("thinking.fold", -1);
        assert_eq!(s.word("thinking.fold"), "on");
        s.step("thinking.fold", 5);
        assert_eq!(s.word("thinking.fold"), "off");
    }

    #[test]
    fn every_section_has_rows_and_every_default_is_a_choice() {
        for sec in SECTIONS {
            assert!(ROWS.iter().any(|r| r.section == *sec), "{sec} has no rows");
        }
        for r in ROWS {
            assert!(r.default < r.choices.len(), "{}", r.key);
        }
    }
}
