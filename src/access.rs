//! Consent comes from the person's current message, never model output, a tracker
//! or a file. Match whole targets without looking up possible names on disk.
use crate::tools::Workspace;
use std::path::{Component, Path, PathBuf};

pub fn local_request(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("~/")
        || lower.contains(r"~\")
        || lower.contains("./")
        || lower.contains(r".\")
        || lower.split_whitespace().any(|word| {
            let word = word.trim_start_matches(['"', '\'', '`']);
            word.starts_with(['@', '/'])
                || matches!(word.as_bytes(), [drive, b':', b'\\' | b'/', ..] if drive.is_ascii_alphabetic())
                || word
                    .trim_end_matches(['.', ',', '?'])
                    .rsplit_once('.')
                    .is_some_and(|(name, ext)| {
                        !name.is_empty()
                            && matches!(
                                ext,
                                "txt"
                                    | "md"
                                    | "csv"
                                    | "rs"
                                    | "pdf"
                                    | "py"
                                    | "docx"
                                    | "xlsx"
                                    | "pptx"
                                    | "js"
                                    | "ts"
                                    | "json"
                                    | "toml"
                                    | "png"
                                    | "jpg"
                                    | "wav"
                                    | "mp4"
                            )
                    })
                || matches!(
                    word.trim_matches(|c: char| !c.is_alphabetic()),
                    "file"
                        | "files"
                        | "folder"
                        | "directory"
                        | "desktop"
                        | "downloads"
                        | "project"
                        | "repository"
                        | "repo"
                        | "local"
                        | "device"
                        | "computer"
                        | "locally"
                        | "mac"
                        | "laptop"
                        | "tracker"
                        | "edit"
                        | "build"
                        | "tests"
                )
        })
}

fn target(ws: &Workspace, raw: &str) -> Option<PathBuf> {
    let raw = raw.trim_start_matches('@');
    if raw.is_empty() || raw.contains(['*', '?']) || Path::new(raw).components().any(|c| c == Component::ParentDir) {
        return None;
    }
    ws.candidate(raw)
        .ok()
        .filter(|path| crate::harness::project_allowed(path))
}

/// Some local models drop the home marker or spell it as a placeholder.
/// Correct only unambiguous references to the user's own named locations.
pub fn candidate(ws: &Workspace, raw: &str, named: &[PathBuf]) -> Result<PathBuf, String> {
    let path = ws.candidate(raw)?;
    if ws.includes(&path) || named.iter().any(|n| path.starts_with(n)) {
        return Ok(path);
    }
    // A model may shorten an explicit path to its basename on a tool call.
    // Never guess between two names or probe the filesystem to pick one.
    let short = Path::new(raw.trim());
    if short.parent() == Some(Path::new("")) && short.extension().is_some() {
        let mut matches = named.iter().filter(|n| n.file_name() == short.file_name());
        if let (Some(target), None) = (matches.next(), matches.next()) {
            return Ok(target.clone());
        }
    }
    let text = raw.trim().replace('\\', "/");
    let tail = [
        "/Users/your_username/",
        "/Users/yourusername/",
        "/Users/username/",
        "/home/username/",
        "/home/user/",
        "/Users/<username>/",
        "/",
    ]
    .iter()
    .find_map(|prefix| text.strip_prefix(prefix))
    .unwrap_or(&text);
    if ["Desktop/", "Documents/", "Downloads/"]
        .iter()
        .any(|p| tail.starts_with(p))
        && !tail.split('/').any(|x| x == "..")
    {
        let home_path = ws.candidate(&format!("~/{tail}"))?;
        if named.iter().any(|n| home_path.starts_with(n)) {
            return Ok(home_path);
        }
    }
    Ok(path)
}

/// Only an explicit path, file name, or folder reference is a grant. In
/// particular "read ~/Work/notes.txt" never names ~/Work as a search root.
pub fn named(ws: &Workspace, text: &str) -> Vec<PathBuf> {
    let lower = text.to_ascii_lowercase();
    if [
        "don't", "don’t", "do not", "never ", "avoid ", "except ", "without ", "ignore ", "not open", "not read",
    ]
    .iter()
    .any(|x| lower.contains(x))
    {
        return Vec::new();
    }
    let mut targets = Vec::new();
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quote = None;
    for c in text.chars().chain([' ']) {
        if let Some(q) = quote {
            if q == c {
                quote = None;
            } else {
                word.push(c);
            }
        } else if matches!(c, '"' | '\'' | '`') && (word.is_empty() || word == "@") {
            quote = Some(c);
        } else if c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')') {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
        } else {
            word.push(c);
        }
    }
    let mut current = false;
    for (i, token) in words.iter().enumerate() {
        let word = token.trim_end_matches(['.', '!', '?', ':']);
        let prev = i.checked_sub(1).map_or("", |j| words[j].as_str()).to_ascii_lowercase();
        let next = words.get(i + 1).map_or("", |w| w.as_str()).to_ascii_lowercase();
        let normalized = word.to_ascii_lowercase();
        if matches!(prev.as_str(), "this" | "current")
            && matches!(
                normalized.as_str(),
                "folder" | "directory" | "project" | "repo" | "repository"
            )
        {
            current = true;
            continue;
        }
        let kind = |s: &str| matches!(s, "folder" | "directory" | "file" | "project" | "repo");
        let named = kind(next.trim_end_matches(['.', ':']))
            || kind(&prev)
            || matches!(prev.as_str(), "named" | "called" | "open" | "read" | "edit");
        let explicit = word.starts_with('@') || word.contains(['/', '\\']) || word.contains('.');
        if !explicit && !named {
            continue;
        }
        if matches!(
            normalized.as_str(),
            "" | "a"
                | "my"
                | "the"
                | "this"
                | "that"
                | "your"
                | "in"
                | "on"
                | "named"
                | "called"
                | "folder"
                | "file"
                | "project"
                | "current"
                | "from"
                | "of"
                | "and"
                | "or"
                | "is"
                | "to"
                | "for"
                | "files"
                | "directory"
                | "repo"
                | "repository"
        ) {
            continue;
        }
        let tail = words[i + 1..]
            .iter()
            .take(5)
            .map(|s| s.trim_end_matches(['.', '!', '?']).to_ascii_lowercase())
            .collect::<Vec<_>>();
        let tail = if tail.first().is_some_and(|s| kind(s)) {
            &tail[1..]
        } else {
            &tail[..]
        };
        let location = if tail.first().is_some_and(|s| matches!(s.as_str(), "on" | "in" | "from")) {
            let j = if tail.get(1).is_some_and(|s| matches!(s.as_str(), "my" | "the")) {
                2
            } else {
                1
            };
            match tail.get(j).map(String::as_str) {
                Some("desktop") => Some("Desktop"),
                Some("downloads") => Some("Downloads"),
                Some("documents") => Some("Documents"),
                _ => None,
            }
        } else {
            None
        };
        // A filename qualified by a named folder belongs there, never in the launch directory.
        if word.contains('.')
            && !word.contains(['/', '\\'])
            && matches!(tail.first().map(String::as_str), Some("in" | "from"))
        {
            let mut j = i + 1;
            if words.get(j).is_some_and(|s| s.eq_ignore_ascii_case("file")) {
                j += 1;
            }
            j += 1;
            if words.get(j).is_some_and(|s| s.eq_ignore_ascii_case("the")) {
                j += 1;
            }
            if words
                .get(j + 1)
                .is_some_and(|s| s.eq_ignore_ascii_case("folder") || s.eq_ignore_ascii_case("directory"))
            {
                continue;
            }
        }
        if let Some(dir) = location.filter(|_| !word.contains(['/', '\\'])) {
            targets.extend(target(ws, &format!("~/{dir}/{word}")));
        } else {
            targets.extend(target(ws, word));
        }
    }
    if current && targets.is_empty() {
        targets.extend(target(ws, "."));
    }
    targets
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_paths_return_to_local_tools_after_web_search() {
        for text in [
            r"Check ~\Videos\scene",
            r"Check .\notes",
            r#"Check "C:\Film Files\stills""#,
            r#"Check "D:/Film Files/scene""#,
            "Play the intro.wav",
        ] {
            assert!(local_request(text), "{text}");
        }
        assert!(!local_request("look up https://example.org"));
    }

    #[test]
    fn correct_home_shorthand_only_for_explicit_targets() {
        if crate::ui::home_dir().is_none() {
            return;
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).canonicalize().unwrap();
        let ws = Workspace::closed(root, Default::default());
        let folder = ws.candidate("~/Desktop/Spark").unwrap();
        assert_eq!(
            named(&ws, "check the notes.txt file in the Spark folder on my desktop"),
            std::slice::from_ref(&folder)
        );
        let targets = [folder.join("intro.wav")];
        assert_eq!(candidate(&ws, "intro.wav", &targets).unwrap(), targets[0]);
        let ambiguous = [folder.join("intro.wav"), folder.join("alternate/intro.wav")];
        assert_eq!(
            candidate(&ws, "intro.wav", &ambiguous).unwrap(),
            ws.candidate("intro.wav").unwrap()
        );
        for prefix in ["/Desktop", "/Users/your_username/Desktop"] {
            let raw = format!("{prefix}/Spark/intro.wav");
            assert_eq!(candidate(&ws, &raw, &targets).unwrap(), targets[0]);
            let other = format!("{prefix}/Spark/other.wav");
            assert_eq!(candidate(&ws, &other, &targets).unwrap(), ws.candidate(&other).unwrap());
        }
    }

    #[test]
    fn matches_only_complete_current_targets() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).canonicalize().unwrap();
        let ws = Workspace::closed(root.clone(), Default::default());
        assert_eq!(named(&ws, "open @src/app.rs"), [root.join("src/app.rs")]);
        assert_eq!(named(&ws, "read \"my notes.txt\"."), [root.join("my notes.txt")]);
        assert!(named(&ws, "do not read memo.txt").is_empty());
        assert!(named(&ws, "open ../private.txt").is_empty());
        assert!(named(&ws, "read .env").is_empty());
        assert!(named(&ws, "hello").is_empty());
        assert!(named(&ws, "read this report").is_empty());
        assert_eq!(named(&ws, "test this project"), std::slice::from_ref(&root));
        assert_eq!(named(&ws, "use this folder: ./work"), [root.join("work")]);
        if crate::ui::home_dir().is_some() {
            let path = ws.candidate("~/Desktop/Film Kit").unwrap();
            assert_eq!(
                named(
                    &ws,
                    "work directly on my device in the \"Film Kit\" folder on my desktop"
                ),
                [path]
            );
        }
    }
}
