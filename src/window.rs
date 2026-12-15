//! How much a model is given to read, and how full that is.
//!
//! A model reads a request into a window of tokens. A local server given a
//! request longer than its window drops the START of it without a word, and
//! the start is the system prompt: the instructions, the rules and the tools.
//! So a local model is told the window to use, sized to what is sent, and a
//! request that still does not fit is refused in words, never cut.
//!
//! The window grows in a few fixed steps, so a local server does not load the
//! model again for every request, and a window the model is already loaded
//! with is kept while it is not much larger than what is needed. It never
//! passes what the model itself supports, nor the most the person allows
//! (Settings, Model, Context size), which keeps memory in check.
//!
//! Sizes are counted at 3.2 characters a token: on the safe side, since code
//! and JSON pack tighter than prose. A provider that reports what it read is
//! believed over the count.

use crate::model::{Msg, ToolSpec};

pub const CHARS_PER_TOKEN: f64 = 3.2;

/// What a picture costs a model to read, in characters' worth.
const PICTURE: usize = 6000;

/// Room left for the answer when a local window is sized.
pub const REPLY_ROOM: u64 = 4096;

/// The window sizes a local model is given, smallest first.
pub const STEPS: &[u64] = &[4096, 8192, 16384, 32768, 65536, 131072, 262144];

/// Characters a message takes when sent.
pub fn msg_len(m: &Msg) -> usize {
    match m {
        Msg::Images(p) => p.len() * PICTURE + p.iter().map(|p| p.note.len()).sum::<usize>(),
        Msg::User(t) => t.len(),
        Msg::Assistant { text, calls, thinking } => {
            text.len()
                + thinking
                    .iter()
                    .map(|b| {
                        b["reasoning_content"]
                            .as_str()
                            .or_else(|| b["thinking"].as_str())
                            .map_or(0, str::len)
                    })
                    .sum::<usize>()
                + calls
                    .iter()
                    .map(|c| c.name.len() + c.args.to_string().len())
                    .sum::<usize>()
        }
        Msg::Tool { content, name, .. } => content.len() + name.len(),
    }
}

/// Characters the tool list takes when sent.
pub fn tools_len(tools: &[ToolSpec]) -> usize {
    tools
        .iter()
        .map(|t| t.name.len() + t.description.len() + t.schema.to_string().len())
        .sum()
}

pub fn tokens(chars: usize) -> u64 {
    (chars as f64 / CHARS_PER_TOKEN).ceil() as u64
}

/// The tokens a whole request takes: instructions, tools and conversation.
pub fn request_tokens(system: &str, messages: &[Msg], tools: &[ToolSpec]) -> u64 {
    tokens(system.len() + tools_len(tools) + messages.iter().map(msg_len).sum::<usize>())
}

/// The window to give a local model for a request of `need` tokens (answer
/// room included), or, when it cannot fit, the most it can be given.
///
/// `model_max` is what the model supports, when known; `ceiling` the most
/// the person allows; `loaded` the window it was last given.
pub fn local_window(need: u64, model_max: Option<u64>, ceiling: u64, loaded: Option<u64>) -> Result<u64, u64> {
    let cap = model_max.map_or(ceiling, |m| m.min(ceiling)).max(STEPS[0]);
    if need > cap {
        return Err(cap);
    }
    // Keep what is loaded while it fits and is not far larger than needed.
    if let Some(l) = loaded {
        if l >= need && l <= cap && l <= (need * 2).max(STEPS[1]) {
            return Ok(l);
        }
    }
    Ok(STEPS.iter().copied().find(|&s| s >= need && s <= cap).unwrap_or(cap))
}

/// Words for a request that does not fit a model's window.
pub fn too_long(need: u64, cap: u64) -> String {
    format!(
        "this conversation needs about {} tokens and the model can be given {} at most, so it was not sent \
         (sending it would cut off the instructions). Use /compact, start a new conversation, or pick a model \
         with a larger window, or raise Settings, Model, Context size.",
        short(need),
        short(cap)
    )
}

fn short(n: u64) -> String {
    if n >= 1000 {
        format!("{}k", n / 1000)
    } else {
        n.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_grows_in_steps_and_never_past_what_is_allowed() {
        assert_eq!(local_window(3000, None, 131072, None), Ok(4096));
        assert_eq!(local_window(9000, Some(32768), 131072, None), Ok(16384));
        assert_eq!(local_window(30000, Some(32768), 131072, None), Ok(32768));
        // The model's own limit, then the person's ceiling.
        assert_eq!(local_window(40000, Some(32768), 131072, None), Err(32768));
        assert_eq!(local_window(70000, None, 65536, None), Err(65536));
        // A model whose limit is not a step gets its limit.
        assert_eq!(local_window(30000, Some(40960), 131072, None), Ok(32768));
        assert_eq!(local_window(35000, Some(40960), 131072, None), Ok(40960));
    }

    #[test]
    fn the_loaded_window_is_kept_while_it_is_close_to_the_need() {
        assert_eq!(local_window(5000, None, 131072, Some(8192)), Ok(8192));
        assert_eq!(local_window(9000, None, 131072, Some(16384)), Ok(16384));
        // Far larger than needed: a smaller step is cheaper on memory.
        assert_eq!(local_window(3000, None, 131072, Some(65536)), Ok(4096));
        // Too small now: grows.
        assert_eq!(local_window(9000, None, 131072, Some(8192)), Ok(16384));
    }

    #[test]
    fn the_instructions_and_tools_are_counted() {
        let tools = [ToolSpec {
            name: "read_file",
            description: "x".repeat(100),
            schema: serde_json::json!({ "type": "object" }),
        }];
        let msgs = [Msg::User("y".repeat(320))];
        let with = request_tokens(&"s".repeat(320), &msgs, &tools);
        let without = request_tokens("", &msgs, &[]);
        assert_eq!(without, 100);
        assert!(with > without + 100 + 30, "{with}");
    }
}
