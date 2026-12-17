//! Talking to models: local ones (Ollama, LM Studio) and cloud ones with the
//! person's own key. Three ways of speaking cover them all: the OpenAI-style
//! chat (LM Studio and most cloud providers), Anthropic's messages, and
//! Ollama's own (src/ollama.rs), which takes a window size. All stream, so answers, thinking and tool calls arrive as they are
//! written.
//!
//! Model lists are asked of each provider, never written into the code: a
//! hard-coded list goes stale as providers retire models.

use crate::keys::Keys;
use futures::StreamExt;
use serde_json::{json, Value};
use std::time::Duration;

/// A provider HashGentic can talk to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provider {
    pub id: String,
    pub label: String,
    pub base: String,
    pub local: bool,
    pub wire: Wire,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wire {
    OpenAi,
    Anthropic,
    Ollama,
}

/// Cloud providers: id, label, API base, and the key name looked up.
pub const CLOUD: &[(&str, &str, &str, Wire)] = &[
    ("openai", "OpenAI", "https://api.openai.com/v1", Wire::OpenAi),
    (
        "anthropic",
        "Anthropic",
        "https://api.anthropic.com/v1",
        Wire::Anthropic,
    ),
    (
        "gemini",
        "Google Gemini",
        "https://generativelanguage.googleapis.com/v1beta/openai",
        Wire::OpenAi,
    ),
    ("openrouter", "OpenRouter", "https://openrouter.ai/api/v1", Wire::OpenAi),
    ("groq", "Groq", "https://api.groq.com/openai/v1", Wire::OpenAi),
    ("deepseek", "DeepSeek", "https://api.deepseek.com/v1", Wire::OpenAi),
    ("mistral", "Mistral", "https://api.mistral.ai/v1", Wire::OpenAi),
    ("moonshot", "Moonshot", "https://api.moonshot.ai/v1", Wire::OpenAi),
    ("cerebras", "Cerebras", "https://api.cerebras.ai/v1", Wire::OpenAi),
    ("xai", "xAI", "https://api.x.ai/v1", Wire::OpenAi),
];

pub fn ollama_base() -> String {
    let h = std::env::var("OLLAMA_HOST").unwrap_or_else(|_| "http://localhost:11434".into());
    let h = if h.starts_with("http") {
        h
    } else {
        format!("http://{h}")
    };
    h.trim_end_matches('/').trim_end_matches("/v1").to_string()
}

pub fn lmstudio_base() -> String {
    std::env::var("LMSTUDIO_URL").unwrap_or_else(|_| "http://localhost:1234/v1".into())
}

/// Ports where local model servers usually answer in the OpenAI style, besides
/// Ollama's and LM Studio's: the common defaults of llama.cpp's server,
/// llamafile, vLLM, Jan, KoboldCpp, GPT4All and text-generation servers.
/// More can be named in `HASHGENTIC_LOCAL_PORTS` (comma-separated).
pub const LOCAL_PORTS: &[u16] = &[8080, 8000, 1337, 5000, 5001, 4891, 8001];

/// The ports looked at for local servers.
pub fn local_ports() -> Vec<u16> {
    let mut ports: Vec<u16> = LOCAL_PORTS.to_vec();
    if let Ok(extra) = std::env::var("HASHGENTIC_LOCAL_PORTS") {
        for p in extra.split([',', ' ']).filter_map(|p| p.trim().parse().ok()) {
            if !ports.contains(&p) {
                ports.push(p);
            }
        }
    }
    ports
}

pub fn provider(id: &str) -> Option<Provider> {
    let make = |id: &str, label: &str, base: String, local: bool, wire: Wire| Provider {
        id: id.to_string(),
        label: label.to_string(),
        base,
        local,
        wire,
    };
    match id {
        "ollama" => Some(make("ollama", "Ollama", ollama_base(), true, Wire::Ollama)),
        "lmstudio" => Some(make("lmstudio", "LM Studio", lmstudio_base(), true, Wire::OpenAi)),
        // A server found on a port of this computer: local-8080 and the like.
        _ if id.strip_prefix("local-").and_then(|p| p.parse::<u16>().ok()).is_some() => {
            let port = &id["local-".len()..];
            Some(make(
                id,
                &format!("Local server :{port}"),
                format!("http://127.0.0.1:{port}/v1"),
                true,
                Wire::OpenAi,
            ))
        }
        _ => CLOUD
            .iter()
            .find(|c| c.0 == id)
            .map(|c| make(c.0, c.1, c.2.to_string(), false, c.3))
            .or_else(|| {
                endpoints().into_iter().find(|(n, _)| n == id).map(|(n, url)| {
                    let local = is_local_url(&url);
                    make(&n, &n, url.trim_end_matches('/').to_string(), local, Wire::OpenAi)
                })
            }),
    }
}

/// Whether a URL points at this computer.
pub fn is_local_url(url: &str) -> bool {
    let host = url
        .split("://")
        .nth(1)
        .unwrap_or(url)
        .split(['/', ':'])
        .next()
        .unwrap_or("");
    matches!(host, "localhost" | "127.0.0.1" | "[::1]" | "0.0.0.0")
}

/// Custom endpoints added with /endpoint: any OpenAI-style server, by name.
/// Kept in `~/.hashgentic/endpoints.toml` as `name = "https://host/v1"`.
pub fn endpoints() -> Vec<(String, String)> {
    let path = crate::settings::home().join("endpoints.toml");
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| t.parse::<toml::Table>().ok())
        .map(|t| {
            t.into_iter()
                .filter_map(|(k, v)| v.as_str().map(|u| (k, u.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

/// Adds or removes a custom endpoint (an empty `url` removes it).
pub fn set_endpoint(name: &str, url: &str) -> std::io::Result<()> {
    let path = crate::settings::home().join("endpoints.toml");
    let mut t: toml::Table = std::fs::read_to_string(&path)
        .ok()
        .and_then(|x| x.parse().ok())
        .unwrap_or_default();
    if url.is_empty() {
        t.remove(name);
    } else {
        t.insert(name.to_string(), toml::Value::String(url.to_string()));
    }
    std::fs::create_dir_all(crate::settings::home())?;
    std::fs::write(path, toml::to_string(&t).unwrap_or_default())
}

/// A model as it is stored: `provider/model`, like `ollama/qwen3-coder:30b`.
pub fn split(full: &str) -> Option<(Provider, String)> {
    let (p, m) = full.split_once('/')?;
    Some((provider(p)?, m.to_string()))
}

// ── Conversation ──────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: Value,
}

#[derive(Clone, Debug)]
pub enum Msg {
    User(String),
    Assistant {
        text: String,
        calls: Vec<ToolCall>,
        /// Thinking blocks as the provider sent them, kept so they can be sent
        /// back where the provider requires it.
        thinking: Vec<Value>,
    },
    Tool {
        id: String,
        name: String,
        content: String,
    },
    /// Pictures for the model to see: attached by the person or opened by a tool.
    Images(Vec<crate::media::Picture>),
}

pub struct ToolSpec {
    pub name: &'static str,
    pub description: String,
    pub schema: Value,
}

/// What a stream gives, piece by piece.
#[derive(Debug)]
pub enum Piece {
    Text(String),
    Thinking(String),
    Call(ToolCall),
    /// A whole thinking block, to send back later (Anthropic).
    ThinkingBlock(Value),
    Usage {
        input: u64,
        output: u64,
    },
    /// Tokens a second, as the server timed them itself.
    Speed(f64),
}

pub struct Request<'a> {
    pub provider: &'a Provider,
    pub model: &'a str,
    pub system: &'a str,
    pub messages: &'a [Msg],
    pub tools: &'a [ToolSpec],
    /// "off", "low", "medium", "high" or "max".
    pub effort: &'a str,
    pub keys: &'a Keys,
    /// The most tokens a local model may be given (Settings, Model, Context size).
    pub ceiling: u64,
    /// Set to stop reading the reply part-way (a model repeating itself).
    pub halt: Option<&'a std::sync::atomic::AtomicBool>,
}

fn halted(req: &Request) -> bool {
    req.halt.is_some_and(|h| h.load(std::sync::atomic::Ordering::Relaxed))
}

/// One client for every model request: connections and TLS sessions are
/// reused, so a turn does not pay to connect again.
pub(crate) fn client() -> reqwest::Client {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(10))
                .pool_idle_timeout(Duration::from_secs(90))
                .tcp_keepalive(Duration::from_secs(30))
                .user_agent(concat!("hashgentic/", env!("CARGO_PKG_VERSION")))
                .build()
                .expect("http client")
        })
        .clone()
}

/// Streams one model turn, calling `on` for every piece. Returns an error
/// string a person can read.
pub async fn stream(req: &Request<'_>, mut on: impl FnMut(Piece)) -> Result<(), String> {
    // Cloud requests pass the cap; a local model costs nothing to ask.
    let _slot = if req.provider.local {
        None
    } else {
        Some(cloud_slot().await)
    };
    match req.provider.wire {
        Wire::OpenAi => stream_openai(req, &mut on).await,
        Wire::Anthropic => stream_anthropic(req, &mut on, true).await,
        Wire::Ollama => crate::ollama::stream(req, &mut on).await,
    }
}

/// Cloud requests across the whole program, helpers included: at most this
/// many in any minute, and this many at once. A run that goes wrong, or text
/// that talks the agent into repeating itself, then spends a quota no faster
/// than this. A request over the cap waits for a place.
pub const CLOUD_PER_MINUTE: usize = 60;
pub const CLOUD_AT_ONCE: usize = 6;

/// A place under the cap, held until the request's answer is read.
pub async fn cloud_slot() -> tokio::sync::SemaphorePermit<'static> {
    static AT_ONCE: std::sync::OnceLock<tokio::sync::Semaphore> = std::sync::OnceLock::new();
    static SENT: std::sync::OnceLock<std::sync::Mutex<std::collections::VecDeque<std::time::Instant>>> =
        std::sync::OnceLock::new();
    let permit = AT_ONCE
        .get_or_init(|| tokio::sync::Semaphore::new(CLOUD_AT_ONCE))
        .acquire()
        .await
        .expect("never closed");
    let sent = SENT.get_or_init(Default::default);
    loop {
        let wait = {
            let mut q = sent.lock().unwrap_or_else(|e| e.into_inner());
            let now = std::time::Instant::now();
            while q
                .front()
                .is_some_and(|t| now.duration_since(*t) >= Duration::from_secs(60))
            {
                q.pop_front();
            }
            if q.len() < CLOUD_PER_MINUTE {
                q.push_back(now);
                None
            } else {
                q.front()
                    .map(|t| Duration::from_secs(60).saturating_sub(now.duration_since(*t)))
            }
        };
        match wait {
            None => return permit,
            Some(w) => tokio::time::sleep(w.max(Duration::from_millis(50))).await,
        }
    }
}

fn key_for(req: &Request) -> Result<Option<String>, String> {
    if req.provider.local {
        return Ok(None);
    }
    req.keys.get(&req.provider.id).map(Some).ok_or_else(|| {
        format!(
            "no key for {}: add one with /key {} <your key>",
            req.provider.label, req.provider.id
        )
    })
}

/// Reads server-sent events from a response, calling `on_data` with each
/// `data:` payload.
/// How long a model may stay silent, before its first word or between two.
pub(crate) const SILENT_FOR: Duration = Duration::from_secs(120);

async fn sse(resp: reqwest::Response, mut on_data: impl FnMut(&str) -> bool) -> Result<(), String> {
    let mut body = resp.bytes_stream();
    let mut buf = String::new();
    loop {
        let chunk = match tokio::time::timeout(SILENT_FOR, body.next()).await {
            Ok(Some(c)) => c,
            Ok(None) => break,
            Err(_) => return Err("the model sent nothing for two minutes, so the turn was stopped".into()),
        };
        let chunk = chunk.map_err(|e| format!("the connection broke: {e}"))?;
        buf.push_str(&String::from_utf8_lossy(&chunk));
        while let Some(nl) = buf.find('\n') {
            let line = buf[..nl].trim_end_matches('\r').to_string();
            buf.drain(..=nl);
            if let Some(data) = line.strip_prefix("data:") {
                let data = data.trim();
                if data == "[DONE]" {
                    return Ok(());
                }
                if !on_data(data) {
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

pub(crate) async fn check(resp: reqwest::Response, label: &str) -> Result<reqwest::Response, String> {
    if resp.status().is_success() {
        return Ok(resp);
    }
    let code = resp.status().as_u16();
    let text = resp.text().await.unwrap_or_default();
    let detail: String = serde_json::from_str::<Value>(&text)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .or_else(|| v.pointer("/error"))
                .or_else(|| v.pointer("/message"))
                .and_then(|m| m.as_str().map(str::to_string))
        })
        .unwrap_or_else(|| text.chars().take(240).collect());
    let hint = match code {
        401 | 403 => " (check the key with /key)",
        404 => " (is the model name right? /model lists what is there)",
        429 => " (rate limit or quota reached; try again later)",
        _ => "",
    };
    Err(format!(
        "{label} answered {code}: {}{hint}",
        crate::secrets::redact(&detail)
    ))
}

// ── OpenAI-style ──────────────────────────────────────────────────────────

/// Providers whose guides ask for a turn's thinking to come back with its
/// tool work, in `reasoning_content`.
fn carries_reasoning(p: &Provider) -> bool {
    matches!(p.id.as_str(), "deepseek" | "moonshot")
}

fn openai_messages(system: &str, messages: &[Msg], carry: bool) -> Vec<Value> {
    let mut out = vec![json!({ "role": "system", "content": system })];
    for m in messages {
        match m {
            Msg::User(t) => out.push(json!({ "role": "user", "content": t })),
            Msg::Assistant { text, calls, thinking } => {
                let mut v = json!({ "role": "assistant", "content": text });
                if carry {
                    if let Some(r) = thinking.iter().find_map(|b| b["reasoning_content"].as_str()) {
                        v["reasoning_content"] = json!(r);
                    }
                }
                if !calls.is_empty() {
                    v["tool_calls"] = calls
                        .iter()
                        .map(|c| json!({ "id": c.id, "type": "function", "function": { "name": c.name, "arguments": c.args.to_string() } }))
                        .collect();
                }
                out.push(v);
            }
            Msg::Tool { id, name, content } => {
                out.push(json!({ "role": "tool", "tool_call_id": id, "name": name, "content": content }))
            }
            Msg::Images(pics) => {
                let mut parts = vec![
                    json!({ "type": "text", "text": pics.iter().map(|p| p.note.as_str()).collect::<Vec<_>>().join("; ") }),
                ];
                for p in pics {
                    parts.push(json!({ "type": "image_url", "image_url": { "url": format!("data:{};base64,{}", p.media_type, p.data) } }));
                }
                out.push(json!({ "role": "user", "content": parts }));
            }
        }
    }
    out
}

/// Splits text into what is inside `<think>` tags and what is not, across
/// chunk boundaries. Local reasoning models write their thinking this way.
#[derive(Default)]
pub struct ThinkSplitter {
    inside: bool,
    pending: String,
}

impl ThinkSplitter {
    pub fn feed(&mut self, chunk: &str, on: &mut impl FnMut(Piece)) {
        self.pending.push_str(chunk);
        loop {
            let tag = if self.inside { "</think>" } else { "<think>" };
            if let Some(i) = self.pending.find(tag) {
                let before: String = self.pending.drain(..i).collect();
                self.pending.drain(..tag.len());
                self.emit(before, on);
                self.inside = !self.inside;
                continue;
            }
            // Keep a possible partial tag at the end for the next chunk.
            let keep = (1..tag.len())
                .rev()
                .find(|&k| self.pending.ends_with(&tag[..k]))
                .unwrap_or(0);
            let cut = self.pending.len() - keep;
            let out: String = self.pending.drain(..cut).collect();
            self.emit(out, on);
            return;
        }
    }

    fn emit(&self, s: String, on: &mut impl FnMut(Piece)) {
        if s.is_empty() {
            return;
        }
        on(if self.inside {
            Piece::Thinking(s)
        } else {
            Piece::Text(s)
        });
    }
}

async fn stream_openai(req: &Request<'_>, on: &mut impl FnMut(Piece)) -> Result<(), String> {
    let key = key_for(req)?;
    let mut body = json!({
        "model": req.model,
        "messages": openai_messages(req.system, req.messages, carries_reasoning(req.provider)),
        "stream": true,
    });
    if !req.tools.is_empty() {
        body["tools"] = req
            .tools
            .iter()
            .map(|t| json!({ "type": "function", "function": { "name": t.name, "description": t.description, "parameters": t.schema } }))
            .collect();
    }
    // Cloud providers and LM Studio say what they read and wrote at the end.
    if !req.provider.local || req.provider.id == "lmstudio" {
        body["stream_options"] = json!({ "include_usage": true });
    }
    if req.provider.id == "openai" && req.effort != "off" {
        let e = match req.effort {
            "low" => "low",
            "medium" => "medium",
            _ => "high",
        };
        body["reasoning_effort"] = json!(e);
    }
    let mut r = client()
        .post(format!("{}/chat/completions", req.provider.base))
        .json(&body);
    if let Some(k) = key {
        r = r.bearer_auth(k);
    }
    let resp = tokio::time::timeout(SILENT_FOR, r.send())
        .await
        .map_err(|_| format!("{} did not answer within two minutes", req.provider.label))?
        .map_err(|e| unreachable_msg(req.provider, &e))?;
    let resp = check(resp, &req.provider.label).await?;

    // Tool calls arrive in pieces, by index.
    let mut calls: Vec<(String, String, String)> = Vec::new();
    let mut think = ThinkSplitter::default();
    let mut reasoning = String::new();
    let carry = carries_reasoning(req.provider);
    sse(resp, |data| {
        if halted(req) {
            return false;
        }
        let Ok(v) = serde_json::from_str::<Value>(data) else {
            return true;
        };
        if let Some(u) = v.get("usage").filter(|u| !u.is_null()) {
            on(Piece::Usage {
                input: u["prompt_tokens"].as_u64().unwrap_or(0),
                output: u["completion_tokens"].as_u64().unwrap_or(0),
            });
        }
        let Some(delta) = v.pointer("/choices/0/delta") else {
            return true;
        };
        for k in ["reasoning_content", "reasoning"] {
            if let Some(t) = delta.get(k).and_then(Value::as_str) {
                if !t.is_empty() {
                    if carry {
                        reasoning.push_str(t);
                    }
                    on(Piece::Thinking(t.to_string()));
                }
            }
        }
        if let Some(t) = delta.get("content").and_then(Value::as_str) {
            think.feed(t, on);
        }
        if let Some(tcs) = delta.get("tool_calls").and_then(Value::as_array) {
            for tc in tcs {
                let i = tc["index"].as_u64().unwrap_or(calls.len() as u64) as usize;
                while calls.len() <= i {
                    calls.push(Default::default());
                }
                if let Some(id) = tc["id"].as_str() {
                    calls[i].0 = id.to_string();
                }
                if let Some(n) = tc.pointer("/function/name").and_then(Value::as_str) {
                    calls[i].1.push_str(n);
                }
                if let Some(a) = tc.pointer("/function/arguments").and_then(Value::as_str) {
                    calls[i].2.push_str(a);
                }
            }
        }
        true
    })
    .await?;
    if !reasoning.is_empty() {
        on(Piece::ThinkingBlock(json!({ "reasoning_content": reasoning })));
    }
    for (n, (id, name, args)) in calls.into_iter().enumerate() {
        if name.is_empty() {
            continue;
        }
        let args = object_args(serde_json::from_str(&args).unwrap_or_else(|_| json!({ "_unreadable": args })));
        let id = if id.is_empty() { format!("call_{n}") } else { id };
        on(Piece::Call(ToolCall { id, name, args }));
    }
    Ok(())
}

/// Tool arguments as a JSON object, whatever shape the model sent: a string
/// holding JSON is read, anything else that is not an object is wrapped.
pub fn object_args(v: Value) -> Value {
    match v {
        Value::Object(_) => v,
        Value::String(s) => match serde_json::from_str::<Value>(&s) {
            Ok(inner @ Value::Object(_)) => inner,
            _ => json!({ "_unreadable": s }),
        },
        Value::Null => json!({}),
        other => json!({ "_unreadable": other.to_string() }),
    }
}

// ── Anthropic ─────────────────────────────────────────────────────────────

/// Marks the end of the conversation so far for caching: the next turn reads
/// everything before it from the cache.
fn cache_last(messages: &mut [Value]) {
    let Some(last) = messages.last_mut() else { return };
    if last["content"].is_string() {
        let t = last["content"].take();
        last["content"] = json!([{ "type": "text", "text": t }]);
    }
    if let Some(block) = last["content"].as_array_mut().and_then(|a| a.last_mut()) {
        block["cache_control"] = json!({ "type": "ephemeral" });
    }
}

fn anthropic_messages(messages: &[Msg]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for m in messages {
        match m {
            Msg::User(t) => out.push(json!({ "role": "user", "content": t })),
            Msg::Assistant { text, calls, thinking } => {
                // Only Anthropic's own blocks: another provider's thinking stays with it.
                let mut content: Vec<Value> = thinking
                    .iter()
                    .filter(|b| matches!(b["type"].as_str(), Some("thinking" | "redacted_thinking")))
                    .cloned()
                    .collect();
                if !text.is_empty() {
                    content.push(json!({ "type": "text", "text": text }));
                }
                for c in calls {
                    content.push(json!({ "type": "tool_use", "id": c.id, "name": c.name, "input": c.args }));
                }
                if content.is_empty() {
                    content.push(json!({ "type": "text", "text": "(no text)" }));
                }
                out.push(json!({ "role": "assistant", "content": content }));
            }
            Msg::Images(pics) => {
                let mut blocks: Vec<Value> = Vec::new();
                for p in pics {
                    blocks.push(json!({ "type": "image", "source": { "type": "base64", "media_type": p.media_type, "data": p.data } }));
                }
                blocks.push(json!({ "type": "text", "text": pics.iter().map(|p| p.note.as_str()).collect::<Vec<_>>().join("; ") }));
                // Pictures join the user message before them, so turns keep alternating.
                if let Some(last) = out.last_mut() {
                    if last["role"] == "user" {
                        if last["content"].is_string() {
                            let t = last["content"].take();
                            last["content"] = json!([{ "type": "text", "text": t }]);
                        }
                        last["content"].as_array_mut().expect("array").extend(blocks);
                        continue;
                    }
                }
                out.push(json!({ "role": "user", "content": blocks }));
            }
            Msg::Tool { id, content, .. } => {
                let block = json!({ "type": "tool_result", "tool_use_id": id, "content": content });
                // Results of one turn go together in one user message.
                if let Some(last) = out.last_mut() {
                    if last["role"] == "user" && last["content"].is_array() {
                        last["content"].as_array_mut().expect("array").push(block);
                        continue;
                    }
                }
                out.push(json!({ "role": "user", "content": [block] }));
            }
        }
    }
    out
}

async fn stream_anthropic(req: &Request<'_>, on: &mut impl FnMut(Piece), with_thinking: bool) -> Result<(), String> {
    let key = key_for(req)?.unwrap_or_default();
    let budget = match req.effort {
        "low" => 2048,
        "medium" => 6000,
        "high" => 16000,
        "max" => 32000,
        _ => 0,
    };
    let mut messages = anthropic_messages(req.messages);
    cache_last(&mut messages);
    let mut body = json!({
        "model": req.model,
        "max_tokens": 32000 + budget,
        // The system prompt and the tools rarely change: cached, they are
        // read again at a fraction of the cost and time.
        "system": [{ "type": "text", "text": req.system, "cache_control": { "type": "ephemeral" } }],
        "messages": messages,
        "stream": true,
    });
    if !req.tools.is_empty() {
        let mut tools: Vec<Value> = req
            .tools
            .iter()
            .map(|t| json!({ "name": t.name, "description": t.description, "input_schema": t.schema }))
            .collect();
        if let Some(last) = tools.last_mut() {
            last["cache_control"] = json!({ "type": "ephemeral" });
        }
        body["tools"] = Value::Array(tools);
    }
    if with_thinking && budget > 0 {
        body["thinking"] = json!({ "type": "enabled", "budget_tokens": budget });
    }
    let send = client()
        .post(format!("{}/messages", req.provider.base))
        .header("x-api-key", key)
        .header("anthropic-version", "2023-06-01")
        .json(&body)
        .send();
    let resp = tokio::time::timeout(SILENT_FOR, send)
        .await
        .map_err(|_| format!("{} did not answer within two minutes", req.provider.label))?
        .map_err(|e| unreachable_msg(req.provider, &e))?;
    if resp.status().as_u16() == 400 && with_thinking && budget > 0 {
        // A model without extended thinking refuses the field: ask again without it.
        let text = resp.text().await.unwrap_or_default();
        if text.contains("thinking") {
            return Box::pin(stream_anthropic(req, on, false)).await;
        }
        return Err(format!(
            "{} answered 400: {}",
            req.provider.label,
            crate::secrets::redact(&text)
        ));
    }
    let resp = check(resp, &req.provider.label).await?;

    // Blocks by index: (kind, id, name, text or json, signature).
    let mut blocks: Vec<(String, String, String, String, String)> = Vec::new();
    sse(resp, |data| {
        if halted(req) {
            return false;
        }
        let Ok(v) = serde_json::from_str::<Value>(data) else {
            return true;
        };
        match v["type"].as_str().unwrap_or("") {
            "message_start" => {
                if let Some(u) = v.pointer("/message/usage") {
                    on(Piece::Usage {
                        input: u["input_tokens"].as_u64().unwrap_or(0),
                        output: 0,
                    });
                }
            }
            "content_block_start" => {
                let i = v["index"].as_u64().unwrap_or(0) as usize;
                while blocks.len() <= i {
                    blocks.push(Default::default());
                }
                let b = &v["content_block"];
                blocks[i].0 = b["type"].as_str().unwrap_or("").to_string();
                blocks[i].1 = b["id"].as_str().unwrap_or("").to_string();
                blocks[i].2 = b["name"].as_str().unwrap_or("").to_string();
            }
            "content_block_delta" => {
                let i = v["index"].as_u64().unwrap_or(0) as usize;
                let d = &v["delta"];
                match d["type"].as_str().unwrap_or("") {
                    "text_delta" => on(Piece::Text(d["text"].as_str().unwrap_or("").to_string())),
                    "thinking_delta" => {
                        let t = d["thinking"].as_str().unwrap_or("");
                        if let Some(b) = blocks.get_mut(i) {
                            b.3.push_str(t);
                        }
                        on(Piece::Thinking(t.to_string()));
                    }
                    "signature_delta" => {
                        if let Some(b) = blocks.get_mut(i) {
                            b.4.push_str(d["signature"].as_str().unwrap_or(""));
                        }
                    }
                    "input_json_delta" => {
                        if let Some(b) = blocks.get_mut(i) {
                            b.3.push_str(d["partial_json"].as_str().unwrap_or(""));
                        }
                    }
                    _ => {}
                }
            }
            "content_block_stop" => {
                let i = v["index"].as_u64().unwrap_or(0) as usize;
                if let Some(b) = blocks.get(i) {
                    match b.0.as_str() {
                        "tool_use" => {
                            let args = if b.3.trim().is_empty() {
                                json!({})
                            } else {
                                serde_json::from_str(&b.3).unwrap_or_else(|_| json!({ "_unreadable": b.3 }))
                            };
                            on(Piece::Call(ToolCall {
                                id: b.1.clone(),
                                name: b.2.clone(),
                                args,
                            }));
                        }
                        "thinking" => on(Piece::ThinkingBlock(
                            json!({ "type": "thinking", "thinking": b.3, "signature": b.4 }),
                        )),
                        _ => {}
                    }
                }
            }
            "message_delta" => {
                if let Some(o) = v.pointer("/usage/output_tokens").and_then(Value::as_u64) {
                    on(Piece::Usage { input: 0, output: o });
                }
            }
            "error" => {
                on(Piece::Text(format!(
                    "\n\n{}",
                    v.pointer("/error/message").and_then(Value::as_str).unwrap_or("error")
                )));
                return false;
            }
            _ => {}
        }
        true
    })
    .await
}

pub(crate) fn unreachable_msg(p: &Provider, e: &reqwest::Error) -> String {
    if p.local {
        format!("{} is not answering at {} (is it running?)", p.label, p.base)
    } else if e.is_timeout() {
        format!("{} took too long to answer", p.label)
    } else {
        format!("{} could not be reached ({e})", p.label)
    }
}

// ── Model lists ───────────────────────────────────────────────────────────

/// The models a provider has, asked of the provider itself.
pub async fn list(p: &Provider, keys: &Keys) -> Result<Vec<String>, String> {
    let v = model_list(p, keys).await?;
    if p.id.starts_with("local-") && !v["data"].is_array() {
        return Err("not a model server".into());
    }
    let mut ids: Vec<String> = v["data"]
        .as_array()
        .or_else(|| v["models"].as_array())
        .map(|a| {
            a.iter()
                .filter_map(|m| {
                    m["id"]
                        .as_str()
                        .or_else(|| m["name"].as_str())
                        .map(|s| s.trim_start_matches("models/").to_string())
                })
                .collect()
        })
        .unwrap_or_default();
    ids.retain(|id| {
        !["embed", "whisper", "tts", "dall-e", "image", "moderation", "audio"]
            .iter()
            .any(|w| id.contains(w))
    });
    ids.sort();
    Ok(ids)
}

/// A provider's own model list, as it sent it.
async fn model_list(p: &Provider, keys: &Keys) -> Result<Value, String> {
    let url = match p.wire {
        Wire::Ollama => format!("{}/api/tags", p.base),
        _ => format!("{}/models", p.base),
    };
    // A port that may hold anything is given less time than a known server.
    let wait = if p.id.starts_with("local-") { 2 } else { 6 };
    let mut r = client().get(url).timeout(Duration::from_secs(wait));
    if !p.local {
        let k = keys.get(&p.id).ok_or("no key")?;
        r = match p.wire {
            Wire::Anthropic => r.header("x-api-key", k).header("anthropic-version", "2023-06-01"),
            _ => r.bearer_auth(k),
        };
    }
    let resp = r.send().await.map_err(|e| unreachable_msg(p, &e))?;
    let resp = check(resp, &p.label).await?;
    resp.json().await.map_err(|e| e.to_string())
}

/// The window a model's entry in its provider's list gives, under whichever
/// name the provider uses for it.
pub fn window_in_entry(m: &Value) -> Option<u64> {
    [
        "loaded_context_length",
        "context_length",
        "max_model_len",
        "context_window",
        "max_context_length",
        "max_input_tokens",
        "inputTokenLimit",
    ]
    .iter()
    .find_map(|k| m[*k].as_u64().or_else(|| m["top_provider"][*k].as_u64()))
    .filter(|n| *n >= 1024)
}

/// How many tokens a model can read, from the provider itself, or `None`
/// when it does not say. Asked once per model and remembered.
pub async fn window_of(p: &Provider, model: &str, keys: &Keys) -> Option<u64> {
    static SEEN: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Option<u64>>>> =
        std::sync::OnceLock::new();
    let seen = SEEN.get_or_init(Default::default);
    let key = format!("{}|{model}", p.base);
    if let Some(w) = seen.lock().ok().and_then(|m| m.get(&key).copied()) {
        return w;
    }
    let w = match p.wire {
        Wire::Ollama => crate::ollama::info(&p.base, model).await.window,
        _ if p.id.starts_with("local-") => {
            // llama.cpp's server says its window in its settings; vLLM in its model list.
            let host = p.base.trim_end_matches('/').trim_end_matches("/v1");
            let props = client()
                .get(format!("{host}/props"))
                .timeout(Duration::from_secs(3))
                .send()
                .await
                .ok();
            let from_props = match props {
                Some(r) if r.status().is_success() => r.json::<Value>().await.ok().and_then(|v| {
                    v.pointer("/default_generation_settings/n_ctx")
                        .or_else(|| v.get("n_ctx"))
                        .and_then(Value::as_u64)
                }),
                _ => None,
            };
            match from_props {
                Some(n) => Some(n),
                None => model_list(p, keys).await.ok().and_then(|v| {
                    v["data"]
                        .as_array()?
                        .iter()
                        .find(|m| m["id"].as_str() == Some(model))
                        .and_then(window_in_entry)
                }),
            }
        }
        _ if p.id == "lmstudio" => {
            // LM Studio's own list says the window a model is loaded with.
            let host = p.base.trim_end_matches('/').trim_end_matches("/v1");
            let got = client()
                .get(format!("{host}/api/v0/models/{model}"))
                .timeout(Duration::from_secs(6))
                .send()
                .await
                .ok();
            match got {
                Some(r) if r.status().is_success() => r.json::<Value>().await.ok().and_then(|v| window_in_entry(&v)),
                _ => None,
            }
        }
        _ => model_list(p, keys).await.ok().and_then(|v| {
            v["data"]
                .as_array()
                .or_else(|| v["models"].as_array())?
                .iter()
                .find(|m| {
                    m["id"]
                        .as_str()
                        .or_else(|| m["name"].as_str())
                        .map(|s| s.trim_start_matches("models/"))
                        == Some(model)
                })
                .and_then(window_in_entry)
        }),
    };
    if let Ok(mut m) = seen.lock() {
        m.insert(key, w);
    }
    w
}

/// Frees a local model from memory now. `model` empty frees every model the
/// server holds. Returns what was done, in words.
pub async fn drop_model(p: &Provider, model: &str) -> Result<String, String> {
    if !p.local {
        return Err("a cloud model uses no memory on this computer".into());
    }
    match p.wire {
        Wire::Ollama => {
            let loaded: Vec<String> = match client()
                .get(format!("{}/api/ps", p.base))
                .timeout(Duration::from_secs(4))
                .send()
                .await
            {
                Ok(r) => r
                    .json::<Value>()
                    .await
                    .ok()
                    .and_then(|v| v["models"].as_array().cloned())
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|m| m["name"].as_str().or_else(|| m["model"].as_str()).map(str::to_string))
                    .collect(),
                Err(e) => return Err(unreachable_msg(p, &e)),
            };
            let targets: Vec<String> = if model.is_empty() {
                loaded.clone()
            } else {
                loaded
                    .iter()
                    .filter(|m| *m == model || m.trim_end_matches(":latest") == model)
                    .cloned()
                    .collect()
            };
            if targets.is_empty() {
                return Ok(if model.is_empty() {
                    "Ollama holds no model in memory now".into()
                } else {
                    format!("{model} is not in memory now")
                });
            }
            for m in &targets {
                // A request that keeps the model for no time at all unloads it.
                let _ = client()
                    .post(format!("{}/api/generate", p.base))
                    .json(&json!({ "model": m, "keep_alive": 0 }))
                    .timeout(Duration::from_secs(20))
                    .send()
                    .await;
            }
            crate::ollama::forget_loaded();
            Ok(format!("freed from memory: {}", targets.join(", ")))
        }
        _ if p.id == "lmstudio" => {
            let out = tokio::process::Command::new("lms")
                .args(["unload", "--all"])
                .stdin(std::process::Stdio::null())
                .output()
                .await
                .map_err(|_| {
                    "LM Studio frees a model from its own window (its lms tool is not on this computer)".to_string()
                })?;
            if out.status.success() {
                Ok("LM Studio freed its models from memory".into())
            } else {
                Err("LM Studio did not free its models; unload them in its window".into())
            }
        }
        _ => Err(format!(
            "{} keeps its model until it is stopped in its own window",
            p.label
        )),
    }
}

/// Every model that can be reached now: local servers that answer, and cloud
/// providers that have a key. Runs the lookups together.
pub async fn discover(keys: &Keys) -> Vec<(String, bool)> {
    let mut providers: Vec<Provider> = vec![provider("ollama").expect("known"), provider("lmstudio").expect("known")];
    // Other servers on this computer, on the ports they usually take, unless
    // that port is already Ollama's, LM Studio's or a named endpoint's.
    let taken: Vec<String> = providers
        .iter()
        .map(|p| p.base.clone())
        .chain(endpoints().into_iter().map(|e| e.1))
        .collect();
    for port in local_ports() {
        if let Some(p) = provider(&format!("local-{port}")) {
            if !taken.iter().any(|t| t.contains(&format!(":{port}"))) {
                providers.push(p);
            }
        }
    }
    for c in CLOUD {
        if keys.get(c.0).is_some() {
            providers.push(provider(c.0).expect("known"));
        }
    }
    for (name, _) in endpoints() {
        if let Some(p) = provider(&name) {
            providers.push(p);
        }
    }
    let lookups = providers.iter().map(|p| async move { (p, list(p, keys).await) });
    let results = futures::future::join_all(lookups).await;
    let mut out = Vec::new();
    for (p, r) in results {
        if let Ok(ids) = r {
            for id in ids {
                out.push((format!("{}/{id}", p.id), p.local));
            }
        }
    }
    out
}

/// Only an unambiguous chat model on a standard loopback server is a startup default.
/// Never select a remote provider, a generic port or a cloud-backed catalogue entry.
pub fn startup_model(found: &[(String, bool)]) -> Option<&str> {
    let mut choices = found.iter().filter_map(|(name, local)| {
        if !local {
            return None;
        }
        let (provider, id) = split(name)?;
        let base = reqwest::Url::parse(&provider.base).ok()?;
        loopback_chat(&provider.id, base.host_str()?, &id).then_some(name.as_str())
    });
    let only = choices.next()?;
    choices.next().is_none().then_some(only)
}

fn loopback_chat(provider: &str, host: &str, id: &str) -> bool {
    let lower = id.to_ascii_lowercase();
    matches!(provider, "ollama" | "lmstudio")
        && matches!(host, "localhost" | "127.0.0.1" | "[::1]")
        && !id.is_empty()
        && !id.chars().any(char::is_control)
        && !["cloud", "embed", "rerank", "whisper"]
            .iter()
            .any(|word| lower.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_never_spends_a_key_or_guesses_between_models() {
        assert!(loopback_chat("ollama", "127.0.0.1", "coder:3b"));
        assert!(!loopback_chat("ollama", "server.example", "coder:3b"));
        assert!(!loopback_chat("local-8000", "localhost", "coder"));
        assert!(!loopback_chat("ollama", "localhost", "coder:cloud"));
        assert!(!loopback_chat("lmstudio", "localhost", "text-embedding"));
        assert!(startup_model(&[("ollama/a".into(), true), ("ollama/b".into(), true)]).is_none());
        assert!(startup_model(&[("ollama/a".into(), false)]).is_none());
    }

    #[test]
    fn reads_a_models_window_under_each_providers_name_for_it() {
        assert_eq!(
            window_in_entry(&json!({ "id": "a", "context_length": 131072 })),
            Some(131072)
        );
        assert_eq!(
            window_in_entry(&json!({ "id": "a", "context_window": 8192 })),
            Some(8192)
        );
        assert_eq!(
            window_in_entry(&json!({ "id": "a", "max_context_length": 32000 })),
            Some(32000)
        );
        assert_eq!(
            window_in_entry(&json!({ "loaded_context_length": 4096, "max_context_length": 32768 })),
            Some(4096)
        );
        assert_eq!(
            window_in_entry(&json!({ "top_provider": { "context_length": 64000 } })),
            Some(64000)
        );
        assert_eq!(window_in_entry(&json!({ "id": "a" })), None);
        assert_eq!(window_in_entry(&json!({ "context_length": 0 })), None);
    }

    #[tokio::test]
    async fn cloud_requests_are_held_to_a_number_at_once() {
        let mut held = Vec::new();
        for _ in 0..CLOUD_AT_ONCE {
            held.push(cloud_slot().await);
        }
        let more = tokio::time::timeout(Duration::from_millis(150), cloud_slot()).await;
        assert!(more.is_err(), "a seventh request waits");
        held.pop();
        let more = tokio::time::timeout(Duration::from_millis(500), cloud_slot()).await;
        assert!(more.is_ok(), "a place freed is taken");
    }

    #[test]
    fn a_server_on_a_local_port_is_a_provider() {
        let p = provider("local-8080").unwrap();
        assert_eq!(
            (p.base.as_str(), p.local, p.wire),
            ("http://127.0.0.1:8080/v1", true, Wire::OpenAi)
        );
        assert!(provider("local-notaport").is_none());
        assert!(local_ports().contains(&8080) && local_ports().contains(&1337));
        assert_eq!(
            window_in_entry(&json!({ "id": "m", "max_model_len": 16384 })),
            Some(16384)
        );
    }

    #[test]
    fn ollama_is_spoken_to_in_its_own_way_at_its_own_address() {
        let p = provider("ollama").unwrap();
        assert_eq!(p.wire, Wire::Ollama);
        assert!(!p.base.ends_with("/v1"), "{}", p.base);
    }

    #[test]
    fn splits_thinking_tags_across_chunks() {
        let mut s = ThinkSplitter::default();
        let mut out = Vec::new();
        for c in ["<thi", "nk>plan it</th", "ink>Answer"] {
            s.feed(c, &mut |p| out.push(format!("{p:?}")));
        }
        assert_eq!(out, vec!["Thinking(\"plan it\")", "Text(\"Answer\")"]);
    }

    #[test]
    fn knows_local_and_cloud_providers() {
        assert!(provider("ollama").unwrap().local);
        assert!(!provider("openai").unwrap().local);
        let (p, m) = split("ollama/qwen3-coder:30b").unwrap();
        assert_eq!((p.id.as_str(), m.as_str()), ("ollama", "qwen3-coder:30b"));
        assert!(split("nobody/x").is_none());
    }

    #[test]
    fn the_end_of_the_conversation_is_marked_for_the_cache() {
        let mut m = anthropic_messages(&[Msg::User("hello".into())]);
        cache_last(&mut m);
        assert_eq!(m[0]["content"][0]["cache_control"]["type"], "ephemeral");
        assert_eq!(m[0]["content"][0]["text"], "hello");
    }

    #[test]
    fn tool_results_of_one_turn_share_a_message() {
        let msgs = vec![
            Msg::Assistant {
                text: String::new(),
                calls: vec![
                    ToolCall {
                        id: "a".into(),
                        name: "read_file".into(),
                        args: json!({}),
                    },
                    ToolCall {
                        id: "b".into(),
                        name: "read_file".into(),
                        args: json!({}),
                    },
                ],
                thinking: vec![],
            },
            Msg::Tool {
                id: "a".into(),
                name: "read_file".into(),
                content: "1".into(),
            },
            Msg::Tool {
                id: "b".into(),
                name: "read_file".into(),
                content: "2".into(),
            },
        ];
        let v = anthropic_messages(&msgs);
        assert_eq!(v.len(), 2);
        assert_eq!(v[1]["content"].as_array().unwrap().len(), 2);
    }

    /// Frees a model from a server named by OLLAMA_HOST (a stand-in in tests).
    ///   OLLAMA_HOST=http://127.0.0.1:<port> cargo test --lib drop_frees_the_model -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn drop_frees_the_model() {
        let p = provider("ollama").unwrap();
        let first = drop_model(&p, "qwen2.5-coder:7b-instruct-q4_K_M").await.unwrap();
        let again = drop_model(&p, "qwen2.5-coder:7b-instruct-q4_K_M").await.unwrap();
        let all = drop_model(&p, "").await.unwrap();
        println!("{first}\n{again}\n{all}");
        assert!(first.starts_with("freed from memory"));
        assert!(again.contains("not in memory"));
        assert!(all.contains("no model"));
    }
}
