//! Mirror only approved local trees. The child never gets an access list entry on
//! a real project. Compare file contents before applying individual changes.
use super::Result;
use crate::{denylist, harness, tools::display_path};
use ring::digest::{Context, SHA256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf, Prefix};
use tempfile::{NamedTempFile, TempDir};

#[derive(Clone, PartialEq, Eq)]
enum Entry {
    Directory,
    File([u8; 32]),
}

type Tree = BTreeMap<PathBuf, Entry>;

struct Root {
    host: PathBuf,
    copy: PathBuf,
    before: Tree,
}

pub(super) struct Workspace {
    _temp: TempDir,
    pub scratch: PathBuf,
    pub cwd: PathBuf,
    roots: Vec<Root>,
}

fn check_dir(path: &Path) -> Result<()> {
    if !path.is_dir() || path.canonicalize()? != path || linked(&path.symlink_metadata()?) {
        return Err("expected an unchanged local directory".into());
    }
    Ok(())
}

fn linked(meta: &fs::Metadata) -> bool {
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

fn regular(path: &Path) -> Result<File> {
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    let file = File::options()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || linked(&meta) || winapi_util::file::information(&file)?.number_of_links() != 1 {
        return Err("expected a regular file with one link".into());
    }
    Ok(file)
}

fn fingerprint(mut file: File, mut dest: impl Write) -> Result<Entry> {
    let mut hash = Context::new(&SHA256);
    let mut buf = [0; 32768];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        dest.write_all(&buf[..n])?;
    }
    Ok(Entry::File(hash.finish().as_ref().try_into()?))
}

fn git(path: &Path) -> bool {
    path.iter().any(|s| s.eq_ignore_ascii_case(".git"))
}

fn private(path: &Path, state: Option<&Path>) -> bool {
    let name = path.to_string_lossy().replace('\\', "/").to_lowercase();
    denylist::is_path_denied(&name)
        || state.is_some_and(|dir| path.starts_with(dir))
        || name.ends_with("/.git/config")
        || name.ends_with("/.git/hooks")
        || name.ends_with("/.git/config.worktree")
        || name.ends_with("/.git/modules")
        || name.ends_with("/.git/worktrees")
}

// During import copy and hash in one pass. During export treat the copy as
// untrusted, including names that would be normalized by ordinary Win32 APIs.
fn scan(root: &Path, dest: Option<&Path>, state: Option<&Path>) -> Result<Tree> {
    let mut pending = vec![PathBuf::new()];
    let mut tree = Tree::new();
    while let Some(dir) = pending.pop() {
        let folder = root.join(&dir);
        check_dir(&folder)?;
        for item in fs::read_dir(&folder)? {
            let item = item?;
            let path = item.path();
            let name = item.file_name();
            let text = name.to_str().ok_or("invalid filename")?;
            let rel = dir.join(&name);
            if text.ends_with(['.', ' ']) || text.contains([':', '\\', '/']) {
                return Err("unsupported Windows filename".into());
            }
            let meta = item.metadata()?;
            if dest.is_some() && (private(&path, state) || linked(&meta)) {
                continue;
            }
            if linked(&meta) || private(&path, state) {
                return Err("private or linked command output".into());
            }
            let entry = if meta.is_dir() {
                if let Some(copy) = dest {
                    fs::create_dir(copy.join(&rel))?;
                }
                pending.push(rel.clone());
                Entry::Directory
            } else {
                let input = regular(&path)?;
                if let Some(copy) = dest {
                    let output = File::create_new(copy.join(&rel))?;
                    let result = fingerprint(input, &output)?;
                    output.set_modified(meta.modified()?)?;
                    result
                } else {
                    fingerprint(input, io::sink())?
                }
            };
            tree.insert(rel, entry);
        }
    }
    Ok(tree)
}

impl Workspace {
    pub fn writable(&self) -> impl Iterator<Item = &Path> {
        self.roots
            .iter()
            .map(|root| display_path(&root.copy))
            .chain(std::iter::once(self.scratch.as_path()))
    }

    pub fn new(roots: &[PathBuf], cwd: &Path) -> Result<Self> {
        let temp = tempfile::Builder::new().prefix("hg-").tempdir()?;
        let base = temp.path().canonicalize()?;
        let scratch = display_path(&base).join("scratch");
        fs::create_dir(&scratch)?;
        let state = crate::settings::home().canonicalize().ok();
        let mut selected = None;
        let mut copies = Vec::new();
        check_dir(cwd)?;
        for host in roots {
            check_dir(host)?;
            if base.starts_with(host) || !harness::project_allowed(host) || private(host, state.as_deref()) || git(host)
            {
                return Err("choose a local project folder".into());
            }
            if roots.iter().any(|other| other != host && host.starts_with(other)) {
                continue;
            }
            let mut parts = host.components();
            let Some(Component::Prefix(prefix)) = parts.next() else {
                return Err("missing drive".into());
            };
            let Prefix::VerbatimDisk(letter) = prefix.kind() else {
                return Err("expected a local drive".into());
            };
            if parts.next() != Some(Component::RootDir) {
                return Err("expected an absolute path".into());
            }
            let copy = base.join(char::from(letter).to_string()).join(parts.as_path());
            fs::create_dir_all(&copy)?;
            let before = scan(host, Some(&copy), state.as_deref())?;
            if let Ok(sub) = cwd.strip_prefix(host) {
                let path = copy.join(sub);
                check_dir(&path)?;
                selected = Some(display_path(&path).to_owned());
            }
            copies.push(Root {
                host: host.clone(),
                copy,
                before,
            });
        }
        Ok(Self {
            _temp: temp,
            scratch,
            cwd: selected.ok_or("unapproved working directory")?,
            roots: copies,
        })
    }

    pub fn apply(self) -> Result<()> {
        let state = crate::settings::home().canonicalize().ok();
        let mut changes = Vec::new();
        for root in &self.roots {
            check_dir(&root.host)?;
            let after = scan(&root.copy, None, None)?;
            for (path, old) in &root.before {
                if after.get(path) != Some(old) {
                    root.validate(path, Some(old), state.as_deref())?;
                }
            }
            for path in after.keys().filter(|p| !root.before.contains_key(*p)) {
                root.validate(path, None, state.as_deref())?;
            }
            changes.push((root, after));
        }
        for (root, after) in changes {
            root.update(after)?;
        }
        Ok(())
    }
}

impl Root {
    fn validate(&self, path: &Path, old: Option<&Entry>, state: Option<&Path>) -> Result<()> {
        let target = self.host.join(path);
        if git(path) || private(&target, state) {
            return Err("protected project output".into());
        }
        // Never follow a junction or short-name alias through a parent of a new file.
        for parent in target.ancestors().skip(1).take_while(|p| p.starts_with(&self.host)) {
            if parent.try_exists()? {
                check_dir(parent)?;
            }
        }
        match (old, target.symlink_metadata()) {
            (None, Err(e)) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            (Some(Entry::Directory), Ok(_)) => check_dir(&target),
            (Some(entry), Ok(meta))
                if !meta.permissions().readonly()
                    && target.canonicalize()? == target
                    && fingerprint(regular(&target)?, io::sink())? == *entry =>
            {
                Ok(())
            }
            _ => Err("project changed during the command or output conflicts with an existing file".into()),
        }
    }

    fn update(&self, after: Tree) -> Result<()> {
        for (path, old) in self.before.iter().rev() {
            if !after.contains_key(path) {
                let target = self.host.join(path);
                check_dir(target.parent().unwrap())?;
                match old {
                    Entry::Directory => fs::remove_dir(target)?,
                    Entry::File(_) => fs::remove_file(target)?,
                }
            }
        }
        for (path, new) in after {
            let old = self.before.get(&path);
            if old == Some(&new) {
                continue;
            }
            let target = self.host.join(&path);
            let parent = target.parent().unwrap();
            check_dir(parent)?;
            if new == Entry::Directory {
                fs::create_dir(target)?;
            } else {
                let mut output = NamedTempFile::new_in(parent)?;
                if fingerprint(regular(&self.copy.join(&path))?, &mut output)? != new {
                    return Err("command output changed".into());
                }
                if old.is_some() {
                    output.persist(target)?;
                } else {
                    output.persist_noclobber(target)?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conflicts_and_links_prevent_writeback() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let original = root.join("input.txt");
        fs::write(&original, "input").unwrap();
        let prepare = || Workspace::new(std::slice::from_ref(&root), &root).unwrap();
        let work = prepare();
        fs::write(work.cwd.join("input.txt"), "command").unwrap();
        fs::write(work.cwd.join("other.txt"), "output").unwrap();
        fs::write(&original, "editor").unwrap();
        assert!(work.apply().is_err());
        assert_eq!(fs::read_to_string(&original).unwrap(), "editor");
        assert!(!root.join("other.txt").exists());
        let work = prepare();
        fs::hard_link(work.cwd.join("input.txt"), work.cwd.join("alias")).unwrap();
        assert!(work.apply().is_err());
        assert!(!root.join("alias").exists());
    }
}
