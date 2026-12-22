//! The lists that open above the message box: `/` commands and `@` files.

use std::path::Path;

pub struct Command {
    pub name: &'static str,
    pub help: &'static str,
}

pub const COMMANDS: &[Command] = &[
    Command {
        name: "help",
        help: "keys and commands",
    },
    Command {
        name: "settings",
        help: "tune everything",
    },
    Command {
        name: "model",
        help: "pick the model: local or cloud",
    },
    Command {
        name: "backup",
        help: "pick a backup model for when the main one is out of reach",
    },
    Command {
        name: "key",
        help: "add or change a provider key",
    },
    Command {
        name: "endpoint",
        help: "add any OpenAI-style server: /endpoint <name> <url> [key]",
    },
    Command {
        name: "thinking",
        help: "how hard it thinks and how much you see",
    },
    Command {
        name: "permissions",
        help: "how much it asks before it acts",
    },
    Command {
        name: "plan",
        help: "plan only: block agent edits",
    },
    Command {
        name: "web",
        help: "search without project context",
    },
    Command {
        name: "project",
        help: "review project access for this chat",
    },
    Command {
        name: "tracker",
        help: "open or create the local tracker",
    },
    Command {
        name: "resume",
        help: "send the saved project plan to the selected model and continue",
    },
    Command {
        name: "context",
        help: "how full the context is",
    },
    Command {
        name: "compact",
        help: "sum up older turns to make room",
    },
    Command {
        name: "queue",
        help: "list waiting messages by number",
    },
    Command {
        name: "cancel",
        help: "remove the newest queued message, a number or all",
    },
    Command {
        name: "now",
        help: "send the oldest queued message to the running task now (ctrl+s)",
    },
    Command {
        name: "devices",
        help: "TVs and streamers used from here; forget one or all",
    },
    Command {
        name: "memory",
        help: "what is kept about you; forget one fact or all",
    },
    Command {
        name: "drop",
        help: "free the local model from memory (all: every loaded one)",
    },
    Command {
        name: "rewind",
        help: "go back to an earlier message",
    },
    Command {
        name: "undo",
        help: "take back the last change",
    },
    Command {
        name: "copy",
        help: "copy the last answer",
    },
    Command {
        name: "history",
        help: "search your past messages",
    },
    Command {
        name: "clear",
        help: "start a new conversation",
    },
    Command {
        name: "status",
        help: "model, folder, settings file, version",
    },
    Command {
        name: "skills",
        help: "guides the model can load, from this project and ~/.agents/skills",
    },
    Command {
        name: "quit",
        help: "leave HashGentic",
    },
];

/// Commands whose name contains `q`, names starting with it first.
pub fn filter_commands(q: &str) -> Vec<&'static Command> {
    let q = q.to_lowercase();
    let mut starts: Vec<&Command> = COMMANDS.iter().filter(|c| c.name.starts_with(&q)).collect();
    let mut inner: Vec<&Command> = COMMANDS
        .iter()
        .filter(|c| !c.name.starts_with(&q) && c.name.contains(&q))
        .collect();
    starts.append(&mut inner);
    starts
}

/// Folders never listed: version control, build output and dependencies.
const SKIP_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".venv",
    "venv",
    "dist",
    "build",
    "__pycache__",
    ".next",
    ".idea",
    ".vscode",
];
const MOST_FILES: usize = 20_000;

/// The project's files as paths relative to `root`, with `/` between parts
/// on every system. Hidden folders, build output and dependencies are left out.
pub fn list_files(root: &Path) -> Vec<String> {
    list_files_within(root, MOST_FILES, None)
}

/// The same, stopping at `most` files or when `budget` runs out, for places
/// where waiting is not an option (the screen, the start of a run).
pub fn list_files_within(root: &Path, most: usize, budget: Option<std::time::Duration>) -> Vec<String> {
    let started = std::time::Instant::now();
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if budget.is_some_and(|b| started.elapsed() > b) {
            break;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let name = e.file_name().to_string_lossy().to_string();
            // Links are not followed, so a link cannot lead the list outside the project.
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() || crate::denylist::is_path_denied(&e.path().to_string_lossy()) {
                continue;
            }
            if ft.is_dir() {
                if depth < 12 && !SKIP_DIRS.contains(&name.as_str()) && !(name.starts_with('.') && name != ".github") {
                    stack.push((e.path(), depth + 1));
                }
            } else if let Ok(rel) = e.path().strip_prefix(root) {
                let parts: Vec<String> = rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().to_string())
                    .collect();
                out.push(parts.join("/"));
                if out.len() >= most {
                    out.sort();
                    return out;
                }
            }
        }
    }
    out.sort();
    out
}

/// How well `path` matches `q`: its letters in order, closer and in the file
/// name scoring higher. `None` when it does not match.
pub fn score(path: &str, q: &str) -> Option<i64> {
    if q.is_empty() {
        return Some(-(path.len() as i64));
    }
    let p = path.to_lowercase();
    let q = q.to_lowercase();
    let name_at = p.rfind('/').map(|i| i + 1).unwrap_or(0);
    let mut score = 0i64;
    let mut last: Option<usize> = None;
    let mut from = 0;
    for qc in q.chars() {
        let rel = p[from..].find(qc)?;
        let at = from + rel;
        score += 10;
        if let Some(l) = last {
            if at == l + 1 {
                score += 15;
            } else {
                score -= (at - l) as i64;
            }
        }
        if at >= name_at {
            score += 5;
        }
        if at == 0 || matches!(p.as_bytes().get(at.wrapping_sub(1)), Some(b'/' | b'_' | b'-' | b'.')) {
            score += 8;
        }
        last = Some(at);
        from = at + qc.len_utf8();
    }
    if p[name_at..].starts_with(&q) {
        score += 40;
    }
    Some(score - p.len() as i64 / 8)
}

/// The best `limit` files for `q`.
pub fn filter_files(files: &[String], q: &str, limit: usize) -> Vec<String> {
    let mut scored: Vec<(i64, &String)> = files.iter().filter_map(|f| score(f, q).map(|s| (s, f))).collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
    scored.into_iter().take(limit).map(|(_, f)| f.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn environment_files_are_left_out_of_the_file_list() {
        let dir = std::env::temp_dir().join(format!("hg-envlist-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in [".env", ".env.local", ".env.example", "main.rs"] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        let files = list_files(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(files, vec![".env.example", "main.rs"]);
    }

    #[test]
    fn commands_starting_with_the_text_come_first() {
        let names: Vec<&str> = filter_commands("s").iter().map(|c| c.name).collect();
        assert_eq!(&names[..2], &["settings", "status"]);
    }

    #[test]
    fn files_match_in_order_and_prefer_the_name() {
        let files = vec![
            "src/main.rs".to_string(),
            "src/menu.rs".to_string(),
            "docs/maintenance.md".to_string(),
        ];
        assert_eq!(filter_files(&files, "main", 3)[0], "src/main.rs");
        assert!(score("src/main.rs", "xyz").is_none());
    }
}
