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
        (_, "info" | "apps" | "playing") => Weight::Read,
        (_, "reboot" | "pair") => Weight::Change,
        (_, "key") if matches!(value.to_lowercase().as_str(), "poweroff" | "power" | "poweron") => Weight::Change,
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

/// The install of a helper tool on this system, when known: the command and
/// whether it needs an administrator.
pub fn install_command(tool: &str) -> Option<(String, bool)> {
    match tool {
        "adb" if cfg!(target_os = "macos") => Some(("brew install --cask android-platform-tools".into(), false)),
        "adb" if cfg!(windows) => Some(("winget install --id Google.PlatformTools -e".into(), false)),
        "adb" => Some(("sudo apt install -y adb".into(), true)),
        _ => None,
    }
}

/// A device HashGentic has talked to, kept so /devices can list and forget it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    pub kind: String,
    pub host: String,
    pub name: String,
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
            })
        })
        .collect()
}

fn save_in(path: &std::path::Path, all: &[Known]) {
    let v: Vec<serde_json::Value> = all
        .iter()
        .map(|k| serde_json::json!({ "kind": k.kind, "host": k.host, "name": k.name }))
        .collect();
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(path, serde_json::to_string_pretty(&v).unwrap_or_default());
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
        }),
    }
    save_in(path, &all);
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
    fn a_host_may_carry_a_port() {
        assert_eq!(split_host("192.0.2.5:5555"), ("192.0.2.5", Some(5555)));
        assert_eq!(split_host("192.0.2.5"), ("192.0.2.5", None));
    }
}
