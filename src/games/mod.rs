//! Built-in game implementations.
//!
//! Each module provides a concrete [`crate::replay::ReplayableGame`] that can be
//! plugged into the verification protocol. Third-party games can implement the
//! trait in their own crates without modifying this library.

pub mod reaction;

pub use reaction::ReactionGame;
