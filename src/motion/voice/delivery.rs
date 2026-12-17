//! Optional line directions. Untagged scripts keep the original phrase boundaries.
use super::{
    tensor::bad,
    text::{Phrase, Pronunciation},
};
use std::io::Result;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Delivery {
    #[default]
    Neutral,
    Warm,
    Calm,
    Excited,
    Curious,
    Surprised,
    Hesitant,
    Relieved,
    Sad,
    Urgent,
}

impl Delivery {
    // Relative pace, opening and closing pitch in semitones, ending gain and pause multiplier.
    fn shape(self) -> (f32, f32, f32, f32, f32) {
        match self {
            Self::Neutral => (1., 0., 0., 1., 1.),
            Self::Warm => (0.96, 0.3, -0.28, 0.95, 0.96),
            Self::Calm => (0.91, -0.25, -0.55, 0.96, 1.25),
            Self::Excited => (1.06, 0.65, 1.0, 1.10, 0.78),
            Self::Curious => (1.0, -0.2, 1.1, 1.08, 0.63),
            Self::Surprised => (0.91, 0.6, 0.0, 1.08, 0.94),
            Self::Hesitant => (0.86, -0.55, 0.45, 0.86, 1.65),
            Self::Relieved => (0.95, 0.45, -0.6, 0.91, 1.0),
            Self::Sad => (0.89, -0.5, -1.15, 0.81, 1.38),
            Self::Urgent => (1.10, 0.55, -0.2, 1.13, 0.66),
        }
    }

    pub(super) fn scales(self, mut base: [f32; 3], pace: f32, voice: super::Voice) -> [f32; 3] {
        // The US pack exposes sample and duration variation, not emotion labels.
        if self != Self::Neutral && voice == super::Voice::American {
            base[0] = 0.67;
            base[2] = 0.41;
        }
        base[1] /= self.pace(pace);
        base
    }

    fn pace(self, base: f32) -> f32 {
        (base * self.shape().0).clamp(0.8, 1.2)
    }

    pub(super) fn pause(self, ms: usize) -> usize {
        (ms as f32 * self.shape().4).round() as usize
    }

    // Small playback-rate bends also affect timbre and duration. Ease through
    // the change so a question lifts gradually and a release settles gently.
    pub(super) fn contour(self, pcm: Vec<f32>) -> Vec<f32> {
        if self == Self::Neutral || pcm.len() < 2 {
            return pcm;
        }
        let (_, from, to, gain, _) = self.shape();
        let mut result = Vec::with_capacity(pcm.len());
        let mut pos = 0.0_f64;
        while pos < (pcm.len() - 1) as f64 {
            let i = pos as usize;
            let t = (pos / (pcm.len() - 1) as f64) as f32;
            let u = t * t * (3. - 2. * t);
            let accent = match self {
                Self::Surprised => 1.8 * (1. - ((t - 0.20) / 0.24).abs()).max(0.),
                Self::Excited => 1.15 * (1. - ((t - 0.62) / 0.32).abs()).max(0.),
                Self::Curious => -0.65 * (1. - ((t - 0.55) / 0.45).abs()).max(0.),
                Self::Relieved => 0.55 * (1. - ((t - 0.22) / 0.30).abs()).max(0.),
                _ => 0.,
            };
            let value = pcm[i] + (pcm[i + 1] - pcm[i]) * pos.fract() as f32;
            result.push(value * (1. + (gain - 1.) * u));
            pos += 2.0_f64.powf((from + (to - from) * u + accent) as f64 / 12.);
        }
        result.push(pcm[pcm.len() - 1]);
        result
    }
}

pub(super) fn phrases(frontend: &Pronunciation, script: &str) -> Result<Vec<(Delivery, Phrase)>> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut delivery = Delivery::Neutral;
    let mut offset = 0;
    for line in script.split_inclusive('\n') {
        let before = offset;
        offset += line.len();
        let Some(prefix) = line.trim_start().strip_prefix('[') else {
            continue;
        };
        let (tag, text) = prefix
            .split_once(']')
            .ok_or_else(|| bad("Close the narration cue with ]."))?;
        if text.trim().is_empty() {
            return Err(bad("Put spoken words on the same line as the narration cue."));
        }
        if !script[start..before].trim().is_empty() {
            append(&mut out, frontend, &script[start..before], delivery)?;
        }
        delivery = match tag {
            "neutral" => Delivery::Neutral,
            "warm" => Delivery::Warm,
            "calm" => Delivery::Calm,
            "excited" => Delivery::Excited,
            "curious" => Delivery::Curious,
            "surprised" => Delivery::Surprised,
            "hesitant" => Delivery::Hesitant,
            "relieved" => Delivery::Relieved,
            "sad" => Delivery::Sad,
            "urgent" => Delivery::Urgent,
            _ => return Err(bad("Unknown narration cue. Use neutral, warm, calm, excited, curious, surprised, hesitant, relieved, sad or urgent.")),
        };
        start = offset - text.len();
    }
    append(&mut out, frontend, &script[start..], delivery)?;
    Ok(out)
}

fn append(out: &mut Vec<(Delivery, Phrase)>, frontend: &Pronunciation, text: &str, delivery: Delivery) -> Result<()> {
    if text.contains(['[', ']']) {
        return Err(bad("Use one delivery cue at the start of a line."));
    }
    if let Some((_, previous)) = out.last_mut() {
        if previous.pause_ms == 0 {
            previous.pause_ms = 220;
        }
    }
    out.extend(
        frontend
            .segments(text, delivery != Delivery::Neutral)?
            .into_iter()
            .map(|p| (delivery, p)),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::voice::Voice;
    #[test]
    fn cues_are_silent_and_stay_in_scope_until_changed() {
        let table = serde_json::json!({"^":[1], "_":[2], "$":[3], " ":[4], "a":[5]});
        let p = Pronunciation::new(Voice::Italian, None, &table).unwrap();
        let lines = phrases(&p, "[curious] a?\r\na.\r\n  [surprised] a!\n[neutral] a").unwrap();
        assert_eq!(
            lines.iter().map(|v| v.0).collect::<Vec<_>>(),
            [
                Delivery::Curious,
                Delivery::Curious,
                Delivery::Surprised,
                Delivery::Neutral
            ]
        );
        assert_eq!(lines[0].1.tokens, p.segments("a?", false).unwrap()[0].tokens);
        for bad in ["[laugh] a", "[sad]", "[warm] [sad] a", "a [warm] a", "[sad a"] {
            assert!(phrases(&p, bad).is_err());
        }
    }
    #[test]
    fn directed_variation_is_specific_to_the_auditioned_pack() {
        let base = [0.58, 1.02, 0.28];
        assert_eq!(Delivery::Neutral.scales(base, 1., Voice::American), base);
        assert_eq!(Delivery::Curious.scales(base, 1., Voice::Italian), base);
        assert_ne!(Delivery::Curious.scales(base, 1., Voice::American), base);
    }

    #[test]
    fn preserves_default_and_bounds_expressive_delivery() {
        let signal = (0..24000).map(|i| (i as f32 * 0.05).sin()).collect::<Vec<_>>();
        assert_eq!(Delivery::Neutral.contour(signal.clone()), signal);
        for d in [
            Delivery::Warm,
            Delivery::Calm,
            Delivery::Excited,
            Delivery::Curious,
            Delivery::Surprised,
            Delivery::Hesitant,
            Delivery::Relieved,
            Delivery::Sad,
            Delivery::Urgent,
        ] {
            let out = d.contour(signal.clone());
            assert_ne!(out, signal);
            assert!((21000..27000).contains(&out.len()));
            assert!(out.iter().all(|x| x.is_finite() && x.abs() < 1.2));
            assert!(d.pace(1.2) <= 1.2 && d.pace(0.8) >= 0.8);
        }
        assert!(Delivery::Hesitant.pause(300) > Delivery::Urgent.pause(300));
    }
}
