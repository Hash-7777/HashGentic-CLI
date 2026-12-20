//! The agent's hands: reading, listing, finding and searching files, and
//! preparing changes. A change is prepared first and written only after the
//! permission check, so the person sees exactly what would be written.
//!
//! Rules the code keeps, whatever the model asks:
//! - nothing on the blocklist is read, listed, searched or written;
//! - a file is changed only after it was read in this conversation and has
//!   not changed on disk since;
//! - before a file is written, its old bytes are kept so `/undo` can put them back.

use crate::agent::DiffLine;
use crate::denylist;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

pub const MOST_READ_BYTES: usize = 200 * 1024;
const MOST_LINES: usize = 2000;
const MOST_HITS: usize = 200;

/// Show ordinary drive paths in chat. Keep canonical paths for all file checks and I/O.
pub(crate) fn display_path(path: &Path) -> &Path {
    #[cfg(windows)]
    if let Some(Component::Prefix(prefix)) = path.components().next() {
        if matches!(prefix.kind(), std::path::Prefix::VerbatimDisk(_)) {
            if let Some(drive_path) = path.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
                return Path::new(drive_path);
            }
        }
    }
    path
}

/// Where a path lies, after it is resolved.
#[derive(Debug, PartialEq, Eq)]
pub enum Place {
    Inside,
    Outside,
}

/// Old bytes of files changed, newest group last. A group is one run's changes.
#[derive(Default)]
pub struct Undo {
    groups: Vec<Vec<(PathBuf, Option<Vec<u8>>)>>,
    open: bool,
}

impl Undo {
    pub fn start_group(&mut self) {
        self.open = false;
    }

    fn keep(&mut self, path: &Path, before: Option<Vec<u8>>) {
        if !self.open {
            self.groups.push(Vec::new());
            self.open = true;
        }
        let g = self.groups.last_mut().expect("group");
        // Only the first copy of a file in a group matters: that is how it was.
        if !g.iter().any(|(p, _)| p == path) {
            g.push((path.to_path_buf(), before));
        }
    }

    /// Puts back the files of the last group. Returns the paths restored.
    pub fn undo_last(&mut self) -> Result<Vec<PathBuf>, String> {
        let Some(g) = self.groups.pop() else {
            return Err("nothing to undo".into());
        };
        self.open = false;
        let mut done = Vec::new();
        for (path, before) in g.into_iter().rev() {
            match before {
                Some(bytes) => std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?,
                None => {
                    let _ = std::fs::remove_file(&path);
                }
            }
            done.push(path);
        }
        Ok(done)
    }

    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }
}

pub struct Workspace {
    /// Base for relative paths. This alone grants no access.
    pub root: PathBuf,
    /// Approved folders available to the command sandbox.
    pub roots: Vec<PathBuf>,
    /// Exact files never grant their parent folder or a shell root.
    files: Vec<PathBuf>,
    /// Dedicated scene and mix directories are never implicit shell roots.
    media: Vec<PathBuf>,
    /// Files read in this conversation: size and time last changed when read.
    reads: HashMap<PathBuf, (u64, Option<SystemTime>)>,
    pub undo: Arc<Mutex<Undo>>,
}

/// A change ready to write.
#[derive(Debug)]
pub struct Pending {
    pub path: PathBuf,
    pub shown: String,
    pub before: Option<Vec<u8>>,
    pub after: Vec<u8>,
    /// For text files: the line diff, lines added and removed.
    pub diff: Option<(Vec<DiffLine>, usize, usize)>,
    /// For other files: a sentence saying what is written.
    pub summary: Option<String>,
}

fn stamp(path: &Path) -> (u64, Option<SystemTime>) {
    std::fs::metadata(path)
        .map(|m| (m.len(), m.modified().ok()))
        .unwrap_or((0, None))
}

/// `path` with `.` and `..` worked out, without touching the disk.
fn tidy(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

impl Workspace {
    pub fn new(root: PathBuf, undo: Arc<Mutex<Undo>>) -> Workspace {
        let root = root.canonicalize().unwrap_or(root);
        Workspace {
            roots: vec![root.clone()],
            files: Vec::new(),
            media: Vec::new(),
            root,
            reads: HashMap::new(),
            undo,
        }
    }

    pub fn closed(root: PathBuf, undo: Arc<Mutex<Undo>>) -> Self {
        Self {
            root,
            roots: Vec::new(),
            files: Vec::new(),
            media: Vec::new(),
            reads: HashMap::new(),
            undo,
        }
    }

    pub fn includes(&self, path: &Path) -> bool {
        self.roots.iter().chain(&self.media).any(|r| path.starts_with(r)) || self.files.iter().any(|f| f == path)
    }

    pub fn grant_media(&mut self, path: &Path) -> Result<(), String> {
        let (real, _) = self.resolve(path.to_str().ok_or("invalid path")?)?;
        if real != path
            || !crate::harness::project_allowed(&real)
            || self.files.contains(&real)
            || (real.exists() && !real.is_dir())
        {
            return Err("Choose a dedicated film or mix directory without links.".into());
        }
        if !self.includes(&real) {
            self.media.push(real);
        }
        Ok(())
    }

    pub fn media_folder(&self, path: &Path) -> bool {
        self.media.iter().any(|p| path.starts_with(p))
    }

    /// Compute the path shown in the access question without probing the filesystem.
    pub fn candidate(&self, p: &str) -> Result<PathBuf, String> {
        if p.chars().any(char::is_control) {
            return Err("invalid path".into());
        }
        let p = p.trim();
        if p.is_empty() {
            return Err("no path given".into());
        }
        let expanded = denylist::expand_home(p);
        let raw = Path::new(&expanded);
        let abs = tidy(&if raw.is_absolute() {
            raw.to_path_buf()
        } else {
            self.root.join(raw)
        });
        #[cfg(windows)]
        let abs = if let Some(std::path::Component::Prefix(prefix)) = abs.components().next() {
            match prefix.kind() {
                std::path::Prefix::Disk(_) => PathBuf::from(format!(r"\\?\{}", abs.display())),
                std::path::Prefix::VerbatimDisk(_) => abs,
                _ => return Err("Choose a local drive path.".into()),
            }
        } else {
            abs
        };
        if !abs.is_absolute() || denylist::is_path_denied(&abs.to_string_lossy()) {
            return Err("private or system location".into());
        }
        Ok(abs)
    }

    /// Recheck the exact target after consent. A file grant cannot become a directory grant.
    pub fn grant(&mut self, path: &Path, folder: bool) -> Result<bool, String> {
        let (real, _) = self.resolve(path.to_str().ok_or("invalid path")?)?;
        if real != path || !crate::harness::project_allowed(&real) {
            return Err("Use the direct, allowed path. Linked locations cannot be approved.".into());
        }
        if folder {
            if !real.is_dir() {
                return Err("Select an existing folder.".into());
            }
            let first = self.roots.is_empty();
            if !self.roots.iter().any(|root| real.starts_with(root)) {
                self.roots.push(real.clone());
            }
            if first {
                self.root = real;
            }
            return Ok(first);
        }
        if real.exists() && !real.is_file() {
            return Err("Select a regular file or request a folder separately.".into());
        }
        if !self.includes(&real) {
            self.files.push(real);
        }
        Ok(false)
    }

    /// The absolute path for `p` and whether it is inside the project, or why it may not be used.
    pub fn resolve(&self, p: &str) -> Result<(PathBuf, Place), String> {
        let abs = self.candidate(p)?;
        // Judge where links lead, not what they are called.
        let mut existing = abs.as_path();
        let real = loop {
            match existing.canonicalize() {
                Ok(parent) => {
                    let suffix = abs.strip_prefix(existing).map_err(|e| e.to_string())?;
                    break if suffix.as_os_str().is_empty() {
                        parent
                    } else {
                        parent.join(suffix)
                    };
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound && !existing.is_symlink() => {
                    existing = existing.parent().ok_or_else(|| e.to_string())?;
                }
                Err(e) => return Err(format!("Cannot resolve {p}: {e}")),
            }
        };
        for candidate in [&abs, &real] {
            if denylist::is_path_denied(&candidate.to_string_lossy()) {
                return Err(format!("{p} is a private or system location, which is never opened"));
            }
        }
        if self.files.contains(&real) && real.exists() && !real.is_file() {
            return Err("a file approval cannot open a folder".into());
        }
        let place = if self.includes(&real) {
            Place::Inside
        } else {
            Place::Outside
        };
        Ok((real, place))
    }

    /// The folder to ask about for a path outside the workspace: the path
    /// itself when it is a folder, otherwise the folder it is in.
    pub fn folder_of(path: &Path) -> PathBuf {
        if path.is_dir() {
            path.to_path_buf()
        } else {
            path.parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| path.to_path_buf())
        }
    }

    /// Adds a folder the person allowed. Refused for private and system places.
    pub fn add_root(&mut self, dir: &Path) -> Result<(), String> {
        let dir = dir.canonicalize().map_err(|e| format!("{}: {e}", dir.display()))?;
        if denylist::is_path_denied(&dir.to_string_lossy()) || dir.parent().is_none() {
            return Err(format!("{} is a private or system location", dir.display()));
        }
        if !self.roots.iter().any(|r| dir.starts_with(r)) {
            self.roots.push(dir);
        }
        Ok(())
    }

    pub fn shown(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .map(|r| r.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| display_path(path).to_string_lossy().into_owned())
    }

    /// An early edit proposal can be replaced with a read only for a direct
    /// file inside an existing grant. The read tool will recheck the path.
    pub(crate) fn needs_first_read(&self, raw: &str) -> bool {
        let Ok(path) = self.candidate(raw) else { return false };
        self.includes(&path)
            && !self.reads.contains_key(&path)
            && self
                .resolve(raw)
                .is_ok_and(|(real, place)| place == Place::Inside && real == path && real.is_file())
    }

    /// Reads a text file with line numbers, from `offset` (1-based) for `limit` lines.
    pub fn read_file(&mut self, path: &Path, offset: usize, limit: usize) -> Result<(String, usize), String> {
        self.read_text_lines(path, offset, limit, true)
    }

    // A small model can copy the gap after the number into its patch.
    // Omit the margin at the source, keeping the exact-match edit guard.
    pub(crate) fn read_text_lines(
        &mut self,
        path: &Path,
        offset: usize,
        limit: usize,
        numbered: bool,
    ) -> Result<(String, usize), String> {
        let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", self.shown(path)))?;
        self.reads.insert(path.to_path_buf(), stamp(path));
        let Some((text, _)) = decode(&bytes) else {
            return Ok((
                format!("{} is a binary file of {} bytes.", self.shown(path), bytes.len()),
                0,
            ));
        };
        let lines: Vec<&str> = text.lines().collect();
        let total = lines.len();
        let start = offset.max(1) - 1;
        let limit = limit.clamp(1, MOST_LINES);
        let mut out = String::new();
        let mut shown = 0;
        for (i, l) in lines.iter().enumerate().skip(start).take(limit) {
            if out.len() > MOST_READ_BYTES {
                out.push_str("... (cut: read further with offset)\n");
                break;
            }
            if numbered {
                out.push_str(&format!("{:>6}  ", i + 1));
            }
            out.push_str(l);
            out.push('\n');
            shown += 1;
        }
        if start + shown < total {
            out.push_str(&format!(
                "... {} more lines; read on with offset {}\n",
                total - start - shown,
                start + shown + 1
            ));
        }
        Ok((out, total))
    }

    /// Marks a file as read (for files read by the Office reader).
    pub fn mark_read(&mut self, path: &Path) {
        self.reads.insert(path.to_path_buf(), stamp(path));
    }

    pub fn list_dir(&self, path: &Path) -> Result<String, String> {
        let rd = std::fs::read_dir(path).map_err(|e| format!("cannot list {}: {e}", self.shown(path)))?;
        let mut entries: Vec<String> = rd
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                let full = e.path();
                if denylist::is_path_denied(&full.to_string_lossy()) {
                    return None;
                }
                let ft = e.file_type().ok()?;
                Some(if ft.is_dir() {
                    format!("{name}/")
                } else {
                    let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                    format!("{name}  ({})", human(size))
                })
            })
            .collect();
        entries.sort();
        let n = entries.len();
        entries.truncate(500);
        let mut out = entries.join("\n");
        if n > 500 {
            out.push_str(&format!("\n... {} more", n - 500));
        }
        Ok(if out.is_empty() { "(empty folder)".into() } else { out })
    }

    /// Project files whose path matches `pattern` (`*` within a name, `**` across folders).
    pub fn find_files(&self, pattern: &str, under: Option<&Path>) -> String {
        let files = crate::menu::list_files(under.unwrap_or(&self.root));
        let hits: Vec<&String> = files.iter().filter(|f| glob(pattern, f)).take(MOST_HITS).collect();
        if hits.is_empty() {
            return format!("no file matches {pattern}");
        }
        hits.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n")
    }

    /// Lines containing `query` in project files (under `under` when given).
    pub fn search(&self, query: &str, under: Option<&Path>, case: bool) -> String {
        // A file given as the place searches that file; a folder, everything under it.
        let (base, only) = match under {
            Some(u) if u.is_file() => (u.parent().unwrap_or(u).to_path_buf(), Some(u.to_path_buf())),
            Some(u) => (u.to_path_buf(), None),
            None => (self.root.clone(), None),
        };
        let files = if let Some(file) = only {
            vec![file.file_name().unwrap_or_default().to_string_lossy().into_owned()]
        } else {
            crate::menu::list_files(&base)
        };
        let q = if case { query.to_string() } else { query.to_lowercase() };
        let mut out = Vec::new();
        for f in files {
            let full = base.join(&f);
            let Ok(meta) = std::fs::metadata(&full) else { continue };
            if meta.len() > 2 * 1024 * 1024 {
                continue;
            }
            let Ok(bytes) = std::fs::read(&full) else { continue };
            let Some((text, _)) = decode(&bytes) else { continue };
            for (i, line) in text.lines().enumerate() {
                let hay = if case { line.to_string() } else { line.to_lowercase() };
                if hay.contains(&q) {
                    let l: String = line.trim().chars().take(200).collect();
                    out.push(format!("{f}:{}: {l}", i + 1));
                    if out.len() >= MOST_HITS {
                        out.push("... more matches; narrow the search".into());
                        return out.join("\n");
                    }
                }
            }
        }
        if out.is_empty() {
            format!("no line contains {query}")
        } else {
            out.join("\n")
        }
    }

    /// Whether `path` may be changed: it must be new, or read and unchanged since.
    pub fn may_change(&self, path: &Path) -> Result<(), String> {
        if !path.exists() {
            return Ok(());
        }
        match self.reads.get(path) {
            None => Err(format!(
                "read {} first: a file is changed only after it is read",
                self.shown(path)
            )),
            Some(s) if *s != stamp(path) => Err(format!(
                "{} changed on disk since it was read: read it again before changing it",
                self.shown(path)
            )),
            Some(_) => Ok(()),
        }
    }

    /// Prepares replacing `old` with `new` in a text file.
    pub fn prepare_edit(&self, path: &Path, old: &str, new: &str, all: bool) -> Result<Pending, String> {
        self.may_change(path)?;
        if !path.exists() {
            return Err(format!(
                "{} does not exist; use write_file to create it",
                self.shown(path)
            ));
        }
        let before = std::fs::read(path).map_err(|e| e.to_string())?;
        let (text, enc) = decode(&before).ok_or_else(|| "not a text file".to_string())?;
        if old.is_empty() {
            return Err("old_text is empty: give the exact text to replace".into());
        }
        // Files with Windows line endings keep them.
        let crlf = text.contains("\r\n");
        let (old_n, new_n) = if crlf && !old.contains("\r\n") {
            (old.replace('\n', "\r\n"), new.replace('\n', "\r\n"))
        } else {
            (old.to_string(), new.to_string())
        };
        let count = text.matches(&old_n).count();
        let after = match (count, all) {
            (0, _) => {
                return Err(format!(
                    "old_text was not found in {}. Read the file again. Use a shorter unique fragment from the latest result, spaces included.",
                    self.shown(path)
                ))
            }
            (1, _) | (_, true) => text.replace(&old_n, &new_n),
            (n, false) => {
                return Err(format!(
                "old_text appears {n} times in {}: include more lines around it so it is unique, or set replace_all",
                self.shown(path)
            ))
            }
        };
        Ok(self.pending_text(path, Some(before), after, enc))
    }

    /// Prepares writing a whole text file. A file that exists keeps how it is
    /// stored and its line endings; a new one takes the project's line endings.
    pub fn prepare_write(&self, path: &Path, content: &str) -> Result<Pending, String> {
        self.may_change(path)?;
        let before = std::fs::read(path).ok();
        if before.is_none() && cfg!(windows) {
            if let Some(why) = windows_name_problem(path) {
                return Err(why);
            }
        }
        let (enc, crlf) = match before.as_deref().and_then(decode) {
            Some((old, enc)) => (enc, old.contains("\r\n")),
            None => (
                Encoding::Utf8,
                before.is_none()
                    && self
                        .roots
                        .iter()
                        .find(|r| path.starts_with(r))
                        .is_some_and(|r| wants_crlf(r, path)),
            ),
        };
        let after = with_endings(content, crlf);
        Ok(self.pending_text(path, before, after, enc))
    }

    fn pending_text(&self, path: &Path, before: Option<Vec<u8>>, after: String, enc: Encoding) -> Pending {
        let old = before.as_deref().and_then(decode).map(|(t, _)| t).unwrap_or_default();
        Pending {
            path: path.to_path_buf(),
            shown: self.shown(path),
            diff: Some(crate::diff::diff(&old, &after)),
            before,
            after: encode(&after, enc),
            summary: None,
        }
    }

    /// Prepares writing bytes made by another tool (Office files).
    pub fn prepare_bytes(&self, path: &Path, bytes: Vec<u8>, summary: String) -> Result<Pending, String> {
        self.may_change(path)?;
        Ok(Pending {
            path: path.to_path_buf(),
            shown: self.shown(path),
            before: std::fs::read(path).ok(),
            after: bytes,
            diff: None,
            summary: Some(summary),
        })
    }

    /// Writes a prepared change, keeping the old bytes for undo.
    pub fn commit(&mut self, p: &Pending) -> Result<(), String> {
        // The file may have changed while the person was deciding.
        if p.path.exists() {
            let now = std::fs::read(&p.path).ok();
            if now != p.before {
                return Err(format!("{} changed on disk while waiting; read it again", p.shown));
            }
        }
        if let Some(dir) = p.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        self.undo
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .keep(&p.path, p.before.clone());
        let tmp = p.path.with_extension(format!(
            "{}hgtmp",
            p.path
                .extension()
                .map(|e| format!("{}.", e.to_string_lossy()))
                .unwrap_or_default()
        ));
        use std::io::Write;
        let mut file = std::fs::File::create_new(&tmp).map_err(|e| io_said(&e, "write", &p.shown))?;
        if let Err(e) = file.write_all(&p.after) {
            drop(file);
            let _ = std::fs::remove_file(&tmp);
            return Err(io_said(&e, "write", &p.shown));
        }
        drop(file);
        if let Err(e) = std::fs::rename(&tmp, &p.path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(io_said(&e, "write", &p.shown));
        }
        self.reads.insert(p.path.clone(), stamp(&p.path));
        Ok(())
    }
}

impl Workspace {
    /// Deletes a file the agent read, keeping its bytes so /undo can bring it back.
    pub fn delete(&mut self, path: &Path) -> Result<(), String> {
        if !path.is_file() {
            return Err(format!("{} is not a file (folders are not deleted)", self.shown(path)));
        }
        self.may_change(path)?;
        let before = std::fs::read(path).map_err(|e| e.to_string())?;
        self.undo
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .keep(path, Some(before));
        std::fs::remove_file(path).map_err(|e| io_said(&e, "delete", &self.shown(path)))?;
        self.reads.remove(path);
        Ok(())
    }

    /// Moves or renames a file; refuses to replace an existing one. Undo puts it back.
    pub fn move_file(&mut self, from: &Path, to: &Path) -> Result<(), String> {
        if !from.is_file() {
            return Err(format!("{} is not a file", self.shown(from)));
        }
        if to.exists() {
            return Err(format!(
                "{} already exists; delete it first if replacing it is meant",
                self.shown(to)
            ));
        }
        if cfg!(windows) {
            if let Some(why) = windows_name_problem(to) {
                return Err(why);
            }
        }
        let bytes = std::fs::read(from).map_err(|e| e.to_string())?;
        {
            let mut u = self.undo.lock().unwrap_or_else(|e| e.into_inner());
            u.keep(to, None);
            u.keep(from, Some(bytes));
        }
        if let Some(d) = to.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::rename(from, to).map_err(|e| io_said(&e, "move", &self.shown(from)))?;
        self.reads.remove(from);
        Ok(())
    }

    /// Project files whose names are close to `name`, best first.
    pub fn fuzzy(&self, name: &str, under: Option<&Path>) -> String {
        let files = crate::menu::list_files(under.unwrap_or(&self.root));
        let hits = crate::menu::filter_files(&files, name, 20);
        if hits.is_empty() {
            format!("no file name is close to {name}")
        } else {
            hits.join("\n")
        }
    }

    /// Where `name` is defined and every place it is used, by file and line.
    pub fn uses_of(&self, name: &str, under: Option<&Path>) -> String {
        if name.trim().is_empty() || name.contains(char::is_whitespace) {
            return "give one name, like getNightlyRate".into();
        }
        let base = under.unwrap_or(&self.root).to_path_buf();
        let is_ident = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
        let defs = [
            "fn ",
            "function ",
            "def ",
            "class ",
            "struct ",
            "enum ",
            "trait ",
            "interface ",
            "type ",
            "const ",
            "let ",
            "var ",
            "static ",
            "mod ",
            "impl ",
        ];
        let (mut found_defs, mut found_uses) = (Vec::new(), Vec::new());
        for f in crate::menu::list_files(&base) {
            let full = base.join(&f);
            let Ok(meta) = std::fs::metadata(&full) else { continue };
            if meta.len() > 2 * 1024 * 1024 {
                continue;
            }
            let Ok(bytes) = std::fs::read(&full) else { continue };
            if bytes.iter().take(4000).any(|b| *b == 0) {
                continue;
            }
            for (i, line) in String::from_utf8_lossy(&bytes).lines().enumerate() {
                let mut from = 0;
                let mut whole = false;
                while let Some(at) = line[from..].find(name) {
                    let s = from + at;
                    let e = s + name.len();
                    let before_ok = line[..s].chars().last().is_none_or(|c| !is_ident(c));
                    let after_ok = line[e..].chars().next().is_none_or(|c| !is_ident(c));
                    if before_ok && after_ok {
                        whole = true;
                        break;
                    }
                    from = e;
                }
                if !whole {
                    continue;
                }
                let t = line.trim();
                let entry = format!("{f}:{}: {}", i + 1, t.chars().take(160).collect::<String>());
                let is_def = defs.iter().any(|d| {
                    t.split_whitespace()
                        .collect::<Vec<_>>()
                        .windows(2)
                        .any(|w| format!("{} ", w[0]) == *d && w[1].trim_start_matches('*').starts_with(name))
                }) || t.starts_with(&format!("{name}(")) && t.ends_with('{');
                if is_def {
                    found_defs.push(entry);
                } else {
                    found_uses.push(entry);
                }
                if found_uses.len() > 300 {
                    break;
                }
            }
        }
        if found_defs.is_empty() && found_uses.is_empty() {
            return format!("{name} is not used in these files");
        }
        format!(
            "Defined ({}):\n{}\n\nUsed ({}):\n{}",
            found_defs.len(),
            found_defs.join("\n"),
            found_uses.len(),
            found_uses.iter().take(200).cloned().collect::<Vec<_>>().join("\n")
        )
    }
}

/// How a text file is stored, so it is written back the same way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    /// UTF-8 starting with a byte-order mark, which some Windows tools write.
    Utf8Bom,
    Utf16Le,
    Utf16Be,
}

/// A file's text and how it is stored, or None for a binary file.
pub fn decode(bytes: &[u8]) -> Option<(String, Encoding)> {
    let utf16 = |b: &[u8], le: bool| -> String {
        let units: Vec<u16> = b
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| {
                if le {
                    u16::from_le_bytes([c[0], c[1]])
                } else {
                    u16::from_be_bytes([c[0], c[1]])
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return Some((String::from_utf8_lossy(rest).into_owned(), Encoding::Utf8Bom));
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return Some((utf16(rest, true), Encoding::Utf16Le));
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return Some((utf16(rest, false), Encoding::Utf16Be));
    }
    let head = &bytes[..bytes.len().min(8000)];
    if !head.contains(&0) {
        return Some((String::from_utf8_lossy(bytes).into_owned(), Encoding::Utf8));
    }
    // UTF-16 without a mark: text in every other byte, nothing in the rest.
    let pairs = head.len() / 2;
    if pairs > 4 && bytes.len().is_multiple_of(2) {
        let zero_odd = head
            .as_chunks::<2>()
            .0
            .iter()
            .filter(|c| c[1] == 0 && c[0] != 0)
            .count();
        if zero_odd * 10 >= pairs * 9 {
            return Some((utf16(bytes, true), Encoding::Utf16Le));
        }
    }
    None
}

/// `text` stored as `enc`.
pub fn encode(text: &str, enc: Encoding) -> Vec<u8> {
    match enc {
        Encoding::Utf8 => text.as_bytes().to_vec(),
        Encoding::Utf8Bom => [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat(),
        Encoding::Utf16Le => {
            let mut b = vec![0xFF, 0xFE];
            text.encode_utf16().for_each(|u| b.extend_from_slice(&u.to_le_bytes()));
            b
        }
        Encoding::Utf16Be => {
            let mut b = vec![0xFE, 0xFF];
            text.encode_utf16().for_each(|u| b.extend_from_slice(&u.to_be_bytes()));
            b
        }
    }
}

/// Use LF for new files unless the project requests CRLF.
pub fn wants_crlf(root: &Path, path: &Path) -> bool {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let config = |name: &str| {
        let file = root.join(name);
        if file.is_symlink() {
            return None;
        }
        std::fs::read_to_string(file).ok()
    };
    if let Some(g) = config(".gitattributes") {
        for line in g.lines().map(str::trim).filter(|l| !l.starts_with('#')) {
            let mut parts = line.split_whitespace();
            let pattern = parts.next().unwrap_or("");
            let applies = pattern == "*" || (!ext.is_empty() && pattern == format!("*.{ext}"));
            if applies {
                if parts.clone().any(|a| a == "eol=crlf") {
                    return true;
                }
                if parts.any(|a| a == "eol=lf") {
                    return false;
                }
            }
        }
    }
    if let Some(e) = config(".editorconfig") {
        let e = e.to_lowercase().replace(' ', "");
        if e.contains("end_of_line=crlf") {
            return true;
        }
        if e.contains("end_of_line=lf") {
            return false;
        }
    }
    false
}

/// `text` with every line ending as `\r\n` (or `\n`).
pub fn with_endings(text: &str, crlf: bool) -> String {
    let lf = text.replace("\r\n", "\n");
    if crlf {
        lf.replace('\n', "\r\n")
    } else {
        lf
    }
}

/// A file name Windows cannot keep, and why; None when it is fine.
pub fn windows_name_problem(path: &Path) -> Option<String> {
    // The last part as written: Windows would read "a:b.txt" as b.txt on drive A.
    let full = path.to_string_lossy();
    let name = full.rsplit(['/', '\\']).next().unwrap_or(&full).to_string();
    if name.is_empty() {
        return None;
    }
    // A drive letter on its own (C:) at the start is the drive, not part of the name.
    let name = match name.as_bytes() {
        [d, b':'] if d.is_ascii_alphabetic() && full.len() == 2 => return None,
        _ => name,
    };
    if let Some(c) = name.chars().find(|c| "<>:\"|?*".contains(*c) || (*c as u32) < 32) {
        return Some(format!("{name} has {c:?}, which Windows does not allow in a file name"));
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Some(format!("{name} ends in a dot or a space, which Windows removes"));
    }
    let stem = name.split('.').next().unwrap_or("").to_uppercase();
    const RESERVED: &[&str] = &[
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1",
        "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    RESERVED
        .contains(&stem.as_str())
        .then(|| format!("{name} is a name Windows keeps for a device ({stem}); choose another"))
}

/// A file error in plain words; on Windows a file another program has open is named as such.
fn io_said(e: &std::io::Error, what: &str, shown: &str) -> String {
    if cfg!(windows) && matches!(e.raw_os_error(), Some(32) | Some(33)) {
        return format!("{shown} is open in another program, and Windows will not let it be changed while it is: close it there and try again");
    }
    format!("cannot {what} {shown}: {e}")
}

pub fn human(n: u64) -> String {
    match n {
        0..=1023 => format!("{n} B"),
        1024..=1_048_575 => format!("{:.1} KB", n as f64 / 1024.0),
        _ => format!("{:.1} MB", n as f64 / 1_048_576.0),
    }
}

/// Matches a path against a pattern: `*` within one name, `**` across folders, `?` one character.
pub fn glob(pattern: &str, path: &str) -> bool {
    let pattern = pattern.trim().trim_start_matches("./");
    // A bare name pattern matches the file name anywhere.
    let target = if !pattern.contains('/') {
        path.rsplit('/').next().unwrap_or(path)
    } else {
        path
    };
    fn m(p: &[u8], s: &[u8]) -> bool {
        match (p.first(), s.first()) {
            (None, None) => true,
            (Some(b'*'), _) => {
                if p.get(1) == Some(&b'*') {
                    let rest = p[2..].strip_prefix(b"/").unwrap_or(&p[2..]);
                    (0..=s.len()).any(|i| m(rest, &s[i..]))
                } else {
                    (0..=s.len())
                        .take_while(|&i| i == 0 || s[i - 1] != b'/')
                        .any(|i| m(&p[1..], &s[i..]))
                }
            }
            (Some(b'?'), Some(c)) if *c != b'/' => m(&p[1..], &s[1..]),
            (Some(a), Some(b)) if a.eq_ignore_ascii_case(b) => m(&p[1..], &s[1..]),
            _ => false,
        }
    }
    m(pattern.as_bytes(), target.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("target/tools-{name}"));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.canonicalize().unwrap()
    }

    #[test]
    fn a_file_is_changed_only_after_it_is_read() {
        let root = scratch("read-first");
        std::fs::write(root.join("a.txt"), "one\ntwo\n").unwrap();
        let mut ws = Workspace::new(root.clone(), Default::default());
        let (p, place) = ws.resolve("a.txt").unwrap();
        assert_eq!(place, Place::Inside);
        assert!(ws.prepare_edit(&p, "two", "2", false).is_err());
        ws.read_file(&p, 1, 100).unwrap();
        let change = ws.prepare_edit(&p, "two", "2", false).unwrap();
        ws.commit(&change).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "one\n2\n");
        // Undo puts it back.
        ws.undo.lock().unwrap().undo_last().unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "one\ntwo\n");
    }

    #[test]
    fn plain_source_preserves_indentation_and_paging() {
        let root = scratch("plain-read");
        let p = root.join("sample.py");
        std::fs::write(&p, "def sample():\n    return 12\n\n# End\n").unwrap();
        let mut ws = Workspace::new(root, Default::default());
        assert!(ws.needs_first_read("sample.py"));
        assert!(!ws.needs_first_read("../outside.py"));
        assert!(!ws.needs_first_read("new.py"));
        assert!(
            !Workspace::closed(p.parent().unwrap().to_path_buf(), Default::default()).needs_first_read("sample.py")
        );
        let (text, n) = ws.read_text_lines(&p, 2, 2, false).unwrap();
        assert!(!ws.needs_first_read("sample.py"));
        assert_eq!(n, 4);
        assert_eq!(text, "    return 12\n\n... 1 more lines; read on with offset 4\n");
        assert!(ws.prepare_edit(&p, "      return 12", "    return 15", false).is_err());
        assert!(ws.prepare_edit(&p, "    return 12", "    return 15", false).is_ok());
    }

    #[test]
    fn an_edit_must_match_exactly_once() {
        let root = scratch("once");
        std::fs::write(root.join("b.txt"), "x\nx\n").unwrap();
        let mut ws = Workspace::new(root, Default::default());
        let (p, _) = ws.resolve("b.txt").unwrap();
        ws.read_file(&p, 1, 10).unwrap();
        assert!(ws.prepare_edit(&p, "x", "y", false).unwrap_err().contains("2 times"));
        assert!(ws.prepare_edit(&p, "x", "y", true).is_ok());
        assert!(ws.prepare_edit(&p, "z", "y", false).unwrap_err().contains("not found"));
    }

    #[test]
    fn a_change_on_disk_after_reading_is_caught() {
        let root = scratch("stale");
        std::fs::write(root.join("c.txt"), "a").unwrap();
        let mut ws = Workspace::new(root, Default::default());
        let (p, _) = ws.resolve("c.txt").unwrap();
        ws.read_file(&p, 1, 10).unwrap();
        std::fs::write(&p, "a longer text").unwrap();
        assert!(ws.prepare_write(&p, "b").unwrap_err().contains("changed on disk"));
    }

    #[test]
    fn private_places_are_refused_and_outside_is_marked() {
        let root = scratch("places");
        let ws = Workspace::new(root, Default::default());
        assert!(ws.resolve("~/.ssh/id_ed25519").is_err());
        assert!(
            ws.resolve("../../.ssh/config").is_err() || ws.resolve("../../.ssh/config").unwrap().1 == Place::Outside
        );
        assert_eq!(ws.resolve("/usr/share").map(|r| r.1).ok(), Some(Place::Outside));
    }

    #[test]
    fn utf16_and_marked_files_are_edited_as_text_and_stay_as_they_were() {
        let root = scratch("enc");
        let mut ws = Workspace::new(root.clone(), Default::default());
        std::fs::write(root.join("u16.txt"), encode("name = old\r\n", Encoding::Utf16Le)).unwrap();
        std::fs::write(root.join("bom.txt"), encode("hello\n", Encoding::Utf8Bom)).unwrap();
        for f in ["u16.txt", "bom.txt"] {
            let (p, _) = ws.resolve(f).unwrap();
            let (shown, _) = ws.read_file(&p, 1, 50).unwrap();
            assert!(!shown.contains("binary"), "{f}: {shown}");
        }
        let (p, _) = ws.resolve("u16.txt").unwrap();
        let c = ws.prepare_edit(&p, "old", "new", false).unwrap();
        assert_eq!(
            decode(&c.after),
            Some(("name = new\r\n".to_string(), Encoding::Utf16Le))
        );
        let (p, _) = ws.resolve("bom.txt").unwrap();
        let c = ws.prepare_write(&p, "bye\n").unwrap();
        assert_eq!(&c.after[..3], &[0xEF, 0xBB, 0xBF], "the mark stays");
        assert_eq!(
            decode(&encode("x", Encoding::Utf16Be)),
            Some(("x".to_string(), Encoding::Utf16Be))
        );
        assert_eq!(decode(&[0, 1, 2, 3, 255, 0, 7]), None, "binary stays binary");
    }

    #[test]
    fn new_files_default_to_lf_without_project_rules() {
        let root = scratch("eol-default");
        std::fs::write(root.join("existing.md"), "one\r\ntwo\r\n").unwrap();
        let mut ws = Workspace::new(root, Default::default());
        let (path, _) = ws.resolve("new.md").unwrap();
        let change = ws.prepare_write(&path, "a\r\nb\r\n").unwrap();
        ws.commit(&change).unwrap();
        assert_eq!(std::fs::read(path).unwrap(), b"a\nb\n");
    }

    #[test]
    fn a_new_file_takes_the_line_endings_the_project_asks_for() {
        let root = scratch("eol");
        std::fs::write(root.join(".gitattributes"), "*.txt text eol=crlf\n").unwrap();
        let ws = Workspace::new(root.clone(), Default::default());
        let (p, _) = ws.resolve("new.txt").unwrap();
        let c = ws.prepare_write(&p, "a\nb\n").unwrap();
        assert_eq!(c.after, b"a\r\nb\r\n");
        let (p, _) = ws.resolve("new.md").unwrap();
        let c = ws.prepare_write(&p, "a\nb\n").unwrap();
        assert_eq!(c.after, b"a\nb\n", "other kinds keep plain endings");
    }

    #[test]
    fn names_windows_cannot_keep_are_named() {
        for bad in [
            "CON", "nul.txt", "aux.rs", "COM1.log", "a:b.txt", "what?.md", "end.", "end ",
        ] {
            assert!(windows_name_problem(Path::new(bad)).is_some(), "{bad}");
        }
        for good in ["console.txt", "notes.md", "a-b_c.rs", "CONTRIBUTING.md"] {
            assert!(windows_name_problem(Path::new(good)).is_none(), "{good}");
        }
    }

    #[test]
    fn keeps_windows_line_endings() {
        let root = scratch("crlf");
        std::fs::write(root.join("w.txt"), "one\r\ntwo\r\n").unwrap();
        let mut ws = Workspace::new(root, Default::default());
        let (p, _) = ws.resolve("w.txt").unwrap();
        ws.read_file(&p, 1, 10).unwrap();
        let c = ws.prepare_edit(&p, "one\ntwo", "1\n2", false).unwrap();
        assert_eq!(String::from_utf8(c.after).unwrap(), "1\r\n2\r\n");
    }

    #[test]
    fn a_folder_the_person_allowed_joins_the_workspace() {
        let root = scratch("roots-a");
        let other = scratch("roots-b");
        std::fs::write(other.join("notes.txt"), "hello there").unwrap();
        let mut ws = Workspace::new(root, Default::default());
        let target = other.join("notes.txt").to_string_lossy().to_string();
        assert_eq!(ws.resolve(&target).unwrap().1, Place::Outside);
        ws.add_root(&Workspace::folder_of(&other.join("notes.txt"))).unwrap();
        assert_eq!(ws.resolve(&target).unwrap().1, Place::Inside);
        assert!(ws.search("hello", Some(&other), false).contains("notes.txt:1"));
        assert!(ws.find_files("*.txt", Some(&other)).contains("notes.txt"));
        // Private places can never be added.
        if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
            let ssh = Path::new(&home).join(".ssh");
            assert!(ws.add_root(&ssh).is_err() || !ssh.exists());
        }
    }

    #[test]
    fn delete_and_move_can_be_undone() {
        let root = scratch("del-move");
        std::fs::write(root.join("a.txt"), "A").unwrap();
        std::fs::write(root.join("b.txt"), "B").unwrap();
        let mut ws = Workspace::new(root.clone(), Default::default());
        let (a, _) = ws.resolve("a.txt").unwrap();
        let (b, _) = ws.resolve("b.txt").unwrap();
        assert!(ws.delete(&a).is_err(), "a file not read is not deleted");
        ws.read_file(&a, 1, 5).unwrap();
        ws.delete(&a).unwrap();
        ws.move_file(&b, &root.join("sub/c.txt")).unwrap();
        assert!(!a.exists() && !b.exists() && root.join("sub/c.txt").exists());
        ws.undo.lock().unwrap().undo_last().unwrap();
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "A");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "B");
        assert!(!root.join("sub/c.txt").exists());
    }

    #[test]
    fn finds_where_a_name_is_defined_and_used() {
        let root = scratch("uses");
        std::fs::write(root.join("lib.js"), "function nightlyRate(n) {\n  return n * 2;\n}\n").unwrap();
        std::fs::write(
            root.join("app.js"),
            "const total = nightlyRate(3);\nconst nightlyRates = [];\n",
        )
        .unwrap();
        let ws = Workspace::new(root, Default::default());
        let r = ws.uses_of("nightlyRate", None);
        assert!(r.contains("Defined (1):\nlib.js:1:"), "{r}");
        assert!(r.contains("app.js:1:"), "{r}");
        assert!(!r.contains("app.js:2:"), "a longer name is not a use: {r}");
    }

    #[test]
    fn globs_match_names_and_folders() {
        assert!(glob("*.rs", "src/main.rs"));
        assert!(glob("src/**/*.rs", "src/a/b/c.rs"));
        assert!(glob("src/*.rs", "src/main.rs"));
        assert!(!glob("src/*.rs", "src/a/main.rs"));
        assert!(glob("**/test_?.py", "tests/test_a.py"));
    }
}
