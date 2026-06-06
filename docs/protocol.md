# bb-score-verifier Protocol

## Overview

Browser games running on-chain (or settling scores on-chain) face a fundamental
trust problem: the client controls its own execution environment. Any score
computed purely in the browser can be forged by modifying JavaScript, patching
memory, or replaying fabricated input logs.

`bb-score-verifier` solves this by making the **server the sole authority over
score computation**. The client records raw inputs; the server deterministically
replays them to compute the score; and the resulting score is cryptographically
signed before being submitted on-chain. The on-chain contract only accepts scores
carrying a valid server signature.

A commit-reveal scheme prevents the server itself from retroactively choosing a
seed that favours or penalises a player.

---

## Protocol Flow

```
Server                                  Client (browser)
  │                                          │
  │  1. Generate secret seed S (32 bytes)    │
  │  2. Compute H = SHA-256(S ∥ round_id    │
  │                          ∥ player_addr) │
  │  3. Store S locally                      │
  │─────────── H (commitment) ──────────────►│
  │                                          │  4. Display commitment to player
  │                                          │  5. Server reveals S
  │◄─────────────── reveal S ───────────────►│  6. Client verifies H = SHA-256(S…)
  │                                          │
  │                                          │  7. Run game seeded with S
  │                                          │     Record all input events
  │◄────────── input_log (JSON) ─────────────│
  │                                          │
  │  8. Replay input_log with S              │
  │     → deterministic score               │
  │  9. sig = Ed25519_sign(                  │
  │       score ∥ round_id ∥ player_addr)   │
  │──── SignedScore { score, sig } ─────────►│
  │                                          │  10. Submit SignedScore on-chain
  │                                          │
  │                              ┌───────────▼───────────┐
  │                              │  GameController.sol   │
  │                              │  verify sig against   │
  │                              │  known server pubkey  │
  │                              │  → settle round       │
  │                              └───────────────────────┘
```

### Step-by-step description

1. **Seed generation** — The server generates 32 cryptographically random bytes
   `S` using `OsRng` (or equivalent). `S` is never sent to the client before
   the game ends.

2. **Commitment** — The server computes `H = SHA-256(S ∥ round_id ∥ player_addr)`
   and sends `H` to the client. This binds the seed to the specific round and
   player; the server cannot reuse a commitment for a different round.

3. **Reveal** — After the game ends and the client has submitted their input log,
   the server reveals `S`. The client (and any third party) can verify
   `H == SHA-256(S ∥ round_id ∥ player_addr)`.

4. **Replay** — The server re-runs the game deterministically using `S` as the
   RNG seed and the submitted input log as the event stream. The Xoshiro256**
   generator ensures identical output given identical seed bytes.

5. **Sign** — The server signs the message
   `score_be_bytes(8) ∥ round_id ∥ "::" ∥ player_addr` with its Ed25519 key.

6. **On-chain settlement** — The `GameController` contract verifies the Ed25519
   signature against the registered server public key and settles the round.

---

## Security Model

### Threats prevented

| Threat | Mitigation |
|--------|-----------|
| **Client forges score** | Score is computed server-side via replay; client never submits a raw score. The contract only accepts signed scores. |
| **Client submits fabricated inputs post-round** | The server replays inputs deterministically; fabricated inputs that were not physically possible during the round window produce low/zero scores. Duration and event ordering are validated by the server. |
| **Man-in-the-middle tampers with score** | Score + metadata is Ed25519-signed; any modification invalidates the signature. |
| **Server substitutes a different seed post-game** | The commitment `H = SHA-256(S ∥ round_id ∥ player_addr)` binds the seed to the round before play begins. A different seed would produce a different `H`. |
| **Replay collision across rounds** | `round_id` and `player_addr` are included in both the commitment and the signed message, preventing cross-round replay attacks. |

### Threats NOT prevented (noted explicitly)

| Threat | Notes |
|--------|-------|
| **Colluding server** | A malicious server can ignore the input log and sign any score it wishes. Mitigation requires a multi-party or decentralised oracle — out of scope for v0.1. |
| **Timing attacks on commitment comparison** | The current `verify_commitment` uses direct byte equality, not a constant-time comparison. For a public API that accepts attacker-controlled inputs this could leak information via timing. A future version should use the `subtle` crate. |
| **Client runs game with wrong seed** | If the client runs a local copy of the game with a seed different from `S`, the input log will not match the server's replay. This is caught at replay time (score mismatch), not prevented proactively. |
| **Denial of service** | A client can submit arbitrarily large input logs. The server should enforce maximum log size before replaying. |
