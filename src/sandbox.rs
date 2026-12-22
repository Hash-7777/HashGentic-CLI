//! The fence around the agent's commands.
//!
//! The blocklist judges a command by its text, and text can hide what it does.
//! The sandbox is applied by the operating system to the command and to
//! everything it starts, to paths as they resolve:
//!
//! - **writes** only inside the project, temporary folders and build caches;
//!   inside the project, `.git/hooks` and `.git/config` stay closed, so nothing
//!   can be planted to run later;
//! - **private places** (keys, credentials, keychains, browser and mail data,
//!   shell start-up files, HashGentic's own folder) are neither read nor written;
//! - **the network** is closed unless the person allowed it.
//!
//! macOS: the system sandbox (`sandbox-exec`). Linux: bubblewrap (`bwrap`) when
//! it is installed. Windows uses an AppContainer and a disposable project copy.
//! Commands typed after ! use the same filesystem boundary.

use std::path::{Path, PathBuf};

#[cfg(windows)]
pub mod windows;

/// Folders under home that are neither read nor written.
pub const PRIVATE_DIRS: &[&str] = &[
    ".ssh",
    ".aws",
    ".gnupg",
    ".azure",
    ".config/gh",
    ".config/gcloud",
    ".config/op",
    ".password-store",
    ".hashgentic",
    ".kube",
    ".docker",
    "Library/Keychains",
    "Library/Cookies",
    "Library/Safari",
    "Library/Mail",
    "Library/Messages",
    "Library/Application Support/Google/Chrome",
    "Library/Application Support/BraveSoftware",
    "Library/Application Support/Firefox",
    "Library/Application Support/Microsoft Edge",
    ".mozilla",
    ".config/google-chrome",
    ".config/chromium",
    ".local/share/keyrings",
];

/// Files under home that are neither read nor written: credentials, and the
/// shell's start-up files, where people export their keys.
pub const PRIVATE_FILES: &[&str] = &[
    ".netrc",
    ".npmrc",
    ".pypirc",
    ".git-credentials",
    ".config/git/credentials",
    ".pgpass",
    ".cargo/credentials",
    ".cargo/credentials.toml",
    ".vault-token",
    ".gem/credentials",
    ".zshrc",
    ".zshenv",
    ".zprofile",
    ".zlogin",
    ".bashrc",
    ".bash_profile",
    ".bash_login",
    ".profile",
    ".config/fish/config.fish",
];

/// Caches under home that builds write to.
pub const CACHES: &[&str] = &[
    ".cache",
    "Library/Caches",
    ".cargo/registry",
    ".cargo/git",
    ".npm",
    ".pnpm-store",
    ".yarn",
    ".bun",
    ".gradle",
    ".m2",
    "go/pkg",
    ".nuget",
    ".deno",
];

/// Places inside the caches that hold programs, or settings a later build runs
/// on its own, outside the sandbox: read, never written.
const RUN_LATER: &[&str] = &[
    ".bun/bin",
    ".deno/bin",
    ".yarn/bin",
    ".gradle/init.d",
    ".gradle/init.gradle",
    ".gradle/init.gradle.kts",
    ".gradle/gradle.properties",
    ".m2/settings.xml",
];

/// Folders under home that hold installed tools: read, never written.
const TOOLS: &[&str] = &[
    ".cargo/bin",
    ".local/bin",
    ".rustup",
    ".nvm/versions",
    ".volta/bin",
    ".volta/tools",
    ".fnm",
    ".local/share/fnm",
    "Library/Application Support/fnm",
    ".local/share/mise/installs",
    ".local/share/uv/python",
    ".asdf/installs",
    ".pyenv/versions",
    ".rbenv/versions",
    crate::skills::PERSONAL,
];

/// The person's own git settings, such as the name on a commit: read, never
/// written. Saved git passwords are in a file of their own, which stays closed.
const GIT_SETTINGS: &[&str] = &[
    ".gitconfig",
    ".config/git/config",
    ".config/git/ignore",
    ".config/git/attributes",
];

/// What only the agent's commands lose on macOS: starting apps and steering
/// them (they run outside the sandbox), saved preferences, the clipboard, and
/// the sockets of container services and terminal sessions.
const AGENT_RULES: &str = "(deny lsopen)\n\
    (deny appleevent-send)\n\
    (deny user-preference-write)\n\
    (deny mach-lookup (global-name \"com.apple.pasteboard.1\"))\n\
    (deny network-outbound\n  (regex #\"/(docker|podman|containerd)[^/]*[.]sock$\")\n  \
    (regex #\"/tmux-[0-9]+/\"))\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Net {
    Off,
    On,
}

/// Whether this system can fence commands.
pub fn available() -> bool {
    tool().is_some()
}

#[cfg(windows)]
fn tool() -> Option<PathBuf> {
    windows::shell()
}

#[cfg(not(windows))]
fn tool() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        let p = PathBuf::from("/usr/bin/sandbox-exec");
        return p.is_file().then_some(p);
    }
    if cfg!(target_os = "linux") {
        static WORKS: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
        return WORKS
            .get_or_init(|| {
                let p = ["/usr/bin/bwrap", "/usr/local/bin/bwrap", "/bin/bwrap"]
                    .iter()
                    .map(PathBuf::from)
                    .find(|p| p.is_file())?;
                // Installed is not enough: some systems forbid the namespaces it
                // needs. It is tried once, and used only if it works.
                let ok = std::process::Command::new(&p)
                    .args(["--ro-bind", "/", "/", "--dev", "/dev", "--unshare-net", "true"])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()
                    .is_ok_and(|s| s.success());
                ok.then_some(p)
            })
            .clone();
    }
    None
}

/// What the sandbox is called on this system, for the screen.
pub fn name() -> &'static str {
    if cfg!(target_os = "macos") {
        "the macOS sandbox"
    } else if cfg!(target_os = "linux") {
        "bubblewrap"
    } else if cfg!(windows) {
        "Windows AppContainer"
    } else {
        "no sandbox"
    }
}

fn quoted(path: &str) -> String {
    format!("\"{}\"", path.replace('\\', "\\\\").replace('"', "\\\""))
}

fn temp_dirs() -> Vec<String> {
    let mut v = vec![
        "/private/tmp".to_string(),
        "/private/var/folders".to_string(),
        "/tmp".to_string(),
        "/var/tmp".to_string(),
    ];
    if let Some(t) = std::env::var_os("TMPDIR") {
        v.push(t.to_string_lossy().trim_end_matches('/').to_string());
    }
    v
}

/// A repository in the project, and the folders between it and the project's
/// top. Moving one of those aside would move the repository's settings with it.
struct Repository {
    git: PathBuf,
    above: Vec<PathBuf>,
}

/// The project's own repository, there or not, and the ones up to three
/// folders inside it.
fn repositories(roots: &[PathBuf]) -> Vec<Repository> {
    const DEEPEST: usize = 3;
    const MOST_FOLDERS: usize = 2_000;
    let mut found = Vec::new();
    let mut seen = 0;
    for root in roots {
        found.push(Repository {
            git: root.join(".git"),
            above: Vec::new(),
        });
        let mut pending = std::collections::VecDeque::from([(root.clone(), 0)]);
        while let Some((dir, depth)) = pending.pop_front() {
            for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let name = entry.file_name();
                if !entry.file_type().is_ok_and(|t| t.is_dir())
                    || [".git", "node_modules", "target", ".venv"]
                        .iter()
                        .any(|skip| name == *skip)
                {
                    continue;
                }
                seen += 1;
                if seen > MOST_FOLDERS {
                    return found;
                }
                let path = entry.path();
                if path.join(".git").symlink_metadata().is_ok() {
                    let mut above: Vec<PathBuf> = path
                        .ancestors()
                        .take_while(|p| *p != root.as_path())
                        .map(Path::to_path_buf)
                        .collect();
                    above.reverse();
                    found.push(Repository {
                        git: path.join(".git"),
                        above,
                    });
                }
                if depth + 1 < DEEPEST {
                    pending.push_back((path, depth + 1));
                }
            }
        }
    }
    found
}

/// The files that tie linked working copies to their repository.
fn worktree_links(git: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(git.join("worktrees"))
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|e| ["commondir", "config.worktree"].map(|n| e.path().join(n)))
        .filter(|p| p.exists())
        .collect()
}

/// Files git takes orders from that a repository does not hold yet. bubblewrap
/// can only close what exists, so these are looked at again after a command.
#[cfg(not(windows))]
pub fn missing_git_files(roots: &[PathBuf]) -> Vec<PathBuf> {
    repositories(roots)
        .iter()
        .filter(|r| r.git.is_dir())
        .flat_map(|r| ["hooks", "config.worktree", "commondir"].map(|n| r.git.join(n)))
        .filter(|p| p.symlink_metadata().is_err())
        .collect()
}

/// Puts aside each of `missing` that a command has created since, so git does
/// not follow it. Returns the names of the ones put aside.
#[cfg(not(windows))]
pub fn put_aside(missing: &[PathBuf]) -> Vec<String> {
    let mut found = Vec::new();
    for path in missing.iter().filter(|p| p.symlink_metadata().is_ok()) {
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        let kept = (0..1000)
            .map(|n| path.with_file_name(format!("closed-by-sandbox-{n}-{name}")))
            .find(|p| p.symlink_metadata().is_err());
        if kept.is_some_and(|to| std::fs::rename(path, to).is_ok()) {
            found.push(format!(".git/{name}"));
        } else {
            found.push(format!(".git/{name} (still there: delete it before using git)"));
        }
    }
    found
}

/// `path` as a pattern that matches it and nothing else. A character that
/// could end or bend the pattern stands for any one character.
fn literal_pattern(path: &str) -> String {
    path.chars()
        .map(|c| match c {
            '/' | '-' | '_' | ' ' => c.to_string(),
            c if c.is_ascii_alphanumeric() => c.to_string(),
            '"' | '\\' | '^' | ']' | '\n' | '\r' => ".".to_string(),
            c if c.is_ascii() => format!("[{c}]"),
            _ => ".+".to_string(),
        })
        .collect()
}

/// The rules that keep a command from changing what git runs. Names match in
/// any letter case and with look-alike letters, as the file system does: only
/// these start this way in a `.git` folder.
fn git_rules(repositories: &[Repository]) -> Vec<String> {
    let mut out = Vec::new();
    for r in repositories {
        let git = r.git.to_string_lossy();
        out.push(format!("(literal {})", quoted(&git)));
        out.push(format!("(subpath {})", quoted(&format!("{git}/hooks"))));
        out.push(format!("(literal {})", quoted(&format!("{git}/config"))));
        let folder = literal_pattern(git.trim_end_matches(".git"));
        let git = format!("^{folder}[.][gG][iI][tT]");
        out.push(format!("(regex #\"{git}$\")"));
        out.push(format!(
            "(regex #\"{git}/([hH][oO][oO]|[cC][oO][nN]|[cC][oO][mM][mM][oO][nN])\")"
        ));
        out.push(format!(
            "(regex #\"{git}/[mM][oO][dD][uU][lL][eE][sS]/(.+/)?([hH][oO][oO][^/]*(/|$)|[cC][oO][nN][^/]*$|[cC][oO][mM][mM][oO][nN][^/]*$)\")"
        ));
        out.extend(
            worktree_links(&r.git)
                .iter()
                .map(|p| format!("(literal {})", quoted(&p.to_string_lossy()))),
        );
    }
    out
}

/// The home folder and the folders between it and each project or installed
/// tool. Programs that resolve a real path look at each of these by name. Private places are left
/// out, even as parents of a project.
fn parents_in_home(home: &Path, roots: &[PathBuf], closed: &[PathBuf]) -> Vec<PathBuf> {
    let read = TOOLS.iter().chain(GIT_SETTINGS);
    let tools: Vec<PathBuf> = read.map(|t| home.join(t)).filter(|t| t.exists()).collect();
    let mut out: Vec<PathBuf> = Vec::new();
    let above = roots
        .iter()
        .chain(&tools)
        .flat_map(|r| r.ancestors().skip(1).take_while(|p| p.starts_with(home)));
    for parent in std::iter::once(home).chain(above) {
        let private = PRIVATE_DIRS.iter().any(|d| parent.starts_with(home.join(d)))
            || closed.iter().any(|c| parent.starts_with(c));
        if !private && !out.iter().any(|p| p == parent) {
            out.push(parent.to_path_buf());
        }
    }
    out
}

/// The macOS profile for a command working in `root`.
pub fn macos_profile(home: &Path, roots: &[PathBuf], net: Net) -> String {
    macos_profile_with(home, roots, net, crate::denylist::closed())
}

fn macos_profile_with(home: &Path, roots: &[PathBuf], net: Net, closed: Option<&[PathBuf]>) -> String {
    let home = home.to_string_lossy();
    let home = home.trim_end_matches('/');
    let under = |rel: &str| format!("{home}/{rel}");
    let mut private: Vec<String> = PRIVATE_DIRS
        .iter()
        .map(|d| format!("(subpath {})", quoted(&under(d))))
        .collect();
    private.extend(PRIVATE_FILES.iter().map(|f| format!("(literal {})", quoted(&under(f)))));
    private.push("(subpath \"/Library/Keychains\")".into());
    private.push("(regex #\"/id_(rsa|dsa|ecdsa|ed25519)[^/]*$\")".into());

    let mut writable: Vec<String> = roots
        .iter()
        .map(|r| format!("(subpath {})", quoted(&r.to_string_lossy())))
        .collect();
    writable.extend(temp_dirs().iter().map(|t| format!("(subpath {})", quoted(t))));
    writable.extend(CACHES.iter().map(|c| format!("(subpath {})", quoted(&under(c)))));
    writable.push("(literal \"/dev/null\")".into());
    writable.push("(literal \"/dev/tty\")".into());
    writable.push("(regex #\"^/dev/(fd/|ttys|pty)\")".into());

    let mut parents = String::new();
    if let Some(closed) = closed {
        // Details of each folder itself: neither its list of names nor anything
        // inside it. The last matching rule wins, so this follows the rule that
        // closes home.
        let literals: Vec<String> = parents_in_home(Path::new(home), roots, closed)
            .iter()
            .map(|p| format!("(literal {})", quoted(&p.to_string_lossy())))
            .collect();
        // With no folder named, the rule would cover every path.
        if !literals.is_empty() {
            parents = format!("(allow file-read-metadata\n  {})\n", literals.join("\n  "));
        }
        private.extend(
            closed
                .iter()
                .map(|c| format!("(subpath {})", quoted(&c.to_string_lossy()))),
        );
        let mut readable = writable.clone();
        readable.extend(GIT_SETTINGS.iter().map(|f| format!("(literal {})", quoted(&under(f)))));
        for dir in TOOLS {
            readable.push(format!("(subpath {})", quoted(&under(dir))));
        }
        private.push(format!(
            "(require-all (subpath {}) (require-not (require-any {})))",
            quoted(home),
            readable.join(" ")
        ));
    }
    let repositories = repositories(roots);
    let mut closed = git_rules(&repositories);
    closed.extend(RUN_LATER.iter().map(|p| format!("(subpath {})", quoted(&under(p)))));
    let mut fixed: Vec<String> = Vec::new();
    for dir in repositories.iter().flat_map(|r| &r.above) {
        let rule = format!("(literal {})", quoted(&dir.to_string_lossy()));
        if !fixed.contains(&rule) {
            fixed.push(rule);
        }
    }
    let fixed = if fixed.is_empty() {
        String::new()
    } else {
        format!("(deny file-write-unlink\n  {})\n", fixed.join("\n  "))
    };
    format!(
        "(version 1)\n(allow default)\n\
         (deny file-read* file-write*\n  {})\n\
         {parents}\
         (deny file-write*\n  (require-not (require-any\n    {})))\n\
         (deny file-write*\n  {})\n{fixed}{}",
        private.join("\n  "),
        writable.join("\n    "),
        closed.join("\n  "),
        if net == Net::Off { "(deny network*)\n" } else { "" }
    )
}

/// The bubblewrap arguments for a command working in `root` (before `sh -c`).
pub fn bwrap_args(home: &Path, roots: &[PathBuf], cwd: &Path, net: Net) -> Vec<String> {
    let mut a: Vec<String> = [
        "--ro-bind",
        "/",
        "/",
        "--dev",
        "/dev",
        "--proc",
        "/proc",
        "--die-with-parent",
        "--new-session",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let mut bind = |flag: &str, p: &Path| {
        if p.exists() {
            let s = p.to_string_lossy().to_string();
            a.extend([flag.to_string(), s.clone(), s]);
        }
    };
    for t in ["/tmp", "/var/tmp"] {
        bind("--bind", Path::new(t));
    }
    for c in CACHES {
        bind("--bind", &home.join(c));
    }
    for p in RUN_LATER {
        bind("--ro-bind", &home.join(p));
    }
    for root in roots {
        bind("--bind", root);
    }
    // A folder that is a mount of its own cannot be moved aside, so neither can
    // the closed files in it. Outer folders come first.
    let repositories = repositories(roots);
    let mut held: Vec<&PathBuf> = repositories.iter().flat_map(|r| &r.above).collect();
    held.sort();
    held.dedup();
    for dir in held {
        bind("--bind", dir);
    }
    for r in &repositories {
        if !r.git.is_dir() {
            bind("--ro-bind", &r.git);
            continue;
        }
        bind("--bind", &r.git);
        for name in ["hooks", "config", "config.worktree", "commondir"] {
            bind("--ro-bind", &r.git.join(name));
        }
        for link in worktree_links(&r.git) {
            bind("--ro-bind", &link);
        }
        let mut modules = vec![(r.git.join("modules"), 0)];
        while let Some((dir, depth)) = modules.pop() {
            for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if ["hooks", "config", "config.worktree", "commondir"]
                    .iter()
                    .any(|n| entry.file_name() == *n)
                {
                    bind("--ro-bind", &path);
                } else if depth < 3 && path.is_dir() {
                    modules.push((path, depth + 1));
                }
            }
        }
    }
    for closed in crate::denylist::closed()
        .unwrap_or_default()
        .iter()
        .filter(|p| p.is_dir())
    {
        a.extend(["--tmpfs".to_string(), closed.to_string_lossy().to_string()]);
    }
    for d in PRIVATE_DIRS {
        let p = home.join(d);
        if p.is_dir() {
            a.extend(["--tmpfs".to_string(), p.to_string_lossy().to_string()]);
        }
    }
    for f in PRIVATE_FILES {
        let p = home.join(f);
        if p.is_file() {
            a.extend([
                "--ro-bind".to_string(),
                "/dev/null".to_string(),
                p.to_string_lossy().to_string(),
            ]);
        }
    }
    // Services that start programs for whoever asks, outside the sandbox.
    let mut services: Vec<PathBuf> = ["docker.sock", "podman/podman.sock", "containerd/containerd.sock"]
        .iter()
        .map(|s| Path::new("/run").join(s))
        .collect();
    for user in std::fs::read_dir("/run/user").into_iter().flatten().flatten() {
        for s in ["bus", "docker.sock", "podman/podman.sock", "systemd/private"] {
            services.push(user.path().join(s));
        }
    }
    for t in std::fs::read_dir("/tmp").into_iter().flatten().flatten() {
        if t.file_name().to_string_lossy().starts_with("tmux-") && t.path().is_dir() {
            a.extend(["--tmpfs".to_string(), t.path().to_string_lossy().to_string()]);
        }
    }
    for s in services.iter().filter(|s| s.exists()) {
        a.extend([
            "--ro-bind".to_string(),
            "/dev/null".to_string(),
            s.to_string_lossy().to_string(),
        ]);
    }
    if net == Net::Off {
        a.push("--unshare-net".into());
    }
    a.extend(["--chdir".to_string(), cwd.to_string_lossy().to_string()]);
    a
}

/// Recognize only a literal return to the current directory. This does not
/// authorize anything. Approval and sandbox checks use the original line.
#[cfg(not(windows))]
pub(crate) fn after_project_cd<'a>(line: &'a str, home: &Path, cwd: &Path) -> Option<&'a str> {
    let (target, command) = line.strip_prefix("cd ")?.split_once(" && ")?;
    if !target
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"/~._-".contains(&b))
    {
        return None;
    }
    let path = match target.strip_prefix("~/") {
        Some(relative) if !relative.starts_with('/') => home.join(relative),
        _ => PathBuf::from(target),
    };
    (target == "." || path == cwd).then_some(command)
}

// On macOS a return to the project uses its physical path, so it does not rely
// on what the profile shows of the parent folders. Keep the operand, shell
// condition and command intact.
#[cfg(not(windows))]
fn macos_line(line: &str, home: &Path, cwd: &Path) -> String {
    if after_project_cd(line, home, cwd).is_some() {
        return format!("cd -P {}", &line[3..]);
    }
    line.to_owned()
}

/// A command that runs `line` in `root` inside the sandbox, or `None` when
/// this system has none.
#[cfg(not(windows))]
pub fn command(line: &str, roots: &[PathBuf], cwd: &Path, net: Net) -> Option<tokio::process::Command> {
    command_with(line, roots, cwd, net, "")
}

/// The same for a command the agent wrote: it loses more on macOS (see
/// [`AGENT_RULES`]), and the keys HashGentic reads from the environment.
#[cfg(not(windows))]
pub fn agent_command(line: &str, roots: &[PathBuf], cwd: &Path, net: Net) -> Option<tokio::process::Command> {
    let mut c = command_with(line, roots, cwd, net, AGENT_RULES)?;
    for name in crate::keys::env_names() {
        c.env_remove(name);
    }
    Some(c)
}

#[cfg(windows)]
pub fn agent_command(line: &str, roots: &[PathBuf], cwd: &Path, net: Net) -> Option<windows::Request> {
    command(line, roots, cwd, net)
}

#[cfg(not(windows))]
fn command_with(line: &str, roots: &[PathBuf], cwd: &Path, net: Net, rules: &str) -> Option<tokio::process::Command> {
    let tool = tool()?;
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let roots: Vec<PathBuf> = roots
        .iter()
        .map(|r| r.canonicalize().unwrap_or_else(|_| r.clone()))
        .collect();
    let cwd = cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf());
    let mut c = tokio::process::Command::new(&tool);
    if cfg!(target_os = "macos") {
        c.arg("-p")
            .arg(macos_profile(&home, &roots, net) + rules)
            .args(["/bin/sh", "-c"])
            .arg(macos_line(line, &home, &cwd));
    } else {
        c.args(bwrap_args(&home, &roots, &cwd, net))
            .args(["/bin/sh", "-c", line]);
    }
    c.current_dir(&cwd);
    Some(c)
}

#[cfg(windows)]
pub fn command(line: &str, roots: &[PathBuf], cwd: &Path, net: Net) -> Option<windows::Request> {
    windows::Request::new(line, roots, cwd, net)
}

/// Whether a command looks like it needs the internet: installing packages,
/// fetching, or talking to a server.
/// The programs of a command line that reach the internet, by name, in each
/// part of the line (after `;`, `&&`, `||`, `|` and in loops). A line that
/// names a web address with no program of the list counts as `web`.
pub fn network_programs(line: &str) -> Vec<String> {
    const NET: &[&str] = &[
        "curl", "wget", "ssh", "scp", "rsync", "brew", "apt", "apt-get", "dnf", "pip", "pip3", "pipx", "uv", "gh",
        "npm", "pnpm", "yarn", "bun", "cargo", "git", "go", "http", "httpie", "aria2c",
    ];
    let l = line.to_lowercase();
    let mut out: Vec<String> = Vec::new();
    for part in l.split(['\n', ';', '|', '&', '(', ')', '`']) {
        for w in part.split_whitespace().take(6) {
            let w = w
                .trim_matches(|c| c == '"' || c == '\'')
                .rsplit('/')
                .next()
                .unwrap_or("");
            if NET.contains(&w) && !out.iter().any(|o| o == w) && wants_network(&part[part.find(w).unwrap_or(0)..]) {
                out.push(w.to_string());
            }
        }
    }
    if out.is_empty() && (l.contains("http://") || l.contains("https://")) {
        out.push("web".into());
    }
    out
}

pub fn wants_network(line: &str) -> bool {
    let l = line.to_lowercase();
    if l.contains("http://") || l.contains("https://") {
        return true;
    }
    // Each part of a chained command is judged: `cd app && pip install x` too.
    l.split(['|', ';', '&', '\n']).any(|seg| {
        let words: Vec<&str> = seg.split_whitespace().collect();
        let first = words
            .first()
            .map(|w| w.rsplit(['/', '\\']).next().unwrap_or(w).trim_end_matches(".exe"))
            .unwrap_or("");
        let second = words.get(1).copied().unwrap_or("");
        let has = |x: &str| words.contains(&x);
        matches!(
            first,
            "curl"
                | "wget"
                | "ssh"
                | "scp"
                | "rsync"
                | "brew"
                | "port"
                | "apt"
                | "apt-get"
                | "dnf"
                | "yum"
                | "pacman"
                | "zypper"
                | "snap"
                | "flatpak"
                | "winget"
                | "choco"
                | "scoop"
                | "pip"
                | "pip3"
                | "pipx"
                | "uv"
                | "uvx"
                | "npx"
                | "bunx"
                | "gem"
                | "conda"
                | "mamba"
                | "composer"
                | "gh"
                | "invoke-webrequest"
                | "iwr"
                | "invoke-restmethod"
                | "irm"
                | "start-bitstransfer"
        ) || (matches!(first, "npm" | "pnpm" | "yarn" | "bun")
            && matches!(
                second,
                "install" | "i" | "add" | "update" | "upgrade" | "publish" | "ci" | "dlx" | "create" | "init" | "x"
            ))
            || (first == "cargo" && matches!(second, "install" | "add" | "update" | "fetch" | "publish" | "search"))
            || (first == "git" && matches!(second, "clone" | "fetch" | "pull" | "push" | "submodule"))
            || (first == "go" && matches!(second, "get" | "install" | "mod"))
            || (first == "docker" && matches!(second, "pull" | "push" | "build" | "run" | "login"))
            || (first == "poetry" && matches!(second, "install" | "add" | "update" | "lock"))
            || (first == "dotnet" && matches!(second, "restore" | "add" | "tool" | "new"))
            || (matches!(first, "python" | "python3" | "py") && has("-m") && (has("pip") || has("ensurepip")))
    })
}

#[cfg(test)]
mod network_tests {
    use super::wants_network;

    #[test]
    fn installers_and_downloads_on_every_system_want_the_network() {
        for c in [
            "winget install jq",
            "choco install jq",
            "scoop install jq",
            "python3 -m pip install requests",
            "py -m pip install requests",
            "npx create-vite app",
            "gem install rails",
            "docker pull ubuntu",
            "cd app && pip install requests",
            "Invoke-WebRequest -Uri x -OutFile y",
            "port install jq",
        ] {
            assert!(wants_network(c), "{c}");
        }
        for c in ["ls -la", "cargo test", "npm test", "python3 -m unittest", "git status"] {
            assert!(!wants_network(c), "{c}");
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn network_permission_is_kept_by_program_not_by_first_word() {
        assert_eq!(
            network_programs("date; echo x; curl -s https://a.example/b | jq ."),
            vec!["curl"]
        );
        assert_eq!(
            network_programs("for r in a b; do curl -s https://x/$r; done"),
            vec!["curl"]
        );
        assert_eq!(
            network_programs("git clone https://x/y && npm install"),
            vec!["git", "npm"]
        );
        assert_eq!(network_programs("python3 fetch.py https://x"), vec!["web"]);
        assert!(network_programs("ls -la").is_empty());
    }

    use super::*;

    #[cfg(not(windows))]
    #[test]
    fn only_a_literal_cd_back_to_the_project_uses_physical_paths() {
        let line = |s| macos_line(s, Path::new("/Users/me"), Path::new("/Users/me/Desktop/H"));
        assert_eq!(line("cd ~/Desktop/H && git status"), "cd -P ~/Desktop/H && git status");
        assert_eq!(
            line("cd /Users/me/Desktop/H && pwd"),
            "cd -P /Users/me/Desktop/H && pwd"
        );
        assert_eq!(line("cd . && pwd"), "cd -P . && pwd");
        let check = |s| after_project_cd(s, Path::new("/Users/me"), Path::new("/Users/me/Desktop/H"));
        assert_eq!(
            check("cd ~/Desktop/H && git status --short"),
            Some("git status --short")
        );
        assert_eq!(
            check("cd ~/Desktop/H && python3 -m unittest"),
            Some("python3 -m unittest")
        );
        assert_eq!(check("cd ~/Desktop/H && git diff | cat"), Some("git diff | cat"));
        assert_eq!(check("cd ~/Desktop/H2 && git status"), None);
        assert_eq!(check("cd ~//Users/me/Desktop/H && git status"), None);
        for cmd in [
            "cd ~/Desktop && ls",
            "cd ../H && pwd",
            "cd ~/Desktop/H2 && pwd",
            "cd $HOME/Desktop/H && pwd",
            "cd .; echo ok",
            "git status",
        ] {
            assert_eq!(line(cmd), cmd);
        }
    }

    #[test]
    fn a_path_cannot_bend_its_pattern() {
        assert_eq!(literal_pattern("/a b/c-d_e/"), "/a b/c-d_e/");
        assert_eq!(literal_pattern("/a.b(c)[d]^\"\\"), "/a[.]b[(]c[)][[]d....");
        assert_eq!(literal_pattern("/caf\u{e9}"), "/caf.+");
    }

    #[cfg(not(windows))]
    #[test]
    fn git_files_a_command_adds_are_put_aside() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/sandbox-put-aside");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".git/hooks")).unwrap();
        let missing = missing_git_files(std::slice::from_ref(&root));
        assert_eq!(missing.len(), 2);
        assert!(put_aside(&missing).is_empty());
        std::fs::write(root.join(".git/commondir"), "elsewhere").unwrap();
        assert_eq!(put_aside(&missing), [".git/commondir"]);
        assert!(!root.join(".git/commondir").exists());
        assert!(root.join(".git/closed-by-sandbox-0-commondir").exists());
    }

    #[test]
    fn a_path_cannot_break_out_of_its_string() {
        assert_eq!(quoted(r#"a"b\c"#), r#""a\"b\\c""#);
    }

    #[test]
    fn the_profile_closes_private_places_and_opens_only_the_project_for_writing() {
        let p = macos_profile(Path::new("/Users/x"), &[PathBuf::from("/Users/x/proj")], Net::Off);
        assert!(p.contains("(subpath \"/Users/x/.ssh\")"));
        assert!(p.contains("(literal \"/Users/x/.zshrc\")"));
        assert!(p.contains("(subpath \"/Users/x/proj\")"));
        // Windows joins folder names its own way and never uses this profile.
        assert!(cfg!(windows) || p.contains("/Users/x/proj/.git/hooks"));
        assert!(p.contains("(deny network*)"));
        assert!(!macos_profile(Path::new("/Users/x"), &[PathBuf::from("/p")], Net::On).contains("network"));
    }

    #[test]
    fn the_profile_shows_the_details_of_parent_folders_and_nothing_else() {
        let profile = |home: &str, roots: &[&str]| {
            let roots: Vec<PathBuf> = roots.iter().map(PathBuf::from).collect();
            macos_profile_with(
                Path::new(home),
                &roots,
                Net::Off,
                Some(&[PathBuf::from("/Users/x/code/closed")]),
            )
        };
        let allowed = |p: &str| {
            let start = p.find("(allow file-read-metadata").expect("the rule");
            assert!(start > p.find("(deny file-read* file-write*").unwrap());
            assert_eq!(p.matches("(allow ").count(), 2, "{p}");
            let end = start + p[start..].find("(deny ").unwrap();
            p[start..end].trim_end().to_string()
        };
        assert_eq!(
            allowed(&profile(
                "/Users/x/",
                &["/Users/x/code/a/app", "/Users/x/code/b", "/Volumes/w/c"]
            )),
            "(allow file-read-metadata\n  (literal \"/Users/x\")\n  (literal \"/Users/x/code/a\")\n  \
             (literal \"/Users/x/code\"))"
        );
        // Home itself closed: no rule at all, never one that names no folder.
        let home = PathBuf::from("/Users/x");
        let p = macos_profile_with(&home, &[home.join("app")], Net::Off, Some(std::slice::from_ref(&home)));
        assert!(!p.contains("file-read-metadata"));
        // A name that only starts like home is another folder.
        assert_eq!(
            allowed(&profile("/Users/x", &["/Users/xy/code/app"])),
            "(allow file-read-metadata\n  (literal \"/Users/x\"))"
        );
        // Private places stay out, even as parents of a project.
        let p = allowed(&profile(
            "/Users/x",
            &["/Users/x/.config/gh/a/b", "/Users/x/code/closed/a/b"],
        ));
        assert_eq!(
            p,
            "(allow file-read-metadata\n  (literal \"/Users/x\")\n  (literal \"/Users/x/.config\")\n  \
             (literal \"/Users/x/code\"))"
        );
    }

    #[test]
    fn knows_commands_that_want_the_internet() {
        assert!(wants_network("npm install left-pad"));
        assert!(wants_network("git pull"));
        assert!(wants_network("curl https://example.com"));
        assert!(!wants_network("npm test"));
        assert!(!wants_network("cargo test"));
        assert!(!wants_network("git status"));
    }

    #[cfg(target_os = "macos")]
    mod on_macos {
        use super::super::*;

        fn scratch(name: &str) -> PathBuf {
            let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("target/sandbox-{name}"));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            d.canonicalize().unwrap()
        }

        async fn run(root: &Path, line: &str, net: Net) -> i32 {
            let mut c = command(line, &[root.to_path_buf()], root, net).expect("sandbox on macOS");
            c.stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            c.status().await.unwrap().code().unwrap_or(-1)
        }

        #[tokio::test]
        async fn writes_inside_the_project_and_not_outside() {
            let root = scratch("write");
            let outside = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/sandbox-outside.txt");
            let _ = std::fs::remove_file(&outside);
            assert_eq!(run(&root, "echo ok > inside.txt", Net::Off).await, 0);
            assert!(root.join("inside.txt").exists());
            assert_ne!(
                run(&root, &format!("echo no > '{}'", outside.display()), Net::Off).await,
                0
            );
            assert!(!outside.exists());
        }

        #[tokio::test]
        async fn every_allowed_folder_is_writable_and_nothing_else() {
            let a = scratch("multi-a");
            let b = scratch("multi-b");
            let outside = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/sandbox-multi-outside.txt");
            let _ = std::fs::remove_file(&outside);
            let line = format!("echo 1 > '{}/x' && echo 2 > '{}/y'", a.display(), b.display());
            let mut c = command(&line, &[a.clone(), b.clone()], &a, Net::Off).unwrap();
            assert!(c.status().await.unwrap().success());
            assert!(a.join("x").exists() && b.join("y").exists());
            let mut c = command(
                &format!("echo 3 > '{}'", outside.display()),
                &[a.clone(), b.clone()],
                &a,
                Net::Off,
            )
            .unwrap();
            assert!(!c.status().await.unwrap().success());
            assert!(!outside.exists());
        }

        #[tokio::test]
        async fn git_hooks_stay_closed() {
            let root = scratch("hooks");
            std::fs::create_dir_all(root.join(".git/hooks")).unwrap();
            assert_ne!(run(&root, "echo x > .git/hooks/pre-commit", Net::Off).await, 0);
            assert_eq!(run(&root, "echo x > .git/notes.txt", Net::Off).await, 0);
        }

        /// Runs `line` with home closed around the project, as the installed tool does.
        async fn run_in_closed_home(root: &Path, line: &str) -> (bool, String) {
            let home = PathBuf::from(std::env::var_os("HOME").unwrap());
            let closed = [home.join("no-such-private-checkout")];
            let profile = macos_profile_with(&home, &[root.to_path_buf()], Net::Off, Some(&closed));
            let out = tokio::process::Command::new("/usr/bin/sandbox-exec")
                .args(["-p", &profile, "/bin/sh", "-c", line])
                .current_dir(root)
                .stdin(std::process::Stdio::null())
                .output()
                .await
                .unwrap();
            let text = [out.stdout, out.stderr].concat();
            (out.status.success(), String::from_utf8_lossy(&text).into_owned())
        }

        #[tokio::test]
        async fn parents_of_the_project_can_be_looked_at_but_not_read() {
            let root = scratch("parents");
            let home = PathBuf::from(std::env::var_os("HOME").unwrap());
            if !root.starts_with(&home) {
                eprintln!("the checkout is outside home; skipped");
                return;
            }
            let beside = root.with_file_name("sandbox-parents-beside.txt");
            std::fs::write(&beside, "beside").unwrap();
            for parent in root.ancestors().skip(1).take_while(|p| p.starts_with(&home)) {
                let p = parent.display();
                let (ok, out) = run_in_closed_home(&root, &format!("stat '{p}'")).await;
                assert!(ok, "{out}");
                let (ok, out) = run_in_closed_home(&root, &format!("ls '{p}'")).await;
                assert!(!ok && out.contains("not permitted"), "{out}");
                let (ok, _) = run_in_closed_home(&root, &format!("touch '{p}'")).await;
                assert!(!ok);
            }
            let ssh = home.join(".ssh");
            for (cmd, path) in [("stat", &ssh), ("ls", &ssh), ("stat", &beside), ("cat", &beside)] {
                let (ok, out) = run_in_closed_home(&root, &format!("{cmd} '{}'", path.display())).await;
                assert!(!ok && out.contains("not permitted"), "{cmd}: {out}");
            }
            let _ = std::fs::remove_file(&beside);
        }

        #[tokio::test]
        async fn a_node_project_under_home_runs_its_tests() {
            let root = scratch("node");
            if !run_in_closed_home(&root, "node --version").await.0 {
                eprintln!("no Node the sandbox can start; skipped");
                return;
            }
            std::fs::write(root.join("sum.js"), "exports.sum = (a, b) => a + b;\n").unwrap();
            std::fs::write(
                root.join("sum.test.js"),
                "const { sum } = require('./sum.js');\n\
                 require('node:test')('adds', () => require('node:assert').strictEqual(sum(2, 3), 5));\n",
            )
            .unwrap();
            for line in ["node -e \"require('fs').realpathSync('.')\"", "node --test sum.test.js"] {
                let (ok, out) = run_in_closed_home(&root, line).await;
                assert!(ok, "{line}: {out}");
            }
            let (ok, out) = run_in_closed_home(
                &root,
                "node -e \"require('fs').readdirSync(require('os').homedir() + '/.ssh')\"",
            )
            .await;
            assert!(!ok && out.contains("EPERM"), "{out}");
        }

        /// Runs an agent command and returns whether it worked and what it printed.
        async fn agent(root: &Path, line: &str) -> (bool, String) {
            let mut c = agent_command(line, &[root.to_path_buf()], root, Net::Off).unwrap();
            let out = c.stdin(std::process::Stdio::null()).output().await.unwrap();
            let text = [out.stdout, out.stderr].concat();
            (out.status.success(), String::from_utf8_lossy(&text).into_owned())
        }

        /// A repository made outside the sandbox, with one commit.
        fn repository(at: &Path) {
            std::fs::create_dir_all(at).unwrap();
            for args in [
                &["init", "-q"][..],
                &["config", "user.name", "Test"],
                &["config", "user.email", "test@example.com"],
                &["config", "commit.gpgsign", "false"],
                &["commit", "-q", "--allow-empty", "-m", "start"],
            ] {
                let done = std::process::Command::new("git")
                    .args(args)
                    .current_dir(at)
                    .status()
                    .unwrap();
                assert!(done.success(), "{args:?}");
            }
        }

        #[tokio::test]
        async fn a_command_cannot_change_what_git_runs() {
            let root = scratch("git-orders");
            repository(&root);
            repository(&root.join("packages/inner"));
            for line in [
                "mv .git moved",
                "echo x >> .git/config",
                "ln .git/config linked",
                "echo elsewhere > .git/commondir",
                "echo x > .git/config.worktree",
                "echo x > .git/CommonDir",
                "mv .git/hooks .git/old",
                "echo x > .git/hooks/pre-commit",
                "echo x >> packages/inner/.git/config",
                "mv packages/inner packages/other",
                "mv packages other",
                "echo x > packages/inner/.git/commondir",
            ] {
                let (ok, out) = agent(&root, line).await;
                assert!(!ok && out.contains("not permitted"), "{line}: {out}");
            }
            // Without a hooks folder, none can be made, in any spelling of the name.
            std::fs::remove_dir_all(root.join(".git/hooks")).unwrap();
            for name in ["hooks", "HOOKS", "hoo\u{212a}s", "hook\u{17f}"] {
                assert!(!agent(&root, &format!("mkdir '.git/{name}'")).await.0, "{name}");
            }
            // Ordinary work goes on.
            for line in [
                "echo a > a.txt && git add a.txt && git commit -q -m second && git log --oneline",
                "git checkout -q -b topic && git tag v1 && git stash list && git gc -q",
                "cd packages/inner && echo b > b.txt && git add b.txt && git commit -q -m inner",
                "mkdir -p packages/new && mv packages/new packages/renamed",
            ] {
                let (ok, out) = agent(&root, line).await;
                assert!(ok, "{line}: {out}");
            }
        }

        #[tokio::test]
        async fn a_project_without_git_cannot_be_given_a_prepared_one() {
            let root = scratch("git-prepared");
            for line in [
                "mkdir evil && mv evil .git",
                "mkdir .GIT",
                "echo 'gitdir: ./evil' > .git",
                "ln -s evil .git",
            ] {
                let (ok, out) = agent(&root, line).await;
                assert!(!ok, "{line}: {out}");
            }
            assert!(root.join(".git").symlink_metadata().is_err());
        }

        #[tokio::test]
        async fn an_agent_command_cannot_start_apps_or_reach_the_clipboard() {
            let root = scratch("agent-apps");
            let app = root.join("Probe.app/Contents/MacOS");
            std::fs::create_dir_all(&app).unwrap();
            let mark = root.with_file_name("sandbox-agent-apps-started.txt");
            let _ = std::fs::remove_file(&mark);
            let script = app.join("Probe");
            std::fs::write(&script, format!("#!/bin/sh\ntouch '{}'\n", mark.display())).unwrap();
            std::process::Command::new("chmod")
                .arg("755")
                .arg(&script)
                .status()
                .unwrap();
            std::fs::write(
                root.join("Probe.app/Contents/Info.plist"),
                "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleExecutable</key><string>Probe</string>\
                 <key>CFBundleIdentifier</key><string>org.example.sandbox-probe</string>\
                 <key>CFBundlePackageType</key><string>APPL</string><key>LSBackgroundOnly</key><true/></dict></plist>",
            )
            .unwrap();
            let (ok, out) = agent(&root, "open -g ./Probe.app").await;
            assert!(!ok, "{out}");
            assert!(!agent(&root, "defaults write org.example.sandbox-probe k v").await.0);
            assert_eq!(agent(&root, "pbpaste | wc -c").await.1.trim(), "0");
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            assert!(!mark.exists());
        }

        #[tokio::test]
        async fn tools_installed_in_home_run_and_cannot_be_changed() {
            let home = scratch("home-tools");
            let root = home.join("project");
            std::fs::create_dir(&root).unwrap();
            let tool = home.join(".nvm/versions/node/v1");
            std::fs::create_dir_all(tool.join("bin")).unwrap();
            std::fs::create_dir_all(tool.join("lib")).unwrap();
            std::fs::create_dir_all(home.join(".bun/bin")).unwrap();
            std::fs::write(home.join(".nvm/private.txt"), "private").unwrap();
            std::fs::create_dir_all(home.join(".config/git")).unwrap();
            std::fs::write(home.join(".gitconfig"), "[user]\n\tname = From Home\n").unwrap();
            std::fs::write(home.join(".config/git/ignore"), "*.tmp\n").unwrap();
            std::fs::write(home.join(".config/git/credentials"), "private").unwrap();
            std::fs::write(tool.join("lib/tool.sh"), "echo tool-ran\n").unwrap();
            std::os::unix::fs::symlink("../lib/tool.sh", tool.join("bin/tool")).unwrap();
            let profile = macos_profile_with(&home, std::slice::from_ref(&root), Net::Off, Some(&[]));
            let run = |line: String| {
                let out = std::process::Command::new("/usr/bin/sandbox-exec")
                    .args(["-p", &profile, "/bin/sh", "-c", &line])
                    .env("HOME", &home)
                    .env_remove("XDG_CONFIG_HOME")
                    .current_dir(&root)
                    .output()
                    .unwrap();
                String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned()
            };
            let at = home.display();
            let out = run(format!(
                "sh '{at}/.nvm/versions/node/v1/bin/tool'; stat -f %N '{at}/.nvm'"
            ));
            assert!(out.contains("tool-ran") && !out.contains("not permitted"), "{out}");
            assert_eq!(run("git config --global user.name".into()).trim(), "From Home");
            for line in [
                format!("cat '{at}/.nvm/private.txt'"),
                format!("cat '{at}/.config/git/credentials'"),
                format!("echo x >> '{at}/.gitconfig'"),
                format!("ls '{at}/.nvm'"),
                format!("echo x > '{at}/.nvm/versions/node/v1/lib/tool.sh'"),
                format!("echo x > '{at}/.bun/bin/x'"),
                format!("mkdir -p '{at}/.gradle/init.d'"),
            ] {
                let out = run(line.clone());
                assert!(out.contains("not permitted"), "{line}: {out}");
            }
            assert_eq!(run(format!("echo x > '{at}/.bun/cache' && echo kept")).trim(), "kept");
        }

        #[tokio::test]
        async fn private_places_cannot_be_read() {
            let root = scratch("private");
            let home = std::env::var("HOME").unwrap();
            // Listing the folder is refused whether or not it exists.
            assert_ne!(
                run(
                    &root,
                    &format!("ls '{home}/.ssh' >/dev/null 2>&1 && cat '{home}/.zshrc' > /dev/null"),
                    Net::Off
                )
                .await,
                0
            );
        }
    }
}
