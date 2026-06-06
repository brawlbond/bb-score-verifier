# bb-score-verifier

**Server-authoritative browser game score verification for on-chain settlement**

Part of the [BrawlBond](https://github.com/brawlbond) open source ecosystem.

---

## The problem

Browser mini-games that settle wagers on-chain (e.g. BrawlBond's skill games)
cannot trust scores produced by the client. JavaScript runs in an environment the
player fully controls — scores can be forged, memory can be patched, and input
logs can be fabricated.

`bb-score-verifier` solves this with a three-part protocol:

1. **Deterministic replay** — the server re-runs the game from the same seed and
   the player's submitted input log. The score never comes from the client.
2. **Commit-reveal** — a SHA-256 commitment published before the game starts
   prevents the server from choosing a favourable seed after the fact.
3. **Ed25519 signing** — the replayed score is signed by the server's private key.
   The on-chain `GameController` contract verifies the signature and will only
   settle rounds with a valid server signature.

---

## Quick start

Add to your `Cargo.toml`:

```toml
[dependencies]
bb-score-verifier = { path = "../bb-score-verifier" }
```

### Server-side (Rust)

```rust
use bb_score_verifier::{RoundServer, ScoreSigner, InputLog};

// Load the server's signing key (keep this secret).
let signer = ScoreSigner::from_bytes(&secret_key_bytes)?;

// Before the round starts — send commitment to the client.
let server = RoundServer::new("round-42", "0xPlayerAddress", os_random_bytes);
let commitment_hex = server.commitment().as_hex();
// → send commitment_hex to client

// After the game — receive input log, replay, sign.
let log = InputLog::from_json(&body)?;
let signed_score = server.verify_and_sign(&log, &signer)?;
// → return signed_score as JSON to client
```

### Client-side (send to contract)

```typescript
// Received from server
const { score, round_id, player_addr, signature } = signedScore;

// Submit on-chain
await gameController.settle(roundId, score, `0x${signature}`);
```

---

## Protocol overview

See [docs/protocol.md](docs/protocol.md) for the full protocol flow, security
model, and threat analysis.

```
Server                          Client
  │── commitment ──────────────►│
  │◄──────────── input_log ─────│
  │── SignedScore ──────────────►│──► GameController.sol
```

---

## Crate structure

| Module | Purpose |
|--------|---------|
| `rng` | Xoshiro256** deterministic PRNG |
| `commit` | SHA-256 commit-reveal scheme |
| `input` | Input event recording and JSON serialization |
| `replay` | Generic deterministic replay engine |
| `signer` | Ed25519 score signing and verification |
| `protocol` | High-level `RoundServer` lifecycle |
| `games::reaction` | Reference `ReactionGame` implementation |

---

## Part of the BrawlBond ecosystem

> Part of [github.com/brawlbond](https://github.com/brawlbond) open source ecosystem.
>
> BrawlBond (`$BRAWL`) — stake-to-play skill games on Base Network.
> Website: [brawlbond.com](https://brawlbond.com)
