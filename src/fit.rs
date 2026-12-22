//! The harness fitted to the model's size.
//!
//! A model of a few billion parameters reads the instructions and every
//! tool's description before it writes a word, and for it they are most of
//! what it reads: a long list of tools it will never need makes it slower and
//! makes it pick the wrong one. So a small model on this computer is given
//! the tools a coding task needs, and the office, web, picture and memory
//! tools only when the request speaks of them; a greeting gets no tools at
//! all; and the instructions say a few things plainly that a large model
//! does without being told. A model with no known size uses the provider default.
//!
//! The size is what Ollama says of the model, or what its name says
//! (`7b`, `1.5b`, `8x7b`, `e4b`); a local model of unknown size is taken as
//! small, which costs a large one nothing it needs.

use crate::model::ToolSpec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// Under 4 billion parameters.
    Tiny,
    /// Under 15 billion, or a local model of unknown size.
    Small,
    Large,
}

/// Billions of parameters, as a model's name gives them.
pub fn billions_from_name(name: &str) -> Option<f64> {
    let n = name.to_lowercase();
    let b = n.as_bytes();
    let mut best: Option<f64> = None;
    for (i, unit) in n.match_indices(['b', 'm']) {
        // The number just before the b, and an expert count like 8x7b.
        let mut j = i;
        while j > 0 && (b[j - 1].is_ascii_digit() || b[j - 1] == b'.') {
            j -= 1;
        }
        if j == i {
            continue;
        }
        // Must stand alone: start of a part, and nothing alphanumeric after.
        let after_ok = b.get(i + 1).is_none_or(|c| !c.is_ascii_alphanumeric());
        let mut start = j;
        let mut experts = 1.0;
        if j >= 2 && b[j - 1] == b'x' {
            let mut k = j - 1;
            while k > 0 && b[k - 1].is_ascii_digit() {
                k -= 1;
            }
            if k < j - 1 {
                experts = n[k..j - 1].parse::<f64>().unwrap_or(1.0);
                start = k;
            }
        }
        // gemma-3n-e4b and the like: the e means effective size.
        if start > 0 && b[start - 1] == b'e' && (start < 2 || !b[start - 2].is_ascii_alphanumeric()) {
            start -= 1;
        }
        let before_ok = start == 0 || !b[start - 1].is_ascii_alphanumeric();
        if !(before_ok && after_ok) {
            continue;
        }
        if let Ok(v) = n[j..i].parse::<f64>() {
            let v = v * experts / if unit == "m" { 1000.0 } else { 1.0 };
            best = Some(best.map_or(v, |b: f64| b.max(v)));
        }
    }
    best
}

/// `7.6B`, `494.03M` and the like, as Ollama writes a model's size.
pub fn billions_from_label(label: &str) -> Option<f64> {
    let t = label.trim().to_uppercase();
    if let Some(n) = t.strip_suffix('B') {
        n.trim().parse().ok()
    } else if let Some(n) = t.strip_suffix('M') {
        n.trim().parse::<f64>().ok().map(|m| m / 1000.0)
    } else {
        None
    }
}

pub fn size_of(local: bool, billions: Option<f64>) -> Size {
    if !local && billions.is_none() {
        return Size::Large;
    }
    match billions {
        Some(b) if b < 4.0 => Size::Tiny,
        Some(b) if b < 15.0 => Size::Small,
        Some(_) => Size::Large,
        None => Size::Small,
    }
}

pub fn profile(setting: &str, local: bool, billions: Option<f64>) -> Size {
    match setting {
        "light" => Size::Tiny,
        "focused" => Size::Small,
        "full" => Size::Large,
        _ => size_of(local, billions),
    }
}

/// Endings of the files a coding task names.
const SOURCE_FILES: &[&str] = &[
    "rs", "py", "js", "mjs", "jsx", "ts", "tsx", "go", "java", "c", "h", "cc", "cpp", "hpp", "cs", "rb", "php",
    "swift", "kt", "scala", "lua", "dart", "zig", "ex", "hs", "lean", "rt", "antt", "sh", "ps1", "sql", "html", "css",
    "scss", "vue", "svelte", "md", "toml", "json", "yaml", "yml", "xml", "bazel",
];

/// Mentions for progress reminders only. Never grants file access.
pub(crate) fn code_paths(request: &str) -> std::collections::HashSet<&str> {
    request
        .split(|c: char| !c.is_alphanumeric() && !matches!(c, '.' | '/' | '_' | '-'))
        .map(|s| s.trim_end_matches('.'))
        .filter(|s| {
            s.rsplit_once('.').is_some_and(|(stem, ext)| {
                !stem.is_empty() && SOURCE_FILES.contains(&ext.to_ascii_lowercase().as_str())
            })
        })
        .collect()
}

/// Start direct unless the request already describes several deliverables.
/// Tool results and the live checklist can expand the scope later.
pub fn multi_part(request: &str) -> bool {
    let lower = request.to_lowercase();
    code_paths(&lower).len() >= 3
        || lower.lines().filter(|line| line.trim_start().starts_with("- ")).count() >= 3
        || [
            "across the project",
            "multi-file",
            "end-to-end",
            "across the repository",
            "in stages",
        ]
        .iter()
        .any(|phrase| lower.contains(phrase))
}

pub fn milestone_rules(size: Size, window: u64) -> &'static str {
    if size == Size::Tiny || window <= 8192 {
        "\nWork on one item. Check it. Keep a short result and the next item. Continue unless blocked."
    } else if size == Size::Small {
        "\nFinish one milestone at a time. Verify it with a focused check. Keep the result and next action concise. Continue until done or blocked."
    } else {
        "\nWork through dependent milestones. Verify each with an observable result, keep unresolved failures visible and continue to the next authorized item. Recheck the whole deliverable before finishing."
    }
}

/// The tools every coding request may need.
const CORE: &[&str] = &[
    "request_access",
    "read_file",
    "list_dir",
    "find_files",
    "search_text",
    "edit_file",
    "write_file",
    "run_command",
    "update_plan",
    "ask_user",
    "move_file",
    "delete_file",
    "uses_of",
    "use_skill",
];

/// Tools offered when the request speaks of what they do.
const BY_WORDS: &[(&[&str], &[&str])] = &[
    (
        &[
            "excel",
            "xlsx",
            "sheet",
            "spreadsheet",
            "workbook",
            "csv",
            "word",
            "docx",
            "document",
            "report",
            "powerpoint",
            "pptx",
            "slide",
            "deck",
            "pdf",
            "convert",
            "letter",
            "invoice",
        ],
        &[
            "write_excel",
            "edit_excel",
            "recalculate_excel",
            "write_word",
            "write_powerpoint",
            "write_pdf",
            "convert_file",
        ],
    ),
    (
        &[
            "web",
            "search",
            "internet",
            "online",
            "http",
            "www",
            "site",
            "page",
            "look up",
            "latest",
            "news",
            "docs for",
            "documentation",
            "url",
            "link",
        ],
        &["web_search", "fetch_url"],
    ),
    (
        &["image", "picture", "photo", "logo", "icon", "draw", "illustration"],
        &["generate_image"],
    ),
    (DEVICE_WORDS, DEVICE_TOOLS),
    (
        &["remember", "recall", "lesson", "last time", "keep in mind"],
        &["remember_fact", "recall_facts", "save_lesson"],
    ),
];

/// Words that make a request about the computer or the devices around it.
/// Phrases are matched as written; short words as whole words only.
pub const DEVICE_WORDS: &[&str] = &[
    "storage",
    "disk space",
    "free space",
    "taking space",
    "taking up space",
    "wifi",
    "wi-fi",
    "internet",
    "router",
    "network",
    "tv",
    "television",
    "printer",
    "printing",
    "bluetooth",
    "battery",
    "crash report",
    "keeps crashing",
    "crashes",
    "freezes",
    "frozen",
    "chromecast",
    "roku",
    "apple tv",
    "android tv",
    "google tv",
    "speaker",
    "startup item",
    "login item",
    "my mac",
    "my pc",
    "my laptop",
    "my computer",
    "my device",
    "fix my",
    "dns",
    "ping",
    "won't connect",
    "not connecting",
    "running slow",
    "slow computer",
    "devices",
];

/// Whether a request is about the computer or the devices around it.
pub fn about_devices(request: &str) -> bool {
    let r = request.to_lowercase();
    let words: Vec<&str> = r.split(|c: char| !c.is_alphanumeric() && c != '-').collect();
    DEVICE_WORDS.iter().any(|w| {
        if w.contains(' ') || w.len() > 6 {
            r.contains(w)
        } else {
            words.contains(w)
        }
    })
}

/// The tools for the person's computer and devices.
pub const DEVICE_TOOLS: &[&str] = &[
    "system_facts",
    "storage_map",
    "read_logs",
    "network_check",
    "discover_devices",
    "propose_fix",
    "admin_handoff",
    "undo_fix",
    "device_control",
    "install_tool",
];

pub const MOTION_TOOLS: &[&str] = &["film_render", "film_voice", "film_score", "motion_guide"];

// A WAV audition needs the narrator, without scene schemas or a movie encoder.
pub(crate) fn media_needs(request: &str) -> (bool, bool) {
    let text = request.to_ascii_lowercase();
    let mut film = text.contains("motion graphic") || text.contains("motion design");
    let mut voice = text.contains("read aloud") || text.contains("text to speech");
    for word in text.split(|c: char| !c.is_alphanumeric()) {
        match word {
            "film" | "films" | "movie" | "video" | "animation" | "animate" | "mp4" | "ffmpeg" | "3d" | "webm"
            | "storyboard" | "reel" | "gif" => film = true,
            "narration" | "voiceover" | "voice" | "narrate" | "voiceovers" | "tts" | "voices" | "narrator" | "wav"
            | "dubbing" => voice = true,
            _ => {}
        }
    }
    (film, voice)
}

/// Maximum bytes of named file content to preload. Larger files remain readable on demand.
pub fn attachment_limit(size: Size) -> usize {
    match size {
        Size::Tiny => 4096,
        Size::Small => 8000,
        Size::Large => 16000,
    }
}

/// The tools a model of this size is given for this request.
pub fn tools_for(size: Size, request: &str, specs: Vec<ToolSpec>) -> Vec<ToolSpec> {
    let (film, voice) = media_needs(request);
    let music = request
        .to_ascii_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| {
            matches!(
                w,
                "music"
                    | "soundtrack"
                    | "sfx"
                    | "foley"
                    | "jingle"
                    | "instrumental"
                    | "sound"
                    | "beats"
                    | "audio"
                    | "bpm"
            )
        });
    let motion = film || voice || music;
    if size == Size::Large {
        // Every tool but those for the computer and its devices, which come
        // only when the conversation is about them: a coding request does not
        // carry their descriptions.
        let devices = about_devices(request);
        return specs
            .into_iter()
            .filter(|s| motion || !MOTION_TOOLS.contains(&s.name))
            .filter(|s| devices || (motion && s.name == "install_tool") || !DEVICE_TOOLS.contains(&s.name))
            .collect();
    }
    let r = request.to_lowercase();
    let coding = r
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| matches!(word, "git" | "repo" | "repository" | "unittest" | "pytest" | "readme"));
    let mut keep: Vec<&str> = CORE.to_vec();
    if size == Size::Tiny {
        keep.retain(|n| !matches!(*n, "uses_of" | "move_file" | "delete_file" | "ask_user"));
    }
    for (words, tools) in BY_WORDS {
        let hit = if words.as_ptr() == DEVICE_WORDS.as_ptr() {
            about_devices(request)
        } else {
            words.iter().any(|w| {
                // "Document the code" and "report the test result" are
                // ordinary coding requests. Explicit formats still win.
                if coding && matches!(*w, "document" | "report") {
                    return false;
                }
                r.contains(w)
            })
        };
        if hit {
            keep.extend_from_slice(tools);
        }
    }
    if film {
        keep.extend_from_slice(MOTION_TOOLS);
        keep.push("install_tool");
    } else {
        if music {
            keep.extend(["film_score", "motion_guide"]);
        }
        if voice {
            keep.extend(["film_voice", "motion_guide"]);
        }
    }
    specs.into_iter().filter(|s| keep.contains(&s.name)).collect()
}

/// A greeting or a thank-you, which needs no tools.
pub fn small_talk(request: &str) -> bool {
    let t: String = request
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    const SAID: &[&str] = &[
        "hi",
        "hello",
        "hey",
        "hiya",
        "yo",
        "thanks",
        "thank you",
        "thanks a lot",
        "thank you so much",
        "ok",
        "okay",
        "cool",
        "great",
        "nice",
        "good morning",
        "good evening",
        "good night",
        "bye",
        "goodbye",
        "how are you",
        "who are you",
        "what are you",
        "hi there",
        "hello there",
        "hey there",
    ];
    SAID.contains(&t.as_str())
}

/// What the instructions say plainly to a small model.
pub fn rules(size: Size) -> &'static str {
    match size {
        Size::Large => "",
        Size::Small | Size::Tiny => {
            "\n\nKeep it simple:\n\
             - Call one tool at a time and wait for its result before the next.\n\
             - Use the tool names and argument names exactly as given.\n\
             - Read a file before you change it, and change only the lines that must change.\n\
             - When the work is done, stop calling tools and answer in a few plain sentences."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_size_from_a_models_name() {
        assert_eq!(billions_from_name("qwen2.5-coder:7b"), Some(7.0));
        assert_eq!(billions_from_name("qwen2.5-coder:1.5b-instruct"), Some(1.5));
        assert_eq!(billions_from_name("llama3.3:70b"), Some(70.0));
        assert_eq!(billions_from_name("mixtral:8x7b"), Some(56.0));
        assert_eq!(billions_from_name("gemma3n:e4b"), Some(4.0));
        assert_eq!(billions_from_name("phi-3-mini-4k-instruct"), None);
        assert_eq!(billions_from_name("deepseek-coder-v2:16b-lite"), Some(16.0));
        assert_eq!(billions_from_name("gpt-oss:20b"), Some(20.0));
        assert_eq!(billions_from_name("codellama"), None);
        assert_eq!(billions_from_label("7.6B"), Some(7.6));
        assert!((billions_from_label("494.03M").unwrap() - 0.494).abs() < 0.001);
    }

    #[test]
    fn small_narration_skips_rendering_but_mixed_tasks_keep_it() {
        for size in [Size::Tiny, Size::Small] {
            for request in ["Read aloud", "Make a WAV", "adjust the voices", "Narrate this"] {
                let tools = tools_for(size, request, crate::harness::tool_specs());
                assert!(tools.iter().any(|t| t.name == "film_voice"));
                assert!(tools.iter().any(|t| t.name == "motion_guide"));
                assert!(!tools
                    .iter()
                    .any(|t| matches!(t.name, "film_render" | "film_score" | "install_tool")));
            }
            let music = tools_for(size, "compose music with foley", crate::harness::tool_specs());
            assert!(music.iter().any(|s| s.name == "film_score"));
            assert!(!music.iter().any(|s| s.name == "film_render"));
            let tools = tools_for(size, "animate a logo with a narrator", crate::harness::tool_specs());
            assert!(MOTION_TOOLS.iter().all(|name| tools.iter().any(|t| t.name == *name)));
        }
        assert_eq!(billions_from_name("local-360M-instruct"), Some(0.36));
        assert!(attachment_limit(Size::Tiny) < attachment_limit(Size::Small));
    }

    #[test]
    fn small_models_get_the_tools_the_request_needs() {
        let all = crate::harness::tool_specs();
        let n = all.len() - MOTION_TOOLS.len();
        let names = |v: &[ToolSpec]| v.iter().map(|s| s.name).collect::<Vec<_>>();
        // A large model gets every tool but the device ones on a coding request,
        // and all of them when the talk is about the computer or a TV.
        let coding = tools_for(Size::Large, "fix the test", crate::harness::tool_specs());
        assert_eq!(coding.len(), n - DEVICE_TOOLS.len());
        assert!(!names(&coding).contains(&"device_control"));
        assert_eq!(
            tools_for(
                Size::Large,
                "what is taking space on my mac",
                crate::harness::tool_specs()
            )
            .len(),
            n
        );
        assert!(!about_devices("the log message in the test is slow"));
        assert!(about_devices("turn up the TV volume"));
        assert!(!about_devices("rename the tvShows table"));
        let small = tools_for(Size::Small, "fix the failing test", crate::harness::tool_specs());
        assert!(names(&small).contains(&"edit_file") && !names(&small).contains(&"write_excel"));
        assert!(small.len() < n);
        let office = tools_for(
            Size::Small,
            "make an Excel sheet of sales",
            crate::harness::tool_specs(),
        );
        assert!(names(&office).contains(&"write_excel") && !names(&office).contains(&"web_search"));
        assert!(names(&coding).contains(&"request_access"));
        assert_eq!(coding.len(), 28);
        for size in [Size::Large, Size::Small, Size::Tiny] {
            let film = tools_for(
                size,
                "Make a short movie with a voice sample",
                crate::harness::tool_specs(),
            );
            assert!(MOTION_TOOLS.iter().all(|name| names(&film).contains(name)));
            assert!(names(&film).contains(&"install_tool"));
            assert!(
                film.iter()
                    .filter(|spec| MOTION_TOOLS.contains(&spec.name))
                    .map(|spec| spec.description.len())
                    .sum::<usize>()
                    <= 2_400
            );
        }
        let repo = tools_for(
            Size::Tiny,
            "Document the repo in README.md and report test results",
            crate::harness::tool_specs(),
        );
        assert!(!names(&repo).contains(&"write_excel"));
        let report = tools_for(
            Size::Tiny,
            "Write a PDF report about this repo",
            crate::harness::tool_specs(),
        );
        assert!(names(&report).contains(&"write_pdf"));
        let tiny = tools_for(Size::Tiny, "fix it", crate::harness::tool_specs());
        assert!(tiny.len() < small.len());
    }

    #[test]
    fn a_greeting_needs_no_tools() {
        assert!(small_talk("Hi!"));
        assert!(small_talk("thank you so much"));
        assert!(!small_talk("hi, fix the login test"));
        assert!(!small_talk("hello.py is broken"));
    }

    #[test]
    fn sizes() {
        assert_eq!(size_of(false, Some(1.0)), Size::Tiny);
        assert_eq!(size_of(true, Some(1.5)), Size::Tiny);
        assert_eq!(size_of(true, Some(7.0)), Size::Small);
        assert_eq!(size_of(true, Some(32.0)), Size::Large);
        assert_eq!(size_of(true, None), Size::Small);
    }

    #[test]
    fn profiles_follow_overrides_and_known_hosted_sizes() {
        assert_eq!(profile("auto", false, None), Size::Large);
        assert_eq!(profile("auto", false, Some(7.0)), Size::Small);
        assert_eq!(profile("light", false, None), Size::Tiny);
        assert_eq!(profile("focused", true, Some(40.0)), Size::Small);
        assert_eq!(profile("full", true, Some(3.0)), Size::Large);
        assert_eq!(milestone_rules(Size::Large, 4096), milestone_rules(Size::Tiny, 32000));
    }

    #[test]
    fn simple_edits_and_repeated_names_stay_direct() {
        assert!(!multi_part("Fix a.rs, test a.rs and review a.rs."));
        assert!(!multi_part("Change the version from 1.2.3 to 1.2.4"));
        assert!(multi_part("Update a.rs, b.rs and c.rs."));
        assert!(multi_part("Refactor in stages"));
    }
}
