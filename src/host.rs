//! Which programs this computer has, found without running any.
//!
//! A model told only the system's name finds out which programs are there by
//! running one and reading the error, and a small one, told `python` is not
//! found, decides Python is not installed and goes off to install it. So the
//! instructions name the programs of a fixed list that are on the search
//! path, and a command that is not found is answered with the one that is
//! (`python3` for `python`). Names only: never a path, which could hold the
//! name of the account.

use std::sync::OnceLock;

const LOOK_FOR: &[&str] = &[
    "python3",
    "python",
    "pip3",
    "pip",
    "node",
    "npm",
    "npx",
    "pnpm",
    "yarn",
    "bun",
    "deno",
    "cargo",
    "rustc",
    "go",
    "java",
    "javac",
    "mvn",
    "gradle",
    "dotnet",
    "ruby",
    "gem",
    "php",
    "composer",
    "git",
    "make",
    "cmake",
    "gcc",
    "clang",
    "rg",
    "fd",
    "jq",
    "curl",
    "docker",
    "pytest",
    "uv",
    "poetry",
    "swift",
    "xcodebuild",
    "brew",
    "apt",
    "libreoffice",
    "soffice",
    "ffmpeg",
    "py",
    "pipx",
    "winget",
    "choco",
    "scoop",
    "port",
    "dnf",
    "pacman",
    "snap",
    "conda",
];

/// The computer's own software installers, most usual first.
const INSTALLERS: &[&str] = &[
    "brew", "port", "winget", "scoop", "choco", "apt", "dnf", "pacman", "snap",
];

/// Whether a program of this name is on the search path.
pub fn on_path(name: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|dir| {
        if cfg!(windows) {
            ["exe", "cmd", "bat"]
                .iter()
                .any(|ext| dir.join(format!("{name}.{ext}")).is_file())
        } else {
            dir.join(name).is_file()
        }
    })
}

/// The programs of the list found on the search path, looked up once.
pub fn programs() -> &'static [&'static str] {
    static FOUND: OnceLock<Vec<&'static str>> = OnceLock::new();
    FOUND.get_or_init(|| LOOK_FOR.iter().copied().filter(|p| on_path(p)).collect())
}

/// The line for the instructions.
pub fn line() -> String {
    let p = programs();
    if p.is_empty() {
        return String::new();
    }
    let mut s = format!("Programs on this computer: {}. Use these names exactly.", p.join(", "));
    let installers: Vec<&str> = INSTALLERS.iter().copied().filter(|i| p.contains(i)).collect();
    s.push_str(" Install what a task needs inside the project first (npm install, a .venv); ");
    if installers.is_empty() {
        s.push_str("this computer has no software installer, so say what the person should install.");
    } else {
        s.push_str(&format!(
            "software for the computer itself comes from {}, and the person is asked first.",
            installers.join(" or ")
        ));
    }
    s
}

/// What to say when `program` was not found: the one that is there instead.
pub fn instead_of(program: &str, found: &[&str]) -> Option<&'static str> {
    let pairs: &[(&str, &[&str])] = &[
        ("python", &["python3"]),
        ("python3", &["python"]),
        ("pip", &["pip3", "uv"]),
        ("pip3", &["pip", "uv"]),
        ("node", &["bun", "deno"]),
        ("npm", &["pnpm", "yarn", "bun"]),
        ("pytest", &["python3", "python"]),
        ("soffice", &["libreoffice"]),
        ("libreoffice", &["soffice"]),
    ];
    let (_, others) = pairs.iter().find(|(p, _)| *p == program)?;
    LOOK_FOR
        .iter()
        .copied()
        .find(|cand| others.contains(cand) && found.contains(cand))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_program_points_at_the_one_that_is_there() {
        assert_eq!(instead_of("python", &["python3", "git"]), Some("python3"));
        assert_eq!(instead_of("pip", &["uv"]), Some("uv"));
        assert_eq!(instead_of("python", &["git"]), None);
        assert_eq!(instead_of("brew", &["python3"]), None);
    }

    #[test]
    fn the_line_names_programs_without_paths() {
        let l = line();
        assert!(!l.contains('/') && !l.contains('\\'), "{l}");
    }
}
