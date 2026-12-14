//! Word wrapping by display width, so every language and every wide character
//! lands in the right column.

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// Display width of `s` in terminal cells.
pub fn width(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

/// Splits `s` into runs of spaces and runs of everything else, so a line is
/// broken only at spaces and never between a word and its punctuation.
fn runs(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut space: Option<bool> = None;
    for (i, c) in s.char_indices() {
        let sp = c.is_whitespace() && c != '\n';
        let nl = c == '\n';
        if nl {
            if start < i {
                out.push(&s[start..i]);
            }
            out.push(&s[i..i + 1]);
            start = i + 1;
            space = None;
            continue;
        }
        if space.is_some_and(|was| was != sp) {
            out.push(&s[start..i]);
            start = i;
        }
        space = Some(sp);
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

/// Splits `text` into rows no wider than `max`, breaking at spaces where it can
/// and inside a word only when the word alone is wider than a row.
pub fn wrap_str(text: &str, max: usize) -> Vec<String> {
    let max = max.max(1);
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut row = String::new();
        let mut row_w = 0;
        for word in runs(para) {
            let w = width(word);
            if row_w + w <= max {
                row.push_str(word);
                row_w += w;
                continue;
            }
            if word.trim().is_empty() {
                out.push(std::mem::take(&mut row).trim_end().to_string());
                row_w = 0;
                continue;
            }
            if !row.trim().is_empty() {
                out.push(std::mem::take(&mut row).trim_end().to_string());
                row_w = 0;
            }
            if w <= max {
                row.push_str(word);
                row_w = w;
            } else {
                for g in word.graphemes(true) {
                    let gw = width(g);
                    if row_w + gw > max {
                        out.push(std::mem::take(&mut row));
                        row_w = 0;
                    }
                    row.push_str(g);
                    row_w += gw;
                }
            }
        }
        out.push(row.trim_end().to_string());
    }
    out
}

/// Wraps styled spans into lines no wider than `max`, each line starting with
/// `indent` (and `first` on the first line, when given). Lines break only at
/// spaces: a word that crosses from one style to another stays whole.
pub fn wrap_spans(
    spans: &[Span<'static>],
    max: usize,
    first: Option<Vec<Span<'static>>>,
    indent: usize,
) -> Vec<Line<'static>> {
    let avail = max.saturating_sub(indent).max(8);
    // Units: a run of spaces, a line break, or a word made of one or more styled pieces.
    enum Unit {
        Space(String, Style),
        Break,
        Word(Vec<(String, Style)>),
    }
    let mut units: Vec<Unit> = Vec::new();
    for s in spans {
        for r in runs(&s.content) {
            if r == "\n" {
                units.push(Unit::Break);
            } else if r.chars().all(char::is_whitespace) {
                units.push(Unit::Space(r.to_string(), s.style));
            } else if let Some(Unit::Word(parts)) = units.last_mut() {
                parts.push((r.to_string(), s.style));
            } else {
                units.push(Unit::Word(vec![(r.to_string(), s.style)]));
            }
        }
    }
    let pad = " ".repeat(indent);
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut cur: Vec<Span<'static>> = Vec::new();
    let mut cur_w = 0;
    let finish = |cur: &mut Vec<Span<'static>>, lines: &mut Vec<Line<'static>>| {
        let mut row: Vec<Span<'static>> = match (&first, lines.is_empty()) {
            (Some(f), true) => f.clone(),
            _ => vec![Span::raw(pad.clone())],
        };
        while cur.last().is_some_and(|l| l.content.trim().is_empty()) {
            cur.pop();
        }
        row.append(cur);
        lines.push(Line::from(row));
    };
    for u in units {
        match u {
            Unit::Break => {
                finish(&mut cur, &mut lines);
                cur_w = 0;
            }
            Unit::Space(t, st) => {
                let w = width(&t);
                if cur_w == 0 && !lines.is_empty() {
                    continue; // no leading space on a wrapped row
                }
                if cur_w + w > avail {
                    finish(&mut cur, &mut lines);
                    cur_w = 0;
                    continue;
                }
                cur.push(Span::styled(t, st));
                cur_w += w;
            }
            Unit::Word(parts) => {
                let w: usize = parts.iter().map(|(t, _)| width(t)).sum();
                if cur_w + w > avail && cur_w > 0 {
                    finish(&mut cur, &mut lines);
                    cur_w = 0;
                }
                if w <= avail {
                    cur.extend(parts.into_iter().map(|(t, st)| Span::styled(t, st)));
                    cur_w += w;
                } else {
                    // Wider than a whole row: cut by characters.
                    for (t, st) in parts {
                        for g in t.graphemes(true) {
                            let gw = width(g);
                            if cur_w + gw > avail {
                                finish(&mut cur, &mut lines);
                                cur_w = 0;
                            }
                            cur.push(Span::styled(g.to_string(), st));
                            cur_w += gw;
                        }
                    }
                }
            }
        }
    }
    if !cur.is_empty() || lines.is_empty() {
        finish(&mut cur, &mut lines);
    }
    lines
}

/// `s` cut to `max` cells, ending with a mark when something was cut.
pub fn truncate(s: &str, max: usize) -> String {
    if width(s) <= max {
        return s.to_string();
    }
    let mut out = String::new();
    let mut w = 0;
    for g in s.graphemes(true) {
        let gw = width(g);
        if w + gw + 1 > max {
            break;
        }
        out.push_str(g);
        w += gw;
    }
    out.push('…');
    out
}

/// `s` cut from the left to `max` cells, for paths: the end is what matters.
pub fn truncate_left(s: &str, max: usize) -> String {
    if width(s) <= max {
        return s.to_string();
    }
    let gs: Vec<&str> = s.graphemes(true).collect();
    let mut out: Vec<&str> = Vec::new();
    let mut w = 1;
    for g in gs.iter().rev() {
        let gw = width(g);
        if w + gw > max {
            break;
        }
        out.push(g);
        w += gw;
    }
    out.reverse();
    format!("…{}", out.concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_at_spaces() {
        assert_eq!(wrap_str("one two three four", 9), vec!["one two", "three", "four"]);
    }

    #[test]
    fn breaks_a_word_wider_than_a_row() {
        assert_eq!(wrap_str("abcdefghij", 4), vec!["abcd", "efgh", "ij"]);
    }

    #[test]
    fn counts_wide_characters_as_two_cells() {
        assert_eq!(width("日本"), 4);
        assert!(wrap_str("日本語のテキスト", 6).iter().all(|r| width(r) <= 6));
    }

    #[test]
    fn keeps_line_breaks() {
        assert_eq!(wrap_str("a\nb", 10), vec!["a", "b"]);
    }

    #[test]
    fn never_breaks_between_a_word_and_its_punctuation() {
        assert_eq!(
            wrap_str("pick a model: /model lists", 14),
            vec!["pick a model:", "/model lists"]
        );
        assert_eq!(wrap_str("it changes nothing.", 18), vec!["it changes", "nothing."]);
        let spans = vec![Span::raw("type "), Span::raw("/"), Span::raw("model now")];
        let rows: Vec<String> = wrap_spans(&spans, 12, None, 0).iter().map(|l| l.to_string()).collect();
        assert_eq!(rows, vec!["type /model", "now"]);
    }

    #[test]
    fn truncates_paths_from_the_left() {
        assert_eq!(truncate_left("/very/long/path/to/project", 12), "…/to/project");
    }
}
