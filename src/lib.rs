//! # bb-score-verifier
//!
//! Server-authoritative browser game score verification for on-chain settlement.
//!
//! ## Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────────────┐
//! │  Server                             Client (browser)                │
//! │                                                                      │
//! │  RoundServer::new()                                                  │
//! │    → commitment ──────────────────────────────────► display          │
//! │                                                                      │
//! │  reveal_seed() ──────────────────────────────────► verify + run game│
//! │                                                                      │
//! │                          input_log ◄────────────── record events     │
//! │  verify_and_sign(log)                                                │
//! │    → SignedScore ────────────────────────────────► submit on-chain   │
//! └─────────────────────────────────────────────────────────────────────┘
//! ```
//!
//! See [`protocol`] for the high-level API and `docs/protocol.md` for the full
//! security model.

pub mod commit;
pub mod games;
pub mod input;
pub mod protocol;
pub mod replay;
pub mod rng;
pub mod signer;

// Convenience re-exports for the most commonly used types.
pub use commit::{commit as compute_commitment, verify_commitment, Commitment, RoundSeed};
pub use input::{InputEvent, InputKind, InputLog};
pub use protocol::{ProtocolError, RoundServer};
pub use replay::{replay, ReplayError, ReplayableGame};
pub use rng::Xoshiro256StarStar;
pub use signer::{ScoreSigner, SignedScore};
