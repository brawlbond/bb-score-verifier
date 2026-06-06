//! Ed25519 score signing and verification.
//!
//! The server signs `(score, round_id, player_addr)` after replay. The resulting
//! [`SignedScore`] is submitted by the client to the on-chain `GameController`
//! contract, which verifies the signature against the known server public key.
//!
//! Uses ed25519-dalek v2 API (`SigningKey` / `VerifyingKey`, trait-based signing).

use ed25519_dalek::{Signer, SigningKey, VerifyingKey};

/// Holds the server's Ed25519 signing key.
///
/// Keep the signing key secret. Only the server should hold an instance of this
/// type; the corresponding [`VerifyingKey`] is published on-chain.
pub struct ScoreSigner {
    keypair: SigningKey,
}

impl ScoreSigner {
    /// Creates a `ScoreSigner` from a 32-byte Ed25519 secret scalar.
    ///
    /// Infallible: `ed25519-dalek` v2's `SigningKey::from_bytes` accepts any 32-byte input.
    pub fn from_bytes(secret_bytes: &[u8; 32]) -> Self {
        Self { keypair: SigningKey::from_bytes(secret_bytes) }
    }

    /// Returns the public [`VerifyingKey`] that should be published on-chain.
    pub fn verifying_key(&self) -> VerifyingKey {
        self.keypair.verifying_key()
    }

    /// Signs `(score, round_id, player_addr)` and returns a [`SignedScore`].
    ///
    /// The message encoding is deterministic — see [`SignedScore::message_bytes`].
    pub fn sign_score(&self, score: u64, round_id: &str, player_addr: &str) -> SignedScore {
        let msg = SignedScore::message_bytes(score, round_id, player_addr);
        let signature: ed25519_dalek::Signature = self.keypair.sign(&msg);
        SignedScore {
            score,
            round_id: round_id.to_owned(),
            player_addr: player_addr.to_owned(),
            signature: hex::encode(signature.to_bytes()),
        }
    }
}

/// A score value that has been cryptographically signed by the server.
///
/// Submitted by the client to the on-chain `GameController` contract.
/// The contract decodes `signature` and verifies it against the registered server
/// public key before accepting the score.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SignedScore {
    /// The authoritative score computed by server-side replay.
    pub score: u64,
    /// Identifies the game round.
    pub round_id: String,
    /// The player's blockchain address (used as domain separator in the message).
    pub player_addr: String,
    /// Hex-encoded 64-byte Ed25519 signature over [`SignedScore::message_bytes`].
    pub signature: String,
}

impl SignedScore {
    /// Verifies the signature against `verifying_key`.
    ///
    /// Returns `true` only when the signature was produced by the matching
    /// [`SigningKey`] over the exact same `(score, round_id, player_addr)` triple.
    pub fn verify(&self, verifying_key: &VerifyingKey) -> bool {
        let msg = Self::message_bytes(self.score, &self.round_id, &self.player_addr);
        let Ok(sig_bytes) = hex::decode(&self.signature) else {
            return false;
        };
        let Ok(sig_arr): Result<[u8; 64], _> = sig_bytes.try_into() else {
            return false;
        };
        let sig = ed25519_dalek::Signature::from_bytes(&sig_arr);
        verifying_key.verify_strict(&msg, &sig).is_ok()
    }

    /// Returns the canonical byte representation of the signed message.
    ///
    /// Encoding: `score_be (8) || len(round_id)_be (4) || round_id || len(player_addr)_be (4) || player_addr`
    ///
    /// Length-prefixed fields prevent second-preimage attacks: two different
    /// `(round_id, player_addr)` pairs cannot produce the same byte sequence.
    pub fn message_bytes(score: u64, round_id: &str, player_addr: &str) -> Vec<u8> {
        let mut msg = Vec::with_capacity(8 + 4 + round_id.len() + 4 + player_addr.len());
        msg.extend_from_slice(&score.to_be_bytes());
        msg.extend_from_slice(&(round_id.len() as u32).to_be_bytes());
        msg.extend_from_slice(round_id.as_bytes());
        msg.extend_from_slice(&(player_addr.len() as u32).to_be_bytes());
        msg.extend_from_slice(player_addr.as_bytes());
        msg
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_signer() -> ScoreSigner {
        ScoreSigner::from_bytes(&[0xABu8; 32])
    }

    #[test]
    fn sign_verify_roundtrip() {
        let signer = test_signer();
        let vk = signer.verifying_key();
        let signed = signer.sign_score(9999, "round-42", "0xCAFE");
        assert!(signed.verify(&vk));
    }

    #[test]
    fn tampered_score_fails() {
        let signer = test_signer();
        let vk = signer.verifying_key();
        let mut signed = signer.sign_score(100, "round-1", "0x1");
        signed.score = 9999; // tamper
        assert!(!signed.verify(&vk));
    }

    #[test]
    fn message_bytes_deterministic() {
        let a = SignedScore::message_bytes(42, "r", "p");
        let b = SignedScore::message_bytes(42, "r", "p");
        assert_eq!(a, b);
    }
}
