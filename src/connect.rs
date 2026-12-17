//! Talking to televisions and streamers on the home network.
//!
//! Each kind of device has its own small set of actions that HashGentic
//! builds itself: the model names the device, the action and a value, never a
//! request or a command line. Only addresses of the home network are reached,
//! and only the port that kind of device listens on. Reading what a device
//! says needs no question; remote keys and opening apps are asked about once
//! a session for each device; anything that changes the device (power off,
//! restart) is asked about every time below god mode.

use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

/// How much an action does, which decides whether the person is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    /// Reads what the device says.
    Read,
    /// Presses a remote key or opens an app.
    Remote,
    /// Changes the device: power, restart, pairing.
    Change,
}

/// The kinds of device and what each can do.
pub const KINDS: &[(&str, &str)] = &[
    ("roku", "Roku: info, apps, playing, key (Home, Back, Select, Up, Down, Left, Right, Play, Rev, Fwd, VolumeUp, VolumeDown, VolumeMute, PowerOff, PowerOn, InputHDMI1-4), launch (app id from apps)"),
    ("cast", "Chromecast or Google TV: info"),
    ("lg", "LG webOS TV: pair (accept on the TV screen), info, software, apps, playing, launch (app id), notify (a short message), key (volumeup, volumedown, mute, unmute, play, pause, stop, poweroff)"),
    ("samsung", "Samsung TV: pair (allow on the TV screen), info, apps, launch (app id), key (home, back, select, up, down, left, right, play, pause, volumeup, volumedown, volumemute, source, power)"),
    ("apple", "Apple TV through pyatv: pair then pair_pin (the PIN on the TV), info, playing, power, apps, launch (app id), key (up, down, left, right, select, menu, home, play, pause, play_pause, next, previous, volume_up, volume_down, poweroff, poweron)"),
    ("android", "Android TV or Google TV through adb: pair (value: port and code shown on the TV), connect (value: port), info, apps, key (Home, Back, Select, Up, Down, Left, Right, Play, VolumeUp, VolumeDown, VolumeMute, Power), launch (app package), reboot"),
];

/// A home-network address: private or link-local IPv4, never this computer.
pub fn home_address(host: &str) -> Result<Ipv4Addr, String> {
    let ip: Ipv4Addr = host
        .trim()
        .parse()
        .map_err(|_| format!("{host} is not an address like 192.0.2.10: use discover_devices to find it"))?;
    if !(ip.is_private() || ip.is_link_local()) || ip.is_loopback() {
        return Err(format!(
            "{ip} is not on the home network; devices are reached on the home network only"
        ));
    }
    Ok(ip)
}

/// What an action weighs, by device kind and action.
pub fn weight(kind: &str, action: &str, value: &str) -> Weight {
    match (kind, action) {
        (_, "info" | "apps" | "playing" | "software") => Weight::Read,
        (_, "reboot" | "pair" | "pair_pin") => Weight::Change,
        (_, "power") => Weight::Read,
        (_, "key") if matches!(value.to_lowercase().as_str(), "poweroff" | "power" | "poweron") => Weight::Change,
        (_, "notify") => Weight::Remote,
        _ => Weight::Remote,
    }
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
        .expect("http client")
}

/// The text between `<tag>` and `</tag>`.
fn tag<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let i = xml.find(&open)? + open.len();
    let j = xml[i..].find(&format!("</{tag}>"))? + i;
    Some(xml[i..j].trim())
}

const ROKU_KEYS: &[&str] = &[
    "Home",
    "Back",
    "Select",
    "Up",
    "Down",
    "Left",
    "Right",
    "Play",
    "Rev",
    "Fwd",
    "InstantReplay",
    "Info",
    "VolumeUp",
    "VolumeDown",
    "VolumeMute",
    "PowerOff",
    "PowerOn",
    "InputHDMI1",
    "InputHDMI2",
    "InputHDMI3",
    "InputHDMI4",
    "InputTuner",
    "InputAV1",
];

/// One action on a Roku, over its control port.
pub async fn roku(ip: Ipv4Addr, action: &str, value: &str) -> Result<String, String> {
    let base = format!("http://{ip}:8060");
    let c = client();
    let refused = |code: u16| {
        if code == 403 {
            "the Roku refused: on the Roku, Settings, System, Advanced system settings, Control by mobile apps, set Network access to Enabled".to_string()
        } else {
            format!("the Roku answered {code}")
        }
    };
    let get = |path: String| {
        let c = c.clone();
        async move {
            let r = c
                .get(path)
                .send()
                .await
                .map_err(|e| format!("the Roku did not answer: {e}"))?;
            let code = r.status().as_u16();
            let t = r.text().await.map_err(|e| e.to_string())?;
            Ok::<(u16, String), String>((code, t))
        }
    };
    match action {
        "info" => {
            let (code, x) = get(format!("{base}/query/device-info")).await?;
            if code != 200 {
                return Err(refused(code));
            }
            let fields = [
                ("name", "user-device-name"),
                ("model", "model-name"),
                ("software", "software-version"),
                ("power", "power-mode"),
                ("network", "network-type"),
                ("signal", "wifi-signal"),
                ("up for (s)", "uptime"),
                ("is a TV", "is-tv"),
            ];
            let mut out = String::new();
            for (label, t) in fields {
                if let Some(v) = tag(&x, t) {
                    out.push_str(&format!("{label}: {v}\n"));
                }
            }
            Ok(out)
        }
        "apps" => {
            let (code, x) = get(format!("{base}/query/apps")).await?;
            if code != 200 {
                return Err(refused(code));
            }
            let mut out = String::new();
            for part in x.split("<app ").skip(1) {
                let id = part
                    .split("id=\"")
                    .nth(1)
                    .and_then(|s| s.split('"').next())
                    .unwrap_or("");
                let name = part.split('>').nth(1).and_then(|s| s.split('<').next()).unwrap_or("");
                out.push_str(&format!("{id}  {name}\n"));
            }
            Ok(out)
        }
        "playing" => {
            let (code, x) = get(format!("{base}/query/active-app")).await?;
            if code != 200 {
                return Err(refused(code));
            }
            Ok(tag(&x, "app")
                .map(|a| format!("now open: {a}"))
                .unwrap_or_else(|| "the home screen".into()))
        }
        "key" | "launch" => {
            let path = if action == "key" {
                let key = ROKU_KEYS
                    .iter()
                    .find(|k| k.eq_ignore_ascii_case(value.trim()))
                    .ok_or_else(|| format!("a Roku key is one of {}", ROKU_KEYS.join(", ")))?;
                format!("{base}/keypress/{key}")
            } else {
                let id = value.trim();
                if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    return Err("launch takes an app id from apps".into());
                }
                format!("{base}/launch/{id}")
            };
            let r = c
                .post(path)
                .send()
                .await
                .map_err(|e| format!("the Roku did not answer: {e}"))?;
            let code = r.status().as_u16();
            if (200..300).contains(&code) {
                Ok(format!("done ({action} {value})"))
            } else {
                Err(refused(code))
            }
        }
        other => Err(format!(
            "a Roku does not do {other}: info, apps, playing, key or launch"
        )),
    }
}

/// What a Chromecast or Google TV says about itself.
pub async fn cast(ip: Ipv4Addr, action: &str) -> Result<String, String> {
    if action != "info" {
        return Err("a Cast device answers info only; playing media is done from the phone or app that casts".into());
    }
    let r = client()
        .get(format!("http://{ip}:8008/setup/eureka_info?options=detail"))
        .send()
        .await
        .map_err(|e| format!("the device did not answer: {e}"))?;
    let code = r.status().as_u16();
    if code != 200 {
        return Err(format!(
            "the device answered {code}: newer ones keep their details private"
        ));
    }
    let v: serde_json::Value = r.json().await.map_err(|e| e.to_string())?;
    let mut out = String::new();
    for (label, key) in [
        ("name", "name"),
        ("software", "build_version"),
        ("cast version", "cast_build_revision"),
        ("up for (s)", "uptime"),
        ("signal", "signal_level"),
        ("connected", "connected"),
    ] {
        if let Some(x) = v.get(key) {
            out.push_str(&format!("{label}: {x}\n"));
        }
    }
    Ok(out)
}

/// Whether Android's adb is on this computer.
pub async fn has_adb() -> bool {
    tokio::process::Command::new("adb")
        .arg("version")
        .stdin(std::process::Stdio::null())
        .output()
        .await
        .is_ok_and(|o| o.status.success())
}

const ANDROID_KEYS: &[(&str, &str)] = &[
    ("home", "KEYCODE_HOME"),
    ("back", "KEYCODE_BACK"),
    ("select", "KEYCODE_DPAD_CENTER"),
    ("up", "KEYCODE_DPAD_UP"),
    ("down", "KEYCODE_DPAD_DOWN"),
    ("left", "KEYCODE_DPAD_LEFT"),
    ("right", "KEYCODE_DPAD_RIGHT"),
    ("play", "KEYCODE_MEDIA_PLAY_PAUSE"),
    ("volumeup", "KEYCODE_VOLUME_UP"),
    ("volumedown", "KEYCODE_VOLUME_DOWN"),
    ("volumemute", "KEYCODE_VOLUME_MUTE"),
    ("power", "KEYCODE_POWER"),
];

async fn adb(args: &[&str]) -> (String, bool) {
    let mut c = tokio::process::Command::new("adb");
    c.args(args).stdin(std::process::Stdio::null()).kill_on_drop(true);
    match tokio::time::timeout(Duration::from_secs(30), c.output()).await {
        Ok(Ok(o)) => {
            let mut s = String::from_utf8_lossy(&o.stdout).into_owned();
            s.push_str(&String::from_utf8_lossy(&o.stderr));
            (s, o.status.success())
        }
        Ok(Err(e)) => (format!("adb could not start: {e}"), false),
        Err(_) => ("adb took too long and was stopped".into(), false),
    }
}

/// One action on an Android TV through adb. `port`: the device's adb port.
pub async fn android(ip: Ipv4Addr, port: u16, action: &str, value: &str) -> Result<String, String> {
    if !has_adb().await {
        return Err("adb, Android's tool for this, is not on this computer: offer install_tool with tool adb".into());
    }
    let target = format!("{ip}:{port}");
    let shell = |cmd: Vec<String>| {
        let target = target.clone();
        async move {
            let mut args = vec!["-s".to_string(), target, "shell".to_string()];
            args.extend(cmd);
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            adb(&refs).await
        }
    };
    let (out, ok) = match action {
        "pair" => {
            let mut it = value.split_whitespace();
            let (Some(p), Some(code)) = (it.next(), it.next()) else {
                return Err("pair takes the pairing port and the code the TV shows, like: 37123 482911".into());
            };
            if p.parse::<u16>().is_err() || !code.chars().all(|c| c.is_ascii_digit()) {
                return Err("pair takes a port number and a code of digits".into());
            }
            adb(&["pair", &format!("{ip}:{p}"), code]).await
        }
        "connect" => adb(&["connect", &target]).await,
        "info" => {
            let (m, ok) = shell(vec!["getprop".into(), "ro.product.model".into()]).await;
            if !ok {
                return Err(format!(
                    "{}\nConnect first (connect), after pairing (pair) if the TV asks for a code.",
                    m.trim()
                ));
            }
            let (v, _) = shell(vec!["getprop".into(), "ro.build.version.release".into()]).await;
            let (d, _) = shell(vec!["df".into(), "-h".into(), "/data".into()]).await;
            (
                format!("model: {}\nAndroid: {}\nstorage:\n{}", m.trim(), v.trim(), d.trim()),
                true,
            )
        }
        "apps" => shell(vec!["pm".into(), "list".into(), "packages".into(), "-3".into()]).await,
        "key" => {
            let code = ANDROID_KEYS
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(value.trim()))
                .map(|(_, c)| *c)
                .ok_or_else(|| {
                    format!(
                        "a key is one of {}",
                        ANDROID_KEYS.iter().map(|k| k.0).collect::<Vec<_>>().join(", ")
                    )
                })?;
            shell(vec!["input".into(), "keyevent".into(), code.into()]).await
        }
        "launch" => {
            let pkg = value.trim();
            if pkg.is_empty() || !pkg.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_') {
                return Err("launch takes an app package from apps, like com.example.app".into());
            }
            shell(vec![
                "monkey".into(),
                "-p".into(),
                pkg.into(),
                "-c".into(),
                "android.intent.category.LEANBACK_LAUNCHER".into(),
                "1".into(),
            ])
            .await
        }
        "reboot" => adb(&["-s", &target, "reboot"]).await,
        other => return Err(format!("an Android TV does not do {other} here")),
    };
    if ok {
        Ok(out)
    } else {
        Err(out.trim().to_string())
    }
}

/// The install of a helper tool on this system, when known: its commands in
/// order, and whether it needs an administrator (then the person runs it).
pub fn install_plan(tool: &str) -> Option<(Vec<Vec<String>>, bool)> {
    let line = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
    let mac = cfg!(target_os = "macos");
    match tool {
        "browser" if mac && crate::host::on_path("brew") => {
            Some((vec![line("brew install --cask google-chrome")], false))
        }
        "browser" if cfg!(windows) && crate::host::on_path("winget") => Some((
            vec![line("winget install --id Google.Chrome -e --source winget")],
            false,
        )),
        "browser" if cfg!(target_os = "linux") && crate::host::on_path("apt") => {
            let ubuntu = std::fs::read_to_string("/etc/os-release")
                .is_ok_and(|s| s.lines().any(|l| matches!(l, "ID=ubuntu" | "ID=\"ubuntu\"")));
            Some((
                vec![line(if ubuntu {
                    "sudo apt install chromium-browser"
                } else {
                    "sudo apt install chromium"
                })],
                true,
            ))
        }
        "browser" if cfg!(target_os = "linux") && crate::host::on_path("dnf") => {
            Some((vec![line("sudo dnf install chromium")], true))
        }
        "browser" if cfg!(target_os = "linux") && crate::host::on_path("pacman") => {
            Some((vec![line("sudo pacman -S chromium")], true))
        }
        "ffmpeg" if mac && crate::host::on_path("brew") => Some((vec![line("brew install ffmpeg")], false)),
        "ffmpeg" if cfg!(windows) && crate::host::on_path("winget") => {
            Some((vec![line("winget install --id Gyan.FFmpeg -e --source winget")], false))
        }
        "ffmpeg" if cfg!(target_os = "linux") && crate::host::on_path("apt") => {
            Some((vec![line("sudo apt install ffmpeg")], true))
        }
        "ffmpeg" if cfg!(target_os = "linux") && crate::host::on_path("dnf") => {
            Some((vec![line("sudo dnf install ffmpeg")], true))
        }
        "ffmpeg" if cfg!(target_os = "linux") && crate::host::on_path("pacman") => {
            Some((vec![line("sudo pacman -S ffmpeg")], true))
        }
        "adb" if mac => Some((vec![line("brew install --cask android-platform-tools")], false)),
        "adb" if cfg!(windows) => Some((vec![line("winget install --id Google.PlatformTools -e")], false)),
        "adb" => Some((vec![line("sudo apt install -y adb")], true)),
        "pyatv" if crate::host::on_path("pipx") => Some((vec![line("pipx install pyatv")], false)),
        "pyatv" if mac && crate::host::on_path("brew") => {
            Some((vec![line("brew install pipx"), line("pipx install pyatv")], false))
        }
        "pyatv" if cfg!(windows) => {
            let py = if crate::host::on_path("py") { "py" } else { "python" };
            Some((vec![line(&format!("{py} -m pip install --user pyatv"))], false))
        }
        "pyatv" => Some((vec![line("sudo apt install -y pipx"), line("pipx install pyatv")], true)),
        _ => None,
    }
}

/// An install plan as the person reads it.
pub fn shown_plan(steps: &[Vec<String>]) -> String {
    steps.iter().map(|s| s.join(" ")).collect::<Vec<_>>().join(" && ")
}

// ── Apple TV, through pyatv's atvremote ─────────────────────────────────────

/// Where pyatv's atvremote is: on the search path, or where pipx puts it.
pub fn atvremote() -> Option<std::path::PathBuf> {
    if crate::host::on_path("atvremote") {
        return Some("atvremote".into());
    }
    let home = crate::ui::home_dir()?;
    let p = home
        .join(".local")
        .join("bin")
        .join(if cfg!(windows) { "atvremote.exe" } else { "atvremote" });
    p.is_file().then_some(p)
}

const APPLE_KEYS: &[&str] = &[
    "up",
    "down",
    "left",
    "right",
    "select",
    "menu",
    "home",
    "play",
    "pause",
    "play_pause",
    "next",
    "previous",
    "volume_up",
    "volume_down",
];

/// The atvremote arguments for an action on the Apple TV at `ip`.
pub fn apple_args(ip: Ipv4Addr, action: &str, value: &str) -> Result<Vec<String>, String> {
    let mut args = vec!["-s".to_string(), ip.to_string()];
    let v = value.trim().to_lowercase().replace([' ', '-'], "_");
    match action {
        "info" => args.push("device_info".into()),
        "playing" => args.push("playing".into()),
        "power" => args.push("power_state".into()),
        "apps" => args.push("app_list".into()),
        "key" if v == "poweroff" || v == "turn_off" => args.push("turn_off".into()),
        "key" if v == "poweron" || v == "turn_on" => args.push("turn_on".into()),
        "key" => {
            let k = APPLE_KEYS.iter().find(|k| **k == v).ok_or_else(|| {
                format!(
                    "an Apple TV key is one of {}, poweroff or poweron",
                    APPLE_KEYS.join(", ")
                )
            })?;
            args.push((*k).into());
        }
        "launch" => {
            let id = value.trim();
            if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
                return Err("launch takes an app id from apps, like com.example.app".into());
            }
            args.push(format!("launch_app={id}"));
        }
        other => return Err(format!("an Apple TV does not do {other} here")),
    }
    Ok(args)
}

/// Pairings waiting for the PIN the Apple TV shows, by address.
static PAIRING: std::sync::OnceLock<tokio::sync::Mutex<std::collections::HashMap<Ipv4Addr, tokio::process::Child>>> =
    std::sync::OnceLock::new();

/// One action on an Apple TV. Pairing takes two steps: `pair` asks the TV to
/// show a PIN, and `pair_pin` (value: the PIN) finishes it; pyatv keeps the result.
pub async fn apple(ip: Ipv4Addr, action: &str, value: &str) -> Result<String, String> {
    let Some(prog) = atvremote() else {
        return Err("pyatv, the tool for Apple TV, is not on this computer: offer install_tool with tool pyatv".into());
    };
    let waiting = PAIRING.get_or_init(Default::default);
    match action {
        "pair" => {
            let mut c = tokio::process::Command::new(&prog);
            c.args(["-s", &ip.to_string(), "--protocol", "companion", "pair"])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .kill_on_drop(true);
            let child = c.spawn().map_err(|e| format!("atvremote could not start: {e}"))?;
            if let Some(mut old) = waiting.lock().await.insert(ip, child) {
                let _ = old.kill().await;
            }
            Ok("The Apple TV now shows a PIN. Ask the person for it, then call pair_pin with the PIN as value.".into())
        }
        "pair_pin" => {
            let pin: String = value.chars().filter(|c| c.is_ascii_digit()).collect();
            if pin.len() < 4 {
                return Err("pair_pin takes the PIN of digits the Apple TV shows".into());
            }
            let Some(mut child) = waiting.lock().await.remove(&ip) else {
                return Err("no pairing is waiting for this Apple TV: call pair first".into());
            };
            use tokio::io::AsyncWriteExt;
            if let Some(mut stdin) = child.stdin.take() {
                stdin
                    .write_all(format!("{pin}\n").as_bytes())
                    .await
                    .map_err(|e| format!("could not give the PIN: {e}"))?;
            }
            let out = tokio::time::timeout(Duration::from_secs(30), child.wait_with_output())
                .await
                .map_err(|_| "pairing did not finish within 30 seconds".to_string())?
                .map_err(|e| e.to_string())?;
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            if out.status.success() && !text.to_lowercase().contains("fail") {
                Ok("paired: pyatv keeps the pairing on this computer".into())
            } else {
                Err(format!("pairing did not work: {}", text.trim()))
            }
        }
        _ => {
            let args = apple_args(ip, action, value)?;
            let mut c = tokio::process::Command::new(&prog);
            c.args(&args).stdin(std::process::Stdio::null()).kill_on_drop(true);
            let out = tokio::time::timeout(Duration::from_secs(30), c.output())
                .await
                .map_err(|_| "the Apple TV did not answer within 30 seconds".to_string())?
                .map_err(|e| format!("atvremote could not start: {e}"))?;
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            if out.status.success() {
                Ok(text)
            } else {
                Err(format!(
                    "{}\nIf the Apple TV has not been paired, pair it first (pair, then pair_pin).",
                    text.trim()
                ))
            }
        }
    }
}

/// A device HashGentic has talked to, kept so /devices can list and forget it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    pub kind: String,
    pub host: String,
    pub name: String,
    /// The pairing key the device gave, when it gives one.
    pub token: String,
    /// The SHA-256 of the certificate the device showed when paired.
    pub pin: String,
}

fn known_path() -> std::path::PathBuf {
    crate::settings::home().join("devices.json")
}

pub fn known() -> Vec<Known> {
    known_in(&known_path())
}

fn known_in(path: &std::path::Path) -> Vec<Known> {
    let Ok(t) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(serde_json::Value::Array(a)) = serde_json::from_str(&t) else {
        return Vec::new();
    };
    a.iter()
        .filter_map(|v| {
            Some(Known {
                kind: v.get("kind")?.as_str()?.to_string(),
                host: v.get("host")?.as_str()?.to_string(),
                name: v.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string(),
                token: v.get("token").and_then(|n| n.as_str()).unwrap_or("").to_string(),
                pin: v.get("pin").and_then(|n| n.as_str()).unwrap_or("").to_string(),
            })
        })
        .collect()
}

fn save_in(path: &std::path::Path, all: &[Known]) {
    let v: Vec<serde_json::Value> = all
        .iter()
        .map(|k| serde_json::json!({ "kind": k.kind, "host": k.host, "name": k.name, "token": k.token, "pin": k.pin }))
        .collect();
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(path, serde_json::to_string_pretty(&v).unwrap_or_default());
    // Pairing keys are in here: readable by this user only.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
}

/// Notes a device as used (its name when known).
pub fn remember_device(kind: &str, host: &str, name: &str) {
    remember_in(&known_path(), kind, host, name)
}

fn remember_in(path: &std::path::Path, kind: &str, host: &str, name: &str) {
    let mut all = known_in(path);
    match all.iter_mut().find(|k| k.kind == kind && k.host == host) {
        Some(k) if !name.is_empty() => k.name = name.into(),
        Some(_) => {}
        None => all.push(Known {
            kind: kind.into(),
            host: host.into(),
            name: name.into(),
            token: String::new(),
            pin: String::new(),
        }),
    }
    save_in(path, &all);
}

/// The pairing kept for a device, if any.
pub fn pairing(kind: &str, host: &str) -> Option<Known> {
    known().into_iter().find(|k| k.kind == kind && k.host == host)
}

/// Keeps a device's pairing key and certificate pin.
pub fn keep_pairing(kind: &str, host: &str, token: &str, pin: &str) {
    let path = known_path();
    remember_in(&path, kind, host, "");
    let mut all = known_in(&path);
    if let Some(k) = all.iter_mut().find(|k| k.kind == kind && k.host == host) {
        if !token.is_empty() {
            k.token = token.into();
        }
        if !pin.is_empty() {
            k.pin = pin.into();
        }
    }
    save_in(&path, &all);
}

/// Forgets devices: `all`, or a number from the /devices list.
pub fn forget_device(which: &str) -> Result<usize, String> {
    forget_in(&known_path(), which)
}

fn forget_in(path: &std::path::Path, which: &str) -> Result<usize, String> {
    let mut all = known_in(path);
    let n = if which.trim().eq_ignore_ascii_case("all") {
        let n = all.len();
        all.clear();
        n
    } else {
        let i: usize = which
            .trim()
            .parse()
            .map_err(|_| "forget takes a number from /devices, or all")?;
        if i == 0 || i > all.len() {
            return Err(format!("there is no device {i}: /devices lists them"));
        }
        all.remove(i - 1);
        1
    };
    if all.is_empty() {
        let _ = std::fs::remove_file(path);
    } else {
        save_in(path, &all);
    }
    Ok(n)
}

/// The address part of an `ip` or `ip:port` the model gave.
pub fn split_host(s: &str) -> (&str, Option<u16>) {
    match s.trim().rsplit_once(':') {
        Some((h, p)) if p.parse::<u16>().is_ok() => (h, p.parse().ok()),
        _ => (s.trim(), None),
    }
}

/// Whether an address answers on a port within a moment, to tell kinds apart.
pub async fn answers(ip: Ipv4Addr, port: u16) -> bool {
    tokio::time::timeout(
        Duration::from_millis(800),
        tokio::net::TcpStream::connect((IpAddr::V4(ip), port)),
    )
    .await
    .is_ok_and(|r| r.is_ok())
}

// ── TVs that speak over an encrypted WebSocket (LG webOS, Samsung) ─────────

use futures::{SinkExt, StreamExt};
use std::sync::{Arc, Mutex};
use tokio_tungstenite::tungstenite::Message;

type Socket = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// Trusts the certificate a TV shows on first pairing, and only that one
/// after: TVs sign their own certificates, so no public authority can vouch
/// for them. The certificate's fingerprint is kept with the pairing.
#[derive(Debug)]
struct Pin {
    expected: Option<String>,
    seen: Arc<Mutex<Option<String>>>,
    algorithms: rustls::crypto::WebPkiSupportedAlgorithms,
}

/// The hex SHA-256 of a certificate.
pub fn fingerprint(der: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, der)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl rustls::client::danger::ServerCertVerifier for Pin {
    fn verify_server_cert(
        &self,
        end_entity: &rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[rustls::pki_types::CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp_response: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        let fp = fingerprint(end_entity.as_ref());
        *self.seen.lock().unwrap_or_else(|e| e.into_inner()) = Some(fp.clone());
        match &self.expected {
            Some(pin) if *pin != fp => Err(rustls::Error::General(
                "the TV's certificate is not the one it showed when paired".into(),
            )),
            _ => Ok(rustls::client::danger::ServerCertVerified::assertion()),
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

/// Opens `url` (wss) to a home-network TV, pinned to `pin` when there is one.
/// The socket and the fingerprint the TV showed.
async fn open(url: &str, pin: &str) -> Result<(Socket, String), String> {
    // The ring provider is marked old only for lacking post-quantum key
    // exchange, which no TV offers; it is the provider the rest of the build uses.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let seen = Arc::new(Mutex::new(None));
    let verifier = Pin {
        expected: (!pin.is_empty()).then(|| pin.to_string()),
        seen: seen.clone(),
        algorithms: provider.signature_verification_algorithms,
    };
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();
    let connector = tokio_tungstenite::Connector::Rustls(Arc::new(config));
    let (ws, _) = tokio::time::timeout(
        Duration::from_secs(8),
        tokio_tungstenite::connect_async_tls_with_config(url, None, false, Some(connector)),
    )
    .await
    .map_err(|_| "the TV did not answer within 8 seconds".to_string())?
    .map_err(|e| format!("the TV refused the connection: {e}"))?;
    let fp = seen
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default();
    Ok((ws, fp))
}

/// The next text message within `wait`, as JSON.
async fn next_json(ws: &mut Socket, wait: Duration) -> Result<serde_json::Value, String> {
    let end = tokio::time::Instant::now() + wait;
    loop {
        let left = end.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() {
            return Err("no answer from the TV in time".into());
        }
        match tokio::time::timeout(left, ws.next()).await {
            Ok(Some(Ok(Message::Text(t)))) => {
                return serde_json::from_str(t.as_str()).map_err(|e| format!("the TV sent something unreadable: {e}"))
            }
            Ok(Some(Ok(_))) => continue,
            Ok(Some(Err(e))) => return Err(format!("the connection broke: {e}")),
            Ok(None) => return Err("the TV closed the connection".into()),
            Err(_) => return Err("no answer from the TV in time".into()),
        }
    }
}

async fn send_json(ws: &mut Socket, v: serde_json::Value) -> Result<(), String> {
    ws.send(Message::text(v.to_string()))
        .await
        .map_err(|e| format!("could not send to the TV: {e}"))
}

/// What the LG connection asks the TV to allow.
const LG_PERMISSIONS: &[&str] = &[
    "LAUNCH",
    "LAUNCH_WEBAPP",
    "APP_TO_APP",
    "CONTROL_AUDIO",
    "CONTROL_DISPLAY",
    "CONTROL_INPUT_MEDIA_PLAYBACK",
    "CONTROL_POWER",
    "READ_INSTALLED_APPS",
    "READ_RUNNING_APPS",
    "READ_NETWORK_STATE",
    "READ_UPDATE_INFO",
    "READ_TV_CURRENT_TIME",
    "WRITE_NOTIFICATION_TOAST",
];

/// One action on an LG webOS TV. The first time, the TV shows a request to
/// allow HashGentic, and its answer is a key kept for the next times.
pub async fn lg(ip: Ipv4Addr, action: &str, value: &str) -> Result<String, String> {
    let host = ip.to_string();
    let known = pairing("lg", &host);
    let (key, pin) = known.map(|k| (k.token, k.pin)).unwrap_or_default();
    let (mut ws, seen) = open(&format!("wss://{ip}:3001/"), &pin).await?;
    let mut register = serde_json::json!({
        "type": "register",
        "id": "register_0",
        "payload": {
            "forcePairing": false,
            "pairingType": "PROMPT",
            "manifest": { "manifestVersion": 1, "permissions": LG_PERMISSIONS },
        }
    });
    if !key.is_empty() {
        register["payload"]["client-key"] = serde_json::Value::String(key.clone());
    }
    send_json(&mut ws, register).await?;
    // With no key yet the TV asks on its screen; the person has a minute to answer.
    let wait = if key.is_empty() { 60 } else { 10 };
    let new_key = loop {
        let m = next_json(&mut ws, Duration::from_secs(wait)).await.map_err(|e| {
            if key.is_empty() {
                format!("{e}: accept HashGentic on the TV screen when it asks")
            } else {
                e
            }
        })?;
        match m.get("type").and_then(|t| t.as_str()) {
            Some("registered") => {
                break m
                    .pointer("/payload/client-key")
                    .and_then(|k| k.as_str())
                    .unwrap_or("")
                    .to_string()
            }
            Some("error") => {
                return Err(format!(
                    "the TV refused: {}",
                    m.get("error").and_then(|e| e.as_str()).unwrap_or("no reason given")
                ))
            }
            _ => continue,
        }
    };
    keep_pairing("lg", &host, &new_key, if pin.is_empty() { &seen } else { "" });
    let (uri, payload): (&str, serde_json::Value) = match action {
        "pair" => return Ok("paired: the TV gave its key, kept on this computer".into()),
        "info" => ("ssap://system/getSystemInfo", serde_json::json!({})),
        "software" => (
            "ssap://com.webos.service.update/getCurrentSWInformation",
            serde_json::json!({}),
        ),
        "apps" => (
            "ssap://com.webos.applicationManager/listLaunchPoints",
            serde_json::json!({}),
        ),
        "playing" => (
            "ssap://com.webos.applicationManager/getForegroundAppInfo",
            serde_json::json!({}),
        ),
        "launch" => {
            let id = value.trim();
            if id.is_empty()
                || !id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
            {
                return Err("launch takes an app id from apps".into());
            }
            ("ssap://system.launcher/launch", serde_json::json!({ "id": id }))
        }
        "notify" => {
            let text: String = value.chars().filter(|c| !c.is_control()).take(120).collect();
            if text.trim().is_empty() {
                return Err("notify takes a short message to show on the TV".into());
            }
            (
                "ssap://system.notifications/createToast",
                serde_json::json!({ "message": text }),
            )
        }
        "key" => match value.trim().to_lowercase().as_str() {
            "volumeup" => ("ssap://audio/volumeUp", serde_json::json!({})),
            "volumedown" => ("ssap://audio/volumeDown", serde_json::json!({})),
            "volumemute" | "mute" => ("ssap://audio/setMute", serde_json::json!({ "mute": true })),
            "unmute" => ("ssap://audio/setMute", serde_json::json!({ "mute": false })),
            "play" => ("ssap://media.controls/play", serde_json::json!({})),
            "pause" => ("ssap://media.controls/pause", serde_json::json!({})),
            "stop" => ("ssap://media.controls/stop", serde_json::json!({})),
            "poweroff" | "power" => ("ssap://system/turnOff", serde_json::json!({})),
            other => {
                return Err(format!(
                    "an LG key here is volumeup, volumedown, mute, unmute, play, pause, stop or poweroff, not {other}"
                ))
            }
        },
        other => return Err(format!("an LG TV does not do {other} here")),
    };
    send_json(
        &mut ws,
        serde_json::json!({ "type": "request", "id": "hg_1", "uri": uri, "payload": payload }),
    )
    .await?;
    let reply = loop {
        let m = next_json(&mut ws, Duration::from_secs(10)).await?;
        if m.get("id").and_then(|i| i.as_str()) == Some("hg_1") {
            break m;
        }
    };
    let _ = ws.close(None).await;
    if reply.get("type").and_then(|t| t.as_str()) == Some("error") {
        return Err(format!(
            "the TV said: {}",
            reply
                .get("error")
                .and_then(|e| e.as_str())
                .unwrap_or("it could not do that")
        ));
    }
    let payload = reply.get("payload").cloned().unwrap_or_default();
    Ok(match action {
        "apps" => payload
            .get("launchPoints")
            .and_then(|a| a.as_array())
            .map(|a| {
                a.iter()
                    .map(|p| {
                        format!(
                            "{}  {}\n",
                            p.get("id").and_then(|x| x.as_str()).unwrap_or(""),
                            p.get("title").and_then(|x| x.as_str()).unwrap_or("")
                        )
                    })
                    .collect()
            })
            .unwrap_or_default(),
        _ => serde_json::to_string_pretty(&payload).unwrap_or_default(),
    })
}

const SAMSUNG_KEYS: &[(&str, &str)] = &[
    ("home", "KEY_HOME"),
    ("back", "KEY_RETURN"),
    ("select", "KEY_ENTER"),
    ("up", "KEY_UP"),
    ("down", "KEY_DOWN"),
    ("left", "KEY_LEFT"),
    ("right", "KEY_RIGHT"),
    ("play", "KEY_PLAY"),
    ("pause", "KEY_PAUSE"),
    ("volumeup", "KEY_VOLUP"),
    ("volumedown", "KEY_VOLDOWN"),
    ("volumemute", "KEY_MUTE"),
    ("source", "KEY_SOURCE"),
    ("power", "KEY_POWER"),
];

/// One action on a Samsung TV. The first time, the TV asks on its screen to
/// allow HashGentic, and gives a key kept for the next times.
pub async fn samsung(ip: Ipv4Addr, action: &str, value: &str) -> Result<String, String> {
    if action == "info" {
        let r = client()
            .get(format!("http://{ip}:8001/api/v2/"))
            .send()
            .await
            .map_err(|e| format!("the TV did not answer: {e}"))?;
        let v: serde_json::Value = r.json().await.map_err(|e| e.to_string())?;
        let d = v.get("device").cloned().unwrap_or_default();
        let mut out = String::new();
        for (label, key) in [
            ("name", "name"),
            ("model", "modelName"),
            ("system", "OS"),
            ("power", "PowerState"),
            ("network", "networkType"),
        ] {
            if let Some(x) = d.get(key) {
                out.push_str(&format!("{label}: {x}\n"));
            }
        }
        return Ok(out);
    }
    let host = ip.to_string();
    let (token, pin) = pairing("samsung", &host).map(|k| (k.token, k.pin)).unwrap_or_default();
    let name = "SGFzaEdlbnRpYw=="; // "HashGentic" in base64, the name the TV shows.
    let mut url = format!("wss://{ip}:8002/api/v2/channels/samsung.remote.control?name={name}");
    if !token.is_empty() {
        url.push_str(&format!("&token={token}"));
    }
    let (mut ws, seen) = open(&url, &pin).await?;
    let wait = if token.is_empty() { 60 } else { 10 };
    let hello = next_json(&mut ws, Duration::from_secs(wait)).await.map_err(|e| {
        if token.is_empty() {
            format!("{e}: allow HashGentic on the TV screen when it asks")
        } else {
            e
        }
    })?;
    match hello.get("event").and_then(|e| e.as_str()) {
        Some("ms.channel.connect") => {
            let new = hello.pointer("/data/token").and_then(|t| t.as_str()).unwrap_or("");
            keep_pairing("samsung", &host, new, if pin.is_empty() { &seen } else { "" });
        }
        Some("ms.channel.unauthorized") => return Err("the TV did not allow HashGentic".into()),
        other => {
            return Err(format!(
                "the TV answered something unexpected: {}",
                other.unwrap_or("nothing")
            ))
        }
    }
    let out = match action {
        "pair" => "paired: the TV allowed HashGentic, kept on this computer".to_string(),
        "key" => {
            let code = SAMSUNG_KEYS
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(value.trim()))
                .map(|(_, c)| *c)
                .ok_or_else(|| {
                    format!(
                        "a Samsung key is one of {}",
                        SAMSUNG_KEYS.iter().map(|k| k.0).collect::<Vec<_>>().join(", ")
                    )
                })?;
            send_json(
                &mut ws,
                serde_json::json!({ "method": "ms.remote.control", "params": {
                    "Cmd": "Click", "DataOfCmd": code, "Option": "false", "TypeOfRemote": "SendRemoteKey"
                }}),
            )
            .await?;
            format!("pressed {}", value.trim())
        }
        "apps" => {
            send_json(
                &mut ws,
                serde_json::json!({ "method": "ms.channel.emit", "params": { "event": "ed.installedApp.get", "to": "host" }}),
            )
            .await?;
            let reply = loop {
                let m = next_json(&mut ws, Duration::from_secs(10)).await?;
                if m.get("event").and_then(|e| e.as_str()) == Some("ed.installedApp.get") {
                    break m;
                }
            };
            reply
                .pointer("/data/data")
                .and_then(|a| a.as_array())
                .map(|a| {
                    a.iter()
                        .map(|p| {
                            format!(
                                "{}  {}\n",
                                p.get("appId").and_then(|x| x.as_str()).unwrap_or(""),
                                p.get("name").and_then(|x| x.as_str()).unwrap_or("")
                            )
                        })
                        .collect()
                })
                .unwrap_or_else(|| "this TV did not list its apps".into())
        }
        "launch" => {
            let id = value.trim();
            if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_') {
                return Err("launch takes an app id from apps".into());
            }
            send_json(
                &mut ws,
                serde_json::json!({ "method": "ms.channel.emit", "params": {
                    "event": "ed.apps.launch", "to": "host", "data": { "appId": id, "action_type": "DEEP_LINK" }
                }}),
            )
            .await?;
            format!("asked the TV to open {id}")
        }
        other => return Err(format!("a Samsung TV does not do {other} here")),
    };
    let _ = ws.close(None).await;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_home_addresses_are_reached() {
        // Home-network addresses are put together here so none is written out whole.
        let home = |a: u8, b: u8, c: u8, d: u8| format!("{a}.{b}.{c}.{d}");
        assert!(home_address(&home(192, 168, 1, 20)).is_ok());
        assert!(home_address(&home(10, 0, 0, 7)).is_ok());
        assert!(home_address(&home(169, 254, 3, 4)).is_ok());
        assert!(home_address("8.8.8.8").is_err());
        assert!(home_address("127.0.0.1").is_err());
        assert!(home_address("tv.example.org").is_err());
    }

    #[test]
    fn actions_weigh_by_what_they_do() {
        assert_eq!(weight("roku", "info", ""), Weight::Read);
        assert_eq!(weight("roku", "key", "Home"), Weight::Remote);
        assert_eq!(weight("roku", "key", "PowerOff"), Weight::Change);
        assert_eq!(weight("android", "reboot", ""), Weight::Change);
        assert_eq!(weight("android", "launch", "com.example.app"), Weight::Remote);
    }

    #[test]
    fn roku_replies_read_back() {
        let x =
            "<device-info><user-device-name>Den</user-device-name><model-name>Roku Ultra</model-name></device-info>";
        assert_eq!(tag(x, "user-device-name"), Some("Den"));
        assert_eq!(tag(x, "model-name"), Some("Roku Ultra"));
        assert_eq!(tag(x, "nothing"), None);
    }

    #[test]
    fn known_devices_are_kept_and_forgotten() {
        let dir = std::env::temp_dir().join(format!("hg-devices-{}", std::process::id()));
        let p = dir.join("devices.json");
        remember_in(&p, "roku", "192.0.2.10", "Den");
        remember_in(&p, "cast", "192.0.2.11", "");
        remember_in(&p, "roku", "192.0.2.10", "Living room");
        let all = known_in(&p);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].name, "Living room");
        assert_eq!(forget_in(&p, "1").unwrap(), 1);
        assert!(forget_in(&p, "5").is_err());
        assert_eq!(forget_in(&p, "all").unwrap(), 1);
        assert!(!p.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_paired_tv_is_held_to_the_certificate_it_first_showed() {
        use rustls::client::danger::ServerCertVerifier;
        use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
        #[allow(deprecated)]
        let algorithms = rustls::crypto::ring::default_provider().signature_verification_algorithms;
        let first = CertificateDer::from(vec![1u8, 2, 3]);
        let other = CertificateDer::from(vec![9u8, 9, 9]);
        let name = ServerName::try_from("tv").unwrap();
        // First pairing: any certificate, and its fingerprint is noted.
        let seen = Arc::new(Mutex::new(None));
        let new = Pin {
            expected: None,
            seen: seen.clone(),
            algorithms,
        };
        assert!(new.verify_server_cert(&first, &[], &name, &[], UnixTime::now()).is_ok());
        let fp = seen.lock().unwrap().clone().unwrap();
        assert_eq!(fp, fingerprint(&[1, 2, 3]));
        // After: only that certificate.
        let held = Pin {
            expected: Some(fp),
            seen: Arc::new(Mutex::new(None)),
            algorithms,
        };
        assert!(held
            .verify_server_cert(&first, &[], &name, &[], UnixTime::now())
            .is_ok());
        assert!(held
            .verify_server_cert(&other, &[], &name, &[], UnixTime::now())
            .is_err());
    }

    #[test]
    fn lg_and_samsung_actions_weigh_by_what_they_do() {
        assert_eq!(weight("lg", "software", ""), Weight::Read);
        assert_eq!(weight("lg", "notify", "hello"), Weight::Remote);
        assert_eq!(weight("lg", "key", "poweroff"), Weight::Change);
        assert_eq!(weight("samsung", "pair", ""), Weight::Change);
        assert_eq!(weight("samsung", "key", "home"), Weight::Remote);
    }

    #[test]
    fn apple_tv_actions_become_fixed_atvremote_commands() {
        let ip = Ipv4Addr::new(192, 0, 2, 9);
        assert_eq!(
            apple_args(ip, "info", "").unwrap(),
            vec!["-s", "192.0.2.9", "device_info"]
        );
        assert_eq!(apple_args(ip, "key", "Volume Up").unwrap()[2], "volume_up");
        assert_eq!(apple_args(ip, "key", "poweroff").unwrap()[2], "turn_off");
        assert_eq!(
            apple_args(ip, "launch", "com.example.tv").unwrap()[2],
            "launch_app=com.example.tv"
        );
        assert!(apple_args(ip, "launch", "x; rm").is_err());
        assert!(apple_args(ip, "key", "self_destruct").is_err());
        assert_eq!(weight("apple", "pair_pin", "1234"), Weight::Change);
        assert_eq!(weight("apple", "power", ""), Weight::Read);
        assert_eq!(weight("apple", "key", "poweroff"), Weight::Change);
        assert_eq!(weight("apple", "key", "menu"), Weight::Remote);
    }

    #[test]
    fn helper_installs_are_known_steps() {
        let (steps, _) = install_plan("pyatv").unwrap();
        assert!(shown_plan(&steps).contains("pyatv"));
        assert!(install_plan("anything-else").is_none());
    }

    #[test]
    fn a_host_may_carry_a_port() {
        assert_eq!(split_host("192.0.2.5:5555"), ("192.0.2.5", Some(5555)));
        assert_eq!(split_host("192.0.2.5"), ("192.0.2.5", None));
    }
}
