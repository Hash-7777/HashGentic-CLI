//! Only the requested chapter enters model context. No filesystem access.
macro_rules! chapters {
    ($($name:literal),+ $(,)?) => {
        const CHAPTERS: &[(&str, &str)] = &[
            $(($name, include_str!(concat!("kit/guide/", $name, ".md")))),+
        ];
    };
}
chapters!(
    "brief",
    "direction",
    "banned",
    "timing",
    "text",
    "camera",
    "3d",
    "cad",
    "record",
    "sound",
    "formats",
    "checks",
    "product-film",
    "reel",
    "explainer",
    "editing",
    "shots",
    "reference",
    "music",
    "voice",
    "sync",
    "engines"
);

pub fn names() -> Vec<&'static str> {
    CHAPTERS.iter().map(|entry| entry.0).collect()
}

pub fn read(name: &str) -> Result<&'static str, String> {
    CHAPTERS
        .iter()
        .find(|entry| entry.0 == name)
        .map(|entry| entry.1)
        .ok_or_else(|| format!("Choose one chapter from {}.", names().join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_chapter_is_bounded_and_individually_available() {
        assert_eq!(names().len(), 22);
        for &(name, body) in CHAPTERS {
            assert!(!body.trim().is_empty() && body.chars().count() <= 3500);
            assert_eq!(read(name).unwrap(), body);
        }
        assert!(read("../brief").is_err());
        assert!(!read("brief").unwrap().contains("cameraAt("));
        assert!(read("camera").unwrap().contains("cameraAt("));
    }
}
