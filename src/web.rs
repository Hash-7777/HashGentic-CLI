//! The web: searching it and reading pages.
//!
//! Search works without a key through a free search page; with a Tavily or
//! Brave key (`/key tavily ...`, `/key brave ...`) those are used instead.
//!
//! A page is fetched only from a public address: the host is looked up first
//! and refused when any address it has is private, loopback or link-local, so
//! a page cannot steer the agent into this computer or the local network.
//! Each redirect is checked the same way.

use crate::keys::Keys;
use serde_json::{json, Value};
use std::net::IpAddr;
use std::time::Duration;

const MOST_BYTES: usize = 3 * 1024 * 1024;
pub const PAGE_CHARS: usize = 20_000;

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!(
            "Mozilla/5.0 (compatible; hashgentic/",
            env!("CARGO_PKG_VERSION"),
            ")"
        ))
        .build()
        .expect("http client")
}

#[derive(Debug, Clone)]
pub struct Hit {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

/// Whether an address is one a fetched page may never reach.
pub fn is_private(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let o = v.octets();
            v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_unspecified()
                || v.is_broadcast()
                || v.is_documentation()
                || o[0] == 0
                || (o[0] == 100 && (64..128).contains(&o[1]))
                || (o[0] == 198 && (o[1] == 18 || o[1] == 19))
                || o[0] >= 224
        }
        IpAddr::V6(v) => {
            let s = v.segments();
            v.is_loopback()
                || v.is_unspecified()
                || (s[0] & 0xfe00) == 0xfc00
                || (s[0] & 0xffc0) == 0xfe80
                || v.to_ipv4_mapped().is_some_and(|m| is_private(&IpAddr::V4(m)))
        }
    }
}

/// Refuses a URL that is not http(s) or whose host leads anywhere private.
pub async fn check_public(url: &reqwest::Url) -> Result<(), String> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err("only http and https addresses are fetched".into());
    }
    let host = url.host_str().ok_or("the address has no host")?;
    let port = url.port_or_known_default().unwrap_or(443);
    let addrs: Vec<IpAddr> = tokio::net::lookup_host((host, port))
        .await
        .map_err(|e| format!("{host} could not be found: {e}"))?
        .map(|a| a.ip())
        .collect();
    if addrs.is_empty() {
        return Err(format!("{host} could not be found"));
    }
    if addrs.iter().any(is_private) {
        return Err(format!(
            "{host} leads to a private or local address, which is never fetched"
        ));
    }
    Ok(())
}

/// A fetched page: its text from `offset`, the total length and the type.
pub struct Page {
    pub url: String,
    pub kind: String,
    pub text: String,
    pub total: usize,
    /// Raw bytes for files that are not pages (PDF, images), when small enough.
    pub bytes: Option<Vec<u8>>,
}

pub async fn fetch(url: &str) -> Result<Page, String> {
    let mut url = reqwest::Url::parse(url.trim()).map_err(|_| format!("{url} is not a web address"))?;
    let c = client();
    for _ in 0..6 {
        check_public(&url).await?;
        let resp = c
            .get(url.clone())
            .send()
            .await
            .map_err(|e| format!("could not fetch: {e}"))?;
        if resp.status().is_redirection() {
            let loc = resp
                .headers()
                .get("location")
                .and_then(|l| l.to_str().ok())
                .ok_or("a redirect without a target")?;
            url = url.join(loc).map_err(|_| "a redirect to a bad address".to_string())?;
            continue;
        }
        if !resp.status().is_success() {
            return Err(format!(
                "{} answered {}",
                url.host_str().unwrap_or(""),
                resp.status().as_u16()
            ));
        }
        let kind = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_lowercase();
        let mut body = Vec::new();
        let mut stream = resp.bytes_stream();
        use futures::StreamExt;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| e.to_string())?;
            body.extend_from_slice(&chunk);
            if body.len() > MOST_BYTES {
                break;
            }
        }
        let text = if kind.contains("html") || kind.is_empty() && body.starts_with(b"<") {
            tidy(&html2text::from_read(&body[..], 100).unwrap_or_default())
        } else if kind.contains("json") || kind.starts_with("text/") || kind.contains("xml") {
            String::from_utf8_lossy(&body).to_string()
        } else {
            String::new()
        };
        let total = text.chars().count();
        let keep_bytes = text.is_empty() && body.len() <= MOST_BYTES;
        return Ok(Page {
            url: url.to_string(),
            kind,
            text,
            total,
            bytes: keep_bytes.then_some(body),
        });
    }
    Err("too many redirects".into())
}

/// A page's text without the rule lines drawn between table rows and
/// without trailing spaces: they carry nothing and fill the model's window.
fn tidy(text: &str) -> String {
    let rule = |l: &str| {
        !l.trim().is_empty()
            && l.chars()
                .all(|c| matches!(c, '─' | '┼' | '┬' | '┴' | '├' | '┤' | '│' | '┌' | '┐' | '└' | '┘' | ' '))
    };
    let mut out = String::with_capacity(text.len());
    for l in text.lines().filter(|l| !rule(l)) {
        out.push_str(l.trim_end());
        out.push('\n');
    }
    out
}

/// A part of a page's text, `PAGE_CHARS` long, from `offset`.
pub fn part(text: &str, offset: usize) -> (String, Option<usize>) {
    let chars: Vec<char> = text.chars().collect();
    let start = offset.min(chars.len());
    let end = (start + PAGE_CHARS).min(chars.len());
    let next = (end < chars.len()).then_some(end);
    (chars[start..end].iter().collect(), next)
}

pub async fn search(query: &str, keys: &Keys, most: usize) -> Result<(Vec<Hit>, &'static str), String> {
    let c = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    if let Some(k) = keys.get("tavily") {
        let v: Value = c
            .post("https://api.tavily.com/search")
            .json(&json!({ "api_key": k, "query": query, "max_results": most }))
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        let hits = v["results"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| Hit {
                title: r["title"].as_str().unwrap_or("").into(),
                url: r["url"].as_str().unwrap_or("").into(),
                snippet: r["content"].as_str().unwrap_or("").chars().take(400).collect(),
            })
            .collect();
        return Ok((hits, "Tavily"));
    }
    if let Some(k) = keys.get("brave") {
        let v: Value = c
            .get("https://api.search.brave.com/res/v1/web/search")
            .query(&[("q", query), ("count", &most.to_string())])
            .header("X-Subscription-Token", k)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        let hits = v
            .pointer("/web/results")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|r| Hit {
                title: r["title"].as_str().unwrap_or("").into(),
                url: r["url"].as_str().unwrap_or("").into(),
                snippet: html2text::from_read(r["description"].as_str().unwrap_or("").as_bytes(), 400)
                    .unwrap_or_default(),
            })
            .collect();
        return Ok((hits, "Brave"));
    }
    // The free search page, read as HTML. It answers a second search sent
    // within a moment of the first with an empty page, so searches are spaced
    // out, and an empty answer is tried once more after a pause.
    static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    // Once the page has asked to slow down, it is left alone for a while:
    // asking again only keeps the slow-down going.
    static RESTING: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    if let Some(until) = *RESTING.lock().unwrap_or_else(|e| e.into_inner()) {
        let now = std::time::Instant::now();
        if now < until {
            return Err(resting_message(until - now));
        }
    }
    for attempt in 0..2 {
        let wait = {
            let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
            let gap = std::time::Duration::from_millis(if attempt == 0 { 1200 } else { 2500 });
            let w = last.map(|t| gap.saturating_sub(t.elapsed())).unwrap_or_default();
            *last = Some(std::time::Instant::now() + w);
            w
        };
        tokio::time::sleep(wait).await;
        let html = c
            .post("https://html.duckduckgo.com/html/")
            .header("User-Agent", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15")
            .form(&[("q", query)])
            .send()
            .await
            .map_err(|e| format!("search could not be reached: {e}"))?;
        // 202 is the page's way of saying "slow down": no results in it.
        if html.status().as_u16() == 202 {
            continue;
        }
        let html = html.text().await.map_err(|e| e.to_string())?;
        let hits = parse_free(&html, most);
        if !hits.is_empty() || attempt == 1 {
            return Ok((hits, "the free search page"));
        }
    }
    *RESTING.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::time::Instant::now() + REST);
    Err(resting_message(REST))
}

/// How long the free search page is left alone after it asks to slow down.
const REST: Duration = Duration::from_secs(120);

fn resting_message(left: Duration) -> String {
    format!(
        "the free search page asked to slow down, so web_search is paused for about {} more seconds. \
         Do not wait or retry the search in this run: read a page you know with fetch_url instead \
         (an official site, its downloads or releases page). A Tavily or Brave key added with /key \
         gives steady searching.",
        left.as_secs().max(1)
    )
}

fn between<'a>(s: &'a str, start: &str, end: &str) -> Option<(&'a str, &'a str)> {
    let i = s.find(start)? + start.len();
    let j = s[i..].find(end)? + i;
    Some((&s[i..j], &s[j + end.len()..]))
}

fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in s.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .trim()
        .to_string()
}

fn decode_link(href: &str) -> String {
    // Links go through a redirect that carries the target as uddg=.
    if let Some(i) = href.find("uddg=") {
        let enc = href[i + 5..].split('&').next().unwrap_or("");
        let mut out = Vec::new();
        let b = enc.as_bytes();
        let mut k = 0;
        while k < b.len() {
            // Two hex digits after the mark, checked as bytes first so a
            // character of another alphabet is never cut in half.
            if b[k] == b'%' && k + 2 < b.len() && b[k + 1].is_ascii_hexdigit() && b[k + 2].is_ascii_hexdigit() {
                if let Ok(v) = u8::from_str_radix(&enc[k + 1..k + 3], 16) {
                    out.push(v);
                    k += 3;
                    continue;
                }
            }
            out.push(b[k]);
            k += 1;
        }
        return String::from_utf8_lossy(&out).to_string();
    }
    href.replace("&amp;", "&")
}

pub fn parse_free(html: &str, most: usize) -> Vec<Hit> {
    let mut out = Vec::new();
    let mut rest = html;
    while out.len() < most {
        let Some(at) = rest.find("class=\"result__a\"") else {
            break;
        };
        let block = &rest[at..];
        let href = between(block, "href=\"", "\"").map(|x| x.0).unwrap_or("");
        let title = between(block, ">", "</a>").map(|x| strip_tags(x.0)).unwrap_or_default();
        let snippet = between(block, "class=\"result__snippet\"", "</a>")
            .map(|x| strip_tags(x.0.trim_start_matches(|c| c != '>').trim_start_matches('>')))
            .unwrap_or_default();
        let url = decode_link(href);
        if url.starts_with("http") && !url.contains("duckduckgo.com/y.js") {
            out.push(Hit { title, url, snippet });
        }
        rest = &rest[at + 10..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_rules_and_trailing_spaces_leave_page_text() {
        let t = "Title\n────┬────\n    │Head   \n────┼────\nNov │[Post][1]   \n\nText ─ with a dash\n";
        assert_eq!(tidy(t), "Title\n    │Head\nNov │[Post][1]\n\nText ─ with a dash\n");
    }

    #[test]
    fn a_paused_search_points_to_reading_pages() {
        let m = resting_message(Duration::from_secs(90));
        assert!(m.contains("90 more seconds"), "{m}");
        assert!(
            m.contains("fetch_url") && m.contains("slow down") && m.contains("Do not wait"),
            "{m}"
        );
        assert!(resting_message(Duration::ZERO).contains("1 more seconds"));
    }

    #[test]
    fn a_link_with_a_stray_percent_and_other_alphabets_is_read_safely() {
        let href = "//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.org%2F%E2%9C%93%\u{e9}x&rut=1";
        let url = decode_link(href);
        assert!(url.starts_with("https://example.org/"), "{url}");
        let _ = decode_link("//duckduckgo.com/l/?uddg=%");
    }

    #[test]
    fn private_addresses_are_refused() {
        for a in [
            "127.0.0.1",
            "10.1.2.3",
            "192.168.1.1",
            "172.16.0.1",
            "169.254.169.254",
            "100.64.0.1",
            "::1",
            "fd00::1",
            "fe80::1",
            "::ffff:192.168.1.1",
        ] {
            assert!(is_private(&a.parse().unwrap()), "{a}");
        }
        for a in ["1.1.1.1", "142.250.0.1", "2606:4700::1111"] {
            assert!(!is_private(&a.parse().unwrap()), "{a}");
        }
    }

    #[tokio::test]
    async fn a_name_that_leads_home_is_refused() {
        let u = reqwest::Url::parse("http://localhost:8080/admin").unwrap();
        assert!(check_public(&u).await.is_err());
        let u = reqwest::Url::parse("file:///etc/passwd").unwrap();
        assert!(check_public(&u).await.is_err());
    }

    #[test]
    fn reads_free_search_results() {
        let html = r#"<div><a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fdoc.rust-lang.org%2Fbook%2F&amp;rut=x">The <b>Rust</b> Book</a>
        <a class="result__snippet" href="x">Learn <b>Rust</b> step by step.</a></div>"#;
        let hits = parse_free(html, 5);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].url, "https://doc.rust-lang.org/book/");
        assert_eq!(hits[0].title, "The Rust Book");
        assert_eq!(hits[0].snippet, "Learn Rust step by step.");
    }

    #[test]
    fn long_pages_come_in_parts() {
        let t = "a".repeat(PAGE_CHARS + 10);
        let (first, next) = part(&t, 0);
        assert_eq!(first.len(), PAGE_CHARS);
        assert_eq!(next, Some(PAGE_CHARS));
        assert_eq!(part(&t, PAGE_CHARS).1, None);
    }

    /// Two searches at once, as an agent sends them: both answer.
    ///   cargo test --lib two_searches_in_a_row -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn two_searches_in_a_row() {
        let keys = crate::keys::Keys::default();
        let a = search("best personal portfolio website design trends 2025", &keys, 8)
            .await
            .unwrap();
        let b = search("developer portfolio design inspiration bento grid dark mode", &keys, 8)
            .await
            .unwrap();
        println!("first {} second {}", a.0.len(), b.0.len());
        assert!(!a.0.is_empty() && !b.0.is_empty());
    }
}
