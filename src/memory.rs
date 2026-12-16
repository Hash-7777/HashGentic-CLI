//! What the agent keeps between conversations, on this computer only.
//!
//! - **Facts** the person wants remembered everywhere (`~/.hashgentic/memory.json`).
//! - **Lessons** about one project: how it is built and tested, its
//!   conventions, traps found (`~/.hashgentic/lessons/<project>.md`). They are
//!   given to the model when a conversation in that project starts.
//!
//! Nothing shaped like a key is ever kept.

use crate::settings::home;
use std::collections::BTreeMap;
use std::path::Path;

const MOST_FACTS: usize = 300;
const MOST_LESSONS_CHARS: usize = 8000;

fn facts_path() -> std::path::PathBuf {
    home().join("memory.json")
}

pub fn facts() -> BTreeMap<String, String> {
    std::fs::read_to_string(facts_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn remember(key: &str, value: &str) -> Result<(), String> {
    if crate::secrets::looks_like_key(value) || crate::secrets::looks_like_key(key) {
        return Err("that looks like a key or token, which is never kept".into());
    }
    let mut f = facts();
    f.insert(key.trim().to_string(), value.trim().chars().take(500).collect());
    while f.len() > MOST_FACTS {
        let first = f.keys().next().cloned().expect("not empty");
        f.remove(&first);
    }
    std::fs::create_dir_all(home()).map_err(|e| e.to_string())?;
    std::fs::write(facts_path(), serde_json::to_string_pretty(&f).unwrap_or_default()).map_err(|e| e.to_string())
}

/// Forgets kept facts: `all`, a number from the `/memory` list, or a fact's
/// name. Returns the names forgotten.
pub fn forget(which: &str) -> Result<Vec<String>, String> {
    forget_in(&facts_path(), which)
}

fn forget_in(path: &Path, which: &str) -> Result<Vec<String>, String> {
    let mut f: BTreeMap<String, String> = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let which = which.trim();
    let gone: Vec<String> = if which.eq_ignore_ascii_case("all") {
        f.keys().cloned().collect()
    } else if let Ok(n) = which.parse::<usize>() {
        f.keys().nth(n.wrapping_sub(1)).cloned().into_iter().collect()
    } else {
        f.keys().filter(|k| k.eq_ignore_ascii_case(which)).cloned().collect()
    };
    if gone.is_empty() {
        return Err(format!("nothing kept is called {which}: /memory lists what is kept"));
    }
    for k in &gone {
        f.remove(k);
    }
    if f.is_empty() {
        let _ = std::fs::remove_file(path);
    } else {
        std::fs::write(path, serde_json::to_string_pretty(&f).unwrap_or_default()).map_err(|e| e.to_string())?;
    }
    Ok(gone)
}

/// Facts whose key or value shares a word with `query` (all of them for an empty query).
pub fn recall(query: &str) -> Vec<(String, String)> {
    let words: Vec<String> = query
        .to_lowercase()
        .split_whitespace()
        .filter(|w| w.len() > 2)
        .map(String::from)
        .collect();
    facts()
        .into_iter()
        .filter(|(k, v)| {
            words.is_empty() || {
                let hay = format!("{k} {v}").to_lowercase();
                words.iter().any(|w| hay.contains(w))
            }
        })
        .take(40)
        .collect()
}

/// A file name for a project's lessons, from its folder path.
fn lessons_file(root: &Path) -> std::path::PathBuf {
    let name: String = root
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let name = name.trim_matches('-');
    let short: String = name
        .chars()
        .rev()
        .take(80)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    home().join("lessons").join(format!("{short}.md"))
}

pub fn lessons(root: &Path) -> String {
    std::fs::read_to_string(lessons_file(root)).unwrap_or_default()
}

pub fn save_lesson(root: &Path, lesson: &str) -> Result<(), String> {
    if crate::secrets::looks_like_key(lesson) {
        return Err("that looks like it holds a key, which is never kept".into());
    }
    let path = lessons_file(root);
    std::fs::create_dir_all(path.parent().expect("has a folder")).map_err(|e| e.to_string())?;
    let mut text = lessons(root);
    let line = format!("- {}\n", lesson.trim().replace('\n', " "));
    if text.contains(line.trim()) {
        return Ok(());
    }
    text.push_str(&line);
    // Oldest lessons go first when the file grows too long.
    while text.len() > MOST_LESSONS_CHARS {
        match text.find('\n') {
            Some(i) => {
                text.drain(..=i);
            }
            None => break,
        }
    }
    std::fs::write(path, text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn facts_are_forgotten_by_number_name_or_all() {
        let dir = std::env::temp_dir().join(format!("hg-forget-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("memory.json");
        let write = || std::fs::write(&p, r#"{"alpha": "a", "beta": "b", "gamma": "c"}"#).unwrap();
        write();
        assert_eq!(forget_in(&p, "2").unwrap(), vec!["beta"]);
        assert_eq!(forget_in(&p, "GAMMA").unwrap(), vec!["gamma"]);
        assert!(forget_in(&p, "nothing").is_err());
        assert_eq!(forget_in(&p, "all").unwrap(), vec!["alpha"]);
        assert!(!p.exists(), "an empty memory leaves no file");
        let _ = std::fs::remove_dir_all(&dir);
    }

    use super::*;

    #[test]
    fn lesson_files_are_named_from_the_folder() {
        let f = lessons_file(Path::new("/Users/x/My Projects/shop"));
        assert!(
            f.to_string_lossy().ends_with("Users-x-My-Projects-shop.md"),
            "{}",
            f.display()
        );
    }
}
