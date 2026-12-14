//! Typing prediction in the message box.
//!
//! Two ideas, shown as faint text after the caret and never sent by themselves:
//!
//! - **The rest of what is being typed**, from the person's own past messages,
//!   kept on this computer. A past message that begins the same way wins; then
//!   the last words typed, found at a word's start inside a past message; then
//!   the word being typed, finished from one used before. No model is asked.
//! - **The next message.** After a reply that ends by offering to do something
//!   ("Want me to ...?"), a plain yes shows in the empty box.
//!
//! A message that looks like it holds a key is never kept.

use crate::secrets;

/// Past messages kept, newest first, and how much of each.
pub const KEEP: usize = 200;
pub const KEEP_CHARS: usize = 300;
/// How much a completion adds at most: words, then characters.
const MOST_WORDS: usize = 4;
const MOST_CHARS: usize = 60;

/// A message as it is kept, or `None`: too short, a command, or holding
/// something shaped like a key.
pub fn keepable(text: &str) -> Option<String> {
    let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() < 4 || t.starts_with('/') || secrets::looks_like_key(&t) {
        return None;
    }
    Some(t.chars().take(KEEP_CHARS).collect())
}

/// `list` with `text` learned: newest first, once each, at most [`KEEP`].
pub fn learn(list: &mut Vec<String>, text: &str) {
    let Some(t) = keepable(text) else { return };
    let low = t.to_lowercase();
    list.retain(|x| x.to_lowercase() != low);
    list.insert(0, t);
    list.truncate(KEEP);
}

/// At most [`MOST_WORDS`] words of `rest`, stopping at the end of a sentence.
fn shorten(rest: &str) -> String {
    let lead = if rest.starts_with(char::is_whitespace) { " " } else { "" };
    let body = match rest.find(['.', '!', '?', '\n']) {
        Some(i) => &rest[..=i],
        None => rest,
    }
    .trim_start();
    // Split keeping each word with the spaces before the next one.
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut prev_space = false;
    for ch in body.chars() {
        if !ch.is_whitespace() && prev_space && !cur.trim().is_empty() {
            words.push(std::mem::take(&mut cur));
        }
        prev_space = ch.is_whitespace();
        cur.push(ch);
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    let joined: String = words.into_iter().take(MOST_WORDS).collect();
    let out = format!("{lead}{joined}").trim_end().to_string();
    if out.chars().count() > MOST_CHARS {
        let cut: String = out.chars().take(MOST_CHARS).collect();
        match cut.rfind(char::is_whitespace) {
            Some(i) => cut[..i].to_string(),
            None => cut,
        }
    } else {
        out
    }
}

/// The rest of what is being typed, from `past` (newest first), or `""`.
pub fn complete(past: &[String], typed: &str) -> String {
    if typed.trim().chars().count() < 2 || typed.ends_with('\n') || typed.starts_with('/') {
        return String::new();
    }
    let low = typed.to_lowercase();
    // 1. A past message that begins the same way.
    for m in past {
        let ml = m.to_lowercase();
        if ml.len() > low.len() && ml.starts_with(&low) && m.is_char_boundary(typed.len()) {
            let rest = shorten(&m[typed.len()..]);
            if !rest.trim().is_empty() {
                return rest;
            }
        }
    }
    // 2. The last words typed, found at a word's start in a past message.
    let ends_space = low.ends_with(char::is_whitespace);
    let mut words: Vec<&str> = low.split_whitespace().collect();
    let partial = if ends_space { "" } else { words.pop().unwrap_or("") };
    for k in (1..=words.len().min(3)).rev() {
        let needle = format!("{} {}", words[words.len() - k..].join(" "), partial);
        for m in past {
            let ml = m.to_lowercase();
            let mut from = 0;
            while let Some(rel) = ml[from..].find(&needle) {
                let at = from + rel;
                let at_word_start = at == 0 || ml[..at].ends_with(char::is_whitespace);
                let end = at + needle.len();
                if at_word_start && ml.len() > end && m.is_char_boundary(end) {
                    let rest = shorten(&m[end..]);
                    if !rest.trim().is_empty() {
                        return rest;
                    }
                }
                from = at + needle.len().max(1);
                if from >= ml.len() {
                    break;
                }
            }
        }
    }
    // 3. The word being typed, finished from one used before.
    if partial.chars().count() >= 3 {
        for m in past {
            for w in m.split_whitespace() {
                let wl = w.to_lowercase();
                if wl.len() > partial.len() && wl.starts_with(partial) && w.is_char_boundary(partial.len()) {
                    let rest = w[partial.len()..].trim_end_matches(['.', ',', '!', '?', ';', ':']);
                    if !rest.is_empty() {
                        return rest.to_string();
                    }
                }
            }
        }
    }
    String::new()
}

/// What a reply waits for.
#[derive(Debug, PartialEq, Eq)]
pub enum Invite {
    /// An offer to do something: a plain yes fits.
    Offer,
    /// A real question: nothing is guessed without a model.
    Question,
    None,
}

/// Whether a reply ends by asking, and what kind of answer fits.
pub fn invites(reply: &str) -> Invite {
    let trimmed = reply.trim();
    let last = trimmed
        .rsplit(['.', '!', '\n'])
        .find(|s| !s.trim().is_empty())
        .unwrap_or("")
        .trim();
    if !(last.ends_with('?') || last.ends_with('\u{061F}')) {
        return Invite::None;
    }
    let l = last.to_lowercase();
    let offers = [
        "want me to",
        "should i",
        "shall i",
        "would you like me to",
        "do you want me to",
        "may i",
    ];
    let choice = [" or "];
    if offers.iter().any(|o| l.contains(o)) && !choice.iter().any(|c| l.contains(c)) {
        Invite::Offer
    } else {
        Invite::Question
    }
}

/// The plain yes shown after an offer.
pub const YES: &str = "Yes, go ahead";

#[cfg(test)]
mod tests {
    use super::*;

    fn past() -> Vec<String> {
        let mut l = Vec::new();
        learn(&mut l, "run the tests and fix what fails");
        learn(&mut l, "add a dark mode switch to the settings page");
        l
    }

    #[test]
    fn finishes_a_past_message_that_starts_the_same_way() {
        assert_eq!(complete(&past(), "add a dark"), " mode switch to the");
    }

    #[test]
    fn finds_the_last_words_inside_a_past_message() {
        assert_eq!(complete(&past(), "please fix what"), " fails");
    }

    #[test]
    fn finishes_a_word_used_before() {
        assert_eq!(complete(&past(), "open setti"), "ngs");
    }

    #[test]
    fn says_nothing_for_short_input_or_commands() {
        assert_eq!(complete(&past(), "a"), "");
        assert_eq!(complete(&past(), "/sett"), "");
    }

    #[test]
    fn never_keeps_a_key_or_a_command() {
        let mut l = Vec::new();
        let key = format!("sk-proj-{}", "x".repeat(32));
        learn(&mut l, &format!("my key is {key}"));
        learn(&mut l, "/settings");
        assert!(l.is_empty());
    }

    #[test]
    fn keeps_newest_first_once_each() {
        let mut l = Vec::new();
        learn(&mut l, "first message");
        learn(&mut l, "second message");
        learn(&mut l, "First Message");
        assert_eq!(l, vec!["First Message".to_string(), "second message".to_string()]);
    }

    #[test]
    fn an_offer_invites_a_yes_and_a_choice_does_not() {
        assert_eq!(invites("Done. Want me to run the tests?"), Invite::Offer);
        assert_eq!(invites("Should I use tabs or spaces?"), Invite::Question);
        assert_eq!(invites("All done."), Invite::None);
    }
}
