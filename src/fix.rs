//! Fixes for the person's computer, from a fixed list.
//!
//! The model names a fix and its few arguments; HashGentic builds the exact
//! steps itself, reads the state the fix will change first so its undo is
//! real rather than guessed, and shows what will change before anything
//! runs. A fix that needs an administrator password is never run here: the
//! person is shown the command to run themselves. Every fix made is written
//! to a local change journal with its undo.

use std::time::Duration;

/// One program run with its arguments, no shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub program: String,
    pub args: Vec<String>,
}

impl Step {
    fn json(&self) -> serde_json::Value {
        serde_json::json!({ "program": self.program, "args": self.args })
    }
    fn from_json(v: &serde_json::Value) -> Option<Self> {
        Some(Step {
            program: v.get("program")?.as_str()?.to_string(),
            args: v
                .get("args")?
                .as_array()?
                .iter()
                .filter_map(|a| a.as_str().map(str::to_string))
                .collect(),
        })
    }
    fn new(program: &str, args: &[&str]) -> Self {
        Step {
            program: program.into(),
            args: args.iter().map(|a| a.to_string()).collect(),
        }
    }
    /// The step as a command line to read.
    pub fn shown(&self) -> String {
        let mut s = self.program.clone();
        for a in &self.args {
            if a.contains(char::is_whitespace) || a.is_empty() {
                s.push_str(&format!(" \"{a}\""));
            } else {
                s.push(' ');
                s.push_str(a);
            }
        }
        s
    }
}

/// A fix ready to show and, with a yes, to make.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub recipe: String,
    pub change: String,
    pub steps: Vec<Step>,
    /// Needs an administrator password: the person runs `admin_command`.
    pub admin: bool,
    pub admin_command: String,
    pub undo: Vec<Step>,
    pub undo_said: String,
    pub risk: &'static str,
}

impl Plan {
    /// What will change and how to undo it, for the person to read first.
    pub fn preview(&self, why: &str) -> String {
        let command = if self.admin {
            self.admin_command.clone()
        } else {
            self.steps.iter().map(Step::shown).collect::<Vec<_>>().join("  then  ")
        };
        let mut s = format!("Change:   {}\n", self.change);
        if !why.trim().is_empty() {
            s.push_str(&format!("Why:      {}\n", why.trim()));
        }
        s.push_str(&format!("Command:  {command}\n"));
        s.push_str(&format!(
            "Admin:    {}\n",
            if self.admin {
                "yes: you run it yourself, in another terminal window"
            } else {
                "no"
            }
        ));
        s.push_str(&format!("Undo:     {}\n", self.undo_said));
        s.push_str(&format!("Risk:     {}", self.risk));
        s
    }
}

/// The fixes, with what each takes.
pub const RECIPES: &[(&str, &str)] = &[
    ("flush_dns", "clear the name lookup cache"),
    ("renew_address", "ask the router for a new network address"),
    ("quit_app", "quit an app that is stuck (app)"),
    ("restart_app", "quit an app and open it again (app)"),
    ("clear_print_queue", "cancel stuck print jobs"),
    (
        "set_dns",
        "use other name servers (servers, like 1.1.1.1 8.8.8.8; service, default Wi-Fi)",
    ),
    (
        "disable_startup_item",
        "stop one of your own items from starting at login (item)",
    ),
];

/// The arguments a fix may take.
#[derive(Clone, Debug, Default)]
pub struct Args {
    pub app: String,
    pub servers: String,
    pub service: String,
    pub item: String,
}

/// A plain name: letters, digits, spaces, dots, dashes, underscores.
fn plain(s: &str, what: &str) -> Result<String, String> {
    let s = s.trim();
    if s.is_empty() {
        return Err(format!("this fix needs {what}"));
    }
    if s.len() > 80 || !s.chars().all(|c| c.is_alphanumeric() || " ._-".contains(c)) {
        return Err(format!(
            "{what} may hold only letters, digits, spaces, dots, dashes and underscores"
        ));
    }
    Ok(s.to_string())
}

async fn read(program: &str, args: &[&str]) -> String {
    let mut c = tokio::process::Command::new(program);
    c.args(args).stdin(std::process::Stdio::null()).kill_on_drop(true);
    match tokio::time::timeout(Duration::from_secs(15), c.output()).await {
        Ok(Ok(o)) => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => String::new(),
    }
}

/// The fix `recipe` planned for this computer, with its undo read from the
/// state it will change.
pub async fn plan(recipe: &str, a: &Args) -> Result<Plan, String> {
    let none = |said: &str| (Vec::new(), said.to_string());
    let mac = cfg!(target_os = "macos");
    let win = cfg!(windows);
    let p = match recipe {
        "flush_dns" => {
            let (undo, undo_said) = none("nothing to undo: the cache fills again by itself");
            if mac {
                Plan {
                    recipe: recipe.into(),
                    change: "clear the name lookup cache".into(),
                    steps: vec![],
                    admin: true,
                    admin_command: "sudo dscacheutil -flushcache; sudo killall -HUP mDNSResponder".into(),
                    undo,
                    undo_said,
                    risk: "very low",
                }
            } else if win {
                Plan {
                    recipe: recipe.into(),
                    change: "clear the name lookup cache".into(),
                    steps: vec![Step::new("ipconfig", &["/flushdns"])],
                    admin: false,
                    admin_command: String::new(),
                    undo,
                    undo_said,
                    risk: "very low",
                }
            } else {
                Plan {
                    recipe: recipe.into(),
                    change: "clear the name lookup cache".into(),
                    steps: vec![],
                    admin: true,
                    admin_command: "sudo resolvectl flush-caches".into(),
                    undo,
                    undo_said,
                    risk: "very low",
                }
            }
        }
        "renew_address" => {
            let (undo, undo_said) = none("nothing to undo: the router gives an address as before");
            let (steps, admin, admin_command) = if mac {
                (vec![], true, "sudo ipconfig set en0 DHCP".to_string())
            } else if win {
                (vec![Step::new("ipconfig", &["/renew"])], false, String::new())
            } else {
                (vec![], true, "sudo dhclient -r && sudo dhclient".to_string())
            };
            Plan {
                recipe: recipe.into(),
                change: "ask the router for a new network address (the connection drops for a few seconds)".into(),
                steps,
                admin,
                admin_command,
                undo,
                undo_said,
                risk: "low: a few seconds offline",
            }
        }
        "quit_app" | "restart_app" => {
            let app = plain(&a.app, "the app's name")?;
            let quit = if mac {
                Step::new("osascript", &["-e", &format!("quit app \"{app}\"")])
            } else if win {
                Step::new(
                    "powershell",
                    &[
                        "-NoProfile",
                        "-NonInteractive",
                        "-Command",
                        &format!("Stop-Process -Name '{app}'"),
                    ],
                )
            } else {
                Step::new("pkill", &["-x", &app])
            };
            let open = if mac {
                Some(Step::new("open", &["-a", &app]))
            } else {
                None
            };
            let restart = recipe == "restart_app";
            if restart && open.is_none() {
                return Err(
                    "restarting an app is offered on a Mac only; quit it here and open it again yourself".into(),
                );
            }
            let mut steps = vec![quit];
            if restart {
                steps.extend(open.clone());
            }
            let (undo, undo_said) = if restart {
                none("nothing to undo: the app is running again")
            } else {
                match open {
                    Some(o) => (vec![o.clone()], o.shown()),
                    None => none("open the app again yourself"),
                }
            };
            Plan {
                recipe: recipe.into(),
                change: if restart {
                    format!("quit {app} and open it again")
                } else {
                    format!("quit {app}")
                },
                steps,
                admin: false,
                admin_command: String::new(),
                undo,
                undo_said,
                risk: "low: unsaved work in that app may be lost if it cannot save on quit",
            }
        }
        "clear_print_queue" => {
            let jobs = read("lpstat", &["-o"]).await;
            let (undo, undo_said) = none("cancelled jobs are not restored: print them again");
            if win {
                Plan {
                    recipe: recipe.into(),
                    change: "stop the print service, clear its waiting jobs and start it again".into(),
                    steps: vec![],
                    admin: true,
                    admin_command:
                        "net stop spooler && del /Q %systemroot%\\System32\\spool\\PRINTERS\\* && net start spooler"
                            .into(),
                    undo,
                    undo_said,
                    risk: "low: every waiting print job is cancelled",
                }
            } else {
                Plan {
                    recipe: recipe.into(),
                    change: format!(
                        "cancel the waiting print jobs{}",
                        if jobs.trim().is_empty() {
                            " (none are waiting now)".to_string()
                        } else {
                            format!(": {}", jobs.lines().count())
                        }
                    ),
                    steps: vec![Step::new("cancel", &["-a"])],
                    admin: false,
                    admin_command: String::new(),
                    undo,
                    undo_said,
                    risk: "low: every waiting print job is cancelled",
                }
            }
        }
        "set_dns" => {
            let servers: Vec<String> = a
                .servers
                .split([' ', ','])
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
            if servers.is_empty() || servers.len() > 4 || servers.iter().any(|s| s.parse::<std::net::IpAddr>().is_err())
            {
                return Err("servers must be one to four addresses, like 1.1.1.1 8.8.8.8".into());
            }
            let service = if a.service.trim().is_empty() {
                "Wi-Fi".to_string()
            } else {
                plain(&a.service, "the network service")?
            };
            let list = servers.join(" ");
            if mac {
                let now = read("networksetup", &["-getdnsservers", &service]).await;
                let before: Vec<&str> = now
                    .lines()
                    .map(str::trim)
                    .filter(|l| l.parse::<std::net::IpAddr>().is_ok())
                    .collect();
                let back = if before.is_empty() {
                    "Empty".to_string()
                } else {
                    before.join(" ")
                };
                Plan {
                    recipe: recipe.into(),
                    change: format!("use the name servers {list} for {service}"),
                    steps: vec![],
                    admin: true,
                    admin_command: format!("sudo networksetup -setdnsservers \"{service}\" {list}"),
                    undo: vec![],
                    undo_said: format!("sudo networksetup -setdnsservers \"{service}\" {back}   (read just now)"),
                    risk: "low: some work or school networks need their own name servers",
                }
            } else if win {
                let now = read(
                    "powershell",
                    &[
                        "-NoProfile",
                        "-NonInteractive",
                        "-Command",
                        &format!("(Get-DnsClientServerAddress -InterfaceAlias '{service}' -AddressFamily IPv4).ServerAddresses -join ','"),
                    ],
                )
                .await;
                let back = if now.trim().is_empty() {
                    format!("Set-DnsClientServerAddress -InterfaceAlias '{service}' -ResetServerAddresses")
                } else {
                    format!(
                        "Set-DnsClientServerAddress -InterfaceAlias '{service}' -ServerAddresses {}",
                        now.trim()
                    )
                };
                Plan {
                    recipe: recipe.into(),
                    change: format!("use the name servers {list} for {service}"),
                    steps: vec![],
                    admin: true,
                    admin_command: format!(
                        "Set-DnsClientServerAddress -InterfaceAlias '{service}' -ServerAddresses {}",
                        servers.join(",")
                    ),
                    undo: vec![],
                    undo_said: format!("{back}   (read just now; in an administrator PowerShell)"),
                    risk: "low: some work or school networks need their own name servers",
                }
            } else {
                Plan {
                    recipe: recipe.into(),
                    change: format!("use the name servers {list} for the connection {service}"),
                    steps: vec![],
                    admin: true,
                    admin_command: format!(
                        "sudo nmcli connection modify \"{service}\" ipv4.dns \"{list}\" && sudo nmcli connection up \"{service}\""
                    ),
                    undo: vec![],
                    undo_said: format!(
                        "sudo nmcli connection modify \"{service}\" ipv4.dns \"\" && sudo nmcli connection up \"{service}\""
                    ),
                    risk: "low: some work or school networks need their own name servers",
                }
            }
        }
        "disable_startup_item" => {
            let item = plain(&a.item, "the item's name")?;
            if mac {
                let home = crate::ui::home_dir().ok_or("no home folder")?;
                let dir = home.join("Library/LaunchAgents");
                let name = if item.ends_with(".plist") {
                    item.clone()
                } else {
                    format!("{item}.plist")
                };
                let from = dir.join(&name);
                if !from.exists() {
                    return Err(format!(
                        "{name} is not one of your own start-up items (~/Library/LaunchAgents); items for every user need an administrator, so turn those off in System Settings, General, Login Items"
                    ));
                }
                let off_dir = home.join("Library/LaunchAgents (turned off by HashGentic)");
                let to = off_dir.join(&name);
                let uid = read("id", &["-u"]).await.trim().to_string();
                let domain = format!("gui/{uid}");
                let from_s = from.to_string_lossy().to_string();
                let to_s = to.to_string_lossy().to_string();
                let off_s = off_dir.to_string_lossy().to_string();
                Plan {
                    recipe: recipe.into(),
                    change: format!("stop {name} from starting at login, and move it aside"),
                    steps: vec![
                        Step::new("launchctl", &["bootout", &domain, &from_s]),
                        Step::new("mkdir", &["-p", &off_s]),
                        Step::new("mv", &[&from_s, &to_s]),
                    ],
                    admin: false,
                    admin_command: String::new(),
                    undo: vec![
                        Step::new("mv", &[&to_s, &from_s]),
                        Step::new("launchctl", &["bootstrap", &domain, &from_s]),
                    ],
                    undo_said: "move it back to ~/Library/LaunchAgents and load it again (undo_fix does it)"
                        .to_string(),
                    risk: "low: the app it belongs to may stop updating itself or start later",
                }
            } else if win {
                return Err("on Windows, turn start-up apps off in Settings, Apps, Startup".into());
            } else {
                Plan {
                    recipe: recipe.into(),
                    change: format!("stop the service {item} from starting at login"),
                    steps: vec![Step::new("systemctl", &["--user", "disable", "--now", &item])],
                    admin: false,
                    admin_command: String::new(),
                    undo: vec![Step::new("systemctl", &["--user", "enable", "--now", &item])],
                    undo_said: format!("systemctl --user enable --now {item}"),
                    risk: "low: what it does stops until it is turned on again",
                }
            }
        }
        other => {
            return Err(format!(
                "unknown fix {other}: one of {}",
                RECIPES.iter().map(|r| r.0).collect::<Vec<_>>().join(", ")
            ))
        }
    };
    Ok(p)
}

/// Runs `steps` in order, stopping at the first that fails. What each said, and the last code.
pub async fn run_steps(steps: &[Step]) -> (String, i32) {
    run_timed_steps(steps, 60).await
}

pub(crate) async fn run_timed_steps(steps: &[Step], seconds: u64) -> (String, i32) {
    let mut out = String::new();
    let mut code = 0;
    for s in steps {
        let mut c = tokio::process::Command::new(&s.program);
        c.args(&s.args).stdin(std::process::Stdio::null()).kill_on_drop(true);
        match tokio::time::timeout(Duration::from_secs(seconds), c.output()).await {
            Ok(Ok(o)) => {
                code = o.status.code().unwrap_or(1);
                out.push_str(&format!("$ {}\n", s.shown()));
                out.push_str(&String::from_utf8_lossy(&o.stdout));
                out.push_str(&String::from_utf8_lossy(&o.stderr));
            }
            Ok(Err(e)) => {
                code = 127;
                out.push_str(&format!("$ {}\n{e}\n", s.shown()));
            }
            Err(_) => {
                code = 124;
                out.push_str(&format!("$ {}\nstopped after {seconds} s\n", s.shown()));
            }
        }
        if code != 0 {
            break;
        }
    }
    (out, code)
}

/// One change made, as the journal keeps it.
#[derive(Clone, Debug)]
pub struct Entry {
    pub when: u64,
    pub recipe: String,
    pub change: String,
    pub done: Vec<Step>,
    pub undo: Vec<Step>,
    pub undo_said: String,
    pub undone: bool,
}

impl Entry {
    fn json(&self) -> String {
        serde_json::json!({
            "when": self.when,
            "recipe": self.recipe,
            "change": self.change,
            "done": self.done.iter().map(Step::json).collect::<Vec<_>>(),
            "undo": self.undo.iter().map(Step::json).collect::<Vec<_>>(),
            "undo_said": self.undo_said,
            "undone": self.undone,
        })
        .to_string()
    }
    fn from_json(line: &str) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_str(line).ok()?;
        let steps = |k: &str| -> Vec<Step> {
            v.get(k)
                .and_then(|a| a.as_array())
                .map(|a| a.iter().filter_map(Step::from_json).collect())
                .unwrap_or_default()
        };
        Some(Entry {
            when: v.get("when")?.as_u64()?,
            recipe: v.get("recipe")?.as_str()?.to_string(),
            change: v.get("change")?.as_str()?.to_string(),
            done: steps("done"),
            undo: steps("undo"),
            undo_said: v.get("undo_said").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            undone: v.get("undone").and_then(|x| x.as_bool()).unwrap_or(false),
        })
    }
}

fn journal_path() -> std::path::PathBuf {
    crate::settings::home().join("changes.jsonl")
}

/// Adds a change to the local journal.
pub fn journal(plan: &Plan) {
    journal_in(&journal_path(), plan)
}

fn journal_in(path: &std::path::Path, plan: &Plan) {
    let e = Entry {
        when: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        recipe: plan.recipe.clone(),
        change: plan.change.clone(),
        done: plan.steps.clone(),
        undo: plan.undo.clone(),
        undo_said: plan.undo_said.clone(),
        undone: false,
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{}", e.json());
    }
}

/// The journal's changes, oldest first.
pub fn entries() -> Vec<Entry> {
    entries_in(&journal_path())
}

fn entries_in(path: &std::path::Path) -> Vec<Entry> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(Entry::from_json)
        .collect()
}

/// Marks the newest change that is not undone yet as undone, and returns it.
pub fn take_last_undo() -> Option<Entry> {
    take_last_undo_in(&journal_path())
}

fn take_last_undo_in(path: &std::path::Path) -> Option<Entry> {
    let mut all = entries_in(path);
    let i = all.iter().rposition(|e| !e.undone && !e.undo.is_empty())?;
    all[i].undone = true;
    let text: String = all.iter().map(|e| e.json() + "\n").collect();
    let _ = std::fs::write(path, text);
    Some(all[i].clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preview_says_what_changes_and_how_to_undo_it() {
        let p = Plan {
            recipe: "quit_app".into(),
            change: "quit Example".into(),
            steps: vec![Step::new("osascript", &["-e", "quit app \"Example\""])],
            admin: false,
            admin_command: String::new(),
            undo: vec![Step::new("open", &["-a", "Example"])],
            undo_said: "open -a Example".into(),
            risk: "low",
        };
        let s = p.preview("it stopped answering");
        assert!(s.contains("Change:   quit Example"), "{s}");
        assert!(s.contains("Why:      it stopped answering"), "{s}");
        assert!(s.contains("Command:  osascript -e \"quit app \"Example\"\""), "{s}");
        assert!(
            s.contains("Admin:    no") && s.contains("Undo:     open -a Example"),
            "{s}"
        );
    }

    #[tokio::test]
    async fn fixes_check_their_arguments() {
        let bad = Args {
            app: "x; rm -rf ~".into(),
            ..Default::default()
        };
        assert!(plan("quit_app", &bad).await.is_err());
        let dns = Args {
            servers: "1.1.1.1 not-an-address".into(),
            ..Default::default()
        };
        assert!(plan("set_dns", &dns).await.is_err());
        assert!(plan("format_disk", &Args::default()).await.is_err());
        let ok = Args {
            app: "Example App".into(),
            ..Default::default()
        };
        let p = plan("quit_app", &ok).await.unwrap();
        assert!(!p.admin && !p.steps.is_empty());
    }

    #[tokio::test]
    async fn a_fix_runs_is_journalled_and_undoes_once() {
        if cfg!(windows) {
            return;
        }
        let dir = std::env::temp_dir().join(format!("hg-journal-{}", std::process::id()));
        let path = dir.join("changes.jsonl");
        let p = Plan {
            recipe: "test".into(),
            change: "a harmless step".into(),
            steps: vec![Step::new("true", &[])],
            admin: false,
            admin_command: String::new(),
            undo: vec![Step::new("true", &[])],
            undo_said: "true".into(),
            risk: "none",
        };
        let (_, code) = run_steps(&p.steps).await;
        assert_eq!(code, 0);
        journal_in(&path, &p);
        let all = entries_in(&path);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].done, p.steps);
        let undo = take_last_undo_in(&path).expect("one to undo");
        assert_eq!(undo.change, "a harmless step");
        assert!(take_last_undo_in(&path).is_none(), "undone only once");
        let (_, failed) = run_steps(&[Step::new("false", &[]), Step::new("true", &[])]).await;
        assert_ne!(failed, 0, "a failed step stops the fix");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn admin_fixes_are_handed_over_not_run() {
        if cfg!(windows) {
            return;
        }
        let p = plan("flush_dns", &Args::default()).await.unwrap();
        assert!(p.admin && p.steps.is_empty() && p.admin_command.contains("sudo"));
    }
}
