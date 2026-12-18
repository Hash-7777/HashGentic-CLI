//! Checksum-pinned locale packs accepted by the renderer.
use std::path::PathBuf;
use std::str::FromStr;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Voice {
    #[default]
    American,
    British,
    Spanish,
    Italian,
}

impl FromStr for Voice {
    type Err = String;
    fn from_str(name: &str) -> Result<Self, String> {
        match name.to_ascii_lowercase().as_str() {
            "en-us" => Ok(Self::American),
            "en-gb" => Ok(Self::British),
            "es-es" => Ok(Self::Spanish),
            "it-it" => Ok(Self::Italian),
            _ => Err("Choose en-us, en-gb, es-es or it-it.".into()),
        }
    }
}

impl Voice {
    pub fn locale(self) -> &'static str {
        match self {
            Self::American => "en-us",
            Self::British => "en-gb",
            Self::Spanish => "es-es",
            Self::Italian => "it-it",
        }
    }

    pub fn pack(self) -> PathBuf {
        let root = if let Some(path) = std::env::var_os("HASHGENTIC_VOICE_ROOT") {
            PathBuf::from(path)
        } else if let Some(path) = std::env::var_os("HASHGENTIC_VOICE_PACK") {
            return path.into();
        } else {
            crate::settings::home().join("voices")
        };
        if self == Self::American && !root.join("en-us").is_dir() {
            root.join("english")
        } else {
            root.join(self.locale())
        }
    }

    pub(super) fn is_english(self) -> bool {
        matches!(self, Self::American | Self::British)
    }

    pub(super) fn signature(self) -> (&'static str, &'static str) {
        match self {
            Self::American => (
                "330fceaa4c57ec186ac567b4d79546bb85c10ff8acf204fab70ebfc7e7a5af7c",
                "228a688612600d9b797d8d53b2b53bbb237761ca70c0488cdc9394a24fd4549b",
            ),
            Self::British => (
                "8003c7798833d1fc8066fcbd1b621ba668826361bba40ac6ffbfd923944e05b8",
                "f52a5b3fb782ef9f1d7473ed960b02e4795eb69332642474c2080d9189786c7c",
            ),
            Self::Spanish => (
                "ef35e509d9c4d2f3977e8e0fdddbb0675c4e69f0d3a2e52d83da6cb755c0b741",
                "7dfe5d278d9f32d4bbfcc431c75e7b864c2cd59aadbcbb41cb3f0d5c2654253d",
            ),
            Self::Italian => (
                "a99d3a2af6d6402744d482ffd57def1c240afcd0a9f3013c45cb36772d299c76",
                "f54ee7ec83743a069d15c201a30fe6ae0c46ba043a3d3c5b8042d52be3a85a2b",
            ),
        }
    }

    pub(super) fn compact_digest(self) -> &'static str {
        match self {
            Self::American => "40916ec5c0d4514a2ea6fb9fa06ee755ef38aabb375b7e59ada26bd9a1f749bc",
            Self::British => "99d07d3a4cea7ea38cd2a31449b670b9e432be0a9d0fe156e64a0fc7dd4ee706",
            Self::Spanish => "01b595bb2dfae7b757b3e007aa445a407758ed23551808abb22a25042751645b",
            Self::Italian => "ae8e36c3896c4c3f2a2129b1d7e3eafd25db53caab9aa4e4befa5c588b3158e0",
        }
    }

    pub(super) fn speaker(self) -> u32 {
        u32::from(self == Self::Spanish)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub voice: Voice,
    pub pace: f32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            voice: Voice::American,
            pace: 1.,
        }
    }
}
