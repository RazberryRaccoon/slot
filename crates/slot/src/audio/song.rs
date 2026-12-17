//! One song from the card, decoded a piece at a time into stereo at the rate slot plays at,
//! whatever rate and channels the file has. From slotPlus's Play-On (see licenses/).

use std::fs::File;
use std::path::Path;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

pub struct Song {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track: u32,
    rate: u32,
    out_rate: u32,
    /// Decoded stereo frames at the file's rate, not yet resampled.
    pending: Vec<[f32; 2]>,
    at: usize,
    /// Where between `pending[at]` and the next frame the next output frame falls.
    frac: f64,
    ended: bool,
}

impl Song {
    pub fn open(path: &Path, out_rate: u32) -> Result<Song, String> {
        let file = File::open(path).map_err(|e| e.to_string())?;
        let stream = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                stream,
                &FormatOptions {
                    enable_gapless: true,
                    ..Default::default()
                },
                &MetadataOptions::default(),
            )
            .map_err(|e| e.to_string())?;
        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or("no audio in the file")?;
        let params = &track.codec_params;
        let rate = params.sample_rate.unwrap_or(out_rate).max(1);
        let decoder = symphonia::default::get_codecs()
            .make(params, &DecoderOptions::default())
            .map_err(|e| e.to_string())?;
        Ok(Song {
            track: track.id,
            format,
            decoder,
            rate,
            out_rate,
            pending: Vec::new(),
            at: 0,
            frac: 0.0,
            ended: false,
        })
    }

    pub fn ended(&self) -> bool {
        self.ended && self.at + 1 >= self.pending.len()
    }

    /// Decode the next packet onto `pending`. False once the song has run out.
    fn decode_more(&mut self) -> bool {
        if self.ended {
            return false;
        }
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(_) => {
                    self.ended = true;
                    return false;
                }
            };
            if packet.track_id() != self.track {
                continue;
            }
            let decoded = match self.decoder.decode(&packet) {
                Ok(d) => d,
                // A damaged packet: skip it and carry on, as a player would.
                Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
                Err(_) => {
                    self.ended = true;
                    return false;
                }
            };
            let spec = *decoded.spec();
            let channels = spec.channels.count().max(1);
            let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
            buf.copy_interleaved_ref(decoded);
            // Drop what's already been played through, so `pending` stays small.
            let done = self.at.min(self.pending.len());
            self.pending.drain(..done);
            self.at -= done;
            for frame in buf.samples().chunks(channels) {
                let l = frame[0];
                let r = frame.get(1).copied().unwrap_or(l);
                self.pending.push([l, r]);
            }
            return true;
        }
    }

    /// Fill `out` with interleaved stereo at the rate it was opened for; whatever's left after
    /// the song ends is silence. Returns how many frames came from the song.
    pub fn fill(&mut self, out: &mut [i16]) -> usize {
        let step = self.rate as f64 / self.out_rate.max(1) as f64;
        let mut made = 0;
        for frame in out.chunks_mut(2) {
            while self.at + 1 >= self.pending.len() {
                if !self.decode_more() {
                    break;
                }
            }
            if self.at + 1 >= self.pending.len() {
                frame.fill(0);
                continue;
            }
            let (a, b) = (self.pending[self.at], self.pending[self.at + 1]);
            let t = self.frac as f32;
            for c in 0..2 {
                let v = a[c] + (b[c] - a[c]) * t;
                frame[c] = (v.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
            }
            self.frac += step;
            let whole = self.frac.floor();
            self.at += whole as usize;
            self.frac -= whole;
            made += 1;
        }
        made
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A WAV file of a sine at `rate`, `secs` long, in `channels`.
    pub(crate) fn wav(path: &Path, rate: u32, channels: u16, secs: f32) {
        let frames = (rate as f32 * secs) as u32;
        let data_len = frames * channels as u32 * 2;
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data_len).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&channels.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * channels as u32 * 2).to_le_bytes());
        b.extend_from_slice(&(channels * 2).to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&data_len.to_le_bytes());
        for n in 0..frames {
            let v =
                ((n as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 12_000.0) as i16;
            for _ in 0..channels {
                b.extend_from_slice(&v.to_le_bytes());
            }
        }
        std::fs::write(path, b).unwrap();
    }

    #[test]
    fn songs_at_any_rate_and_in_mono_come_out_in_stereo_at_the_wanted_rate() {
        let d = tempfile::tempdir().unwrap();
        for (rate, channels) in [(22_050, 1), (44_100, 2), (96_000, 2)] {
            let path = d.path().join(format!("{rate}.wav"));
            wav(&path, rate, channels, 1.0);
            let mut song = Song::open(&path, 48_000).unwrap();
            let mut out = vec![0i16; 2 * 48_000 * 2];
            let made = song.fill(&mut out);
            assert!((47_990..=48_000).contains(&made), "{rate}: {made}");
            assert!(song.ended());
            assert_eq!(out[100], out[101]);
            assert!(out[..2 * made].iter().any(|v| v.abs() > 8_000));
            assert!(out[2 * made..].iter().all(|v| *v == 0));
        }
    }

    #[test]
    fn a_file_that_is_not_music_says_so() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("junk.mp3");
        std::fs::write(&path, b"not music at all").unwrap();
        assert!(Song::open(&path, 48_000).is_err());
    }
}
