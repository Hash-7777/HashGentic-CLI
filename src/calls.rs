//! Tool calls as models really write them, put right before they run.
//!
//! A local model is taught one way of calling a tool by the family it comes
//! from, and writes that way whether or not its server turns the call into the
//! tool-call field. A call that is not read is shown as the answer and the
//! tool never runs. The ways read here:
//!
//! - JSON with the call's name and arguments, under any of the usual keys
//!   (`name`, `tool`, `tool_name`, `action`, `function`; `arguments`,
//!   `parameters`, `args`, `input`, `tool_input`, `action_input`, `params`),
//!   or with the arguments written beside the name; one call or a list.
//! - Inside marks: `<tool_call>…</tool_call>`, `<|tool_call|>…`,
//!   `[TOOL_CALLS] […]` and `[TOOL_CALLS]name[ARGS]{…}`, `<|python_tag|>…`,
//!   `functools[…]`, a `tool_code` block, a `json` block holding a whole call.
//! - `<function=name>{…}</function>`, or with one `<parameter=key>value</parameter>`
//!   per argument, closing tags optional; and `<invoke name="…">` with
//!   `<parameter name="…">` lines.
//! - `name(key="value", n=2)` in a tool_code block or ending the reply.
//! - A tool's name alone on a line, then its arguments as JSON.
//! - JSON broken by line breaks typed straight into a string (a file's text).
//!
//! A call is kept only when it names a tool that was offered. A marked call
//! counts wherever it sits, because the mark says what it is. An unmarked one
//! counts only when it opens or ends the reply, so an answer that shows an
//! example among its words is left alone.
//!
//! Then, before a call runs, its arguments are put right against the tool's
//! own description: a key spelt another usual way (`file_path` for `path`,
//! `src` and `dst` for `from` and `to`), a key in other capitals, a number or
//! a yes/no written as text. And a plain `cat`, `type`, `ls` or `dir` is
//! answered by the file tools, which work the same on every system.

use crate::model::{object_args, ToolCall, ToolSpec};
use serde_json::{json, Map, Value};

const NAME_KEYS: &[&str] = &["name", "tool", "tool_name", "action", "function", "recipient_name"];
const ARG_KEYS: &[&str] = &[
    "arguments",
    "parameters",
    "args",
    "input",
    "tool_input",
    "action_input",
    "params",
];

// ── Reading calls out of text ──────────────────────────────────────────────

/// Only stop a stream at a complete, standalone call, never at an inner
/// brace or a line in a multi-line file argument.
pub(crate) fn single_json_call(line: &str, known: &[&str]) -> bool {
    serde_json::from_str::<Value>(line).is_ok_and(|v| v.is_object() && from_value(&v, known).len() == 1)
}

/// Every tool call written in `text` that names one of `known`.
pub fn text_calls(text: &str, known: &[&str]) -> Vec<ToolCall> {
    let mut out = marked_calls(text, known);
    if out.is_empty() {
        out = unmarked_calls(text, known);
    }
    for (i, c) in out.iter_mut().enumerate() {
        c.id = format!("text_{i}");
    }
    out
}

fn call(name: &str, args: Value) -> ToolCall {
    ToolCall {
        id: String::new(),
        name: name.to_string(),
        args: object_args(args),
    }
}

/// A call from a JSON value, under whichever keys the model used.
fn from_value(v: &Value, known: &[&str]) -> Vec<ToolCall> {
    match v {
        Value::Array(items) => items.iter().flat_map(|i| from_value(i, known)).collect(),
        Value::Object(o) => {
            // {"function": {"name": …, "arguments": …}} and {"type": "function", …}
            if let Some(inner) = o.get("function").filter(|f| f.is_object()) {
                return from_value(inner, known);
            }
            let Some((name_key, name)) = NAME_KEYS
                .iter()
                .find_map(|k| o.get(*k).and_then(Value::as_str).map(|n| (*k, n)))
            else {
                return vec![];
            };
            if !known.contains(&name) {
                return vec![];
            }
            let args = ARG_KEYS.iter().find_map(|k| o.get(*k)).cloned().unwrap_or_else(|| {
                // The arguments written beside the name.
                let rest: Map<String, Value> = o
                    .iter()
                    .filter(|(k, _)| k.as_str() != name_key && k.as_str() != "type" && k.as_str() != "id")
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                Value::Object(rest)
            });
            vec![call(name, args)]
        }
        _ => vec![],
    }
}

/// The JSON value starting at `at`, read leniently. Returns it and where it ends.
fn json_at(text: &str, at: usize) -> Option<(Value, usize)> {
    let mut stream = serde_json::Deserializer::from_str(&text[at..]).into_iter::<Value>();
    if let Some(Ok(v)) = stream.next() {
        return Some((v, at + stream.byte_offset()));
    }
    // Line breaks or tabs typed straight into a string: find the end by
    // brackets, mend the strings, read again.
    let end = matching_end(&text[at..])?;
    let raw = &text[at..at + end];
    let mut fixed = String::with_capacity(raw.len() + 16);
    let mut in_str = false;
    let mut escaped = false;
    for ch in raw.chars() {
        if in_str {
            match ch {
                _ if escaped => {
                    escaped = false;
                    fixed.push(ch);
                }
                '\\' => {
                    escaped = true;
                    fixed.push(ch);
                }
                '"' => {
                    in_str = false;
                    fixed.push(ch);
                }
                '\n' => fixed.push_str("\\n"),
                '\r' => fixed.push_str("\\r"),
                '\t' => fixed.push_str("\\t"),
                _ => fixed.push(ch),
            }
        } else {
            if ch == '"' {
                in_str = true;
            }
            fixed.push(ch);
        }
    }
    serde_json::from_str(&fixed).ok().map(|v| (v, at + end))
}

/// Where the bracketed value at the start of `s` closes, strings respected.
fn matching_end(s: &str) -> Option<usize> {
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escaped = false;
    for (i, ch) in s.char_indices() {
        if in_str {
            match ch {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_str = false,
                _ => {}
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' | '[' => depth += 1,
            '}' | ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// Every JSON call in `s`, wherever it sits, with where each starts and ends.
fn json_calls_in(s: &str, known: &[&str]) -> Vec<(usize, usize, ToolCall)> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(rel) = s[i..].find(['{', '[']) {
        let at = i + rel;
        match json_at(s, at) {
            Some((v, end)) => {
                let cs = from_value(&v, known);
                if cs.is_empty() {
                    i = at + 1;
                } else {
                    for c in cs {
                        out.push((at, end, c));
                    }
                    i = end.max(at + 1);
                }
            }
            None => i = at + 1,
        }
    }
    out
}

/// The text after `mark`, up to `close` or the end.
fn regions<'a>(text: &'a str, mark: &str, close: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(rel) = text[i..].find(mark) {
        let start = i + rel + mark.len();
        let end = text[start..].find(close).map(|e| start + e).unwrap_or(text.len());
        out.push(&text[start..end]);
        i = end.max(start);
        if i >= text.len() {
            break;
        }
    }
    out
}

fn marked_calls(text: &str, known: &[&str]) -> Vec<ToolCall> {
    let mut out = Vec::new();
    let mut spans: Vec<&str> = Vec::new();
    for (mark, close) in [
        ("<tool_call>", "</tool_call>"),
        ("<|tool_call|>", "<|/tool_call|>"),
        ("<tool_response>", "</tool_response>"),
        ("<|python_tag|>", "<|eom_id|>"),
        ("functools", "\n\n"),
        ("```tool_code", "```"),
        // A plan in words with each step a json block holding one whole call.
        ("```json", "```"),
        ("<tools>", "</tools>"),
    ] {
        spans.extend(regions(text, mark, close));
    }
    for span in &spans {
        out.extend(json_calls_in(span, known).into_iter().map(|(_, _, c)| c));
        out.extend(python_calls(span, known, false));
    }
    // [TOOL_CALLS] [{…}]  and  [TOOL_CALLS]name[ARGS]{…}
    for span in regions(text, "[TOOL_CALLS]", "\u{0}") {
        let mut found = json_calls_in(span, known)
            .into_iter()
            .map(|(_, _, c)| c)
            .collect::<Vec<_>>();
        for piece in span.split("[TOOL_CALLS]") {
            if let Some((name, rest)) = piece.split_once("[ARGS]") {
                let name = name.trim();
                if known.contains(&name) {
                    if let Some(at) = rest.find('{') {
                        if let Some((v, _)) = json_at(rest, at) {
                            found.push(call(name, v));
                        }
                    }
                }
            }
        }
        out.extend(found);
    }
    out.extend(function_tags(text, known));
    out.extend(invoke_tags(text, known));
    out
}

/// `<function=name>{…}</function>` and `<function=name><parameter=k>v</parameter>`.
fn function_tags(text: &str, known: &[&str]) -> Vec<ToolCall> {
    let mut out = Vec::new();
    for part in text.split("<function=").skip(1) {
        let Some(gt) = part.find('>') else { continue };
        let name = part[..gt].trim().trim_matches('"');
        if !known.contains(&name) {
            continue;
        }
        let body = &part[gt + 1..];
        let body = body.split("</function>").next().unwrap_or(body);
        if body.contains("<parameter=") {
            let mut args = Map::new();
            for p in body.split("<parameter=").skip(1) {
                let Some(gt) = p.find('>') else { continue };
                let key = p[..gt].trim().trim_matches('"').to_string();
                let val = p[gt + 1..].split("</parameter>").next().unwrap_or("");
                args.insert(key, guess_value(val.trim_matches('\n')));
            }
            out.push(call(name, Value::Object(args)));
        } else if let Some(at) = body.find('{') {
            if let Some((v, _)) = json_at(body, at) {
                out.push(call(name, v));
            }
        } else {
            out.push(call(name, json!({})));
        }
    }
    out
}

/// `<invoke name="tool"><parameter name="key">value</parameter></invoke>`.
fn invoke_tags(text: &str, known: &[&str]) -> Vec<ToolCall> {
    let mut out = Vec::new();
    for part in text.split("<invoke name=\"").skip(1) {
        let Some(q) = part.find('"') else { continue };
        let name = &part[..q];
        if !known.contains(&name) {
            continue;
        }
        let body = part.split("</invoke>").next().unwrap_or(part);
        let mut args = Map::new();
        for p in body.split("<parameter name=\"").skip(1) {
            let Some(q) = p.find('"') else { continue };
            let key = p[..q].to_string();
            let Some(gt) = p[q..].find('>') else { continue };
            let val = p[q + gt + 1..].split("</parameter>").next().unwrap_or("");
            args.insert(key, guess_value(val));
        }
        out.push(call(name, Value::Object(args)));
    }
    out
}

/// A value written as text: JSON when it reads as JSON, else the text itself.
fn guess_value(s: &str) -> Value {
    let t = s.trim();
    if t.starts_with(['{', '[']) || t == "true" || t == "false" || t.parse::<f64>().is_ok() {
        if let Ok(v) = serde_json::from_str(t) {
            return v;
        }
    }
    Value::String(s.to_string())
}

/// Calls written in a language's own way: `name(key="value", n=2)` and
/// `name.call(key="value")`. With `ending`, only a call that ends the text.
fn python_calls(text: &str, known: &[&str], ending: bool) -> Vec<ToolCall> {
    let mut out = Vec::new();
    let mut last_end = 0;
    for name in known {
        for (at, _) in text.match_indices(name) {
            if text[..at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
            {
                continue;
            }
            let after_name = &text[at + name.len()..];
            let rest = after_name.strip_prefix(".call").unwrap_or(after_name);
            let Some(inner) = rest.strip_prefix('(') else { continue };
            let Some((args, used)) = keyword_args(inner) else {
                continue;
            };
            last_end = last_end.max(at + name.len() + (after_name.len() - inner.len()) + used);
            out.push((at, call(name, Value::Object(args))));
        }
    }
    if ending && !out.is_empty() && !text[last_end..].trim().trim_matches('`').trim().is_empty() {
        return vec![];
    }
    out.sort_by_key(|(at, _)| *at);
    out.into_iter().map(|(_, c)| c).collect()
}

/// `key="value", n=2, flag=True)`: the arguments and the bytes read, the
/// closing bracket included.
fn keyword_args(s: &str) -> Option<(Map<String, Value>, usize)> {
    let mut args = Map::new();
    let b = s.as_bytes();
    let mut i = 0;
    let skip_ws = |i: &mut usize| {
        while *i < b.len() && (b[*i] as char).is_whitespace() {
            *i += 1;
        }
    };
    loop {
        skip_ws(&mut i);
        if i < b.len() && b[i] == b')' {
            return Some((args, i + 1));
        }
        let key_start = i;
        while i < b.len() && ((b[i] as char).is_alphanumeric() || b[i] == b'_') {
            i += 1;
        }
        let key = s.get(key_start..i)?.to_string();
        skip_ws(&mut i);
        if key.is_empty() || i >= b.len() || b[i] != b'=' {
            return None;
        }
        i += 1;
        skip_ws(&mut i);
        let val: Value;
        if i < b.len() && (b[i] == b'"' || b[i] == b'\'') {
            let triple = s[i..].starts_with("\"\"\"") || s[i..].starts_with("'''");
            let (open, close) = if triple { (3, &s[i..i + 3]) } else { (1, &s[i..i + 1]) };
            let body_start = i + open;
            let mut j = body_start;
            let mut text = String::new();
            loop {
                if j >= b.len() {
                    return None;
                }
                if s[j..].starts_with(close) {
                    break;
                }
                if b[j] == b'\\' && !triple && j + 1 < b.len() {
                    let next = s[j + 1..].chars().next()?;
                    text.push(match next {
                        'n' => '\n',
                        't' => '\t',
                        other => other,
                    });
                    j += 1 + next.len_utf8();
                    continue;
                }
                let ch = s[j..].chars().next()?;
                text.push(ch);
                j += ch.len_utf8();
            }
            i = j + close.len();
            val = Value::String(text);
        } else if i < b.len() && (b[i] == b'{' || b[i] == b'[') {
            let end = matching_end(&s[i..])?;
            val = serde_json::from_str(&s[i..i + end]).ok()?;
            i += end;
        } else {
            let start = i;
            while i < b.len() && b[i] != b',' && b[i] != b')' {
                i += 1;
            }
            let word = s.get(start..i)?.trim();
            val = match word {
                "True" | "true" => Value::Bool(true),
                "False" | "false" => Value::Bool(false),
                "None" | "null" => Value::Null,
                w => w
                    .parse::<i64>()
                    .map(Value::from)
                    .or_else(|_| w.parse::<f64>().map(Value::from))
                    .ok()?,
            };
        }
        args.insert(key, val);
        skip_ws(&mut i);
        if i < b.len() && b[i] == b',' {
            i += 1;
        }
    }
}

/// Calls with no mark: JSON or a name-then-JSON that opens or ends the reply,
/// or a language-style call that ends it.
fn unmarked_calls(text: &str, known: &[&str]) -> Vec<ToolCall> {
    let found = json_calls_in(text, known);
    if !found.is_empty() {
        let quiet = |s: &str| {
            s.trim()
                .trim_matches('`')
                .trim()
                .trim_start_matches("json")
                .trim()
                .trim_matches('`')
                .trim()
                .is_empty()
        };
        let first = found.first().map(|f| f.0).unwrap_or(0);
        let last = found.last().map(|f| f.1).unwrap_or(0);
        // Between calls, only fences, blank lines and short words of what each is for.
        if quiet(&text[..first]) || quiet(&text[last..]) {
            return found.into_iter().map(|(_, _, c)| c).collect();
        }
    }
    let named = named_calls(text, known);
    if !named.is_empty() {
        return named;
    }
    let words = word_calls(text, known);
    if !words.is_empty() {
        return words;
    }
    python_calls(text, known, true)
        .into_iter()
        .filter(|_| text.lines().filter(|l| !l.trim().is_empty()).count() <= 12)
        .collect()
}

/// A tool's name and its arguments as `key:value` or `key=value` words, on a
/// line inside a code block or ending the reply: `read_file path:src/a.py`.
fn word_calls(text: &str, known: &[&str]) -> Vec<ToolCall> {
    let mut out = Vec::new();
    let mut in_block = false;
    let last = text
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty() && !l.trim().starts_with("```"))
        .unwrap_or("");
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            in_block = !in_block;
            continue;
        }
        if !(in_block || std::ptr::eq(line, last)) {
            continue;
        }
        let t = t.trim_start_matches("$ ");
        let Some(name) = known
            .iter()
            .find(|n| t.starts_with(**n) && t[n.len()..].starts_with(' '))
        else {
            continue;
        };
        let mut args = Map::new();
        let mut rest = t[name.len()..].trim();
        while !rest.is_empty() {
            let Some(sep) = rest.find([':', '=']) else { break };
            let key = rest[..sep].trim();
            if key.is_empty() || !key.chars().all(|c| c.is_alphanumeric() || c == '_') {
                break;
            }
            let after = rest[sep + 1..].trim_start();
            let (val, next) = match after.chars().next() {
                Some(q @ ('"' | '\'')) => match after[1..].find(q) {
                    Some(e) => (&after[1..1 + e], &after[e + 2..]),
                    None => (&after[1..], ""),
                },
                _ => {
                    // Up to the next word that starts another key.
                    let mut end = after.len();
                    for (i, _) in after.match_indices(' ') {
                        let w = after[i + 1..].split([':', '=']).next().unwrap_or("");
                        if !w.is_empty()
                            && w.len() < after.len() - i - 1
                            && w.chars().all(|c| c.is_alphanumeric() || c == '_')
                        {
                            end = i;
                            break;
                        }
                    }
                    (&after[..end], &after[end..])
                }
            };
            args.insert(key.to_string(), guess_value(val.trim()));
            rest = next.trim();
        }
        if args.is_empty() {
            // Arguments in order, as on a command line: matched to the tool's
            // required arguments when it runs (see `repair`).
            let words = shell_words(t[name.len()..].trim());
            if !words.is_empty() {
                args.insert("_in_order".into(), Value::from(words));
            }
        }
        if !args.is_empty() {
            out.push(call(name, Value::Object(args)));
        }
    }
    // The same call written twice in a row is one call.
    out.dedup_by(|a, b| a.name == b.name && a.args == b.args);
    out
}

/// Words as a command line splits them: quotes hold spaces, and `\n`, `\t`
/// and `\"` inside double quotes are what they stand for.
fn shell_words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut has = false;
    let mut quote: Option<char> = None;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, ' ' | '\t') => {
                if has {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            (None, '"' | '\'') => {
                quote = Some(c);
                has = true;
            }
            (Some(q), _) if c == q => quote = None,
            (Some('"'), '\\') => match chars.next() {
                Some('n') => cur.push('\n'),
                Some('t') => cur.push('\t'),
                Some(o) => cur.push(o),
                None => {}
            },
            _ => {
                cur.push(c);
                has = true;
            }
        }
    }
    if has {
        out.push(cur);
    }
    out
}

/// A tool's name alone at the start of a line, then its arguments as JSON:
/// `read_file {"path": "a.js"}`, `update_plan` followed by a list, and the like.
fn named_calls(text: &str, known: &[&str]) -> Vec<ToolCall> {
    let mut out = Vec::new();
    for line_start in std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)) {
        let line = text[line_start..].trim_start_matches(['`', ' ', '*']);
        let Some(name) = known.iter().find(|n| {
            line.starts_with(**n)
                && line[n.len()..]
                    .chars()
                    .next()
                    .is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
        }) else {
            continue;
        };
        let after = &line[name.len()..];
        let Some(open) = after.find(['{', '[']) else { continue };
        // Only spaces, colons, brackets or a code fence may sit between the name and its arguments.
        let between = &after[..open];
        if !between
            .chars()
            .all(|c| c.is_whitespace() || matches!(c, ':' | '(' | '`' | '='))
            && !between.trim().trim_matches('`').eq_ignore_ascii_case("json")
        {
            continue;
        }
        let Some((v, _)) = json_at(after, open) else { continue };
        let args = match v {
            Value::Array(items) => match *name {
                "update_plan" => json!({ "items": items }),
                "ask_user" => json!({ "choices": items }),
                _ => continue,
            },
            other => other,
        };
        out.push(call(name, args));
    }
    out
}

/// Whether a line of a reply starts a tool call written as text: `Some(true)`
/// it does, `Some(false)` it does not, `None` not known yet (an unfinished
/// line that could still become one). Lines are shown as they come, so only
/// a line that could be a call waits.
pub fn line_starts_call(line: &str, complete: bool, names: &[&str]) -> Option<bool> {
    const MARKS: &[&str] = &[
        "{",
        "<tool_call",
        "<tool_response>",
        "<|",
        "<function=",
        "<invoke",
        "<tools>",
        "[TOOL_CALLS",
        "```json",
        "```tool_code",
        "functools[",
    ];
    let t = line.trim_start_matches([' ', '\t']);
    let t = if complete { t.trim_end_matches(['\n', '\r']) } else { t };
    if t.is_empty() {
        return if complete { Some(false) } else { None };
    }
    if MARKS.iter().any(|m| t.starts_with(m)) {
        return Some(true);
    }
    for n in names {
        if let Some(after) = t.strip_prefix(n) {
            match after.chars().next() {
                // A name alone on its line: its arguments may follow on the next.
                None => return if complete { Some(true) } else { None },
                Some('(' | '.' | ' ' | '{' | ':' | '[') => return Some(true),
                _ => {}
            }
        }
    }
    let could_be = MARKS.iter().any(|m| m.starts_with(t)) || names.iter().any(|n| n.starts_with(t));
    if could_be && !complete {
        None
    } else {
        Some(false)
    }
}

// ── Putting arguments right ────────────────────────────────────────────────

/// Other usual spellings of an argument.
const ALIASES: &[(&str, &[&str])] = &[
    (
        "path",
        &[
            "file",
            "file_path",
            "filepath",
            "filename",
            "file_name",
            "target_file",
            "directory",
            "dir",
            "folder",
        ],
    ),
    ("content", &["contents", "file_content", "data", "body", "code"]),
    (
        "old_text",
        &["old", "old_string", "old_str", "search", "find", "original", "before"],
    ),
    (
        "new_text",
        &[
            "new",
            "new_string",
            "new_str",
            "replace",
            "replacement",
            "after",
            "updated",
        ],
    ),
    ("command", &["cmd", "shell", "script", "commands"]),
    ("query", &["q", "search_query", "keywords", "search"]),
    ("url", &["link", "href", "uri", "address"]),
    ("from", &["src", "source", "old_path", "from_path", "source_path"]),
    ("to", &["dst", "dest", "destination", "new_path", "to_path", "target"]),
    ("pattern", &["glob", "name_pattern", "file_pattern"]),
    ("text", &["search_term", "needle", "term", "pattern"]),
    ("items", &["plan", "steps", "todos"]),
];

/// Puts a call's arguments right against the tool's description. Returns
/// what was changed, for the record.
pub fn repair(c: &mut ToolCall, specs: &[ToolSpec]) -> Vec<String> {
    let mut notes = Vec::new();
    let Some(spec) = specs.iter().find(|s| s.name == c.name) else {
        return notes;
    };
    let Some(props) = spec.schema["properties"].as_object() else {
        return notes;
    };
    let Value::Object(args) = &mut c.args else { return notes };
    // Arguments given in order: the required ones first, as the tool lists them.
    if let Some(Value::Array(words)) = args.remove("_in_order") {
        let mut order: Vec<String> = spec.schema["required"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| r.as_str().map(str::to_string))
            .collect();
        for k in props.keys() {
            if !order.contains(k) {
                order.push(k.clone());
            }
        }
        let free: Vec<String> = order.into_iter().filter(|k| !args.contains_key(k.as_str())).collect();
        for (k, v) in free.into_iter().zip(words) {
            args.insert(k, v);
        }
        notes.push("arguments given in order matched to their names".into());
    }
    // A key in other capitals or with dashes.
    let keys: Vec<String> = args.keys().cloned().collect();
    for k in keys {
        if props.contains_key(&k) {
            continue;
        }
        let plain = k.to_lowercase().replace('-', "_");
        if plain != k && !args.contains_key(&plain) {
            if let Some(v) = args.remove(&k) {
                if props.contains_key(&plain) {
                    notes.push(format!("{k} read as {plain}"));
                }
                args.insert(plain, v);
            }
        }
    }
    // Another usual spelling, only into a key that is missing.
    for (target, others) in ALIASES {
        if !props.contains_key(*target) || args.contains_key(*target) {
            continue;
        }
        if let Some(other) = others
            .iter()
            .find(|o| !props.contains_key(**o) && args.contains_key(**o))
        {
            if let Some(v) = args.remove(*other) {
                args.insert(target.to_string(), v);
                notes.push(format!("{other} read as {target}"));
            }
        }
    }
    // Numbers and yes/no written as text, and a list given where text belongs.
    for (k, v) in args.iter_mut() {
        let want = props.get(k).and_then(|p| p["type"].as_str()).unwrap_or("");
        let fixed = match (want, &*v) {
            ("integer", Value::String(s)) => s.trim().parse::<i64>().ok().map(Value::from),
            ("number", Value::String(s)) => s.trim().parse::<f64>().ok().map(Value::from),
            ("boolean", Value::String(s)) => match s.trim().to_lowercase().as_str() {
                "true" | "yes" | "1" => Some(Value::Bool(true)),
                "false" | "no" | "0" => Some(Value::Bool(false)),
                _ => None,
            },
            ("string", Value::Array(a)) if k == "command" => Some(Value::String(
                a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" "),
            )),
            ("string", Value::Number(n)) => Some(Value::String(n.to_string())),
            ("array", Value::String(s)) if s.trim_start().starts_with('[') => serde_json::from_str(s).ok(),
            _ => None,
        };
        if let Some(f) = fixed {
            *v = f;
            notes.push(format!("{k} given its proper type"));
        }
    }
    notes
}

// ── Commands the file tools answer ─────────────────────────────────────────

/// A plain `cat`, `type`, `ls` or `dir` as the file tool that answers it, so
/// it works the same on every system and inside the project's rules.
pub fn translate(cmd: &str) -> Option<ToolCall> {
    let t = cmd.trim();
    if t.contains(['|', '>', '<', ';', '&', '$', '`', '*', '?']) || t.contains('\n') {
        return None;
    }
    let words: Vec<&str> = t.split_whitespace().collect();
    let unquote = |s: &str| s.trim_matches(|c| c == '"' || c == '\'').to_string();
    match words.as_slice() {
        ["cat", f] | ["type", f] => Some(call("read_file", json!({ "path": unquote(f) }))),
        ["ls"] | ["dir"] => Some(call("list_dir", json!({ "path": "." }))),
        ["ls", flags @ .., p] if flags.iter().all(|f| f.starts_with('-')) && !p.starts_with('-') => {
            Some(call("list_dir", json!({ "path": unquote(p) })))
        }
        ["ls", flags @ ..] if flags.iter().all(|f| f.starts_with('-')) => {
            Some(call("list_dir", json!({ "path": "." })))
        }
        ["dir", p] if !p.starts_with('/') => Some(call("list_dir", json!({ "path": unquote(p) }))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KNOWN: &[&str] = &[
        "read_file",
        "edit_file",
        "write_file",
        "move_file",
        "update_plan",
        "run_command",
    ];

    fn one(text: &str) -> ToolCall {
        let cs = text_calls(text, KNOWN);
        assert_eq!(cs.len(), 1, "{text}\n{cs:?}");
        cs.into_iter().next().unwrap()
    }

    #[test]
    fn reads_calls_in_every_usual_style() {
        let cases = [
            "<tool_call>{\"name\": \"read_file\", \"arguments\": {\"path\": \"a.rs\"}}</tool_call>",
            "<tool_call>\n{\"name\": \"read_file\", \"arguments\": {\"path\": \"a.rs\"}}",
            "<|tool_call|>{\"name\": \"read_file\", \"parameters\": {\"path\": \"a.rs\"}}<|/tool_call|>",
            "[TOOL_CALLS] [{\"name\": \"read_file\", \"arguments\": {\"path\": \"a.rs\"}}]",
            "[TOOL_CALLS]read_file[ARGS]{\"path\": \"a.rs\"}",
            "<|python_tag|>{\"name\": \"read_file\", \"parameters\": {\"path\": \"a.rs\"}}",
            "functools[{\"name\": \"read_file\", \"arguments\": {\"path\": \"a.rs\"}}]",
            "```tool_code\nread_file(path=\"a.rs\")\n```",
            "<function=read_file>{\"path\": \"a.rs\"}</function>",
            "<function=read_file>\n<parameter=path>\na.rs\n</parameter>\n</function>",
            "<function=read_file><parameter=path>a.rs",
            "<invoke name=\"read_file\">\n<parameter name=\"path\">a.rs</parameter>\n</invoke>",
            "{\"tool\": \"read_file\", \"args\": {\"path\": \"a.rs\"}}",
            "{\"action\": \"read_file\", \"action_input\": {\"path\": \"a.rs\"}}",
            "{\"name\": \"read_file\", \"path\": \"a.rs\"}",
            "{\"type\": \"function\", \"function\": {\"name\": \"read_file\", \"arguments\": \"{\\\"path\\\": \\\"a.rs\\\"}\"}}",
            "```json\n{\"name\": \"read_file\", \"arguments\": {\"path\": \"a.rs\"}}\n```",
            "I need to see the file first.\n{\"name\": \"read_file\", \"arguments\": {\"path\": \"a.rs\"}}",
            "read_file\n{\"path\": \"a.rs\"}",
            "Let me look.\nread_file(path=\"a.rs\")",
            "read_file.call(path='a.rs')",
            "{\"name\": \"read_file\", \"arguments\": {\"path\": \"a.rs\"}}}",
        ];
        for t in cases {
            let c = one(t);
            assert_eq!(c.name, "read_file", "{t}");
            assert_eq!(c.args["path"], "a.rs", "{t}");
        }
    }

    #[test]
    fn several_calls_and_file_text_with_raw_line_breaks() {
        let t = "<tool_call>{\"name\": \"read_file\", \"arguments\": {\"path\": \"a\"}}</tool_call>\n<tool_call>{\"name\": \"read_file\", \"arguments\": {\"path\": \"b\"}}</tool_call>";
        let cs = text_calls(t, KNOWN);
        assert_eq!(cs.len(), 2);
        assert_eq!((cs[0].id.as_str(), cs[1].id.as_str()), ("text_0", "text_1"));
        let raw =
            "{\"name\": \"write_file\", \"arguments\": {\"path\": \"x.py\", \"content\": \"def f():\n\treturn 1\n\"}}";
        let c = one(raw);
        assert_eq!(c.args["content"], "def f():\n\treturn 1\n");
        let py = "```tool_code\nwrite_file(path=\"x.py\", content=\"\"\"line one\nline two\"\"\")\n```";
        assert_eq!(one(py).args["content"], "line one\nline two");
    }

    #[test]
    fn a_plan_in_words_with_a_json_block_per_step() {
        let t = "### Step 1: Read the tests\n```json\n{\"name\": \"read_file\", \"arguments\": {\"path\": \"test_calc.py\"}}\n```\n\nOnce you read the file, let's proceed to the next step.";
        assert_eq!(one(t).args["path"], "test_calc.py");
    }

    #[test]
    fn a_name_with_key_value_words_in_a_block_or_ending_the_reply() {
        let t = "First, let's read the file:\n\n```sh\nread_file path:/tmp/p/calc.py\n```\n\nAfter reading it I will fix it.```sh\nread_file path:/tmp/p/calc.py\n```";
        let cs = text_calls(t, KNOWN);
        assert_eq!(cs.len(), 1, "{cs:?}");
        assert_eq!(cs[0].args["path"], "/tmp/p/calc.py");
        let c = one("I will run it.\nrun_command command=\"python3 -m unittest\" cwd=.");
        assert_eq!(
            (c.args["command"].as_str(), c.args["cwd"].as_str()),
            (Some("python3 -m unittest"), Some("."))
        );
        assert!(text_calls(
            "You can use read_file path:x later if needed, it is simple.\nThanks.",
            KNOWN
        )
        .is_empty());
    }

    #[test]
    fn arguments_in_order_in_a_block_are_matched_to_their_names() {
        let t = "Fix it:\n```\nedit_file calc.py \"def add(a, b):\\n    return a - b\" \"def add(a, b):\\n    return a + b\"\n```\nRun:\n```\nrun_command \"python3 -m unittest\"\n```";
        let mut cs = text_calls(t, KNOWN);
        assert_eq!(cs.len(), 2, "{cs:?}");
        for c in cs.iter_mut() {
            repair(c, &crate::harness::tool_specs());
        }
        assert_eq!(cs[0].args["path"], "calc.py");
        assert_eq!(cs[0].args["old_text"], "def add(a, b):\n    return a - b");
        assert_eq!(cs[0].args["new_text"], "def add(a, b):\n    return a + b");
        assert_eq!(cs[1].args["command"], "python3 -m unittest");
    }

    #[test]
    fn examples_inside_an_answer_are_not_calls() {
        assert!(text_calls("To read a file, send {\"name\": \"read_file\", \"arguments\": {\"path\": \"a\"}} and wait for the result before you go on.", KNOWN).is_empty());
        assert!(text_calls("{\"name\": \"rm_everything\"}", KNOWN).is_empty());
        assert!(text_calls("use {braces} freely", KNOWN).is_empty());
        assert!(text_calls("Then read_file will show {it}", KNOWN).is_empty());
        assert!(text_calls(
            "Call read_file(path=\"a\") to see it, then edit the second line by hand.",
            KNOWN
        )
        .is_empty());
        assert!(text_calls("<function=delete_everything>{}</function>", KNOWN).is_empty());
    }

    fn specs() -> Vec<ToolSpec> {
        crate::harness::tool_specs()
    }

    #[test]
    fn arguments_are_put_right_against_the_tool() {
        let mut c = call("move_file", json!({ "src": "a", "dst": "b" }));
        let notes = repair(&mut c, &specs());
        assert_eq!((c.args["from"].as_str(), c.args["to"].as_str()), (Some("a"), Some("b")));
        assert_eq!(notes.len(), 2);
        let mut c = call("read_file", json!({ "File_Path": "a.rs", "offset": "10" }));
        repair(&mut c, &specs());
        assert_eq!(c.args["path"], "a.rs", "{:?}", c.args);
        let mut c = call("read_file", json!({ "file_path": "a.rs", "offset": "10", "limit": 5 }));
        repair(&mut c, &specs());
        assert_eq!(
            (c.args["path"].as_str(), c.args["offset"].as_i64()),
            (Some("a.rs"), Some(10))
        );
        let mut c = call(
            "edit_file",
            json!({ "path": "a", "old_string": "x", "new_string": "y" }),
        );
        repair(&mut c, &specs());
        assert_eq!(
            (c.args["old_text"].as_str(), c.args["new_text"].as_str()),
            (Some("x"), Some("y"))
        );
        let mut c = call("run_command", json!({ "command": ["cargo", "test"] }));
        repair(&mut c, &specs());
        assert_eq!(c.args["command"], "cargo test");
        // A correct call is left alone.
        let mut c = call("read_file", json!({ "path": "a.rs" }));
        assert!(repair(&mut c, &specs()).is_empty());
    }

    #[test]
    fn a_line_that_starts_a_call_is_held_and_others_flow() {
        let n = KNOWN;
        assert_eq!(line_starts_call("I will read it now.\n", true, n), Some(false));
        assert_eq!(line_starts_call("I will", false, n), Some(false));
        assert_eq!(line_starts_call("{\"name\"", false, n), Some(true));
        assert_eq!(line_starts_call("<", false, n), None);
        assert_eq!(line_starts_call("<b>bold</b>\n", true, n), Some(false));
        assert_eq!(line_starts_call("[TOOL_CALLS]", false, n), Some(true));
        assert_eq!(line_starts_call("```", false, n), None);
        assert_eq!(line_starts_call("```rust\n", true, n), Some(false));
        assert_eq!(line_starts_call("read_", false, n), None);
        assert_eq!(line_starts_call("read_file(path=", false, n), Some(true));
        assert_eq!(line_starts_call("read_file\n", true, n), Some(true));
        assert_eq!(line_starts_call("reading the file\n", true, n), Some(false));
        assert_eq!(line_starts_call("re", false, n), None);
        assert_eq!(line_starts_call("re", true, n), Some(false));
    }

    #[test]
    fn plain_reading_commands_are_answered_by_the_file_tools() {
        assert_eq!(
            translate("cat src/main.rs").map(|c| c.args["path"].clone()),
            Some(json!("src/main.rs"))
        );
        assert_eq!(
            translate("type \"notes.txt\"").map(|c| c.name),
            Some("read_file".to_string())
        );
        assert_eq!(
            translate("ls -la src").map(|c| c.args["path"].clone()),
            Some(json!("src"))
        );
        assert_eq!(translate("ls").map(|c| c.name), Some("list_dir".to_string()));
        assert_eq!(translate("dir").map(|c| c.name), Some("list_dir".to_string()));
        for keep in [
            "cat a b",
            "cat a | head",
            "ls *.rs",
            "cat $HOME/x",
            "ls; rm x",
            "cat -n a.rs",
        ] {
            assert!(translate(keep).is_none(), "{keep}");
        }
    }
}
