//! Orthographic pronunciation for the continental Spanish and Italian voices.

fn vowel(c: char) -> bool {
    "aeiouáéíóúüàèìòù".contains(c)
}

fn plain(c: char) -> char {
    match c {
        'á' | 'à' => 'a',
        'é' | 'è' => 'e',
        'í' | 'ì' => 'i',
        'ó' | 'ò' => 'o',
        'ú' | 'ù' | 'ü' => 'u',
        _ => c,
    }
}

fn soft(c: char) -> bool {
    matches!(plain(c), 'e' | 'i')
}

fn stress(word: &[char], spanish: bool) -> Option<usize> {
    if let Some(i) = word.iter().position(|c| "áéíóúàèìòù".contains(*c)) {
        return Some(i);
    }
    let mut nuclei = Vec::new();
    for (i, &c) in word.iter().enumerate() {
        if !vowel(c)
            || (spanish
                && c == 'u'
                && i > 0
                && matches!(word[i - 1], 'g' | 'q')
                && word.get(i + 1).is_some_and(|&v| soft(v)))
        {
            continue;
        }
        let diphthong = spanish
            && i > 0
            && vowel(word[i - 1])
            && (matches!(plain(c), 'i' | 'u') || matches!(plain(word[i - 1]), 'i' | 'u'));
        if diphthong && nuclei.last() == Some(&(i - 1)) {
            if matches!(plain(c), 'a' | 'e' | 'o') {
                *nuclei.last_mut().unwrap() = i;
            }
        } else {
            nuclei.push(i);
        }
    }
    let last = *word.last()?;
    let penultimate = !spanish || vowel(last) || matches!(last, 'n' | 's');
    nuclei
        .get(nuclei.len().saturating_sub(if penultimate { 2 } else { 1 }))
        .copied()
}

pub(super) fn spanish(word: &str) -> String {
    if word == "hashgentic" {
        return "xˈaʃ xˈentik".into();
    }
    let letters: Vec<_> = word.chars().collect();
    let at = stress(&letters, true);
    let mut out = String::new();
    let mut i = 0;
    while i < letters.len() {
        let raw = letters[i];
        let c = plain(raw);
        let next = letters.get(i + 1).copied().unwrap_or(' ');
        let after = letters.get(i + 2).copied().unwrap_or(' ');
        let prev = if i == 0 { ' ' } else { letters[i - 1] };
        if Some(i) == at {
            out.push('ˈ');
        }
        let (sound, skip) = match (c, next) {
            ('c', 'h') => ("tʃ", 1),
            ('l', 'l') => ("ʝ", 1),
            ('r', 'r') => ("r", 1),
            ('q', 'u') => ("k", 1),
            ('g', 'u') if raw == 'g' && soft(after) => (if vowel(prev) { "ɣ" } else { "ɡ" }, 1),
            ('g', 'ü') if soft(after) => ("ɡw", 1),
            ('c', v) if soft(v) => ("θ", 0),
            ('g', v) if soft(v) => ("x", 0),
            ('c' | 'q', _) => ("k", 0),
            ('j', _) => ("x", 0),
            ('g', _) => (if vowel(prev) { "ɣ" } else { "ɡ" }, 0),
            ('b' | 'v', _) => (if vowel(prev) { "β" } else { "b" }, 0),
            ('d', _) => (if vowel(prev) { "ð" } else { "d" }, 0),
            ('h' | '\'', _) => ("", 0),
            ('ñ', _) => ("ɲ", 0),
            ('z', _) => ("θ", 0),
            ('r', _) => (
                if matches!(prev, ' ' | 'n' | 'l' | 's') {
                    "r"
                } else {
                    "ɾ"
                },
                0,
            ),
            ('x', _) => ("ks", 0),
            ('y', ' ') => ("i", 0),
            ('y', _) => ("ʝ", 0),
            ('i' | 'u', _) if Some(i) != at && (vowel(prev) || vowel(next)) && raw == c => {
                (if c == 'i' { "j" } else { "w" }, 0)
            }
            _ => {
                if c.is_ascii_lowercase() {
                    out.push(c);
                }
                i += 1;
                continue;
            }
        };
        out.push_str(sound);
        i += skip + 1;
    }
    out
}

pub(super) fn italian(word: &str) -> String {
    if word == "hashgentic" {
        return "aʃ dʒˈɛntik".into();
    }
    let letters: Vec<_> = word.chars().collect();
    let at = match word {
        "subito" => Some(1),
        "musica" | "musiche" => Some(1),
        "verifica" | "verificano" => Some(3),
        "video" => Some(1),
        "numero" | "numeri" => Some(1),
        "ultimo" | "ultima" | "ultimi" | "ultime" => Some(0),
        "pubblica" => Some(1),
        "ritmo" => Some(1),
        _ => stress(&letters, false),
    };
    let mut out = String::new();
    let mut i = 0;
    while i < letters.len() {
        let raw = letters[i];
        let c = plain(raw);
        let next = letters.get(i + 1).copied().unwrap_or(' ');
        let after = letters.get(i + 2).copied().unwrap_or(' ');
        if Some(i) == at {
            out.push('ˈ');
        }
        let (sound, skip) = match (c, next) {
            ('s', 'c') if soft(after) => (
                "ʃ",
                if after == 'i' && letters.get(i + 3).is_some_and(|&v| vowel(v)) {
                    2
                } else {
                    1
                },
            ),
            ('g', 'n') => ("ɲ", 1),
            ('g', 'l') if after == 'i' => (
                "ʎ",
                if letters.get(i + 3).is_some_and(|&v| vowel(v)) {
                    2
                } else {
                    1
                },
            ),
            ('c', 'h') => ("k", 1),
            ('g', 'h') => ("ɡ", 1),
            ('c', v) if soft(v) => ("tʃ", usize::from(v == 'i' && vowel(after) && at != Some(i + 1))),
            ('g', v) if soft(v) => ("dʒ", usize::from(v == 'i' && vowel(after) && at != Some(i + 1))),
            ('c', _) => ("k", 0),
            ('g', _) => ("ɡ", 0),
            ('q', 'u') => ("kw", 1),
            ('z', 'z') => ("tts", 1),
            ('z', _) => ("ts", 0),
            ('s', v) if i > 0 && vowel(letters[i - 1]) && vowel(v) => ("z", 0),
            ('e', _) if raw == 'è' => ("ɛ", 0),
            ('o', _) if raw == 'ò' => ("ɔ", 0),
            ('h' | '\'', _) => ("", 0),
            _ => {
                if c.is_ascii_lowercase() {
                    out.push(c);
                }
                i += 1;
                continue;
            }
        };
        out.push_str(sound);
        i += skip + 1;
    }
    out
}

const ES_SMALL: [&str; 30] = [
    "cero",
    "uno",
    "dos",
    "tres",
    "cuatro",
    "cinco",
    "seis",
    "siete",
    "ocho",
    "nueve",
    "diez",
    "once",
    "doce",
    "trece",
    "catorce",
    "quince",
    "dieciséis",
    "diecisiete",
    "dieciocho",
    "diecinueve",
    "veinte",
    "veintiuno",
    "veintidós",
    "veintitrés",
    "veinticuatro",
    "veinticinco",
    "veintiséis",
    "veintisiete",
    "veintiocho",
    "veintinueve",
];
const ES_TENS: [&str; 10] = [
    "",
    "",
    "",
    "treinta",
    "cuarenta",
    "cincuenta",
    "sesenta",
    "setenta",
    "ochenta",
    "noventa",
];
const ES_HUNDREDS: [&str; 10] = [
    "",
    "ciento",
    "doscientos",
    "trescientos",
    "cuatrocientos",
    "quinientos",
    "seiscientos",
    "setecientos",
    "ochocientos",
    "novecientos",
];
const IT_SMALL: [&str; 20] = [
    "zero",
    "uno",
    "due",
    "tre",
    "quattro",
    "cinque",
    "sei",
    "sette",
    "otto",
    "nove",
    "dieci",
    "undici",
    "dodici",
    "tredici",
    "quattordici",
    "quindici",
    "sedici",
    "diciassette",
    "diciotto",
    "diciannove",
];
const IT_TENS: [&str; 10] = [
    "",
    "",
    "venti",
    "trenta",
    "quaranta",
    "cinquanta",
    "sessanta",
    "settanta",
    "ottanta",
    "novanta",
];

pub(super) fn number(word: &str, es: bool) -> String {
    let digits = |text: &str| {
        text.bytes()
            .filter(u8::is_ascii_digit)
            .map(|b| {
                if es {
                    ES_SMALL[(b - b'0') as usize]
                } else {
                    IT_SMALL[(b - b'0') as usize]
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    if let Some((a, b)) = word.split_once(['.', ',']) {
        return format!(
            "{} {} {}",
            number(a, es),
            if es { "coma" } else { "virgola" },
            digits(b)
        );
    }
    let Ok(n) = word.parse::<usize>() else {
        return digits(word);
    };
    if n > 9999 || word.len() > 1 && word.starts_with('0') {
        return digits(word);
    }
    if es {
        spanish_integer(n)
    } else {
        italian_integer(n)
    }
}

fn spanish_integer(n: usize) -> String {
    match n {
        0..=29 => ES_SMALL[n].into(),
        30..=99 if n.is_multiple_of(10) => ES_TENS[n / 10].into(),
        30..=99 => format!("{} y {}", ES_TENS[n / 10], ES_SMALL[n % 10]),
        100 => "cien".into(),
        101..=999 if n.is_multiple_of(100) => ES_HUNDREDS[n / 100].into(),
        101..=999 => format!("{} {}", ES_HUNDREDS[n / 100], spanish_integer(n % 100)),
        _ => {
            let base = if n < 2000 {
                "mil".into()
            } else {
                format!("{} mil", ES_SMALL[n / 1000])
            };
            if n.is_multiple_of(1000) {
                base
            } else {
                format!("{base} {}", spanish_integer(n % 1000))
            }
        }
    }
}

fn italian_integer(n: usize) -> String {
    if n < 20 {
        return IT_SMALL[n].into();
    }
    let (mut head, tail) = if n < 100 {
        let mut prefix = IT_TENS[n / 10].to_string();
        if matches!(n % 10, 1 | 8) {
            prefix.pop();
        }
        (prefix, n % 10)
    } else if n < 1000 {
        (
            if n < 200 {
                "cento".into()
            } else {
                format!("{}cento", IT_SMALL[n / 100])
            },
            n % 100,
        )
    } else {
        (
            if n < 2000 {
                "mille".into()
            } else {
                format!("{}mila", IT_SMALL[n / 1000])
            },
            n % 1000,
        )
    };
    if tail != 0 {
        if n >= 100 {
            head.push(' ');
        }
        head.push_str(&italian_integer(tail));
    }
    head
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn continental_pronunciation_and_numbers() {
        assert_eq!(spanish("niño"), "nˈiɲo");
        assert_eq!(spanish("acción"), "akθjˈon");
        assert_eq!(italian("scena"), "ʃˈena");
        assert_eq!(italian("gnocchi"), "ɲˈokki");
        assert_eq!(number("26,5", true), "veintiséis coma cinco");
        assert_eq!(number("28", false), "ventotto");
    }
}
