//! Integration tests for the full bb-score-verifier protocol.
//!
//! These tests exercise the end-to-end flow as well as individual subsystems.

use bb_score_verifier::{
    commit::{commit, verify_commitment, RoundSeed},
    games::ReactionGame,
    input::{InputEvent, InputKind, InputLog},
    protocol::RoundServer,
    replay::replay,
    rng::Xoshiro256StarStar,
    signer::ScoreSigner,
};

// ── helpers ─────────────────────────────────────────────────────────────────

fn dummy_seed(b: u8) -> RoundSeed {
    RoundSeed([b; 32])
}

fn tap(ms: u64) -> InputEvent {
    InputEvent { timestamp_ms: ms, kind: InputKind::Tap, key: "tap".into() }
}

fn test_signer(b: u8) -> ScoreSigner {
    ScoreSigner::from_bytes(&[b; 32])
}

// ── commit-reveal ────────────────────────────────────────────────────────────

/// Commit-reveal round trip: verification must succeed for matching data.
#[test]
fn commit_reveal_roundtrip() {
    let seed = dummy_seed(0xAA);
    let c = commit(&seed, "round-001", "0xPLAYER1");
    assert!(
        verify_commitment(&c, &seed, "round-001", "0xPLAYER1"),
        "commitment should verify with correct seed/round/player"
    );
}

/// Tampering with the seed must cause verification to fail.
#[test]
fn commit_reveal_tamper_seed() {
    let seed = dummy_seed(0xAA);
    let c = commit(&seed, "round-001", "0xPLAYER1");
    let tampered = dummy_seed(0xBB);
    assert!(
        !verify_commitment(&c, &tampered, "round-001", "0xPLAYER1"),
        "commitment should not verify with a different seed"
    );
}

/// Tampering with the round_id must cause verification to fail.
#[test]
fn commit_reveal_tamper_round_id() {
    let seed = dummy_seed(0x01);
    let c = commit(&seed, "round-A", "0xPLAYER");
    assert!(!verify_commitment(&c, &seed, "round-B", "0xPLAYER"));
}

/// Tampering with player_addr must cause verification to fail.
#[test]
fn commit_reveal_tamper_player_addr() {
    let seed = dummy_seed(0x01);
    let c = commit(&seed, "round-A", "0xPLAYER");
    assert!(!verify_commitment(&c, &seed, "round-A", "0xATTACKER"));
}

// ── Xoshiro256** determinism ─────────────────────────────────────────────────

/// Same seed must always produce the same sequence of values.
#[test]
fn xoshiro_determinism() {
    let sequence = |seed: u64| {
        let mut rng = Xoshiro256StarStar::from_seed(seed);
        (0..50).map(|_| rng.next_u64()).collect::<Vec<_>>()
    };
    assert_eq!(sequence(999), sequence(999));
    assert_ne!(sequence(1), sequence(2));
}

/// f64 output stays in [0, 1).
#[test]
fn xoshiro_f64_range() {
    let mut rng = Xoshiro256StarStar::from_seed(42);
    for _ in 0..10_000 {
        let v = rng.next_f64();
        assert!(v >= 0.0 && v < 1.0, "f64 out of range: {v}");
    }
}

// ── ReactionGame replay determinism ─────────────────────────────────────────

/// Same seed + same inputs → same score, no matter how many times replayed.
#[test]
fn reaction_game_replay_determinism() {
    let seed = dummy_seed(0x55);
    let mut log = InputLog::new();
    // Apply taps across a broad range to hit some windows.
    for ms in (400u64..=8000).step_by(300) {
        log.push(tap(ms));
    }

    let score1 = replay::<ReactionGame>(&seed, &log);
    let score2 = replay::<ReactionGame>(&seed, &log);
    let score3 = replay::<ReactionGame>(&seed, &log);
    assert_eq!(score1, score2, "scores should be identical on re-replay");
    assert_eq!(score2, score3, "scores should be identical on re-replay");
}

/// Different inputs on the same seed produce different scores (sanity check).
#[test]
fn reaction_game_different_inputs_differ() {
    let seed = dummy_seed(0x55);

    let log_empty = InputLog::new();
    let mut log_full = InputLog::new();
    for ms in (400u64..=8000).step_by(200) {
        log_full.push(tap(ms));
    }

    let score_empty = replay::<ReactionGame>(&seed, &log_empty);
    let score_full = replay::<ReactionGame>(&seed, &log_full);
    // With no taps, score must be 0; with many taps it should be higher.
    assert_eq!(score_empty, 0);
    assert!(score_full > 0, "expected at least one successful tap");
}

// ── ScoreSigner round trip ───────────────────────────────────────────────────

/// Sign and verify with the matching key must succeed.
#[test]
fn score_signer_sign_verify_roundtrip() {
    let signer = test_signer(0xDE);
    let vk = signer.verifying_key();
    let signed = signer.sign_score(42, "round-X", "0xALICE");
    assert!(signed.verify(&vk), "valid signature should verify");
}

/// Modifying the score after signing must invalidate the signature.
#[test]
fn score_signer_tampered_score_fails() {
    let signer = test_signer(0xDE);
    let vk = signer.verifying_key();
    let mut signed = signer.sign_score(100, "round-X", "0xALICE");
    signed.score = 9999; // forge
    assert!(!signed.verify(&vk), "tampered score should not verify");
}

/// Modifying the player_addr after signing must invalidate the signature.
#[test]
fn score_signer_tampered_player_fails() {
    let signer = test_signer(0xDE);
    let vk = signer.verifying_key();
    let mut signed = signer.sign_score(50, "round-Y", "0xBOB");
    signed.player_addr = "0xEVIL".to_owned();
    assert!(!signed.verify(&vk), "tampered player_addr should not verify");
}

/// Verifying with the wrong public key must fail.
#[test]
fn score_signer_wrong_key_fails() {
    let signer_a = test_signer(0x01);
    let signer_b = test_signer(0x02);
    let signed = signer_a.sign_score(77, "round-Z", "0xCHARLIE");
    assert!(
        !signed.verify(&signer_b.verifying_key()),
        "signature from key A should not verify with key B"
    );
}

// ── Full protocol flow ───────────────────────────────────────────────────────

/// End-to-end: RoundServer::new → commitment → reveal → verify_and_sign →
/// SignedScore::verify.
#[test]
fn full_protocol_flow() {
    let rng_bytes = [0xCAu8; 32];
    let signer = test_signer(0xFF);

    // Step 1: server creates round, publishes commitment.
    let server = RoundServer::new("round-final", "0xHERO", rng_bytes);
    let commitment_hex = server.commitment().as_hex();
    assert_eq!(commitment_hex.len(), 64, "commitment should be 32 bytes hex");

    // Step 2: client verifies commitment against revealed seed.
    let revealed_seed = server.reveal_seed();
    assert!(
        verify_commitment(server.commitment(), revealed_seed, "round-final", "0xHERO"),
        "client-side commitment verification must pass"
    );

    // Step 3: client submits input log; server replays and signs.
    let mut log = InputLog::new();
    for ms in (400u64..=7000).step_by(250) {
        log.push(tap(ms));
    }
    log.duration_ms = 10_000;

    let signed = server
        .verify_and_sign::<ReactionGame>(&log, &signer)
        .expect("verify_and_sign should succeed");

    assert_eq!(signed.round_id, "round-final");
    assert_eq!(signed.player_addr, "0xHERO");

    // Step 4: on-chain contract (simulated) verifies the signature.
    assert!(
        signed.verify(&signer.verifying_key()),
        "on-chain signature verification must pass"
    );
}

/// Full protocol is deterministic: running twice with identical inputs yields
/// the same signed score (same bytes → same signature, since Ed25519 is
/// deterministic per RFC 8032).
#[test]
fn full_protocol_determinism() {
    let signer = test_signer(0xAB);
    let mut log = InputLog::new();
    log.push(tap(600));
    log.push(tap(1500));

    let server1 = RoundServer::new("det-round", "0xDET", [0x77u8; 32]);
    let signed1 = server1.verify_and_sign::<ReactionGame>(&log, &signer).unwrap();

    let server2 = RoundServer::new("det-round", "0xDET", [0x77u8; 32]);
    let signed2 = server2.verify_and_sign::<ReactionGame>(&log, &signer).unwrap();

    assert_eq!(signed1.score, signed2.score);
    assert_eq!(signed1.signature, signed2.signature);
}
