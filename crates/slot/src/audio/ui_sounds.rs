//! The button sounds: short notes made from a few fading partials, in several voices ("packs").
//! Nothing here is a recording; each pack keeps a sound's pitch and length and swaps its voice.

use std::f32::consts::TAU;

use slot_store::SoundPack;

#[derive(Copy, Clone, PartialEq, Eq, Debug, Hash)]
pub enum UiSound {
    /// One step: the next cart, the next row.
    Move,
    /// Several at once: to the next letter.
    Jump,
    /// Another shelf or collection.
    Shelf,
    /// Into a menu or page.
    Open,
    /// Out of one.
    Back,
    /// A setting changed.
    Change,
    /// The cart turned over, and back.
    Flip,
    FlipBack,
}

impl UiSound {
    pub const ALL: [UiSound; 8] = [
        UiSound::Move,
        UiSound::Jump,
        UiSound::Shelf,
        UiSound::Open,
        UiSound::Back,
        UiSound::Change,
        UiSound::Flip,
        UiSound::FlipBack,
    ];

    /// How loud its loudest moment is, the same in every pack.
    fn peak(self) -> f32 {
        match self {
            UiSound::Move => 0.22,
            UiSound::Jump | UiSound::Shelf => 0.26,
            UiSound::Flip | UiSound::FlipBack => 0.24,
            _ => 0.30,
        }
    }
}

struct Partial(f32, f32, f32); // ratio, loudness, how long it rings

const TICK: &[Partial] = &[Partial(1.0, 1.0, 0.012), Partial(2.0, 0.3, 0.006)];
const SOFT: &[Partial] = &[Partial(1.0, 1.0, 0.07), Partial(2.0, 0.15, 0.03)];
const LOW: &[Partial] = &[
    Partial(1.0, 1.0, 0.10),
    Partial(3.0, 0.25, 0.05),
    Partial(5.0, 0.08, 0.03),
];

#[derive(Copy, Clone, PartialEq)]
enum Kind {
    Tone,
    Tick,
    Low,
}

struct Synth {
    pack: SoundPack,
    rate: f32,
    out: Vec<f32>,
}

impl Synth {
    fn note(&mut self, start: f32, mut freq: f32, amp: f32, kind: Kind, mut length: f32) {
        use SoundPack::*;
        let partials = match kind {
            Kind::Tone => SOFT,
            Kind::Tick => TICK,
            Kind::Low => LOW,
        };
        let mut d = partials[0].2;
        match (self.pack, kind) {
            (Wood, Kind::Tone | Kind::Tick) => {
                freq *= 0.5;
                d *= 0.55;
            }
            (Felt, Kind::Tone) => {
                d *= 1.2;
                length *= 1.2;
            }
            (Kalimba, Kind::Tone) => {
                d *= 1.4;
                length *= 1.4;
            }
            (Chip, Kind::Tick) => {
                d *= 2.5;
                length = length.max(0.035);
            }
            (Chip, _) => d *= 1.1,
            _ => {}
        }
        // a tick or a thump sounds the same in most packs
        let voice = match (self.pack, kind) {
            (Chip, _) => Chip,
            (Wood, Kind::Tone | Kind::Tick) => Wood,
            (Bubble, Kind::Tick) => Bubble,
            (p, Kind::Tone) => p,
            _ => Classic,
        };
        let rate = self.rate;
        let (first, n) = ((start * rate) as usize, (length * rate) as usize);
        if self.out.len() < first + n {
            self.out.resize(first + n, 0.0);
        }
        let w = TAU * freq;
        let (mut phase, mut smooth) = (0.0f32, 0.0f32);
        let end = (length * 0.25).min(1.0) * 0.2;
        for i in 0..n {
            let t = i as f32 / rate;
            let fade = |ring: f32| (-t / ring).exp();
            let rise = |over: f32| (t / over).min(1.0);
            let v = match voice {
                Wood => {
                    rise(0.002)
                        * fade(d)
                        * ((w * t).sin()
                            + 0.55 * (w * 4.0 * t).sin() * fade(0.02)
                            + 0.25 * (w * 9.8 * t).sin() * fade(0.008))
                }
                Felt => {
                    rise(0.006)
                        * fade(d)
                        * ((w * t).sin()
                            + 0.35 * (2.0 * w * t).sin() * fade(d * 0.25)
                            + 0.12 * (3.0 * w * t).sin() * fade(d * 0.12))
                        * 0.78
                        + (0.5 * w * t).sin() * fade(0.016) * 0.22
                }
                Kalimba => {
                    rise(0.002)
                        * fade(d)
                        * ((w * t).sin() + 0.3 * (w * 5.4 * t).sin() * fade(0.025))
                }
                Bubble => {
                    phase += w * (1.0 - 0.45 * (-t * 38.0).exp()) / rate;
                    rise(0.004) * fade(d) * phase.sin()
                }
                Chip => {
                    phase = (phase + freq / rate).fract();
                    let wave = match kind {
                        Kind::Low => 4.0 * (phase - 0.5).abs() - 1.0,
                        _ if phase < 0.25 => 1.0,
                        _ => -0.6,
                    };
                    smooth += (wave - smooth) * 0.55;
                    let steps = (fade(d) * 12.0).floor() / 12.0;
                    rise(0.0015) * smooth * steps * if kind == Kind::Low { 0.7 } else { 0.32 }
                }
                _ => {
                    rise(0.004)
                        * partials
                            .iter()
                            .map(|p| p.1 * fade(p.2) * (w * p.0 * t).sin())
                            .sum::<f32>()
                }
            };
            let left = ((length - t) / end).clamp(0.0, 1.0);
            self.out[first + i] += v * amp * left;
        }
    }

    /// Filtered noise swelling and dying: a cart turning in the hand.
    fn whoosh(&mut self) {
        let n = (0.20 * self.rate) as usize;
        self.out.resize(n.max(self.out.len()), 0.0);
        let (mut seed, mut a, mut b) = (0x9e37_79b9u32, 0.0f32, 0.0f32);
        for i in 0..n {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = ((seed >> 9) & 0xffff) as f32 / 32768.0 - 1.0;
            let t = i as f32 / n as f32;
            let swell = (std::f32::consts::PI * t.powf(0.7)).sin() * (1.0 - t * 0.5);
            a += (noise - a) * (0.10 + 0.25 * t);
            b += (a - b) * 0.35;
            self.out[i] += (a - b * 0.6) * swell * 0.42;
        }
    }
}

const C6: f32 = 1046.5;
const E6: f32 = 1318.51;
const G6: f32 = 1567.98;
const A6: f32 = 1760.0;
const C7: f32 = 2093.0;

/// The sound, in mono, its loudest moment at `UiSound::peak`.
pub fn synth(sound: UiSound, pack: SoundPack, rate: u32) -> Vec<f32> {
    if pack == SoundPack::Off || rate == 0 {
        return Vec::new();
    }
    let mut s = Synth {
        pack,
        rate: rate as f32,
        out: Vec::new(),
    };
    match sound {
        UiSound::Move => s.note(0.0, A6, 0.07, Kind::Tick, 0.05),
        UiSound::Jump => {
            s.note(0.0, C7, 0.045, Kind::Tick, 0.04);
            s.note(0.012, G6, 0.05, Kind::Tone, 0.12);
        }
        UiSound::Shelf => {
            s.note(0.0, 1400.0, 0.06, Kind::Tick, 0.03);
            s.note(0.0, 260.0, 0.07, Kind::Low, 0.09);
        }
        UiSound::Open => {
            s.note(0.0, C6, 0.13, Kind::Tone, 0.2);
            s.note(0.045, G6, 0.12, Kind::Tone, 0.25);
        }
        UiSound::Back => {
            s.note(0.0, G6, 0.11, Kind::Tone, 0.2);
            s.note(0.045, C6, 0.11, Kind::Tone, 0.25);
        }
        UiSound::Change => {
            s.note(0.0, E6, 0.12, Kind::Tone, 0.2);
            s.note(0.04, A6, 0.12, Kind::Tone, 0.25);
        }
        UiSound::Flip => {
            s.whoosh();
            s.note(0.11, E6, 0.06, Kind::Tone, 0.15);
        }
        UiSound::FlipBack => {
            s.whoosh();
            s.note(0.09, C6, 0.06, Kind::Tone, 0.15);
        }
    }
    let loudest = s.out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    if loudest > 0.0 {
        let by = sound.peak() / loudest;
        s.out.iter_mut().for_each(|v| *v *= by);
    }
    s.out
}

/// One pack, ready to play: made when the pack or the device's rate changes.
#[derive(Default)]
pub struct UiSounds {
    made: Option<(SoundPack, u32)>,
    sounds: Vec<Vec<f32>>,
}

impl UiSounds {
    /// The sound in stereo at `gain`, or None when they're off.
    pub fn render(
        &mut self,
        sound: UiSound,
        pack: SoundPack,
        rate: u32,
        gain: f32,
    ) -> Option<Vec<i16>> {
        if pack == SoundPack::Off || rate == 0 || gain <= 0.0 {
            return None;
        }
        if self.made != Some((pack, rate)) {
            self.sounds = UiSound::ALL.map(|s| synth(s, pack, rate)).into();
            self.made = Some((pack, rate));
        }
        let at = UiSound::ALL.iter().position(|s| *s == sound)?;
        let mut out = Vec::with_capacity(self.sounds[at].len() * 2);
        for v in &self.sounds[at] {
            let s = (v * gain * 32767.0).clamp(-32768.0, 32767.0) as i16;
            out.extend([s, s]);
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_in_every_pack_is_short_equally_loud_and_ends_in_silence() {
        for pack in SoundPack::ALL.into_iter().filter(|p| *p != SoundPack::Off) {
            for sound in UiSound::ALL {
                let s = synth(sound, pack, 48_000);
                let secs = s.len() as f32 / 48_000.0;
                assert!((0.02..0.5).contains(&secs), "{pack:?} {sound:?}: {secs} s");
                let top = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                assert!((top - sound.peak()).abs() < 0.001, "{pack:?} {sound:?}");
                assert!(s.iter().all(|v| v.is_finite()));
                let last = s.last().unwrap().abs();
                assert!(last < 0.01, "{pack:?} {sound:?} clicks at its end: {last}");
                assert!(s[0].abs() < 0.12, "{pack:?} {sound:?} clicks at its start");
            }
        }
    }

    #[test]
    fn off_plays_nothing() {
        let mut ui = UiSounds::default();
        assert!(ui
            .render(UiSound::Move, SoundPack::Off, 48_000, 1.0)
            .is_none());
        assert!(ui
            .render(UiSound::Move, SoundPack::Wood, 48_000, 0.0)
            .is_none());
        assert!(ui
            .render(UiSound::Move, SoundPack::Wood, 48_000, 1.0)
            .is_some());
    }
}
