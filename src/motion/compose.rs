//! Render an editable cue sheet using the same audio clock as the narrator.
use super::{
    audio::{self, Frame, Levels, RATE},
    encode::Scratch,
};
use serde_json::Value;
use std::{
    fs,
    io::{Error, Read, Result},
    path::{Path, PathBuf},
};

const MAX_SECONDS: usize = 120;

// The narrator writes an exact PCM layout. Never treat arbitrary WAV bytes as samples.
fn dialogue(path: &Path) -> Result<Vec<Frame>> {
    let mut file = fs::File::open(path)?;
    let mut header = [0; 44];
    file.read_exact(&mut header)?;
    let bytes = u32::from_le_bytes(header[40..44].try_into().unwrap()) as usize;
    if bytes == 0
        || !bytes.is_multiple_of(6)
        || bytes > MAX_SECONDS * RATE * 6
        || file.metadata()?.len() != 44 + bytes as u64
    {
        return Err(Error::other("Use a complete narrator WAV up to 120 seconds."));
    }
    let mut reference = Vec::new();
    audio::wav(&mut reference, &[])?;
    if header[0..4] != reference[0..4]
        || header[8..40] != reference[8..40]
        || u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize != bytes + 36
    {
        return Err(Error::other("Use a HashGentic 48 kHz stereo 24-bit narration WAV."));
    }
    let mut data = vec![0; bytes];
    file.read_exact(&mut data)?;
    let sample = |b: &[u8]| (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8388607.;
    Ok(data
        .as_chunks::<6>()
        .0
        .iter()
        .map(|b| [sample(b), sample(&b[3..])])
        .collect())
}

fn validate(doc: &Value) -> Result<()> {
    let seconds = doc["seconds"].as_f64().unwrap_or_default();
    if !(0.4..=MAX_SECONDS as f64).contains(&seconds) || doc.to_string().len() > 65536 {
        return Err(Error::other("Use a score of 0.4 to 120 seconds and at most 64 KiB."));
    }
    if let Some(marks) = doc.get("marks") {
        for (id, value) in marks
            .as_object()
            .ok_or_else(|| Error::other("Supply marks as named seconds."))?
        {
            if id.trim().is_empty()
                || id.chars().any(char::is_control)
                || !value.as_f64().is_some_and(|t| (0.0..seconds).contains(&t))
            {
                return Err(Error::other("Give marks single-line names and times inside the film."));
            }
        }
    }
    let list = |key: &str, section: &Value| -> Result<usize> {
        match section.get(key) {
            None => Ok(0),
            Some(Value::Array(items))
                if items
                    .iter()
                    .all(|v| if key == "chords" { v.is_array() } else { v.is_object() }) =>
            {
                Ok(items.len())
            }
            _ => Err(Error::other(format!("Check the {key} array."))),
        }
    };
    list("sections", doc)?;
    let mut count = list("hits", doc)?;
    for section in std::iter::once(doc).chain(doc["sections"].as_array().into_iter().flatten()) {
        count += list("notes", section)?;
        list("chords", section)?;
        for chord in section["chords"].as_array().into_iter().flatten() {
            count += chord.as_array().unwrap().len();
        }
    }
    if !(1..=512).contains(&count) {
        return Err(Error::other(
            "Write 1 to 512 notes, chord tones and hits per cue sheet.",
        ));
    }
    Ok(())
}

pub async fn write(folder: PathBuf, doc: Value, spoken: Option<(PathBuf, String)>) -> Result<Levels> {
    validate(&doc)?;
    if folder.try_exists()? {
        return Err(Error::other("Choose a new folder for the mix."));
    }
    let scratch = Scratch::new(folder.parent().ok_or_else(|| Error::other("Choose a mix folder."))?)?;
    let stop = crate::shell::StopSignal::current();
    let worker = tokio::task::spawn_blocking(move || -> Result<_> {
        let voice = spoken.as_ref().map(|(path, _)| dialogue(path)).transpose()?;
        let narration = voice.as_deref().zip(spoken.as_ref().map(|(_, text)| text.as_str()));
        let output = scratch.0.join("take");
        let levels = audio::deliver(&output, &doc, narration)?;
        fs::write(output.join("score.json"), serde_json::to_vec_pretty(&doc)?)?;
        Ok((scratch, levels))
    });
    // Only publish completed takes. Dropping a cancelled worker's result removes its scratch files.
    let (scratch, levels) = tokio::select! {
        result=worker=>result.map_err(Error::other)??,
        _=stop.wait()=>return Err(Error::other("Score cancelled.")),
    };
    fs::create_dir(&folder)?;
    for entry in fs::read_dir(scratch.0.join("take"))? {
        let entry = entry?;
        fs::hard_link(entry.path(), folder.join(entry.file_name()))?;
    }
    Ok(levels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[tokio::test]
    async fn offline_mix_round_trip_keeps_stems_cues_and_source() {
        let dir = Scratch::new(&std::env::temp_dir()).unwrap();
        let voice = dir.0.join("voice.wav");
        let track: Vec<_> = (0..RATE / 2).map(|i| [(i as f32 * 0.07).sin() * 0.2; 2]).collect();
        let mut bytes = vec![];
        audio::wav(&mut bytes, &track).unwrap();
        fs::write(&voice, &bytes).unwrap();
        let samples = dialogue(&voice).unwrap();
        assert!(samples.iter().zip(&track).all(|(a, b)| (a[0] - b[0]).abs() < 0.000001));
        let doc = json!({"seconds":1,"bpm":120,"notes":[{"voice":"pluck","midi":67}],"marks":{"land":0.5},"hits":[{"mark":"land","voice":"kick","midi":36}]});
        let folder = dir.0.join("take");
        let levels = write(folder.clone(), doc.clone(), Some((voice.clone(), "One line.".into())))
            .await
            .unwrap();
        assert!(levels.peak <= -1.0 && levels.lufs.is_finite());
        for file in [
            "music.wav",
            "effects.wav",
            "mix.wav",
            "dialogue.wav",
            "chapters.txt",
            "approximate.srt",
            "score.json",
        ] {
            assert!(folder.join(file).is_file());
        }
        assert!(write(folder.clone(), doc, None).await.is_err());
        assert_eq!(fs::read(&voice).unwrap(), bytes);
        bytes[24] = 0;
        fs::write(&voice, bytes).unwrap();
        assert!(dialogue(&voice).is_err());
        assert!(validate(&json!({"seconds":1,"marks":{"bad":1},"notes":[{}]})).is_err());
    }
}
