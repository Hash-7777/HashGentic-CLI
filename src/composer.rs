//! The message box: a small text editor with history and a faint prediction.

use crate::wrap::width as w;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default, Clone)]
pub struct Composer {
    pub text: String,
    /// Caret position as a byte index into `text`, always on a grapheme edge.
    pub caret: usize,
    /// Faint text shown after the caret, taken with tab or the right arrow.
    pub ghost: String,
    /// Where history browsing is: `None` when editing a fresh message.
    hist_at: Option<usize>,
    /// The message being written before history browsing started.
    draft: String,
}

impl Composer {
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn set(&mut self, text: &str) {
        self.text = text.to_string();
        self.caret = self.text.len();
        self.ghost.clear();
    }

    pub fn take(&mut self) -> String {
        self.hist_at = None;
        self.ghost.clear();
        self.caret = 0;
        std::mem::take(&mut self.text)
    }

    pub fn insert(&mut self, s: &str) {
        let s = s.replace("\r\n", "\n").replace('\r', "\n").replace('\t', "    ");
        self.text.insert_str(self.caret, &s);
        self.caret += s.len();
        self.hist_at = None;
    }

    fn prev_edge(&self) -> usize {
        self.text[..self.caret]
            .grapheme_indices(true)
            .next_back()
            .map(|(i, _)| i)
            .unwrap_or(0)
    }

    fn next_edge(&self) -> usize {
        self.text[self.caret..]
            .graphemes(true)
            .next()
            .map(|g| self.caret + g.len())
            .unwrap_or(self.caret)
    }

    pub fn backspace(&mut self) {
        if self.caret == 0 {
            return;
        }
        let p = self.prev_edge();
        self.text.replace_range(p..self.caret, "");
        self.caret = p;
    }

    pub fn delete(&mut self) {
        let n = self.next_edge();
        self.text.replace_range(self.caret..n, "");
    }

    pub fn left(&mut self) {
        self.caret = self.prev_edge();
    }

    pub fn right(&mut self) {
        self.caret = self.next_edge();
    }

    fn line_start(&self) -> usize {
        self.text[..self.caret].rfind('\n').map(|i| i + 1).unwrap_or(0)
    }

    fn line_end(&self) -> usize {
        self.text[self.caret..]
            .find('\n')
            .map(|i| self.caret + i)
            .unwrap_or(self.text.len())
    }

    pub fn home(&mut self) {
        self.caret = self.line_start();
    }

    pub fn end(&mut self) {
        self.caret = self.line_end();
    }

    pub fn word_left(&mut self) {
        let before = &self.text[..self.caret];
        let trimmed = before.trim_end();
        self.caret = after_last_space(trimmed);
    }

    pub fn word_right(&mut self) {
        let after = &self.text[self.caret..];
        let skip = after.len() - after.trim_start().len();
        let rest = &after[skip..];
        let word = rest.find(char::is_whitespace).unwrap_or(rest.len());
        self.caret += skip + word;
    }

    /// Deletes the word before the caret.
    pub fn delete_word(&mut self) {
        let end = self.caret;
        self.word_left();
        self.text.replace_range(self.caret..end, "");
    }

    /// Deletes from the start of the line to the caret.
    pub fn delete_to_line_start(&mut self) {
        let s = self.line_start();
        self.text.replace_range(s..self.caret, "");
        self.caret = s;
    }

    /// Whether the caret is on the first or last line, where up and down
    /// browse history instead of moving the caret.
    pub fn on_first_line(&self) -> bool {
        !self.text[..self.caret].contains('\n')
    }

    pub fn on_last_line(&self) -> bool {
        !self.text[self.caret..].contains('\n')
    }

    pub fn up(&mut self) {
        let col = w(&self.text[self.line_start()..self.caret]);
        let ls = self.line_start();
        if ls == 0 {
            return;
        }
        let prev_start = self.text[..ls - 1].rfind('\n').map(|i| i + 1).unwrap_or(0);
        self.caret = at_col(&self.text, prev_start, ls - 1, col);
    }

    pub fn down(&mut self) {
        let col = w(&self.text[self.line_start()..self.caret]);
        let le = self.line_end();
        if le >= self.text.len() {
            return;
        }
        let next_start = le + 1;
        let next_end = self.text[next_start..]
            .find('\n')
            .map(|i| next_start + i)
            .unwrap_or(self.text.len());
        self.caret = at_col(&self.text, next_start, next_end, col);
    }

    /// Steps back through `history` (newest first). Returns false at the end.
    pub fn history_prev(&mut self, history: &[String]) -> bool {
        let next = match self.hist_at {
            None => 0,
            Some(i) => i + 1,
        };
        if next >= history.len() {
            return false;
        }
        if self.hist_at.is_none() {
            self.draft = self.text.clone();
        }
        self.hist_at = Some(next);
        self.set(&history[next]);
        true
    }

    pub fn history_next(&mut self, history: &[String]) -> bool {
        match self.hist_at {
            None => false,
            Some(0) => {
                self.hist_at = None;
                let d = std::mem::take(&mut self.draft);
                self.set(&d);
                true
            }
            Some(i) => {
                self.hist_at = Some(i - 1);
                self.set(&history[i - 1]);
                true
            }
        }
    }

    pub fn browsing_history(&self) -> bool {
        self.hist_at.is_some()
    }

    /// Takes the prediction into the text. Returns false when there was none.
    pub fn accept_ghost(&mut self) -> bool {
        if self.ghost.is_empty() || self.caret != self.text.len() {
            return false;
        }
        let g = std::mem::take(&mut self.ghost);
        self.insert(&g);
        true
    }

    /// The word being typed when it starts with `mark` (like `/` or `@`),
    /// with its byte range, so a menu can complete it.
    pub fn token_at_caret(&self, mark: char) -> Option<(usize, String)> {
        let before = &self.text[..self.caret];
        let start = after_last_space(before);
        let word = &before[start..];
        if word.starts_with(mark) {
            Some((start, word[mark.len_utf8()..].to_string()))
        } else {
            None
        }
    }

    /// Replaces the word that starts at `start` and ends at the caret.
    pub fn replace_token(&mut self, start: usize, with: &str) {
        self.text.replace_range(start..self.caret, with);
        self.caret = start + with.len();
    }

    /// Rows of the box for a width, and the caret's (row, column).
    pub fn layout(&self, width: usize) -> (Vec<String>, (usize, usize)) {
        let width = width.max(4);
        let mut rows: Vec<String> = Vec::new();
        let mut caret = (0, 0);
        let mut offset = 0;
        for (li, line) in self.text.split('\n').enumerate() {
            if li > 0 {
                offset += 1;
            }
            let mut row = String::new();
            let mut row_w = 0;
            let mut byte = offset;
            if self.caret == byte {
                caret = (rows.len(), 0);
            }
            for g in line.graphemes(true) {
                let gw = w(g);
                if row_w + gw > width {
                    rows.push(std::mem::take(&mut row));
                    row_w = 0;
                }
                row.push_str(g);
                row_w += gw;
                byte += g.len();
                if self.caret == byte {
                    caret = (rows.len(), row_w);
                }
            }
            rows.push(row);
            offset += line.len();
        }
        if caret.1 >= width {
            caret = (caret.0 + 1, 0);
            if rows.len() <= caret.0 {
                rows.push(String::new());
            }
        }
        (rows, caret)
    }
}

/// The byte index on the line `start..end` closest to display column `col`.
fn at_col(text: &str, start: usize, end: usize, col: usize) -> usize {
    let mut cw = 0;
    let mut at = start;
    for (i, g) in text[start..end].grapheme_indices(true) {
        if cw >= col {
            return start + i;
        }
        cw += w(g);
        at = start + i + g.len();
    }
    at
}

/// Where the last word of `s` starts: just past its last space, whatever
/// that space is (some are several bytes long, like the narrow one in
/// screenshot file names).
fn after_last_space(s: &str) -> usize {
    s.char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace())
        .map(|(i, c)| i + c.len_utf8())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_space_in_a_dropped_file_name_is_safe() {
        let mut c = Composer::default();
        c.insert("/Desktop/Screenshot at 10.00.40\u{202f}PM.png");
        assert_eq!(c.token_at_caret('@'), None);
        c.insert(" @PM\u{202f}x");
        assert_eq!(c.token_at_caret('@'), None);
        c.insert("\u{202f}@sr");
        assert_eq!(c.token_at_caret('@').map(|t| t.1), Some("sr".to_string()));
        c.word_left();
        c.insert("Z");
        assert!(c.text.ends_with("\u{202f}Z@sr"), "{}", c.text);
    }

    #[test]
    fn edits_by_grapheme() {
        let mut c = Composer::default();
        c.insert("café");
        c.backspace();
        assert_eq!(c.text, "caf");
        c.left();
        c.insert("X");
        assert_eq!(c.text, "caXf");
    }

    #[test]
    fn deletes_words_and_lines() {
        let mut c = Composer::default();
        c.insert("run the tests");
        c.delete_word();
        assert_eq!(c.text, "run the ");
        c.delete_to_line_start();
        assert_eq!(c.text, "");
    }

    #[test]
    fn moves_between_lines_by_column() {
        let mut c = Composer::default();
        c.insert("first line\nsecond");
        c.up();
        assert_eq!(&c.text[..c.caret], "first ");
        c.down();
        assert_eq!(&c.text[..c.caret], "first line\nsecond");
    }

    #[test]
    fn browses_history_and_returns_to_the_draft() {
        let h = vec!["newest".to_string(), "older".to_string()];
        let mut c = Composer::default();
        c.insert("draft");
        assert!(c.history_prev(&h));
        assert_eq!(c.text, "newest");
        assert!(c.history_prev(&h));
        assert_eq!(c.text, "older");
        assert!(!c.history_prev(&h));
        assert!(c.history_next(&h));
        assert!(c.history_next(&h));
        assert_eq!(c.text, "draft");
    }

    #[test]
    fn finds_the_command_being_typed() {
        let mut c = Composer::default();
        c.insert("look at @src/ma");
        assert_eq!(c.token_at_caret('@'), Some((8, "src/ma".to_string())));
        c.replace_token(8, "@src/main.rs ");
        assert_eq!(c.text, "look at @src/main.rs ");
    }

    #[test]
    fn lays_out_wrapped_rows_with_the_caret() {
        let mut c = Composer::default();
        c.insert("abcdef");
        let (rows, caret) = c.layout(4);
        assert_eq!(rows, vec!["abcd", "ef"]);
        assert_eq!(caret, (1, 2));
    }
}
