//! High-level server-side protocol orchestration.
//!
//! [`RoundServer`] manages the full lifecycle of a single game round from the
//! server's perspective: seed generation, commitment, seed reveal, replay, and
//! signing. Clients interact with the server's HTTP API; this module encodes the
//! correct ordering of those operations.

use crate::{
    commit::{commit, verify_commitment, Commitment, RoundSeed},
    input::InputLog,
    replay::{replay, ReplayableGame},
    signer::{ScoreSigner, SignedScore},
};

/// Errors that can occur during the server-side protocol execution.
#[derive(Debug)]
pub enum ProtocolError {
    /// The stored commitment does not match `commit(seed, round_id, player_addr)`.
    ///
    /// This should never happen in normal operation; it indicates a programming
    /// error or memory corruption on the server.
    CommitmentMismatch,
    /// The input log could not be applied to produce a valid score.
    ReplayFailed(String),
    /// Score signing failed (e.g. invalid key material).
    SigningFailed,
}

impl std::fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProtocolError::CommitmentMismatch => write!(f, "commitment/seed mismatch"),
            ProtocolError::ReplayFailed(msg) => write!(f, "replay failed: {msg}"),
            ProtocolError::SigningFailed => write!(f, "signing failed"),
        }
    }
}

impl std::error::Error for ProtocolError {}

/// Full server-side round lifecycle manager.
///
/// # Typical usage
/// ```rust,ignore
/// // Step 1 — before game starts
/// let server = RoundServer::new("round-42", "0xPLAYER", random_bytes);
/// send_to_client(server.commitment().as_hex());
///
/// // Step 2 — client requests seed reveal (after game)
/// send_to_client(server.reveal_seed().as_hex());
///
/// // Step 3 — server receives input log, replays, signs
/// let signed = server.verify_and_sign(&input_log, &signer)?;
/// // Client submits `signed` to the GameController contract
/// ```
pub struct RoundServer {
    /// Unique identifier for this game round.
    pub round_id: String,
    /// The player's blockchain address.
    pub player_addr: String,
    /// The secret seed — revealed only after the game ends.
    seed: RoundSeed,
    /// The SHA-256 commitment published before the round starts.
    pub commitment: Commitment,
}

impl RoundServer {
    /// Creates a new round, generating a seed and its commitment.
    ///
    /// `rng_bytes` must come from a cryptographically secure RNG on the server
    /// (e.g. `rand_core::OsRng`). The commitment is computed immediately and can
    /// be sent to the client.
    pub fn new(
        round_id: impl Into<String>,
        player_addr: impl Into<String>,
        rng_bytes: [u8; 32],
    ) -> Self {
        let round_id = round_id.into();
        let player_addr = player_addr.into();
        let seed = RoundSeed::generate(rng_bytes);
        let commitment = commit(&seed, &round_id, &player_addr);
        Self { round_id, player_addr, seed, commitment }
    }

    /// Returns a reference to the published commitment.
    ///
    /// Send this to the client **before** the game starts.
    pub fn commitment(&self) -> &Commitment {
        &self.commitment
    }

    /// Returns the seed for the client to verify after the game ends.
    ///
    /// The client can call [`crate::commit::verify_commitment`] to confirm the
    /// server did not substitute a different seed. Only call this **after** the
    /// client has submitted their input log.
    pub fn reveal_seed(&self) -> &RoundSeed {
        &self.seed
    }

    /// Verifies the stored commitment, replays the input log using game type `G`,
    /// and returns a signed score ready for on-chain submission.
    ///
    /// The caller selects the game type at the call site:
    /// ```rust,ignore
    /// server.verify_and_sign::<ReactionGame>(&log, &signer)?;
    /// server.verify_and_sign::<BrawlFlap>(&log, &signer)?;
    /// ```
    /// This prevents a wrong-game bug where a BrawlFlap score is computed by
    /// ReactionGame logic and returned as a validly-signed but incorrect value.
    ///
    /// # Errors
    /// * [`ProtocolError::CommitmentMismatch`] — internal integrity check failed.
    pub fn verify_and_sign<G>(
        &self,
        log: &InputLog,
        signer: &ScoreSigner,
    ) -> Result<SignedScore, ProtocolError>
    where
        G: ReplayableGame,
        G::Score: Into<u64>,
    {
        // Internal integrity check: commitment must still match.
        if !verify_commitment(&self.commitment, &self.seed, &self.round_id, &self.player_addr) {
            return Err(ProtocolError::CommitmentMismatch);
        }

        // Deterministic replay → authoritative score.
        let score: u64 = replay::<G>(&self.seed, log).into();

        // Sign and return.
        let signed = signer.sign_score(score, &self.round_id, &self.player_addr);
        Ok(signed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signer::ScoreSigner;

    #[test]
    fn commitment_integrity() {
        let server = RoundServer::new("r1", "0xABC", [7u8; 32]);
        let c = server.commitment();
        assert!(verify_commitment(c, server.reveal_seed(), "r1", "0xABC"));
    }

    #[test]
    fn verify_and_sign_empty_log() {
        use crate::games::ReactionGame;
        let signer = ScoreSigner::from_bytes(&[0x11u8; 32]);
        let server = RoundServer::new("r1", "0xABC", [7u8; 32]);
        let log = InputLog::new();
        let signed = server.verify_and_sign::<ReactionGame>(&log, &signer).unwrap();
        // Empty log → score 0
        assert_eq!(signed.score, 0);
        assert!(signed.verify(&signer.verifying_key()));
    }
}
