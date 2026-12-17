//! Offline speech synthesis and mastering for HashGentic.
mod delivery;
mod graph;
mod master;
mod romance;
mod tensor;
mod text;
mod voices;

use super::audio::{self, Levels};
pub use voices::{Options, Voice};

use std::io::{Read, Result, Write};
use std::path::{Path, PathBuf};
use tensor::bad;

const MAX_SCRIPT: usize = 3_000;

pub fn default_pack() -> PathBuf {
    Voice::American.pack()
}

pub fn read_script(path: &Path) -> Result<String> {
    let mut script = String::new();
    std::fs::File::open(path)?
        .take(MAX_SCRIPT as u64 + 1)
        .read_to_string(&mut script)?;
    Ok(script)
}

fn verified_file(folder: &Path, name: &str, limit: usize, sha256: &str) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(folder.join(name))
        .map_err(|err| {
            bad(format!(
                "Cannot open narrator pack file {}: {err}",
                folder.join(name).display()
            ))
        })?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)?;
    let digest = ring::digest::digest(&ring::digest::SHA256, &bytes);
    let actual = digest.as_ref().iter().map(|b| format!("{b:02x}")).collect::<String>();
    if bytes.len() > limit || actual != sha256 {
        return Err(bad(format!("The installed narrator pack has a mismatched {name}.")));
    }
    Ok(bytes)
}

/// Run on a dedicated CPU worker while the agent loop continues to handle input.
pub async fn audition(pack: PathBuf, output: PathBuf, script: String, options: Options) -> Result<Levels> {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    struct CancelOnDrop(Arc<AtomicBool>);
    impl Drop for CancelOnDrop {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Release);
        }
    }
    let cancel = CancelOnDrop(Arc::new(AtomicBool::new(false)));
    let worker = cancel.0.clone();
    let stop = crate::shell::StopSignal::current();
    tokio::select! {
        result = tokio::task::spawn_blocking(move || {
            write_voice(&pack, &output, &script, options, || worker.load(Ordering::Acquire))
        }) => result.map_err(|e| bad(format!("Voice worker failed: {e}")))?,
        _ = stop.wait() => Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "Narration stopped.")),
    }
}

/// Synthesize a new PCM WAV with the built-in CPU engine. Existing files are preserved.
pub fn write_sample(pack: &Path, output: &Path, script: &str, cancelled: impl Fn() -> bool) -> Result<()> {
    write_voice(pack, output, script, Options::default(), cancelled).map(|_| ())
}

pub fn write_voice(
    pack: &Path,
    output: &Path,
    script: &str,
    options: Options,
    cancelled: impl Fn() -> bool,
) -> Result<Levels> {
    if !(0.80..=1.20).contains(&options.pace) {
        return Err(bad("Choose a voice pace from 0.80 to 1.20."));
    }
    if script.trim().is_empty() || script.len() > MAX_SCRIPT || script.contains('\0') {
        return Err(bad("Enter a script of 1 to 3,000 UTF-8 bytes."));
    }
    if !output.extension().is_some_and(|x| x.eq_ignore_ascii_case("wav")) {
        return Err(bad("Choose an output ending in .wav."));
    }
    if output.symlink_metadata().is_ok() {
        return Err(bad("Choose a new WAV path."));
    }
    let folder = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !folder.is_dir() {
        return Err(bad("The parent folder for the WAV does not exist."));
    }
    let (model_hash, weights_hash) = options.voice.signature();
    let metadata = verified_file(pack, "model.json", 300_000, model_hash)?;
    let metadata: serde_json::Value = serde_json::from_slice(&metadata)?;
    let dictionary = if options.voice.is_english() {
        Some(verified_file(
            pack,
            "cmudict.dict",
            4_000_000,
            "81917843c7f44ce2b094ac63873c2c7a4cf802040792c455ba3ca406891c3d22",
        )?)
    } else {
        None
    };
    let dictionary = dictionary
        .as_deref()
        .map(std::str::from_utf8)
        .transpose()
        .map_err(|_| bad("The voice dictionary must be UTF-8."))?;
    let frontend = text::Pronunciation::new(options.voice, dictionary, &metadata["phonemes"])?;
    let phrases = delivery::phrases(&frontend, script)?;
    let weights = verified_file(pack, "weights.f32", 80 * 1024 * 1024, weights_hash)?;
    let graph = graph::Graph::load(&weights, &metadata)?;
    drop(weights);
    let rate = metadata["rate"]
        .as_u64()
        .ok_or_else(|| bad("Missing narrator sample rate."))? as u32;
    let setting = |field, default| metadata["inference"][field].as_f64().unwrap_or(default) as f32;
    let mut scales = [
        setting("noise_scale", 0.58),
        setting("length_scale", 1.02),
        setting("noise_w", 0.28),
    ];
    let mut pcm = Vec::new();
    let mut previous_pause = 0;
    let length = scales[1];
    for (delivery, phrase) in phrases {
        scales[1] = length / delivery.pace(options.pace);
        let audio = graph.speak(phrase.tokens, scales, options.voice.speaker(), &cancelled)?;
        if audio.data.is_empty() || audio.data.iter().any(|x| !x.is_finite()) {
            return Err(bad("The voice returned invalid audio."));
        }
        let spoken = delivery.contour(master::trim_and_fade(&audio.data, rate));
        if spoken.is_empty() {
            return Err(bad("A narration phrase returned silence."));
        }
        if !pcm.is_empty() {
            pcm.resize(pcm.len() + (rate as usize * previous_pause) / 1000, 0.);
        }
        pcm.extend_from_slice(&spoken);
        previous_pause = delivery.pause(phrase.pause_ms);
    }
    let (track, levels) = master::speech(&pcm, rate)?;
    let scratch = super::encode::Scratch::new(folder)?;
    let staged = scratch.0.join("narration.wav");
    let mut file = std::io::BufWriter::new(std::fs::File::create_new(&staged)?);
    audio::wav(&mut file, &track)?;
    file.flush()?;
    if cancelled() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Interrupted,
            "Narration stopped.",
        ));
    }
    std::fs::hard_link(staged, output)?;
    Ok(levels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs the English narrator voice pack"]
    fn synthesizes_a_new_wav_and_preserves_it_on_retry() {
        let scratch = crate::motion::encode::Scratch::new(&std::env::temp_dir()).unwrap();
        let output = scratch.0.join("narration.wav");
        let pack = default_pack();
        write_sample(&pack, &output, "Motion is ready.", || false).unwrap();
        let audio = std::fs::read(&output).unwrap();
        assert_eq!(&audio[..4], b"RIFF");
        assert_eq!(&audio[8..12], b"WAVE");
        assert_eq!(u32::from_le_bytes(audio[24..28].try_into().unwrap()), 48_000);
        assert!(audio.len() > 48_000);
        assert_eq!(u16::from_le_bytes(audio[22..24].try_into().unwrap()), 2);
        assert_eq!(u16::from_le_bytes(audio[34..36].try_into().unwrap()), 24);
        assert!(audio[44..]
            .chunks_exact(3)
            .any(|sample| sample[2] > 5 && sample[2] < 250));
        assert!(write_sample(&pack, &output, "A different sentence.", || false).is_err());
        assert_eq!(std::fs::read(&output).unwrap(), audio);
    }
}
