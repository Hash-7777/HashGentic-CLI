//! Formatted answers: bold, inline code, lists, headings and code blocks,
//! drawn with the theme and wrapped to the screen.

use crate::theme::Theme;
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
            let first = lead
                .take()
                .map(|l| vec![Span::raw(" ".repeat(indent + extra)), Span::styled(l, t.dim())]);
            let hang = if first.is_some() {
                indent + extra + 2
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
                    HeadingLevel::H1 | HeadingLevel::H2 => t.gold_bright(),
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
                let s = styles.last().copied().unwrap_or_default().patch(t.strong());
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
                let s = styles
                    .last()
                    .copied()
                    .unwrap_or_default()
                    .add_modifier(Modifier::UNDERLINED);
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
                        let l = format!("{n}.");
                        *n += 1;
                        format!("{l:<2}")
                    }
                    _ => "- ".to_string(),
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
                    spans.push(Span::styled(text.to_string(), s));
                }
            }
            Event::Code(code) => spans.push(Span::styled(code.to_string(), t.code())),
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
        let mut spans = vec![
            Span::raw(" ".repeat(indent + 1)),
            Span::styled(format!(" {row}"), t.code_block()),
        ];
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
                "  - one",
                "  - two",
                "",
                "    let a = 1;                      js "
            ]
        );
    }
}
