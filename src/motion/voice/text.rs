//! Normalize text, resolve pronunciation, and split narration into phrases.
use super::{romance, tensor::bad, Voice};
use serde_json::Value;
use std::{collections::HashMap, io::Result};

pub(super) struct Pronunciation {
    voice: Voice,
    words: HashMap<String, String>,
    symbols: HashMap<char, u32>,
}

pub(super) struct Phrase {
    pub tokens: Vec<f32>,
    pub pause_ms: usize,
}

impl Pronunciation {
    pub(super) fn new(voice: Voice, dict: Option<&str>, table: &Value) -> Result<Self> {
        let symbols = table
            .as_object()
            .ok_or_else(|| bad("Voice pack has no phoneme map."))?
            .iter()
            .filter_map(|(key, v)| {
                let mut c = key.chars();
                let ch = c.next()?;
                (c.next().is_none()).then_some((ch, u32::try_from(v.get(0)?.as_u64()?).ok()?))
            })
            .collect::<HashMap<_, _>>();
        if ['^', '_', '$', ' '].iter().any(|c| !symbols.contains_key(c)) {
            return Err(bad("Voice pack is missing framing tokens."));
        }
        let mut words = HashMap::new();
        for line in dict.unwrap_or_default().lines() {
            let Some((word, codes)) = line.split_once(' ') else {
                continue;
            };
            if word.contains('(') {
                continue;
            }
            let mut pronounced = String::new();
            for code in codes.split_whitespace().take_while(|c| !c.starts_with('#')) {
                if !phoneme(code, &mut pronounced) {
                    pronounced.clear();
                    break;
                }
            }
            if !pronounced.is_empty() {
                words.insert(word.into(), pronounced);
            }
        }
        if voice.is_english() && words.len() < 1000 {
            return Err(bad("The narration dictionary is incomplete."));
        }
        words.insert("hashgentic".into(), "hˈæʃ dʒˈɛntɪk".into());
        Ok(Self { voice, words, symbols })
    }

    fn word(&self, word: &str) -> String {
        let numeric = word.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b','));
        if !self.voice.is_english() {
            let normalized = numeric.then(|| romance::number(word, self.voice == Voice::Spanish));
            return normalized
                .as_deref()
                .unwrap_or(word)
                .split_whitespace()
                .map(|word| match self.voice {
                    Voice::Spanish => romance::spanish(word),
                    Voice::Italian => romance::italian(word),
                    _ => unreachable!(),
                })
                .collect::<Vec<_>>()
                .join(" ");
        }
        let sound = if numeric {
            number(&word.replace(',', "."))
                .split_whitespace()
                .filter_map(|part| self.words.get(part))
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(" ")
        } else if let Some(s) = self.words.get(word) {
            s.clone()
        } else if let Some(base) = word.strip_suffix("'s").and_then(|base| self.words.get(base)) {
            let suffix = match base.chars().last() {
                Some('s' | 'z' | 'ʃ' | 'ʒ') => "ɪz",
                Some('p' | 't' | 'k' | 'f' | 'θ') => "s",
                _ => "z",
            };
            format!("{base}{suffix}")
        } else {
            word.chars()
                .filter_map(|ch| self.words.get(ch.encode_utf8(&mut [0; 4])))
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(" ")
        };
        if self.voice == Voice::British {
            british(word, &sound)
        } else {
            sound
        }
    }

    fn encode(&self, text: &str) -> Vec<f32> {
        let pad = self.symbols[&'_'] as f32;
        let mut out = vec![self.symbols[&'^'] as f32, pad];
        for c in text.chars() {
            if let Some(id) = self.symbols.get(&c) {
                out.extend([*id as f32, pad]);
            }
        }
        out.push(self.symbols[&'$'] as f32);
        out
    }

    pub(super) fn segments(&self, script: &str, directed: bool) -> Result<Vec<Phrase>> {
        let chars = normalize(script);
        if chars
            .iter()
            .any(|c| c.is_alphabetic() && !c.is_ascii_alphabetic() && !"àáèéìíñòóùúü".contains(*c))
        {
            return Err(bad(format!(
                "The {} voice needs text in its supported Latin alphabet.",
                self.voice.locale()
            )));
        }
        let mut segments = Vec::new();
        let mut phrase = String::new();
        let mut words = 0;
        let mut interjection = false;
        let mut i = 0;
        while i < chars.len() {
            if chars[i].is_alphabetic() || chars[i].is_ascii_digit() {
                let start = i;
                let numeric = chars[start].is_ascii_digit();
                i += 1;
                while i < chars.len()
                    && if numeric {
                        chars[i].is_ascii_digit()
                            || ((chars[i] == '.' || (!self.voice.is_english() && chars[i] == ','))
                                && chars.get(i + 1).is_some_and(char::is_ascii_digit))
                    } else {
                        chars[i].is_alphabetic()
                            || (chars[i] == '\'' && chars.get(i + 1).is_some_and(|c| c.is_alphabetic()))
                    }
                {
                    i += 1;
                }
                let word = chars[start..i].iter().collect::<String>();
                interjection = directed
                    && matches!(
                        word.as_str(),
                        "oh" | "ah" | "wow" | "hey" | "huh" | "ooh" | "eh" | "ay" | "vaya" | "uy" | "ehi" | "ahi"
                    );
                let mut phones = self.word(&word);
                if directed && self.voice.is_english() {
                    let linked = next_word(&chars[i..]);
                    phones = connected(&word, phones, self.voice, linked);
                }
                if phones.is_empty() {
                    return Err(bad(format!(
                        "No pronunciation is available for {word:?} in {}.",
                        self.voice.locale()
                    )));
                }
                let length = phones.chars().count();
                if length > 165 {
                    return Err(bad("A word is too long for the narrator. Break up long identifiers."));
                }
                if phrase.chars().count() + length > 165 && words > 0 {
                    let pause = phrase.rfind([',', ';', ':']).filter(|&i| {
                        phrase[..i].chars().count() >= 50 && phrase[i + 1..].chars().count() + length < 160
                    });
                    if let Some(pause) = pause {
                        let tail = phrase.split_off(pause + 1).trim_start().to_string();
                        segments.push(Phrase {
                            tokens: self.encode(&phrase),
                            pause_ms: 120,
                        });
                        words = tail.split_whitespace().count();
                        phrase = tail;
                    } else {
                        if !phrase.ends_with([',', ';', ':']) {
                            phrase.push(',');
                        }
                        segments.push(Phrase {
                            tokens: self.encode(&phrase),
                            pause_ms: 95,
                        });
                        phrase.clear();
                        words = 0;
                    }
                }
                if words > 0 {
                    phrase.push(' ');
                }
                phrase.push_str(&phones);
                words += 1;
                continue;
            }
            let c = chars[i];
            i += 1;
            if words == 0 {
                continue;
            }
            match c {
                '.' | '!' | '?' | '…' | '\n' => {
                    let rest = &chars[i..];
                    if interjection && c == '!' && words == 1 && next_word(rest) {
                        phrase.push(',');
                        continue;
                    }
                    let paragraph = c == '\n' && rest.iter().take_while(|ch| ch.is_whitespace()).any(|&ch| ch == '\n');
                    if c == '\n' && !paragraph {
                        continue;
                    }
                    let ellipsis = c == '…' || (c == '.' && rest.starts_with(&['.', '.']));
                    phrase.push(if matches!(c, '…' | '\n') { '.' } else { c });
                    segments.push(Phrase {
                        tokens: self.encode(&phrase),
                        pause_ms: if paragraph
                            || rest
                                .iter()
                                .take_while(|ch| ch.is_whitespace())
                                .filter(|&&ch| ch == '\n')
                                .count()
                                >= 2
                        {
                            460
                        } else if ellipsis {
                            380
                        } else if c == '?' {
                            300
                        } else {
                            220
                        },
                    });
                    phrase.clear();
                    words = 0;
                }
                ',' | ':' | ';' => phrase.push(c),
                _ => {}
            }
        }
        if words > 0 {
            phrase.push('.');
            segments.push(Phrase {
                tokens: self.encode(&phrase),
                pause_ms: 0,
            });
        }
        if segments.is_empty() {
            return Err(bad("Enter a narration script with spoken words."));
        }
        Ok(segments)
    }
}

// Only join adjacent words on one line. A line break is a deliberate boundary.
fn next_word(rest: &[char]) -> bool {
    rest.iter()
        .find(|&&c| !matches!(c, ' ' | '\t'))
        .is_some_and(|c| c.is_alphanumeric())
}

// Keep lexical stress on content words. Function words at a pause retain
// their full dictionary form. Untagged reads never pass through this path.
fn connected(word: &str, phones: String, voice: Voice, linked: bool) -> String {
    let phones = if voice == Voice::American {
        phones.replace("iːɹ", "ɪəɹ").replace("ɑː", "ɑ").replace("ɔː", "ɔ")
    } else {
        phones
    };
    if !linked {
        return phones;
    }
    if voice == Voice::American {
        // Reduce stress without dropping the vowel in short linked syllables.
        match word {
            "a" => return "ɐ".into(),
            "you" => return "juː".into(),
            "there" => return "ðɛɹ".into(),
            "we've" => return "wiːv".into(),
            "we'd" => return "wiːd".into(),
            "you're" => return "jʊɹ".into(),
            "if" => return "ɪf".into(),
            "what" => return "wʌt".into(),
            _ => {}
        }
    }
    match word {
        "a" => "ə".into(),
        "and" => "ənd".into(),
        "for" if voice == Voice::American => "fɔːɹ".into(),
        "for" => "fə".into(),
        "of" => "əv".into(),
        "to" => "tə".into(),
        "i" | "you" | "we" | "it" | "it's" | "did" | "was" | "is" | "have" | "had" | "would" | "could" | "should"
        | "that" | "we'd" | "the" | "let's" => phones.replace(['ˈ', 'ː'], ""),
        _ => phones,
    }
}

fn normalize(input: &str) -> Vec<char> {
    let mut chars = Vec::new();
    let mut lower = input.chars().flat_map(char::to_lowercase).peekable();
    while let Some(c) = lower.next() {
        let next = lower.peek().copied();
        if let (Some(row), Some(col)) = (
            "aeioun".find(c),
            next.and_then(|n| {
                ['\u{0300}', '\u{0301}', '\u{0303}', '\u{0308}']
                    .iter()
                    .position(|&m| m == n)
            }),
        ) {
            let formed = [
                ['à', 'á', 'a', 'a'],
                ['è', 'é', 'e', 'e'],
                ['ì', 'í', 'i', 'i'],
                ['ò', 'ó', 'o', 'o'],
                ['ù', 'ú', 'u', 'ü'],
                ['n', 'n', 'ñ', 'n'],
            ][row][col];
            lower.next();
            chars.push(formed);
        } else {
            chars.push(match c {
                '’' => '\'',
                '–' | '—' => ',',
                _ => c,
            });
        }
    }
    chars
}

fn british(word: &str, phones: &str) -> String {
    let bath = matches!(
        word,
        "after"
            | "ask"
            | "answer"
            | "asked"
            | "asking"
            | "bath"
            | "basket"
            | "branch"
            | "cast"
            | "chance"
            | "classes"
            | "draft"
            | "example"
            | "faster"
            | "half"
            | "past"
            | "paths"
            | "plants"
            | "tasks"
            | "can't"
            | "class"
            | "dance"
            | "fast"
            | "glass"
            | "last"
            | "pass"
            | "path"
            | "staff"
            | "task"
    );
    let phones = if bath {
        phones.replace('æ', "ɑː")
    } else {
        phones.to_string()
    };
    let phones = phones.replace("oʊ", "əʊ").replace('ɚ', "ə");
    let phones = match word {
        "box" | "clock" | "copy" | "dot" | "from" | "got" | "hot" | "job" | "jobs" | "lock" | "log" | "model"
        | "models" | "not" | "off" | "on" | "option" | "options" | "product" | "products" | "project" | "projects"
        | "stop" | "top" | "watch" => phones.replace("ɑː", "ɒ"),
        _ => phones,
    };
    let sounds: Vec<_> = phones.chars().collect();
    let vowel = |c| "aeiouæɑɒɔəɛɜɪʊʌ".contains(c);
    let mut result = String::new();
    for (i, &c) in sounds.iter().enumerate() {
        if c == 'ɹ' && i > 0 && (vowel(sounds[i - 1]) || sounds[i - 1] == 'ː') {
            let next = sounds[i + 1..].iter().copied().find(|&c| c != 'ˈ' && c != 'ˌ');
            if !next.is_some_and(vowel) {
                continue;
            }
        }
        result.push(c);
    }
    result
}

fn phoneme(code: &str, out: &mut String) -> bool {
    let stress = code.as_bytes().last().copied().filter(u8::is_ascii_digit);
    let phone = if stress.is_some() {
        &code[..code.len() - 1]
    } else {
        code
    };
    let sound = match (phone, stress) {
        ("AH", Some(b'0')) => "ə",
        ("ER", Some(b'0')) => "ɚ",
        ("AA", _) => "ɑː",
        ("AE", _) => "æ",
        ("AH", _) => "ʌ",
        ("AO", _) => "ɔː",
        ("AW", _) => "aʊ",
        ("AY", _) => "aɪ",
        ("EH", _) => "ɛ",
        ("ER", _) => "ɜːɹ",
        ("EY", _) => "eɪ",
        ("IH", _) => "ɪ",
        ("IY", _) => "iː",
        ("OW", _) => "oʊ",
        ("OY", _) => "ɔɪ",
        ("UH", _) => "ʊ",
        ("UW", _) => "uː",
        ("B", _) => "b",
        ("CH", _) => "tʃ",
        ("D", _) => "d",
        ("DH", _) => "ð",
        ("F", _) => "f",
        ("G", _) => "ɡ",
        ("HH", _) => "h",
        ("JH", _) => "dʒ",
        ("K", _) => "k",
        ("L", _) => "l",
        ("M", _) => "m",
        ("N", _) => "n",
        ("NG", _) => "ŋ",
        ("P", _) => "p",
        ("R", _) => "ɹ",
        ("S", _) => "s",
        ("SH", _) => "ʃ",
        ("T", _) => "t",
        ("TH", _) => "θ",
        ("V", _) => "v",
        ("W", _) => "w",
        ("Y", _) => "j",
        ("Z", _) => "z",
        ("ZH", _) => "ʒ",
        _ => return false,
    };
    match stress {
        Some(b'1') => out.push('ˈ'),
        Some(b'2') => out.push('ˌ'),
        _ => {}
    }
    out.push_str(sound);
    true
}

const SMALL: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 10] = [
    "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

fn number(text: &str) -> String {
    let digits = |s: &str| {
        s.bytes()
            .filter(u8::is_ascii_digit)
            .map(|c| SMALL[(c - b'0') as usize])
            .collect::<Vec<_>>()
            .join(" ")
    };
    if let Some((int, fract)) = text.split_once('.') {
        return format!("{} point {}", number(int), digits(fract));
    }
    let Ok(n) = text.parse::<usize>() else {
        return digits(text);
    };
    if text.len() > 1 && text.starts_with('0') {
        return digits(text);
    }
    if n < 20 {
        return SMALL[n].into();
    }
    let (high, suffix, remainder) = match n {
        20..=99 => (TENS[n / 10].to_string(), "", n % 10),
        100..=999 => (SMALL[n / 100].into(), " hundred", n % 100),
        1000..=999_999 => (number(&(n / 1000).to_string()), " thousand", n % 1000),
        _ => return digits(text),
    };
    if remainder == 0 {
        format!("{high}{suffix}")
    } else {
        format!("{high}{suffix} {}", number(&remainder.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linked_us_vowels_preserve_contractions_and_accent_boundaries() {
        assert_eq!(connected("we'd", "wˈiːd".into(), Voice::American, true), "wiːd");
        assert_eq!(connected("a", "ə".into(), Voice::American, true), "ɐ");
        assert_eq!(connected("a", "ə".into(), Voice::British, true), "ə");
        assert_eq!(connected("we'd", "wˈiːd".into(), Voice::American, false), "wˈiːd");
    }

    #[test]
    fn soften_only_linked_function_words() {
        assert_eq!(connected("you", "jˈuː".into(), Voice::American, true), "juː");
        assert_eq!(connected("you", "jˈuː".into(), Voice::American, false), "jˈuː");
        assert_eq!(connected("new", "nˈuː".into(), Voice::American, true), "nˈuː");
        assert!(!next_word(&[' ', '\n', 'a']));
    }

    #[test]
    fn separates_paragraphs_questions_and_hesitation() {
        let table = serde_json::json!({"^":[1], "_":[2], "$":[3], " ":[4], "a":[5]});
        let p = Pronunciation::new(Voice::Italian, None, &table).unwrap();
        assert_eq!(p.segments("Oh! Bene!", true).unwrap().len(), 1);
        for (line, directed) in [("Oh! Bene!", false), ("Oh!\nBene!", true), ("Basta! Bene!", true)] {
            assert_eq!(p.segments(line, directed).unwrap().len(), 2);
        }
        let phrases = p.segments("a? a… a... a.\n\na\n\na\na", false).unwrap();
        assert_eq!(
            phrases.iter().map(|p| p.pause_ms).collect::<Vec<_>>(),
            [300, 380, 380, 460, 460, 0]
        );
    }

    #[test]
    fn british_vowels_depend_on_the_word() {
        assert_eq!(british("branch", "bɹˈæntʃ"), "bɹˈɑːntʃ");
        assert_eq!(british("model", "mˈɑːdəl"), "mˈɒdəl");
        assert_eq!(british("car", "kˈɑːɹ"), "kˈɑː");
        assert_eq!(british("cat", "kˈæt"), "kˈæt");
    }

    #[test]
    fn accepts_pasted_accented_text() {
        assert_eq!(
            super::normalize("VI\u{0301}DEO — nin\u{0303}o")
                .iter()
                .collect::<String>(),
            "vídeo , niño"
        );
    }

    #[test]
    fn expands_versions_and_english_numbers() {
        assert_eq!(number("1.02"), "one point zero two");
        assert_eq!(number("240"), "two hundred forty");
    }
}
