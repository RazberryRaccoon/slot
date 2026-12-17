//! Notes in the log every frame that held the picture up, and which part of it did. A hiccup you
//! can feel is over before anyone can look at it; this is what tells them where it came from.

use std::time::Duration;

/// Three frames: shorter than this is hard to see.
const LONG: Duration = Duration::from_millis(50);
/// Enough to see a pattern, without filling the card.
const MOST: u32 = 200;

#[derive(Default)]
pub struct StallLog {
    said: u32,
}

impl StallLog {
    /// The line for a frame made of these parts, when it was long enough to notice.
    pub fn note(&mut self, during: &str, parts: &[(&str, Duration)]) -> Option<String> {
        let whole: Duration = parts.iter().map(|(_, took)| *took).sum();
        if whole < LONG || self.said >= MOST {
            return None;
        }
        self.said += 1;
        let each: Vec<String> = parts
            .iter()
            .map(|(name, took)| format!("{name} {:.0}", took.as_secs_f64() * 1e3))
            .collect();
        Some(format!(
            "slot: stall: {:.0} ms during {during} ({})",
            whole.as_secs_f64() * 1e3,
            each.join(", ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn only_a_long_frame_is_noted_and_never_without_end() {
        let mut log = StallLog::default();
        assert_eq!(
            log.note("play", &[("update", ms(4)), ("swap", ms(12))]),
            None
        );
        assert_eq!(
            log.note("play", &[("update", ms(380)), ("swap", ms(12))]),
            Some("slot: stall: 392 ms during play (update 380, swap 12)".into())
        );
        let said = (0..1000)
            .filter(|_| log.note("play", &[("update", ms(60))]).is_some())
            .count();
        assert_eq!(said as u32, MOST - 1);
    }
}
