//! API keys for cloud models.
//!
//! A key comes from the environment (`OPENAI_API_KEY`, `ANTHROPIC_API_KEY`,
//! and so on) or from `~/.hashgentic/keys.toml`, written by `/key` and readable
//! by its owner only on Linux and macOS. Keys are plain text there, protected by
//! the user account, not encrypted. A key is never shown, never kept in
//! history and never sent to any host but its own provider.

use crate::settings::home;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct Keys {
    map: BTreeMap<String, String>,
}

/// The environment variable for each provider's key.
pub fn env_name(provider: &str) -> String {
    match provider {
        "gemini" => "GEMINI_API_KEY".into(),
        "xai" => "XAI_API_KEY".into(),
        p => format!("{}_API_KEY", p.to_uppercase()),
    }
}

/// Every environment variable HashGentic takes a key from.
pub fn env_names() -> Vec<String> {
    crate::model::CLOUD
        .iter()
        .map(|c| c.0)
        .chain(["tavily", "brave"])
        .map(env_name)
        .collect()
}

impl Keys {
    pub fn load() -> Keys {
        let mut map = BTreeMap::new();
        if let Ok(text) = std::fs::read_to_string(home().join("keys.toml")) {
            if let Ok(t) = text.parse::<toml::Table>() {
                for (k, v) in t {
                    if let Some(s) = v.as_str() {
                        map.insert(k, s.trim().to_string());
                    }
                }
            }
        }
        for id in crate::model::CLOUD.iter().map(|c| c.0).chain(["tavily", "brave"]) {
            if let Ok(v) = std::env::var(env_name(id)) {
                if !v.trim().is_empty() {
                    map.entry(id.to_string()).or_insert_with(|| v.trim().to_string());
                }
            }
        }
        Keys { map }
    }

    pub fn get(&self, provider: &str) -> Option<String> {
        self.map.get(provider).filter(|k| !k.is_empty()).cloned()
    }

    pub fn providers(&self) -> Vec<String> {
        self.map.keys().cloned().collect()
    }

    /// Saves a key for `provider` (or removes it when `key` is empty).
    pub fn set(&mut self, provider: &str, key: &str) -> std::io::Result<()> {
        if key.is_empty() {
            self.map.remove(provider);
        } else {
            self.map.insert(provider.to_string(), key.to_string());
        }
        // Only keys typed with /key are written; keys from the environment stay there.
        let path = home().join("keys.toml");
        let mut saved: toml::Table = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| t.parse().ok())
            .unwrap_or_default();
        if key.is_empty() {
            saved.remove(provider);
        } else {
            saved.insert(provider.to_string(), toml::Value::String(key.to_string()));
        }
        std::fs::create_dir_all(home())?;
        let tmp = home().join("keys.toml.tmp");
        std::fs::write(&tmp, toml::to_string(&saved).unwrap_or_default())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
        }
        std::fs::rename(tmp, path)
    }
}
