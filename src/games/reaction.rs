//! Reaction tap game — reference implementation of [`ReplayableGame`].
//!
//! # Rules
//! * The server generates 10 timing windows using the round seed.
//! * Each window is `(start_ms, end_ms)` where the duration is 200 ms–500 ms and
//!   windows are spaced 300 ms–800 ms apart.
//! * A `Tap` event whose `timestamp_ms` falls within an open window scores +1.
//! * Maximum possible score is 10.
//!
//! This game demonstrates how any mini-game can be integrated into the
//! `bb-score-verifier` protocol by implementing [`ReplayableGame`].

use crate::{
    input::{InputEvent, InputKind},
    replay::ReplayableGame,
    rng::Xoshiro256StarStar,
};

/// Number of timing windows per round.
const WINDOW_COUNT: usize = 10;

/// A timing window defined by `[start_ms, end_ms]`.
#[derive(Debug, Clone)]
struct Window {
    start_ms: u64,
    end_ms: u64,
    scored: bool,
}

/// Server-authoritative reaction tap game.
///
/// On construction the full window schedule is generated from the seed so both
/// server and client have identical game state before any events are applied.
pub struct ReactionGame {
    windows: Vec<Window>,
    score: u32,
}

impl ReplayableGame for ReactionGame {
    type Score = u32;

    /// Builds the 10-window schedule deterministically from `rng`.
    fn new(rng: &mut Xoshiro256StarStar) -> Self {
        let mut windows = Vec::with_capacity(WINDOW_COUNT);
        let mut cursor_ms: u64 = 500; // first window starts at ~500 ms

        for _ in 0..WINDOW_COUNT {
            let duration = rng.next_range(200, 501) as u64; // 200–500 ms window
            let end_ms = cursor_ms + duration;
            windows.push(Window { start_ms: cursor_ms, end_ms, scored: false });

            let gap = rng.next_range(300, 801) as u64; // 300–800 ms gap
            cursor_ms = end_ms + gap;
        }

        Self { windows, score: 0 }
    }

    /// Scores a `Tap` event that lands inside an unscored window.
    fn apply_event(&mut self, event: &InputEvent) {
        if event.kind != InputKind::Tap {
            return;
        }
        let t = event.timestamp_ms;
        for win in &mut self.windows {
            if !win.scored && t >= win.start_ms && t <= win.end_ms {
                win.scored = true;
                self.score += 1;
                break; // each tap can only score one window
            }
        }
    }

    /// Returns the number of successfully scored windows (0–10).
    fn finalize(self) -> Self::Score {
        self.score
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{commit::RoundSeed, input::InputLog, replay::replay};

    fn seed_from_u8(b: u8) -> RoundSeed {
        RoundSeed([b; 32])
    }

    #[test]
    fn perfect_score_impossible_without_correct_timing() {
        // No events → score should be 0
        let log = InputLog::new();
        let score = replay::<ReactionGame>(&seed_from_u8(1), &log);
        assert_eq!(score, 0);
    }

    #[test]
    fn replay_determinism() {
        let seed = seed_from_u8(77);
        let mut log = InputLog::new();
        // Probe: tap at 600 ms (likely inside first window)
        log.push(crate::input::InputEvent {
            timestamp_ms: 600,
            kind: InputKind::Tap,
            key: "tap".into(),
        });

        let score1 = replay::<ReactionGame>(&seed, &log);
        let score2 = replay::<ReactionGame>(&seed, &log);
        assert_eq!(score1, score2, "replay must be deterministic");
    }

    #[test]
    fn different_seed_may_differ() {
        let mut log = InputLog::new();
        log.push(crate::input::InputEvent {
            timestamp_ms: 600,
            kind: InputKind::Tap,
            key: "tap".into(),
        });
        // With different seeds the windows are at different positions;
        // scores may or may not differ, but the test ensures no panic.
        let _s1 = replay::<ReactionGame>(&seed_from_u8(1), &log);
        let _s2 = replay::<ReactionGame>(&seed_from_u8(2), &log);
    }
}
