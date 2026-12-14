//! A line diff of a change, with a little unchanged context around each part.

use crate::agent::DiffLine;

const CONTEXT: usize = 2;
/// Above this many lines on both sides, the middle is compared by a cheaper
/// trim of the shared start and end only.
const MOST_CELLS: usize = 4_000_000;

/// The changed lines between `old` and `new`, with line numbers in the new
/// file (in the old one for removed lines), and the counts added and removed.
pub fn diff(old: &str, new: &str) -> (Vec<DiffLine>, usize, usize) {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    // Shared start and end are skipped before comparing the middle.
    let mut pre = 0;
    while pre < a.len() && pre < b.len() && a[pre] == b[pre] {
        pre += 1;
    }
    let mut suf = 0;
    while suf < a.len() - pre && suf < b.len() - pre && a[a.len() - 1 - suf] == b[b.len() - 1 - suf] {
        suf += 1;
    }
    let am = &a[pre..a.len() - suf];
    let bm = &b[pre..b.len() - suf];

    // Edit script over the middle: 0 same, 1 removed, 2 added.
    let mut ops: Vec<(u8, usize, usize)> = Vec::new();
    if am.len() * bm.len() <= MOST_CELLS {
        let (n, m) = (am.len(), bm.len());
        let mut lcs = vec![vec![0u32; m + 1]; n + 1];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                lcs[i][j] = if am[i] == bm[j] {
                    lcs[i + 1][j + 1] + 1
                } else {
                    lcs[i + 1][j].max(lcs[i][j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n || j < m {
            if i < n && j < m && am[i] == bm[j] {
                ops.push((0, i, j));
                i += 1;
                j += 1;
            } else if j < m && (i == n || lcs[i][j + 1] >= lcs[i + 1][j]) {
                ops.push((2, i, j));
                j += 1;
            } else {
                ops.push((1, i, j));
                i += 1;
            }
        }
    } else {
        ops.extend((0..am.len()).map(|i| (1, i, 0)));
        ops.extend((0..bm.len()).map(|j| (2, am.len(), j)));
    }

    let added = ops.iter().filter(|o| o.0 == 2).count();
    let removed = ops.iter().filter(|o| o.0 == 1).count();
    // Show changed lines with CONTEXT lines around them; gaps elsewhere.
    let changed: Vec<usize> = ops
        .iter()
        .enumerate()
        .filter(|(_, o)| o.0 != 0)
        .map(|(k, _)| k)
        .collect();
    let near = |k: usize| changed.iter().any(|&c| c.abs_diff(k) <= CONTEXT);
    let mut out = Vec::new();
    let mut skipped = 0usize;
    // Shared start: only its last CONTEXT lines can be near the first change.
    let start_ctx = pre.min(CONTEXT);
    if pre > start_ctx {
        out.push(DiffLine::Gap(pre - start_ctx));
    }
    for (k, line) in a.iter().enumerate().take(pre).skip(pre - start_ctx) {
        out.push(DiffLine::Context(k + 1, line.to_string()));
    }
    for (k, &(op, i, j)) in ops.iter().enumerate() {
        match op {
            1 => out.push(DiffLine::Removed(pre + i + 1, am[i].to_string())),
            2 => out.push(DiffLine::Added(pre + j + 1, bm[j].to_string())),
            _ => {
                if near(k) {
                    if skipped > 0 {
                        out.push(DiffLine::Gap(skipped));
                        skipped = 0;
                    }
                    out.push(DiffLine::Context(pre + j + 1, bm[j].to_string()));
                } else {
                    skipped += 1;
                }
            }
        }
    }
    if skipped > 0 {
        out.push(DiffLine::Gap(skipped));
    }
    let end_ctx = suf.min(CONTEXT);
    for k in 0..end_ctx {
        let bi = b.len() - suf + k;
        out.push(DiffLine::Context(bi + 1, b[bi].to_string()));
    }
    if suf > end_ctx {
        out.push(DiffLine::Gap(suf - end_ctx));
    }
    (out, added, removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_a_changed_line_with_context() {
        let old = "a\nb\nc\nd\ne\nf\ng\n";
        let new = "a\nb\nc\nD\ne\nf\ng\n";
        let (lines, add, rem) = diff(old, new);
        assert_eq!((add, rem), (1, 1));
        assert!(lines.contains(&DiffLine::Removed(4, "d".into())));
        assert!(lines.contains(&DiffLine::Added(4, "D".into())));
        assert!(lines.contains(&DiffLine::Context(3, "c".into())));
        assert_eq!(lines.first(), Some(&DiffLine::Gap(1)));
    }

    #[test]
    fn a_new_file_is_all_added() {
        let (lines, add, rem) = diff("", "one\ntwo\n");
        assert_eq!((add, rem), (2, 0));
        assert_eq!(lines.len(), 2);
    }
}
