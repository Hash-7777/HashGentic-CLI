//! What is kept between runs, on this computer only: past messages for
//! history and prediction. Stored in `~/.hashgentic/messages.json`, readable by
//! its owner only. A message that looks like it holds a key is never kept.

use crate::predict;
use crate::settings::home;
use std::path::PathBuf;

fn path() -> PathBuf {
    home().join("messages.json")
}

/// Past messages, newest first.
pub fn load() -> Vec<String> {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
        .unwrap_or_default()
}

pub fn save(list: &[String]) {
    let dir = home();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let Ok(text) = serde_json::to_string(list) else { return };
    let tmp = dir.join("messages.json.tmp");
    if std::fs::write(&tmp, text).is_err() {
        return;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    let _ = std::fs::rename(tmp, path());
}

/// Adds a sent message and saves, when learning is on.
pub fn remember(list: &mut Vec<String>, text: &str, keep: bool) {
    if !keep {
        return;
    }
    let before = list.len();
    predict::learn(list, text);
    if list.len() != before || list.first().map(|s| s.as_str()) != Some(text) || before > 0 {
        save(list);
    }
}

pub fn forget() {
    let _ = std::fs::remove_file(path());
}

/// Models picked before, newest first.
pub fn load_recent_models() -> Vec<String> {
    std::fs::read_to_string(home().join("recent-models.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_recent_models(list: &[String]) {
    let _ = std::fs::create_dir_all(home());
    if let Ok(t) = serde_json::to_string(list) {
        let _ = std::fs::write(home().join("recent-models.json"), t);
    }
}
