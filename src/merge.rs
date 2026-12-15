//! A change a small model wrote in its answer, made in the file.
//!
//! A model of a few billion parameters often answers a request to fix a
//! function by writing the fixed function in its reply, and goes on doing so
//! when told to use the edit tool. When it shows a function or class that a
//! file it read in this run defines under the same name, that definition is
//! the change it means: it is turned into an ordinary edit of that file, so
//! the permission question, the diff and undo all apply as if it had made the
//! call itself.
//!
//! Definitions are found by language shape: an indented `def` or `class`
//! block, or a `fn`, `function`, `func`, method or class whose body is in
//! braces. A name defined in more than one read file is left alone.

/// Code blocks of an answer that hold code, with their language word.
pub fn code_blocks(answer: &str) -> Vec<(String, String)> {
    answer
        .split("```")
        .skip(1)
        .step_by(2)
        .filter_map(|block| {
            let (first, body) = block.split_once('\n')?;
            let lang = first.trim().to_lowercase();
            if matches!(lang.as_str(), "sh" | "bash" | "shell" | "console" | "json" | "text") {
                return None;
            }
            Some((lang, body.to_string()))
        })
        .collect()
}

/// The name a line defines, whether its body is in braces, and whether it
/// is a class (whose methods are definitions too).
fn defines(line: &str) -> Option<(String, bool, bool)> {
    let t = line.trim_start();
    let t = t
        .trim_start_matches("export ")
        .trim_start_matches("pub ")
        .trim_start_matches("async ")
        .trim_start_matches("static ")
        .trim_start_matches("public ")
        .trim_start_matches("private ");
    for (kw, braces) in [
        ("def ", false),
        ("class ", false),
        ("fn ", true),
        ("function ", true),
        ("func ", true),
    ] {
        if let Some(rest) = t.strip_prefix(kw) {
            let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            if name.is_empty() {
                return None;
            }
            // A Python class or def ends with a colon; a braced one opens a brace.
            let braced = braces || (kw == "class " && line.contains('{'));
            return Some((name, braced, kw == "class "));
        }
    }
    None
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// Each definition in `code`: its name and the byte range of its whole text.
pub fn definitions(code: &str) -> Vec<(String, usize, usize)> {
    let lines: Vec<(usize, &str)> = {
        let mut at = 0;
        code.split_inclusive('\n')
            .map(|l| {
                let s = at;
                at += l.len();
                (s, l)
            })
            .collect()
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let (start, line) = lines[i];
        let Some((name, braced, class)) = defines(line) else {
            i += 1;
            continue;
        };
        // Decorators just above belong to it.
        let mut from = i;
        while from > 0 && lines[from - 1].1.trim_start().starts_with('@') {
            from -= 1;
        }
        let begin = lines[from].0;
        let mut end_line = i;
        if braced {
            let mut depth = 0i32;
            let mut opened = false;
            for (j, (_, l)) in lines.iter().enumerate().skip(i) {
                for ch in l.chars() {
                    match ch {
                        '{' => {
                            depth += 1;
                            opened = true;
                        }
                        '}' => depth -= 1,
                        _ => {}
                    }
                }
                end_line = j;
                if opened && depth <= 0 {
                    break;
                }
            }
        } else {
            let own = indent(line);
            for (j, (_, l)) in lines.iter().enumerate().skip(i + 1) {
                if !l.trim().is_empty() && indent(l) <= own {
                    break;
                }
                end_line = j;
            }
            // Blank lines at the end are not part of it.
            while end_line > i && lines[end_line].1.trim().is_empty() {
                end_line -= 1;
            }
        }
        let (s, l) = lines[end_line];
        let end = s + l.trim_end_matches(['\n', '\r']).len();
        let _ = start;
        out.push((name, begin, end));
        // A class's methods are looked at too.
        i = if class { i + 1 } else { end_line + 1 };
    }
    out
}

/// The edits an answer means: (file, the text now there, the text to put).
pub fn edits(answer: &str, files: &[(String, String)]) -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> = Vec::new();
    for (_, code) in code_blocks(answer) {
        for (name, s, e) in definitions(&code) {
            let new = code[s..e].to_string();
            let found: Vec<(&String, String)> = files
                .iter()
                .filter_map(|(path, text)| {
                    definitions(text)
                        .into_iter()
                        .find(|(n, _, _)| *n == name)
                        .map(|(_, fs, fe)| (path, text[fs..fe].to_string()))
                })
                .collect();
            // Only a name one read file defines; and only a real change.
            if let [(path, old)] = found.as_slice() {
                // Keep the file's own indentation of the definition.
                if old.trim() != new.trim() && !out.iter().any(|(p, o, _)| p == *path && o == old) {
                    out.push(((*path).clone(), old.clone(), reindent(&new, old)));
                }
            }
        }
    }
    out
}

/// `new` moved to the indentation `old` starts at.
fn reindent(new: &str, old: &str) -> String {
    let want = indent(old.lines().next().unwrap_or(""));
    let have = indent(new.lines().next().unwrap_or(""));
    if want == have {
        return new.to_string();
    }
    new.lines()
        .map(|l| {
            if l.trim().is_empty() {
                String::new()
            } else if want > have {
                format!("{}{l}", " ".repeat(want - have))
            } else {
                l.chars().skip(have.min(indent(l)).min(have - want)).collect()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const CALC: &str =
        "def add(a, b):\n    return a - b\n\n\ndef average(values):\n    return sum(values) / (len(values) + 1)\n";

    #[test]
    fn functions_shown_in_an_answer_become_edits_of_the_file_read() {
        let answer = "Update add:\n\n```python\ndef add(a, b):\n    return a + b\n```\n\nAnd average:\n\n```python\ndef average(values):\n    return sum(values) / len(values)\n```\n\nThen run:\n```sh\npython3 -m unittest\n```";
        let files = vec![("calc.py".to_string(), CALC.to_string())];
        let e = edits(answer, &files);
        assert_eq!(e.len(), 2, "{e:?}");
        assert_eq!(
            e[0],
            (
                "calc.py".into(),
                "def add(a, b):\n    return a - b".into(),
                "def add(a, b):\n    return a + b".into()
            )
        );
        assert_eq!(
            e[1].1,
            "def average(values):\n    return sum(values) / (len(values) + 1)"
        );
        // Applied, the file reads as intended.
        let mut text = CALC.to_string();
        for (_, old, new) in &e {
            text = text.replacen(old.as_str(), new, 1);
        }
        assert!(
            text.contains("return a + b") && text.contains("/ len(values)\n"),
            "{text}"
        );
    }

    #[test]
    fn braced_functions_and_methods() {
        let js = "export function total(items) {\n  let t = 0;\n  for (const i of items) { t -= i; }\n  return t;\n}\n\nfunction other() { return 1; }\n";
        let d = definitions(js);
        assert_eq!(
            d.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
            vec!["total", "other"]
        );
        assert!(js[d[0].1..d[0].2].ends_with("return t;\n}"));
        let answer =
            "```js\nfunction total(items) {\n  let t = 0;\n  for (const i of items) { t += i; }\n  return t;\n}\n```";
        let e = edits(answer, &[("a.js".into(), js.into())]);
        assert_eq!(e.len(), 1);
        assert!(e[0].2.contains("t += i"));
    }

    #[test]
    fn unclear_or_unchanged_code_is_left_alone() {
        let files = vec![
            ("a.py".to_string(), CALC.to_string()),
            ("b.py".to_string(), CALC.to_string()),
        ];
        assert!(
            edits("```python\ndef add(a, b):\n    return a + b\n```", &files).is_empty(),
            "two files define it"
        );
        let one = vec![("a.py".to_string(), CALC.to_string())];
        assert!(
            edits("```python\ndef add(a, b):\n    return a - b\n```", &one).is_empty(),
            "no change"
        );
        assert!(
            edits("```python\ndef brand_new():\n    pass\n```", &one).is_empty(),
            "nothing to replace"
        );
        assert!(edits("```sh\ndef add\n```", &one).is_empty());
    }

    #[test]
    fn methods_keep_the_files_indentation() {
        let file = "class A:\n    def f(self):\n        return 1\n\n    def g(self):\n        return 2\n";
        let e = edits(
            "```python\ndef f(self):\n    return 3\n```",
            &[("a.py".into(), file.into())],
        );
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].2, "    def f(self):\n        return 3");
    }
}
