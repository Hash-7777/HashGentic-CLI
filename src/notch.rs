//! Short alerts for a Mac notch alert app.
//!
//! When a run finishes, or stops to wait for the person, one short record is
//! written to the local activity feed `~/.hashnotch/activities.json` (or the
//! older `~/.hashdisland/`, whichever already exists). Metadata only: an icon
//! and a title, never a model, a prompt or an answer.
//!
//! The feed is shared, merge-by-id: this record replaces HashGentic's previous
//! one, leaves every other poster's alone, keeps the file small, and is written
//! through a temporary file so a reader never sees half a file. Best effort:
//! without the app the file is never read, and every failure is ignored.
//! macOS only; other systems write nothing.

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const ID: &str = "hashgentic";
const MOST: usize = 8;
const FEED_DIRS: [&str; 2] = [".hashnotch", ".hashdisland"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alert {
    Finished,
    NeedsYou,
}

impl Alert {
    fn record(self) -> Value {
        match self {
            Alert::Finished => {
                json!({ "id": ID, "icon": "checkmark.circle.fill", "title": "HashGentic finished", "dismissAfter": 3 })
            }
            Alert::NeedsYou => {
                json!({ "id": ID, "icon": "hand.raised.fill", "title": "HashGentic needs you", "dismissAfter": 6 })
            }
        }
    }
}

/// The folder the alert app reads: the current name, or the older one when
/// only that exists on this machine.
pub fn feed_dir_in(home: &Path) -> PathBuf {
    FEED_DIRS
        .iter()
        .map(|n| home.join(n))
        .find(|d| d.is_dir())
        .unwrap_or_else(|| home.join(FEED_DIRS[0]))
}

/// Posts `alert` to the feed under `home`.
pub fn post_in(home: &Path, alert: Alert) -> std::io::Result<()> {
    let dir = feed_dir_in(home);
    let path = dir.join("activities.json");
    let mut items: Vec<Value> = fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let mut record = alert.record();
    if let Some(o) = record.as_object_mut() {
        o.insert(
            "image".into(),
            Value::String(
                dir.join("logos")
                    .join(format!("{ID}.png"))
                    .to_string_lossy()
                    .into_owned(),
            ),
        );
    }
    items.retain(|i| i.get("id").and_then(Value::as_str) != Some(ID));
    items.push(record);
    let n = items.len();
    if n > MOST {
        items.drain(0..n - MOST);
    }
    fs::create_dir_all(&dir)?;
    let tmp = dir.join(format!(".activities.{}.tmp", std::process::id()));
    fs::write(&tmp, serde_json::to_string_pretty(&items)?)?;
    fs::rename(tmp, path)
}

/// Posts `alert` when this is a Mac and alerts are on. Never fails loudly.
pub fn post(alert: Alert, on: bool) {
    if !on || !cfg!(target_os = "macos") || cfg!(test) {
        return;
    }
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        std::thread::spawn(move || {
            let _ = post_in(&home, alert);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("target/notch-{name}"));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn replaces_its_own_record_and_keeps_others() {
        let home = scratch("merge");
        fs::create_dir_all(home.join(".hashnotch")).unwrap();
        fs::write(
            home.join(".hashnotch/activities.json"),
            r#"[{"id":"other","title":"x"}]"#,
        )
        .unwrap();
        post_in(&home, Alert::NeedsYou).unwrap();
        post_in(&home, Alert::Finished).unwrap();
        let items: Vec<Value> =
            serde_json::from_str(&fs::read_to_string(home.join(".hashnotch/activities.json")).unwrap()).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["id"], "other");
        assert_eq!(items[1]["title"], "HashGentic finished");
        let text = serde_json::to_string(&items[1]).unwrap();
        assert!(!text.contains("model") && !text.contains("prompt"));
    }

    #[test]
    fn writes_where_the_older_folder_already_is() {
        let home = scratch("old");
        fs::create_dir_all(home.join(".hashdisland")).unwrap();
        assert_eq!(feed_dir_in(&home), home.join(".hashdisland"));
        let fresh = scratch("fresh");
        assert_eq!(feed_dir_in(&fresh), fresh.join(".hashnotch"));
    }
}
