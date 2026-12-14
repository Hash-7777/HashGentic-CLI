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
                if let CodeBlockKind::Fenced(lang) = kind {
                    if !lang.is_empty() {
                        out.push(Line::from(vec![
                            Span::raw(" ".repeat(indent + 2)),
                            Span::styled(lang.to_string(), t.faint()),
                        ]));
                    }
                }
            }
            Event::End(TagEnd::CodeBlock) => {
                in_code = false;
                for l in code_buf.trim_end_matches('\n').split('\n') {
                    for row in wrap::wrap_str(l, width.saturating_sub(indent + 2).max(8)) {
                        out.push(Line::from(vec![
                            Span::raw(" ".repeat(indent + 2)),
                            Span::styled(row, t.code()),
                        ]));
                    }
                }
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
                    Span::styled("─".repeat(width.saturating_sub(indent * 2).min(40)), t.faint()),
                ]));
            }
            _ => {}
        }
    }
    if in_code && !code_buf.is_empty() {
        // A code block still being written: show what has arrived.
        for l in code_buf.split('\n') {
            out.push(Line::from(vec![
                Span::raw(" ".repeat(indent + 2)),
                Span::styled(l.to_string(), t.code()),
            ]));
        }
    }
    flush(&mut spans, &mut out, &mut item_lead, list_depth);
    while out.last().is_some_and(|l| l.width() == 0) {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Palette, Theme};

    fn plain(lines: &[Line]) -> Vec<String> {
        lines.iter().map(|l| l.to_string()).collect()
    }

    #[test]
    fn renders_lists_code_and_paragraphs() {
        let t = Theme { palette: Palette::Mono };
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
                "    js",
                "    let a = 1;"
            ]
        );
    }
}
