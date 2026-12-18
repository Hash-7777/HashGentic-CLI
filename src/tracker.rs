//! Local chat checklist. Only the current section can be offered for resume.
use crate::agent::{PlanItem, PlanState};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const NAME: &str = "HashGentic tracker.md";
const HEADER: &str = "# HashGentic tracker\n\n## Current plan\n";
const HISTORY: &str = "\n## Previous plan\n";
const LIMIT: u64 = 512 * 1024;

pub struct Tracker {
    path: PathBuf,
    original: String,
    history: String,
    pub items: Vec<PlanItem>,
    pub changes: Vec<String>,
    pub checked: bool,
    snapshots: HashMap<String, String>,
}

fn read(path: &Path) -> io::Result<String> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() > LIMIT {
        return Err(io::Error::other("expected a small regular file"));
    }
    fs::read_to_string(path)
}

fn private_file(path: &Path, text: &str) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

fn replace(path: &Path, before: &str, text: &str) -> io::Result<()> {
    if text.len() > LIMIT as usize {
        return Err(io::Error::other("local file size limit reached"));
    }
    let tmp = path.with_file_name(format!(
        ".hashgentic-{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    private_file(&tmp, text)?;
    let result = match read(path) {
        Ok(current) if current == before => fs::rename(&tmp, path),
        _ => Err(io::Error::other("file changed elsewhere, reopen the chat")),
    };
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

// Restrict private excludes to a real repository directory. Never follow a
// project-supplied link to a different location or change a shared ignore file.
fn exclude(root: &Path) -> io::Result<()> {
    let Some(base) = root.ancestors().find(|p| p.join(".git").symlink_metadata().is_ok()) else {
        return Ok(());
    };
    let git = base.join(".git");
    let info = git.join("info");
    if !git.symlink_metadata()?.is_dir() || !git.join("HEAD").symlink_metadata()?.is_file() {
        return Err(io::Error::other("cannot verify a private Git directory"));
    }
    let command = |args: &[&str]| {
        std::process::Command::new("git")
            .current_dir(root)
            .args(["-c", "core.fsmonitor=false"])
            .args(args)
            .arg("--")
            .arg(NAME)
            .output()
    };
    let tracked = command(&["ls-files", "--cached"])?;
    if !tracked.status.success() || !tracked.stdout.is_empty() {
        return Err(io::Error::other("tracker may already be versioned"));
    }
    if command(&["check-ignore", "-q"])?.status.success() {
        return Ok(());
    }
    if !info.try_exists()? {
        fs::create_dir(&info)?;
    }
    if !info.symlink_metadata()?.is_dir() {
        return Err(io::Error::other("linked Git info folder"));
    }
    let path = info.join("exclude");
    let relative = root.join(NAME);
    let relative = relative.strip_prefix(base).map_err(io::Error::other)?;
    let mut rule = String::new();
    for component in relative {
        rule.push('/');
        for c in component
            .to_str()
            .ok_or_else(|| io::Error::other("invalid folder name"))?
            .chars()
        {
            if c.is_control() {
                return Err(io::Error::other("invalid folder name"));
            }
            if "*?[]\\".contains(c) {
                rule.push('\\');
            }
            rule.push(c);
        }
    }
    if path.try_exists()? {
        let old = read(&path)?;
        if !old.lines().any(|line| line == rule) {
            replace(&path, &old, &format!("{old}\n{rule}\n"))?;
        }
    } else {
        private_file(&path, &format!("{rule}\n"))?;
    }
    if !command(&["check-ignore", "-q"])?.status.success() {
        return Err(io::Error::other("Git does not ignore this tracker"));
    }
    Ok(())
}

pub fn clean(text: &str) -> String {
    if crate::secrets::looks_like_key(text) {
        return "[private detail omitted]".into();
    }
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .collect()
}

// Treat tracker paths as untrusted. A missing, linked or oversized file
// needs review rather than assuming an old check still applies.
fn fingerprint(root: &Path, relative: &str, budget: &mut u64) -> Option<String> {
    use std::io::Read;
    use std::path::Component;
    if relative.is_empty() || relative.contains(':') || clean(relative) != relative {
        return None;
    }
    let mut file = root.to_owned();
    for part in Path::new(relative).components() {
        let Component::Normal(name) = part else { return None };
        if name.eq_ignore_ascii_case(".git") {
            return None;
        }
        file.push(name);
        if crate::denylist::is_path_denied(&file.to_string_lossy()) || file.symlink_metadata().ok()?.is_symlink() {
            return None;
        }
    }
    let meta = file.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > (*budget).min(4 * 1024 * 1024) || !file.canonicalize().ok()?.starts_with(root) {
        return None;
    }
    *budget -= meta.len();
    let mut bytes = Vec::new();
    fs::File::open(file)
        .ok()?
        .take(meta.len() + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 != meta.len() {
        return None;
    }
    let hash = ring::digest::digest(&ring::digest::SHA256, &bytes);
    Some(hash.as_ref().iter().map(|b| format!("{b:02x}")).collect())
}

impl Tracker {
    pub fn open(root: &Path) -> io::Result<Self> {
        let root = root.canonicalize()?;
        if root.parent().is_none()
            || crate::ui::home_dir().as_ref() == Some(&root)
            || crate::denylist::is_path_denied(&root.to_string_lossy())
        {
            return Err(io::Error::other("open a project folder to use a tracker"));
        }
        let path = root.join(NAME);
        let original = match read(&path) {
            Ok(s) if s.starts_with(HEADER) => s,
            Ok(_) => return Err(io::Error::other("existing file has a different format")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e),
        };
        exclude(&root)?;
        let original = if original.is_empty() {
            private_file(&path, HEADER)?;
            HEADER.to_owned()
        } else {
            original
        };
        let (body, old) = original[HEADER.len()..]
            .split_once(HISTORY)
            .unwrap_or((&original[HEADER.len()..], ""));
        let history = if old.is_empty() {
            String::new()
        } else {
            format!("{HISTORY}{old}")
        };
        let mut items = Vec::new();
        let mut changes = Vec::new();
        let mut snapshots = HashMap::new();
        for line in body.lines() {
            for (prefix, state) in [
                ("- [x] ", PlanState::Done),
                ("- [>] ", PlanState::Working),
                ("- [ ] ", PlanState::Waiting),
            ] {
                if let Some(text) = line.strip_prefix(prefix) {
                    items.push(PlanItem {
                        text: clean(text),
                        state,
                    });
                }
            }
            if let Some(path) = line.strip_prefix("- File: ") {
                changes.push(clean(path));
            } else if let (Some(path), Some(hash)) = (changes.last(), line.strip_prefix("  SHA256: ")) {
                if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                    snapshots.insert(path.clone(), hash.to_owned());
                }
            }
        }
        let checked = body.lines().any(|s| s == "Project check passed.");
        Ok(Self {
            path,
            original,
            history,
            items,
            changes,
            checked,
            snapshots,
        })
    }

    pub fn unchanged(&self) -> bool {
        read(&self.path).is_ok_and(|current| current == self.original)
    }

    pub fn archive(&mut self) {
        if self.original.len() > HEADER.len() {
            self.history = format!("{HISTORY}{}", &self.original[HEADER.len()..]);
        }
        self.items.clear();
        self.changes.clear();
        self.snapshots.clear();
        self.checked = false;
    }

    pub fn track(&mut self, raw: String) {
        let path = clean(&raw);
        self.checked = false;
        if !self.changes.contains(&path) {
            self.changes.push(path.clone());
        }
        self.snapshots.remove(&path);
        if let Some(hash) = fingerprint(self.path.parent().unwrap(), &raw, &mut (4 * 1024 * 1024)) {
            self.snapshots.insert(path, hash);
        }
    }

    pub fn body(&self) -> String {
        self.render(false)
    }

    fn render(&self, local: bool) -> String {
        let mut text = String::new();
        for item in &self.items {
            let mark = match item.state {
                PlanState::Done => 'x',
                PlanState::Working => '>',
                PlanState::Waiting => ' ',
            };
            text.push_str(&format!("- [{mark}] {}\n", clean(&item.text)));
        }
        text.push_str("\n### Recorded changes\n");
        let mut budget = 32 * 1024 * 1024;
        let mut stale = false;
        for (i, path) in self.changes.iter().enumerate() {
            text.push_str(&format!("- File: {}\n", clean(path)));
            let hash = self.snapshots.get(path);
            if local {
                if let Some(hash) = hash {
                    text.push_str(&format!("  SHA256: {hash}\n"));
                }
            } else if i >= 256
                || hash.is_none()
                || fingerprint(self.path.parent().unwrap(), path, &mut budget).as_ref() != hash
            {
                stale = true;
                text.push_str("  Recheck this path. Contents changed or could not be verified.\n");
            }
        }
        if stale {
            text.push_str("\nEarlier checks are stale. Inspect current files, preserve unrelated edits and rerun relevant checks before relying on completed items.\n");
        }
        text.push_str(if self.checked && !stale {
            "\nProject check passed.\n"
        } else {
            "\nNo current passing check recorded.\n"
        });
        text
    }

    pub fn save(&mut self) -> io::Result<()> {
        let next = format!("{HEADER}{}{}", self.render(true), self.history);
        if self.original != next {
            replace(&self.path, &self.original, &next)?;
            self.original = next;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(name: &str) -> PathBuf {
        let base = if cfg!(target_os = "macos") {
            PathBuf::from("/tmp")
        } else {
            std::env::temp_dir()
        };
        let root = base.join(format!(
            "hg-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        root
    }

    #[test]
    fn persists_the_current_checklist_without_replaying_history() {
        let dir = project("plan");
        let mut t = Tracker::open(&dir).unwrap();
        t.items = vec![PlanItem {
            text: "First\nstep".into(),
            state: PlanState::Working,
        }];
        t.changes.push("one.rs".into());
        t.save().unwrap();
        let mut loaded = Tracker::open(&dir).unwrap();
        assert_eq!(loaded.items[0].text, "First step");
        assert_eq!(loaded.items[0].state, PlanState::Working);
        loaded.items[0].state = PlanState::Done;
        loaded.checked = true;
        loaded.save().unwrap();
        assert!(Tracker::open(&dir).unwrap().checked);
        assert!(!t.unchanged());
        t.checked = true;
        assert!(t.save().is_err());
        loaded.archive();
        loaded.changes.push("two.rs".into());
        loaded.save().unwrap();
        let current = Tracker::open(&dir).unwrap();
        assert!(!current.body().contains("First step"));
        assert!(current.original.contains("[x] First step"));
        assert!(!current.checked);
        assert!(!crate::menu::list_files(&dir).iter().any(|f| f == NAME));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn resume_rechecks_content_and_keeps_hashes_local() {
        let dir = project("content");
        let path = dir.join("item.rs");
        fs::write(&path, "first").unwrap();
        let mut t = Tracker::open(&dir).unwrap();
        t.track("item.rs".into());
        t.checked = true;
        t.save().unwrap();
        let mut loaded = Tracker::open(&dir).unwrap();
        assert!(loaded.body().contains("Project check passed"));
        assert!(!loaded.body().contains("SHA256"));
        fs::write(&path, "other").unwrap();
        assert!(loaded.body().contains("stale"));
        assert!(!loaded.body().contains("Project check passed"));
        loaded.track("item.rs".into());
        assert!(!loaded.checked);
        assert!(!loaded.body().contains("stale"));
        fs::remove_file(path).unwrap();
        assert!(loaded.body().contains("stale"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn legacy_and_outside_paths_cannot_reuse_evidence() {
        let dir = project("legacy");
        let mut t = Tracker::open(&dir).unwrap();
        t.changes.push("old.txt".into());
        t.checked = true;
        assert!(t.body().contains("stale"));
        for name in ["../other", "/outside", ".git/config", NAME] {
            assert!(fingerprint(&dir, name, &mut 100).is_none());
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn normalized_paths_never_borrow_proof_from_a_different_file() {
        let dir = project("names");
        fs::write(dir.join("a b"), "first").unwrap();
        let mut tracker = Tracker::open(&dir).unwrap();
        tracker.track("a  b".into());
        assert!(tracker.body().contains("stale"));
        assert!(fingerprint(&dir, "a b", &mut 4).is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn keeps_unrelated_files_and_private_details_out() {
        let dir = project("other");
        fs::write(dir.join(NAME), "notes").unwrap();
        assert!(Tracker::open(&dir).is_err());
        assert_eq!(fs::read_to_string(dir.join(NAME)).unwrap(), "notes");
        assert!(crate::denylist::command_touches_denied_path(
            "cat 'HashGentic tracker.md'"
        ));
        assert_eq!(clean(&format!("sk-{}", "z".repeat(32))), "[private detail omitted]");
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn refuses_a_linked_tracker() {
        let dir = project("linked");
        fs::write(dir.join("elsewhere"), HEADER).unwrap();
        std::os::unix::fs::symlink(dir.join("elsewhere"), dir.join(NAME)).unwrap();
        assert!(Tracker::open(&dir).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn private_exclusion_is_specific_and_idempotent() {
        let dir = project("exclude");
        let sub = dir.join("a [test]");
        fs::create_dir(&sub).unwrap();
        assert!(std::process::Command::new("git")
            .current_dir(&dir)
            .args(["init", "-q"])
            .status()
            .unwrap()
            .success());
        Tracker::open(&sub).unwrap();
        Tracker::open(&sub).unwrap();
        let exclude = fs::read_to_string(dir.join(".git/info/exclude")).unwrap();
        assert_eq!(exclude.matches(NAME).count(), 1);
        assert!(!dir.join(".gitignore").exists());
        assert!(!std::process::Command::new("git")
            .current_dir(&dir)
            .args(["check-ignore", "-q", NAME])
            .status()
            .unwrap()
            .success());
        fs::remove_dir_all(dir).unwrap();
    }
}
