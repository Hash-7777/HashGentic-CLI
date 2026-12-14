//! Shapes of keys and tokens, so text that holds one is never kept or shown.
//!
//! Matched by shape only. No real value is stored here.

/// Prefixes of provider keys and tokens, with the shortest body that counts.
const SHAPES: &[(&str, usize)] = &[
    ("sk-ant-", 16),
    ("sk-", 20),
    ("csk-", 20),
    ("xai-", 20),
    ("nvapi-", 20),
    ("tvly-", 16),
    ("gsk_", 32),
    ("hf_", 20),
    ("fw_", 20),
    ("AIza", 30),
    ("ghp_", 30),
    ("gho_", 30),
    ("ghu_", 30),
    ("ghs_", 30),
    ("ghr_", 30),
    ("github_pat_", 30),
    ("AKIA", 16),
    ("xoxb-", 10),
    ("xoxp-", 10),
];

fn body_len(s: &str) -> usize {
    s.chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .count()
}

/// Whether `text` holds something shaped like an API key, token or private key.
pub fn looks_like_key(text: &str) -> bool {
    if text.contains("PRIVATE KEY") {
        return true;
    }
    for (i, _) in text.char_indices() {
        // A key starts a word: the character before it is not part of one.
        let starts_word = text[..i]
            .chars()
            .last()
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        if !starts_word {
            continue;
        }
        let rest = &text[i..];
        for (prefix, min) in SHAPES {
            if let Some(after) = rest.strip_prefix(prefix) {
                if body_len(after) >= *min {
                    return true;
                }
            }
        }
    }
    false
}

/// `text` with anything shaped like a key replaced by a mark.
pub fn redact(text: &str) -> String {
    text.split_inclusive(char::is_whitespace)
        .map(|w| {
            if looks_like_key(w.trim_end()) {
                let tail: String = w.chars().skip_while(|c| !c.is_whitespace()).collect();
                format!("[hidden key]{tail}")
            } else {
                w.to_string()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_modern_key_shapes() {
        assert!(looks_like_key("sk-proj-abcdefghijklmnopqrstuvwxyz0123"));
        assert!(looks_like_key("token ghp_abcdefghijklmnopqrstuvwxyz0123456789"));
        assert!(looks_like_key("-----BEGIN OPENSSH PRIVATE KEY-----"));
    }

    #[test]
    fn leaves_ordinary_words_alone() {
        assert!(!looks_like_key("task-management-controller-for-the-team"));
        assert!(!looks_like_key("ask-a-question-about-the-settings-page"));
        assert!(!looks_like_key("run the tests"));
    }

    #[test]
    fn redacts_only_the_key() {
        assert_eq!(
            redact("use sk-abcdefghijklmnopqrstuvwxyz please"),
            "use [hidden key] please"
        );
    }
}
