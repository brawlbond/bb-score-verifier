//! Commit-reveal scheme for round seeds.
//!
//! The server generates a random seed before each round and publishes a SHA-256
//! commitment. The commitment binds the seed to a specific `(round_id, player_addr)`
//! pair, preventing the server from swapping seeds after the game ends.
//!
//! # Flow
//! 1. Server: `seed = RoundSeed::generate(random_bytes)`
//! 2. Server: `commitment = commit(&seed, round_id, player_addr)` → send to client
//! 3. *game runs*
//! 4. Server: reveal `seed` → client can verify the commitment
//! 5. Server: replay with revealed seed → sign score

use sha2::{Digest, Sha256};

/// A 32-byte random seed for a single game round.
///
/// Must be generated server-side and kept secret until after the game ends.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct RoundSeed(pub [u8; 32]);

impl RoundSeed {
    /// Creates a `RoundSeed` from 32 random bytes (server-generated).
    pub fn generate(rng_bytes: [u8; 32]) -> Self {
        Self(rng_bytes)
    }

    /// Returns the seed encoded as a lowercase hex string.
    pub fn as_hex(&self) -> String {
        hex::encode(self.0)
    }
}

/// A SHA-256 commitment binding a seed to `(round_id, player_addr)`.
///
/// Published by the server before the game starts. Clients can verify the
/// commitment after the seed is revealed to confirm the server did not substitute
/// a different seed post-game.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct Commitment(pub [u8; 32]);

impl Commitment {
    /// Returns the commitment encoded as a lowercase hex string.
    pub fn as_hex(&self) -> String {
        hex::encode(self.0)
    }
}

/// Computes `SHA-256(seed_bytes || len(round_id) || round_id_bytes || len(player_addr) || player_addr_bytes)`.
///
/// The domain separator structure ensures commitments from different rounds or
/// players cannot be confused with one another.
pub fn commit(seed: &RoundSeed, round_id: &str, player_addr: &str) -> Commitment {
    let mut hasher = Sha256::new();
    hasher.update(seed.0);
    // Length-prefix each field to prevent second-preimage via field-boundary ambiguity:
    // without prefixes, (round_id="ar", player_addr="b") and
    // (round_id="a", player_addr="rb") would hash identically.
    hasher.update((round_id.len() as u32).to_be_bytes());
    hasher.update(round_id.as_bytes());
    hasher.update((player_addr.len() as u32).to_be_bytes());
    hasher.update(player_addr.as_bytes());
    let result: [u8; 32] = hasher.finalize().into();
    Commitment(result)
}

/// Returns `true` when `commitment` matches `commit(seed, round_id, player_addr)`.
///
/// Uses a constant-time byte comparison to prevent timing oracle attacks: if this
/// function were ever called on a timed HTTP path, early-exit comparison would leak
/// how many leading bytes of a forged commitment are correct.
pub fn verify_commitment(
    commitment: &Commitment,
    seed: &RoundSeed,
    round_id: &str,
    player_addr: &str,
) -> bool {
    let expected = commit(seed, round_id, player_addr);
    // XOR-fold over all 32 bytes — the result is 0 iff the arrays are identical.
    // This runs in constant time regardless of content (no short-circuit branches).
    let diff = commitment.0.iter().zip(expected.0.iter()).fold(0u8, |acc, (a, b)| acc | (a ^ b));
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_seed() -> RoundSeed {
        RoundSeed([1u8; 32])
    }

    #[test]
    fn commit_verify_roundtrip() {
        let seed = dummy_seed();
        let c = commit(&seed, "round-1", "0xDEAD");
        assert!(verify_commitment(&c, &seed, "round-1", "0xDEAD"));
    }

    #[test]
    fn wrong_seed_fails() {
        let seed = dummy_seed();
        let c = commit(&seed, "round-1", "0xDEAD");
        let bad_seed = RoundSeed([2u8; 32]);
        assert!(!verify_commitment(&c, &bad_seed, "round-1", "0xDEAD"));
    }

    #[test]
    fn wrong_round_id_fails() {
        let seed = dummy_seed();
        let c = commit(&seed, "round-1", "0xDEAD");
        assert!(!verify_commitment(&c, &seed, "round-2", "0xDEAD"));
    }

    #[test]
    fn as_hex_length() {
        let seed = dummy_seed();
        let c = commit(&seed, "r", "p");
        assert_eq!(c.as_hex().len(), 64);
    }
}
