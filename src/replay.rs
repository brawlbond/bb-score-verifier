//! Deterministic replay engine.
//!
//! Any game that implements [`ReplayableGame`] can be verified by the server.
//! The server creates a fresh game instance seeded from the [`crate::commit::RoundSeed`],
//! feeds every event from the [`crate::input::InputLog`] in order, then calls
//! `finalize()` to obtain the authoritative score.

use crate::{commit::RoundSeed, input::InputLog, rng::Xoshiro256StarStar};

/// Trait that every verifiable mini-game must implement.
///
/// Implementations must be fully deterministic: given the same initial
/// `Xoshiro256StarStar` state and the same sequence of events, `finalize()` must
/// always return the same score.
pub trait ReplayableGame {
    /// The score type produced by this game.
    type Score: std::fmt::Debug + Clone + PartialOrd + serde::Serialize;

    /// Creates a new game instance, consuming entropy from `rng` to set up the
    /// initial game state (e.g. window positions, obstacle layout).
    fn new(rng: &mut Xoshiro256StarStar) -> Self;

    /// Applies a single input event to the game state.
    fn apply_event(&mut self, event: &crate::input::InputEvent);

    /// Consumes the game and returns the final score.
    fn finalize(self) -> Self::Score;
}

/// Errors that can occur during replay.
#[derive(Debug)]
pub enum ReplayError {
    /// The commitment stored on the server does not match the seed used for replay.
    SeedMismatch,
    /// The input log could not be parsed or applied.
    InvalidLog(String),
}

impl std::fmt::Display for ReplayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReplayError::SeedMismatch => write!(f, "commitment/seed mismatch"),
            ReplayError::InvalidLog(msg) => write!(f, "invalid input log: {msg}"),
        }
    }
}

impl std::error::Error for ReplayError {}

/// Replays `log` using `seed` and returns the authoritative score for game `G`.
///
/// # Type parameter
/// `G` — any type implementing [`ReplayableGame`]. The caller selects which game
/// implementation to use; this function is generic so the same engine works for
/// every game in the BrawlBond ecosystem.
///
/// # Example
/// ```rust,ignore
/// let score = replay::<ReactionGame>(&round_seed, &input_log);
/// ```
pub fn replay<G: ReplayableGame>(seed: &RoundSeed, log: &InputLog) -> G::Score {
    let mut rng = Xoshiro256StarStar::from_seed_bytes(&seed.0);
    let mut game = G::new(&mut rng);
    for event in &log.events {
        game.apply_event(event);
    }
    game.finalize()
}
