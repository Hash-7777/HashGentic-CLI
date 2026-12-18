//! Local chat checklist. Only the current section can be offered for resume.
use crate::agent::{PlanItem, PlanState};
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
        self.checked = false;
    }

    pub fn body(&self) -> String {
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
        for path in &self.changes {
            text.push_str(&format!("- File: {}\n", clean(path)));
        }
        text.push_str(if self.checked {
            "\nProject check passed.\n"
        } else {
            "\nNo current passing check recorded.\n"
        });
        text
    }

    pub fn save(&mut self) -> io::Result<()> {
        let next = format!("{HEADER}{}{}", self.body(), self.history);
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
