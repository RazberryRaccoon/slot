//! Play time: how often the running count is written to `Saves/play_log.txt`.

/// Seconds of play kept in memory before they're written: a flat battery loses at most this.
pub const FLUSH_SECS: f64 = 60.0;
