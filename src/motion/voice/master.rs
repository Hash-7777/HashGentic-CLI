//! Speech cleanup and transparent level matching on the film clock.
use crate::motion::audio::{self, Frame, Levels, RATE};
use std::{f64::consts::PI, io::Result};

/// Keep the edges of the utterance close without clipping quiet consonants.
pub(super) fn trim_and_fade(pcm: &[f32], rate: u32) -> Vec<f32> {
    let hop = (rate as usize / 100).max(1);
    let peak = pcm.iter().copied().map(f32::abs).fold(0., f32::max);
    let threshold = (peak * 0.014).max(0.001);
    let voiced = |chunk: &[f32]| {
        let energy = chunk.iter().map(|v| v * v).sum::<f32>() / chunk.len() as f32;
        energy >= threshold * threshold
    };
    let mut blocks = pcm.chunks(hop);
    let Some(first) = blocks.position(voiced) else {
        return Vec::new();
    };
    let last = blocks.rposition(voiced).map_or(first, |next| first + 1 + next);
    let start = first.saturating_sub(3) * hop;
    let end = ((last + 6) * hop).min(pcm.len());
    let mut sound = pcm[start..end].to_vec();
    let fade = ((rate as usize / 250).min(sound.len() / 2)).max(1);
    let n = sound.len();
    for i in 0..fade {
        let gain = i as f32 / fade as f32;
        sound[i] *= gain;
        sound[n - 1 - i] *= gain;
    }
    sound
}

fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Band-limited interpolation into the existing 48 kHz mastering path.
fn resample(pcm: &[f32], source: usize) -> Vec<Frame> {
    const HALF: isize = 12;
    let divisor = gcd(source, RATE);
    let (advance, phases) = (source / divisor, RATE / divisor);
    let cutoff = (RATE as f64 / source as f64).min(1.);
    let taps = (0..phases)
        .map(|phase| {
            let fraction = phase as f64 / phases as f64;
            let mut weights = [0.; (HALF * 2) as usize];
            for (i, w) in weights.iter_mut().enumerate() {
                let x = (i as isize - HALF + 1) as f64 - fraction;
                let at = x * cutoff * PI;
                let sinc = if at.abs() < 1e-12 { 1. } else { at.sin() / at };
                let window = (0.5 + 0.5 * (PI * x / HALF as f64).cos()).max(0.);
                *w = sinc * window;
            }
            let sum = weights.iter().sum::<f64>();
            weights.map(|w| (w / sum) as f32)
        })
        .collect::<Vec<_>>();
    let len = (pcm.len() * phases).div_ceil(advance);
    let alpha = (-2. * PI * 55. / RATE as f64).exp() as f32;
    let (mut previous, mut filtered) = (0., 0.);
    (0..len)
        .map(|i| {
            let position = i * advance;
            let center = (position / phases) as isize;
            let weights = &taps[position % phases];
            let sample = weights
                .iter()
                .enumerate()
                .map(|(k, w)| {
                    let at = center + k as isize - HALF + 1;
                    if at < 0 {
                        0.
                    } else {
                        pcm.get(at as usize).copied().unwrap_or_default() * w
                    }
                })
                .sum::<f32>();
            filtered = alpha * (filtered + sample - previous);
            previous = sample;
            [filtered, filtered]
        })
        .collect()
}

// Attenuate only the treble when it dominates a voiced passage. The
// short detector and slower release preserve consonant onsets and quiet tails.
fn de_ess(track: &mut [Frame]) {
    let alpha = (-2. * PI * 4800. / RATE as f64).exp() as f32;
    let (mut low, mut high_power, mut power, mut reduction) = (0., 0., 0., 0.);
    for frame in track {
        let x = frame[0];
        low += (1. - alpha) * (x - low);
        let high = x - low;
        high_power += 0.006 * (high * high - high_power);
        power += 0.006 * (x * x - power);
        let target = ((high_power / (power + 0.0001) - 0.18) * 2.).clamp(0., 0.40);
        let speed = if target > reduction { 0.01 } else { 0.0004 };
        reduction += speed * (target - reduction);
        *frame = [x - high * reduction; 2];
    }
}

pub(super) fn speech(pcm: &[f32], source: u32) -> Result<(Vec<Frame>, Levels)> {
    if !matches!(source, 16000 | 22050 | 24000 | 44100 | 48000) {
        return Err(std::io::Error::other("Unsupported voice model sample rate."));
    }
    let mut track = resample(pcm, source as usize);
    de_ess(&mut track);
    // The high-pass filter and interpolation can leave a tail after the input fade.
    let length = track.len();
    let fade = (RATE / 250).min(length / 2);
    for i in 0..fade {
        let gain = i as f32 / fade as f32;
        for x in &mut track[i] {
            *x *= gain;
        }
        for x in &mut track[length - 1 - i] {
            *x *= gain;
        }
    }
    if track.len() < RATE * 2 / 5 {
        track.resize(RATE * 2 / 5, [0.; 2]);
    }
    let levels = audio::master(&mut track)?;
    Ok((track, levels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn softens_strong_sibilance_but_preserves_vowels_and_silence() {
        for hz in [0., 300., 8500.] {
            let mut signal = (0..RATE / 4)
                .map(|i| [(2. * PI * hz * i as f64 / RATE as f64).sin() as f32 * 0.25; 2])
                .collect::<Vec<_>>();
            let energy = |frames: &[Frame]| frames.iter().map(|f| f[0] * f[0]).sum::<f32>();
            let before = energy(&signal);
            de_ess(&mut signal);
            let after = energy(&signal);
            if hz < 1000. {
                assert_eq!(before, after);
            } else {
                assert!(after < before * 0.85 && after > before * 0.4);
            }
        }
    }

    #[test]
    fn mastering_keeps_duration_and_controls_loudness() {
        let pcm = (0..22050)
            .map(|i| (2. * PI * 310. * i as f64 / 22050.).sin() as f32 * 0.12)
            .collect::<Vec<_>>();
        let (track, levels) = speech(&pcm, 22050).unwrap();
        assert_eq!(track.len(), RATE);
        assert!((levels.lufs + 14.).abs() < 0.31);
        assert!(levels.peak <= -1.);
        assert!(track.iter().all(|f| f[0] == f[1]));
        assert_eq!(track.first(), Some(&[0.; 2]));
        assert_eq!(track.last(), Some(&[0.; 2]));
    }

    #[test]
    fn trimming_keeps_a_short_buffer_around_the_signal() {
        let mut pcm = vec![0.; 22050];
        pcm[4000..8000].fill(0.2);
        let result = trim_and_fade(&pcm, 22050);
        assert!(result.len() > 4000 && result.len() < 7000);
        assert_eq!(result.first(), Some(&0.));
        assert_eq!(result.last(), Some(&0.));
    }
}
