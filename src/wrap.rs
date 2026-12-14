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

/// Splits `text` into rows no wider than `max`, breaking at spaces where it can
/// and inside a word only when the word alone is wider than a row.
pub fn wrap_str(text: &str, max: usize) -> Vec<String> {
    let max = max.max(1);
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut row = String::new();
        let mut row_w = 0;
        for word in para.split_word_bounds() {
            let w = width(word);
            if row_w + w <= max {
                row.push_str(word);
                row_w += w;
                continue;
            }
            if word.trim().is_empty() {
                // A space at the end of a row is dropped, not carried over.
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
/// `indent` (and `first` on the first line, when given).
pub fn wrap_spans(
    spans: &[Span<'static>],
    max: usize,
    first: Option<Vec<Span<'static>>>,
    indent: usize,
) -> Vec<Line<'static>> {
    let avail = max.saturating_sub(indent).max(8);
    // Flatten to (word, style) pieces.
    let mut pieces: Vec<(String, Style)> = Vec::new();
    for s in spans {
        for w in s.content.split_word_bounds() {
            pieces.push((w.to_string(), s.style));
        }
    }
    let pad = " ".repeat(indent);
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut cur: Vec<Span<'static>> = Vec::new();
    let mut cur_w = 0;
    let start_line = |cur: &mut Vec<Span<'static>>, lines: &mut Vec<Line<'static>>| {
        let mut row: Vec<Span<'static>> = Vec::new();
        if lines.is_empty() {
            if let Some(f) = &first {
                row.extend(f.iter().cloned());
            } else {
                row.push(Span::raw(pad.clone()));
            }
        } else {
            row.push(Span::raw(pad.clone()));
        }
        // Drop trailing spaces.
        while let Some(last) = cur.last() {
            if last.content.trim().is_empty() {
                cur.pop();
            } else {
                break;
            }
        }
        row.append(cur);
        lines.push(Line::from(row));
    };
    for (word, style) in pieces {
        if word == "\n" || word == "\r\n" {
            start_line(&mut cur, &mut lines);
            cur_w = 0;
            continue;
        }
        let w = width(&word);
        if cur_w + w > avail {
            if word.trim().is_empty() {
                start_line(&mut cur, &mut lines);
                cur_w = 0;
                continue;
            }
            if cur_w > 0 {
                start_line(&mut cur, &mut lines);
                cur_w = 0;
            }
            if w > avail {
                for chunk in wrap_str(&word, avail) {
                    let cw = width(&chunk);
                    if cur_w + cw > avail && cur_w > 0 {
                        start_line(&mut cur, &mut lines);
                        cur_w = 0;
                    }
                    cur.push(Span::styled(chunk, style));
                    cur_w += cw;
                }
                continue;
            }
        }
        if cur_w == 0 && word.trim().is_empty() && !lines.is_empty() {
            continue; // no leading space on a wrapped row
        }
        cur.push(Span::styled(word, style));
        cur_w += w;
    }
    if !cur.is_empty() || lines.is_empty() {
        start_line(&mut cur, &mut lines);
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
    fn truncates_paths_from_the_left() {
        assert_eq!(truncate_left("/very/long/path/to/project", 12), "…/to/project");
    }
}
