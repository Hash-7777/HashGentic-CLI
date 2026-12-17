//! Read only the requested locale from the executable. No extraction or cache.
use super::Voice;

pub(super) fn file(voice: Voice, name: &str) -> Option<&'static [u8]> {
    macro_rules! data {
        ($folder:literal, $file:literal) => {
            include_bytes!(concat!(env!("NARRATOR_DATA"), "/", $folder, "/", $file)) as &[u8]
        };
    }
    macro_rules! locale {
        ($folder:literal) => {
            match name {
                "model.json" => Some(data!($folder, "model.json")),
                "weights.f32" => Some(data!($folder, "weights.f32")),
                _ => None,
            }
        };
    }
    if name == "cmudict.dict" && voice.is_english() {
        return Some(data!("english", "cmudict.dict"));
    }
    match voice {
        Voice::American => locale!("english"),
        Voice::British => locale!("en-gb"),
        Voice::Spanish => locale!("es-es"),
        Voice::Italian => locale!("it-it"),
    }
}

pub(super) fn credits() -> String {
    macro_rules! credit {
        ($folder:literal) => {{
            let source = include_str!(concat!(env!("NARRATOR_DATA"), "/", $folder, "/SOURCE.md"));
            let card = include_str!(concat!(env!("NARRATOR_DATA"), "/", $folder, "/MODEL_CARD"));
            let source = source.rsplit("## Attribution").next().unwrap_or(source);
            let source = source.split("Select this folder").next().unwrap_or(source);
            format!("{}\n{}\n", source.trim(), card)
        }};
    }
    [
        credit!("english"),
        credit!("en-gb"),
        credit!("es-es"),
        credit!("it-it"),
        include_str!(concat!(env!("NARRATOR_DATA"), "/english/CMUDICT-LICENSE")).to_owned(),
    ]
    .join("\n")
}
