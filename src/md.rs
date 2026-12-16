//! Formatted answers: bold, inline code, lists, headings and code blocks,
//! drawn with the theme and wrapped to the screen.

use crate::theme::{CodeWord, Theme};
use crate::wrap;
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

/// Renders `src` into lines no wider than `width`, every line starting at `indent`.
pub fn render(src: &str, width: usize, indent: usize, t: &Theme) -> Vec<Line<'static>> {
    let mut out: Vec<Line<'static>> = Vec::new();
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut styles: Vec<Style> = vec![t.text()];
    let mut list_depth: usize = 0;
    let mut item_lead: Option<String> = None;
    let mut in_code = false;
    let mut code_buf = String::new();
    let mut code_lang = String::new();
    let mut ordered: Vec<Option<u64>> = Vec::new();

    let flush =
        |spans: &mut Vec<Span<'static>>, out: &mut Vec<Line<'static>>, lead: &mut Option<String>, depth: usize| {
            if spans.is_empty() && lead.is_none() {
                return;
            }
            let extra = depth.saturating_sub(1) * 2;
            let lead_w = lead.as_deref().map(wrap::width).unwrap_or(2);
            let first = lead
                .take()
                .map(|l| vec![Span::raw(" ".repeat(indent + extra)), Span::styled(l, t.bullet())]);
            let hang = if first.is_some() {
                indent + extra + lead_w
            } else {
                indent + extra
            };
            out.extend(wrap::wrap_spans(spans, width, first, hang));
            spans.clear();
        };

    let parser = Parser::new_ext(src, Options::ENABLE_STRIKETHROUGH);
    for ev in parser {
        match ev {
            Event::Start(Tag::Paragraph) => {}
            Event::End(TagEnd::Paragraph) => {
                flush(&mut spans, &mut out, &mut item_lead, list_depth);
                if list_depth == 0 {
                    out.push(Line::default());
                }
            }
            Event::Start(Tag::Heading { level, .. }) => {
                let s = match level {
                    HeadingLevel::H1 | HeadingLevel::H2 => t.heading(),
                    _ => t.strong(),
                };
                styles.push(s);
            }
            Event::End(TagEnd::Heading(_)) => {
                styles.pop();
                flush(&mut spans, &mut out, &mut item_lead, list_depth);
                out.push(Line::default());
            }
            Event::Start(Tag::Strong) => {
                let s = styles.last().copied().unwrap_or_default().patch(t.vivid_strong());
                styles.push(s);
            }
            Event::Start(Tag::Emphasis) => {
                let s = styles
                    .last()
                    .copied()
                    .unwrap_or_default()
                    .add_modifier(Modifier::ITALIC);
                styles.push(s);
            }
            Event::Start(Tag::Strikethrough) => {
                let s = styles
                    .last()
                    .copied()
                    .unwrap_or_default()
                    .add_modifier(Modifier::CROSSED_OUT);
                styles.push(s);
            }
            Event::End(TagEnd::Strong) | Event::End(TagEnd::Emphasis) | Event::End(TagEnd::Strikethrough) => {
                styles.pop();
            }
            Event::Start(Tag::Link { .. }) => {
                let s = styles.last().copied().unwrap_or_default().patch(t.link());
                styles.push(s);
            }
            Event::End(TagEnd::Link) => {
                styles.pop();
            }
            Event::Start(Tag::List(start)) => {
                flush(&mut spans, &mut out, &mut item_lead, list_depth);
                list_depth += 1;
                ordered.push(start);
            }
            Event::End(TagEnd::List(_)) => {
                flush(&mut spans, &mut out, &mut item_lead, list_depth);
                list_depth = list_depth.saturating_sub(1);
                ordered.pop();
                if list_depth == 0 {
                    out.push(Line::default());
                }
            }
            Event::Start(Tag::Item) => {
                flush(&mut spans, &mut out, &mut item_lead, list_depth);
                item_lead = Some(match ordered.last_mut() {
                    Some(Some(n)) => {
                        let l = format!("{n}. ");
                        *n += 1;
                        l
                    }
                    _ if t.marks.rule == '-' => "- ".to_string(),
                    _ => "• ".to_string(),
                });
            }
            Event::End(TagEnd::Item) => {
                flush(&mut spans, &mut out, &mut item_lead, list_depth);
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                flush(&mut spans, &mut out, &mut item_lead, list_depth);
                in_code = true;
                code_buf.clear();
                code_lang = match kind {
                    CodeBlockKind::Fenced(lang) => lang.split_whitespace().next().unwrap_or("").to_string(),
                    _ => String::new(),
                };
            }
            Event::End(TagEnd::CodeBlock) => {
                in_code = false;
                out.extend(code_rows(&code_buf, &code_lang, width, indent, t));
                out.push(Line::default());
            }
            Event::Text(text) => {
                if in_code {
                    code_buf.push_str(&text);
                } else {
                    let s = styles.last().copied().unwrap_or_default();
                    if styles.len() == 1 {
                        // Plain words: numbers and file names get their own colours.
                        spans.extend(tint(&text, s, t));
                    } else {
                        spans.push(Span::styled(text.to_string(), s));
                    }
                }
            }
            Event::Code(code) => {
                let style = if looks_like_path(&code) {
                    t.path_chip()
                } else {
                    t.inline_code()
                };
                spans.push(Span::styled(code.to_string(), style));
            }
            Event::SoftBreak => spans.push(Span::raw(" ")),
            Event::HardBreak => spans.push(Span::raw("\n")),
            Event::Rule => {
                flush(&mut spans, &mut out, &mut item_lead, list_depth);
                out.push(Line::from(vec![
                    Span::raw(" ".repeat(indent)),
                    Span::styled(t.rule(width.saturating_sub(indent * 2).min(40)), t.faint()),
                ]));
            }
            _ => {}
        }
    }
    if in_code && !code_buf.is_empty() {
        // A code block still being written: show what has arrived.
        out.extend(code_rows(&code_buf, &code_lang, width, indent, t));
    }
    flush(&mut spans, &mut out, &mut item_lead, list_depth);
    while out.last().is_some_and(|l| l.width() == 0) {
        out.pop();
    }
    out
}

/// Whether a word names a file or folder: it has a slash, or ends in a
/// known extension, and no spaces.
pub fn looks_like_path(w: &str) -> bool {
    const EXT: &[&str] = &[
        "py", "rs", "js", "ts", "tsx", "jsx", "md", "json", "toml", "yaml", "yml", "html", "css", "txt", "pdf", "docx",
        "xlsx", "pptx", "csv", "sh", "go", "java", "c", "h", "cpp", "rb", "swift", "kt", "lock", "xml", "svg", "png",
        "jpg", "jpeg", "gif", "log", "sql", "ini", "cfg", "env", "vue", "php", "zip",
    ];
    let w = w.trim();
    if w.is_empty() || w.len() > 160 || w.contains(char::is_whitespace) || w.starts_with("http") {
        return false;
    }
    let has_ext = w
        .rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && EXT.contains(&ext.to_lowercase().as_str()));
    has_ext || (w.contains('/') && w.chars().any(|c| c.is_alphabetic()) && !w.contains("://"))
}

/// Plain text with its numbers and file names coloured.
fn tint(text: &str, base: Style, t: &Theme) -> Vec<Span<'static>> {
    let mut out: Vec<Span<'static>> = Vec::new();
    let mut plain = String::new();
    let push_plain = |plain: &mut String, out: &mut Vec<Span<'static>>| {
        if !plain.is_empty() {
            out.push(Span::styled(std::mem::take(plain), base));
        }
    };
    for piece in text.split_inclusive(char::is_whitespace) {
        let word = piece.trim_end();
        let core = word
            .trim_end_matches(['.', ',', ';', ':', '!', '?', ')'])
            .trim_start_matches('(');
        let lead_len = word.len() - word.trim_start_matches('(').len();
        let tail_start = lead_len + core.len();
        let is_num = !core.is_empty()
            && core.chars().next().is_some_and(|c| c.is_ascii_digit())
            && core.chars().all(|c| c.is_ascii_digit() || ".,%xkKmMsb".contains(c));
        let style = if is_num {
            Some(t.number())
        } else if core.len() > 2 && looks_like_path(core) {
            Some(t.path())
        } else {
            None
        };
        match style {
            Some(s) => {
                plain.push_str(&word[..lead_len]);
                push_plain(&mut plain, &mut out);
                out.push(Span::styled(core.to_string(), s));
                plain.push_str(&piece[tail_start..]);
            }
            None => plain.push_str(piece),
        }
    }
    push_plain(&mut plain, &mut out);
    out
}

/// One row of a code block, its words coloured by what they are.
fn code_spans(row: &str, lang: &str, t: &Theme) -> Vec<Span<'static>> {
    const KEYWORDS: &[&str] = &[
        "fn",
        "let",
        "mut",
        "pub",
        "use",
        "mod",
        "struct",
        "enum",
        "impl",
        "trait",
        "match",
        "if",
        "else",
        "for",
        "while",
        "loop",
        "return",
        "break",
        "continue",
        "in",
        "as",
        "where",
        "const",
        "static",
        "async",
        "await",
        "def",
        "class",
        "import",
        "from",
        "with",
        "try",
        "except",
        "finally",
        "raise",
        "pass",
        "lambda",
        "yield",
        "None",
        "True",
        "False",
        "and",
        "or",
        "not",
        "is",
        "function",
        "var",
        "new",
        "this",
        "typeof",
        "export",
        "default",
        "null",
        "undefined",
        "true",
        "false",
        "package",
        "func",
        "go",
        "defer",
        "interface",
        "type",
        "switch",
        "case",
        "public",
        "private",
        "protected",
        "void",
        "int",
        "string",
        "bool",
        "self",
        "Self",
        "echo",
        "then",
        "fi",
        "do",
        "done",
        "elif",
        "esac",
        "local",
        "catch",
        "throw",
        "extends",
        "super",
    ];
    let hash_comments = matches!(
        lang,
        "py" | "python"
            | "sh"
            | "bash"
            | "zsh"
            | "shell"
            | "rb"
            | "ruby"
            | "toml"
            | "yaml"
            | "yml"
            | "r"
            | "perl"
            | "dockerfile"
            | "make"
            | "makefile"
    );
    let dash_comments = matches!(lang, "sql" | "lua" | "haskell" | "hs");
    let chars: Vec<char> = row.chars().collect();
    let mut out: Vec<Span<'static>> = Vec::new();
    let mut i = 0;
    let mut plain = String::new();
    let flush = |plain: &mut String, out: &mut Vec<Span<'static>>| {
        if !plain.is_empty() {
            out.push(Span::styled(std::mem::take(plain), t.code_word(CodeWord::Plain)));
        }
    };
    while i < chars.len() {
        let c = chars[i];
        let rest: String = chars[i..].iter().collect();
        let comment = (hash_comments && c == '#')
            || (!hash_comments && !dash_comments && rest.starts_with("//"))
            || (dash_comments && rest.starts_with("--"));
        if comment {
            flush(&mut plain, &mut out);
            out.push(Span::styled(rest, t.code_word(CodeWord::Comment)));
            return out;
        }
        if c == '"' || c == '`' || (c == '\'' && lang != "rust" && lang != "rs") {
            flush(&mut plain, &mut out);
            let mut j = i + 1;
            while j < chars.len() && chars[j] != c {
                if chars[j] == '\\' {
                    j += 1;
                }
                j += 1;
            }
            let end = (j + 1).min(chars.len());
            out.push(Span::styled(
                chars[i..end].iter().collect::<String>(),
                t.code_word(CodeWord::Str),
            ));
            i = end;
            continue;
        }
        if c.is_ascii_digit() && (i == 0 || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '_')) {
            flush(&mut plain, &mut out);
            let mut j = i;
            while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '.' || chars[j] == '_') {
                j += 1;
            }
            out.push(Span::styled(
                chars[i..j].iter().collect::<String>(),
                t.code_word(CodeWord::Number),
            ));
            i = j;
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let mut j = i;
            while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') {
                j += 1;
            }
            let word: String = chars[i..j].iter().collect();
            let next = chars[j..].iter().find(|c| !c.is_whitespace());
            let kind = if KEYWORDS.contains(&word.as_str()) {
                CodeWord::Keyword
            } else if next == Some(&'(') {
                CodeWord::Func
            } else {
                CodeWord::Plain
            };
            if kind == CodeWord::Plain {
                plain.push_str(&word);
            } else {
                flush(&mut plain, &mut out);
                out.push(Span::styled(word, t.code_word(kind)));
            }
            i = j;
            continue;
        }
        plain.push(c);
        i += 1;
    }
    flush(&mut plain, &mut out);
    out
}

/// A code block's rows: shaded to one width, the language as a quiet label at
/// the right of the first row rather than a line of its own.
fn code_rows(code: &str, lang: &str, width: usize, indent: usize, t: &Theme) -> Vec<Line<'static>> {
    let inner = width.saturating_sub(indent + 4).clamp(8, 100);
    let mut rows: Vec<String> = Vec::new();
    for l in code.trim_end_matches('\n').split('\n') {
        rows.extend(wrap::wrap_str(l, inner));
    }
    let mut out = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let used = wrap::width(row);
        let mut spans = vec![Span::raw(" ".repeat(indent + 1)), Span::styled(" ", t.code_block())];
        spans.extend(code_spans(row, lang, t));
        let label = if i == 0 && !lang.is_empty() && used + lang.len() + 3 <= inner {
            lang
        } else {
            ""
        };
        let fill = inner.saturating_sub(used + label.len());
        spans.push(Span::styled(" ".repeat(fill), t.code_block()));
        if !label.is_empty() {
            spans.push(Span::styled(
                label.to_string(),
                t.faint().patch(t.code_block()).fg(t.faint().fg.unwrap_or_default()),
            ));
        }
        spans.push(Span::styled(" ", t.code_block()));
        out.push(Line::from(spans));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;

    fn plain(lines: &[Line]) -> Vec<String> {
        lines.iter().map(|l| l.to_string()).collect()
    }

    #[test]
    fn numbers_and_file_names_get_their_own_colours() {
        let t = Theme::default();
        let spans = tint("Fixed textutil.py, so 6 tests pass (all of them).", t.text(), &t);
        let text: String = spans.iter().map(|s| s.content.to_string()).collect();
        assert_eq!(text, "Fixed textutil.py, so 6 tests pass (all of them).");
        let styled = |w: &str| spans.iter().find(|s| s.content == w).map(|s| s.style);
        assert_eq!(styled("textutil.py"), Some(t.path()));
        assert_eq!(styled("6"), Some(t.number()));
        assert!(looks_like_path("src/date.rs") && looks_like_path("README.md"));
        assert!(
            !looks_like_path("e.g.")
                && !looks_like_path("https://example.org/a.html")
                && !looks_like_path("and/or what")
        );
    }

    #[test]
    fn long_numbered_lists_keep_a_space_and_wrap_under_their_text() {
        let t = Theme::mono();
        let src: String = (1..=12).map(|i| format!("{i}. item number {i}\n")).collect();
        let out = plain(&render(&src, 80, 0, &t));
        assert_eq!(out[11], "12. item number 12");
        let wrapped = plain(&render(
            "10. a long line that has to wrap onto a second line here",
            30,
            0,
            &t,
        ));
        assert!(wrapped[1].starts_with("    "), "{wrapped:?}");
    }

    #[test]
    fn code_blocks_are_coloured_by_meaning() {
        let t = Theme::default();
        let spans = code_spans("def slugify(s): return \"-\".join(w) # whole words", "python", &t);
        let style = |w: &str| spans.iter().find(|s| s.content.trim() == w).map(|s| s.style);
        assert_eq!(style("def"), Some(t.code_word(CodeWord::Keyword)));
        assert_eq!(style("slugify"), Some(t.code_word(CodeWord::Func)));
        assert_eq!(style("\"-\""), Some(t.code_word(CodeWord::Str)));
        assert_eq!(style("# whole words"), Some(t.code_word(CodeWord::Comment)));
        let joined: String = spans.iter().map(|s| s.content.to_string()).collect();
        assert_eq!(joined, "def slugify(s): return \"-\".join(w) # whole words");
    }

    #[test]
    fn renders_lists_code_and_paragraphs() {
        let t = Theme::mono();
        let out = plain(&render(
            "Hello **there**.\n\n- one\n- two\n\n```js\nlet a = 1;\n```",
            40,
            2,
            &t,
        ));
        assert_eq!(
            out,
            vec![
                "  Hello there.",
                "",
                "  • one",
                "  • two",
                "",
                "    let a = 1;                      js "
            ]
        );
    }
}
