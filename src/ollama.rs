//! Talking to Ollama in its own way.
//!
//! Ollama's OpenAI-style door takes no window size, and a model is then given
//! Ollama's default window, which on most computers is far smaller than the
//! instructions and tools of a coding agent: the start of the request, the
//! instructions, is dropped without a word. Its own chat route takes
//! the window (`num_ctx`), how long to keep the model loaded (`keep_alive`)
//! and whether it should think, and says at the end how many tokens it read
//! and wrote.
//!
//! What a model supports (its window, tools, thinking, pictures) is asked of
//! Ollama once per model and remembered for the session.

use crate::model::{
    check, client, object_args, unreachable_msg, Msg, Piece, Request, ThinkSplitter, ToolCall, SILENT_FOR,
};
use crate::window;
use futures::StreamExt;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

/// How long Ollama keeps a model loaded after a request during a run: long
/// enough for a test run or a pause to read, never for good.
const KEEP_LOADED: &str = "15m";

/// What a model on Ollama supports. `None` where Ollama did not say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub window: Option<u64>,
    pub tools: Option<bool>,
    pub thinking: Option<bool>,
    pub vision: Option<bool>,
    /// Billions of parameters, as Ollama states them.
    pub billions: Option<f64>,
}

fn infos() -> &'static Mutex<HashMap<String, Info>> {
    static M: std::sync::OnceLock<Mutex<HashMap<String, Info>>> = std::sync::OnceLock::new();
    M.get_or_init(Default::default)
}

/// After a model is freed, the window it was loaded with no longer holds.
pub fn forget_loaded() {
    if let Ok(mut m) = loaded().lock() {
        m.clear();
    }
}

/// The window each model was last loaded with.
fn loaded() -> &'static Mutex<HashMap<String, u64>> {
    static M: std::sync::OnceLock<Mutex<HashMap<String, u64>>> = std::sync::OnceLock::new();
    M.get_or_init(Default::default)
}

/// Reads Ollama's description of a model.
pub fn read_show(v: &Value) -> Info {
    let window = v["model_info"].as_object().and_then(|o| {
        o.iter()
            .find(|(k, _)| k.ends_with(".context_length"))
            .and_then(|(_, n)| n.as_u64())
    });
    let caps: Option<Vec<&str>> = v["capabilities"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect());
    let has = |c: &str| caps.as_ref().map(|cs| cs.contains(&c));
    Info {
        window,
        tools: has("tools"),
        thinking: has("thinking"),
        vision: has("vision"),
        billions: v["details"]["parameter_size"]
            .as_str()
            .and_then(crate::fit::billions_from_label),
    }
}

/// What a model supports, asked of Ollama once.
pub async fn info(base: &str, model: &str) -> Info {
    let key = format!("{base}|{model}");
    if let Some(i) = infos().lock().ok().and_then(|m| m.get(&key).cloned()) {
        return i;
    }
    let got = async {
        let resp = client()
            .post(format!("{base}/api/show"))
            .json(&json!({ "model": model }))
            .timeout(Duration::from_secs(8))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        resp.json::<Value>().await.ok()
    }
    .await;
    let i = got.as_ref().map(read_show).unwrap_or_default();
    if got.is_some() {
        if let Ok(mut m) = infos().lock() {
            m.insert(key, i.clone());
        }
    }
    i
}

/// The conversation in Ollama's shape.
pub fn messages(system: &str, msgs: &[Msg]) -> Vec<Value> {
    let mut out = vec![json!({ "role": "system", "content": system })];
    for m in msgs {
        match m {
            Msg::User(t) => out.push(json!({ "role": "user", "content": t })),
            Msg::Assistant { text, calls, .. } => {
                let mut v = json!({ "role": "assistant", "content": text });
                if !calls.is_empty() {
                    v["tool_calls"] = calls
                        .iter()
                        .map(|c| json!({ "function": { "name": c.name, "arguments": c.args } }))
                        .collect();
                }
                out.push(v);
            }
            Msg::Tool { name, content, .. } => {
                out.push(json!({ "role": "tool", "tool_name": name, "content": content }))
            }
            Msg::Images(pics) => out.push(json!({
                "role": "user",
                "content": pics.iter().map(|p| p.note.as_str()).collect::<Vec<_>>().join("; "),
                "images": pics.iter().map(|p| p.data.as_str()).collect::<Vec<_>>(),
            })),
        }
    }
    out
}

/// The tools written into the instructions, for a model that has no tool
/// field: it answers with a call in tags, which the harness reads.
pub fn tools_as_text(tools: &[crate::model::ToolSpec]) -> String {
    let mut s = String::from(
        "\n\n# Tools\nTo use a tool, answer with only this, one call per tag:\n<tool_call>{\"name\": \"tool name\", \"arguments\": {...}}</tool_call>\nThe tools:\n",
    );
    for t in tools {
        let args: Vec<String> = t.schema["properties"]
            .as_object()
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default();
        s.push_str(&format!("- {}({}): {}\n", t.name, args.join(", "), t.description));
    }
    s
}

pub async fn stream(req: &Request<'_>, on: &mut impl FnMut(Piece)) -> Result<(), String> {
    let base = req.provider.base.as_str();
    let i = info(base, req.model).await;
    // A model without tool support refuses a request that carries tools.
    let native_tools = i.tools != Some(false);
    let system = if native_tools || req.tools.is_empty() {
        req.system.to_string()
    } else {
        format!("{}{}", req.system, tools_as_text(req.tools))
    };
    let sent_tools: &[crate::model::ToolSpec] = if native_tools { req.tools } else { &[] };
    let estimate = window::request_tokens(&system, req.messages, sent_tools);
    let key = format!("{base}|{}", req.model);
    let last = loaded().lock().ok().and_then(|m| m.get(&key).copied());
    let ctx = window::local_window(estimate + window::REPLY_ROOM, i.window, req.ceiling, last)
        .map_err(|cap| window::too_long(estimate + window::REPLY_ROOM, cap))?;

    let mut body = json!({
        "model": req.model,
        "messages": messages(&system, req.messages),
        "stream": true,
        "keep_alive": KEEP_LOADED,
        "options": { "num_ctx": ctx },
    });
    if !sent_tools.is_empty() {
        body["tools"] = sent_tools
            .iter()
            .map(|t| json!({ "type": "function", "function": { "name": t.name, "description": t.description, "parameters": t.schema } }))
            .collect();
    }
    if i.thinking == Some(true) {
        body["think"] = if req.model.contains("gpt-oss") {
            json!(match req.effort {
                "low" | "off" => "low",
                "medium" => "medium",
                _ => "high",
            })
        } else {
            json!(req.effort != "off")
        };
    }
    let resp = tokio::time::timeout(SILENT_FOR, client().post(format!("{base}/api/chat")).json(&body).send())
        .await
        .map_err(|_| format!("{} did not answer within two minutes", req.provider.label))?
        .map_err(|e| unreachable_msg(req.provider, &e))?;
    let resp = check(resp, &req.provider.label).await?;
    if let Ok(mut m) = loaded().lock() {
        m.insert(key, ctx);
    }

    let mut think = ThinkSplitter::default();
    let mut n = 0usize;
    let mut body = resp.bytes_stream();
    let mut buf = String::new();
    loop {
        let chunk = match tokio::time::timeout(SILENT_FOR, body.next()).await {
            Ok(Some(c)) => c.map_err(|e| format!("the connection broke: {e}"))?,
            Ok(None) => break,
            Err(_) => return Err("the model sent nothing for two minutes, so the turn was stopped".into()),
        };
        buf.push_str(&String::from_utf8_lossy(&chunk));
        if req.halt.is_some_and(|h| h.load(std::sync::atomic::Ordering::Relaxed)) {
            return Ok(());
        }
        while let Some(nl) = buf.find('\n') {
            let line: String = buf.drain(..=nl).collect();
            if read_line(line.trim(), estimate, &mut think, &mut n, on)? {
                return Ok(());
            }
        }
    }
    read_line(buf.trim(), estimate, &mut think, &mut n, on).map(|_| ())
}

pub(crate) fn invalid_tool_json(error: &str) -> bool {
    error.strip_prefix("Ollama stopped: ").is_some_and(|detail| {
        detail.starts_with("invalid character ") && detail.ends_with("in string literal")
            || detail.starts_with("error parsing tool call")
    })
}

/// One line of Ollama's stream. Returns true when the reply is over.
pub fn read_line(
    line: &str,
    estimate: u64,
    think: &mut ThinkSplitter,
    n: &mut usize,
    on: &mut impl FnMut(Piece),
) -> Result<bool, String> {
    if line.is_empty() {
        return Ok(false);
    }
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return Ok(false);
    };
    if let Some(e) = v["error"].as_str() {
        return Err(format!("Ollama stopped: {}", crate::secrets::redact(e)));
    }
    let m = &v["message"];
    if let Some(t) = m["thinking"].as_str().filter(|t| !t.is_empty()) {
        on(Piece::Thinking(t.to_string()));
    }
    if let Some(t) = m["content"].as_str().filter(|t| !t.is_empty()) {
        think.feed(t, on);
    }
    for c in m["tool_calls"].as_array().into_iter().flatten() {
        let name = c.pointer("/function/name").and_then(Value::as_str).unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let args = object_args(c.pointer("/function/arguments").cloned().unwrap_or(json!({})));
        let id = c["id"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| format!("call_{n}"));
        *n += 1;
        on(Piece::Call(ToolCall {
            id,
            name: name.to_string(),
            args,
        }));
    }
    if v["done"].as_bool() == Some(true) {
        // With part of the conversation already read, Ollama counts only what
        // it read anew; the whole is then the estimate.
        let read = v["prompt_eval_count"].as_u64().unwrap_or(0);
        on(Piece::Usage {
            input: if read * 2 < estimate { estimate } else { read },
            output: v["eval_count"].as_u64().unwrap_or(0),
        });
        // Ollama times its own writing, in nanoseconds.
        if let (Some(n), Some(ns)) = (v["eval_count"].as_u64(), v["eval_duration"].as_u64()) {
            if n >= 10 && ns > 0 {
                on(Piece::Speed(n as f64 / (ns as f64 / 1e9)));
            }
        }
        return Ok(true);
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_a_model_supports() {
        let v = json!({
            "model_info": { "general.architecture": "qwen2", "qwen2.context_length": 32768 },
            "capabilities": ["completion", "tools"]
        });
        assert_eq!(
            read_show(&v),
            Info {
                window: Some(32768),
                tools: Some(true),
                thinking: Some(false),
                vision: Some(false),
                billions: None
            }
        );
        assert_eq!(read_show(&json!({})), Info::default());
    }

    #[test]
    fn reads_a_stream_of_words_calls_and_counts() {
        let mut got = Vec::new();
        let mut think = ThinkSplitter::default();
        let mut n = 0;
        let mut on = |p: Piece| got.push(format!("{p:?}"));
        let lines = [
            r#"{"message":{"role":"assistant","content":"","thinking":"Look first."},"done":false}"#,
            r#"{"message":{"role":"assistant","content":"Reading it."},"done":false}"#,
            r#"{"message":{"role":"assistant","content":"","tool_calls":[{"function":{"name":"read_file","arguments":{"path":"a.rs"}}}]},"done":false}"#,
            r#"{"message":{"role":"assistant","content":""},"done":true,"prompt_eval_count":5000,"eval_count":42}"#,
        ];
        let mut over = false;
        for l in lines {
            over = read_line(l, 6000, &mut think, &mut n, &mut on).unwrap();
        }
        assert!(over);
        let all = got.join("\n");
        assert!(all.contains("Thinking(\"Look first.\")"), "{all}");
        assert!(all.contains("Text(\"Reading it.\")"), "{all}");
        assert!(all.contains("name: \"read_file\"") && all.contains("a.rs"), "{all}");
        assert!(all.contains("Usage { input: 5000, output: 42 }"), "{all}");
    }

    #[test]
    fn ollamas_own_timing_gives_the_speed() {
        let mut got = Vec::new();
        let mut think = ThinkSplitter::default();
        let mut n = 0;
        let mut on = |p: Piece| got.push(format!("{p:?}"));
        read_line(
            r#"{"done":true,"prompt_eval_count":10,"eval_count":100,"eval_duration":2000000000}"#,
            0,
            &mut think,
            &mut n,
            &mut on,
        )
        .unwrap();
        assert!(got.iter().any(|g| g == "Speed(50.0)"), "{got:?}");
    }

    #[test]
    fn a_count_of_only_the_new_part_gives_way_to_the_whole() {
        let mut got = Vec::new();
        let mut think = ThinkSplitter::default();
        let mut n = 0;
        let mut on = |p: Piece| got.push(format!("{p:?}"));
        read_line(
            r#"{"done":true,"prompt_eval_count":300,"eval_count":9}"#,
            9000,
            &mut think,
            &mut n,
            &mut on,
        )
        .unwrap();
        assert!(got[0].contains("input: 9000"), "{got:?}");
    }

    #[test]
    fn an_error_in_the_stream_stops_the_turn_in_words() {
        let mut think = ThinkSplitter::default();
        let mut n = 0;
        let e = read_line(
            r#"{"error":"model ran out of memory"}"#,
            0,
            &mut think,
            &mut n,
            &mut |_| {},
        )
        .unwrap_err();
        assert!(e.contains("out of memory"), "{e}");
    }

    #[test]
    fn calls_and_results_go_back_in_ollamas_shape() {
        let msgs = [
            Msg::Assistant {
                text: String::new(),
                calls: vec![ToolCall {
                    id: "1".into(),
                    name: "read_file".into(),
                    args: json!({ "path": "a" }),
                }],
                thinking: vec![],
            },
            Msg::Tool {
                id: "1".into(),
                name: "read_file".into(),
                content: "text".into(),
            },
        ];
        let v = messages("rules", &msgs);
        assert_eq!(v[0]["role"], "system");
        assert_eq!(v[1]["tool_calls"][0]["function"]["arguments"]["path"], "a");
        assert_eq!(v[2]["tool_name"], "read_file");
    }
}
