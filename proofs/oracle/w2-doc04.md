# W2-DOC04: Create `docs/EXTERNAL_ORACLE_THREAT_MODEL.md`

- **Work Package:** `WP-2` (`rant-oracle/`)
- **Primary Crate:** `rant-oracle/Cargo.toml` (pure-`std`, empty `[dependencies]`, isolated `[workspace]`, `#![forbid(unsafe_code)]`, `#![deny(missing_debug_implementations)]`, `0` `#[allow]`, `0` non-test panics)
- **Normative Anchors:** `docs/rant-self-hosting/TECHNICAL_CONTRACTS.md` §2; `artifacts/foundation/schemas/oracle_ipc.schema.json`
- **Implemented Invariants:**
  - Framing & Transport (`src/w2_i01.rs`, `src/w2_i02.rs`, `src/w2_i03.rs`, `src/w2_i04.rs`, `src/w2_i05.rs`): 4-byte BE length prefix in `[1, 16_777_216]` validated before allocation with 64 KiB incremental reads, `UnixStream::pair()` DDC socketpair + `0700`/`0600` non-symlink `< 104`-byte `sun_path` daemon ACLs, portable `PeerCredProvider`.
  - Strict Codec & Crypto (`src/w2_i05.rs`, `src/w2_i11.rs`, `src/w2_i14.rs`): pure-`std` FIPS 180-4 SHA-256 (NIST vectors verified), RFC 4648 §3.5 canonical Base64, strict lowercase UUIDv4, duplicate-key & lone-surrogate & trailing-garbage JSON rejection, canonical `proof_receipt_sha256` (`\n`-delimited with `"PING"` sentinel), exact 7-code fail-closed exit table (`0..6`), `<= 2` transient `EAGAIN`/`EINTR` retries.
  - Replay Protection (`src/w2_i10.rs`): Round-2 amended `FastReplayTable` (open-addressed power-of-two table + 32-byte seeded mixer + `VecDeque<(Instant, [u8; 32])>` FIFO expiry queue + backward-shift delete by key, strict reject-on-full `ERR_REPLAY_NONCE`).
- **Verification & ABBA Telemetry:**
  - Unit/Chaos/Security/Proof gates: `20/20` PASS under `RUSTFLAGS="-D warnings"`, `--offline --locked`, `./scripts/quiet_gate.sh` (`0` bytes stdout/stderr).
  - 10-pair interleaved ABBA (`200,000` replay checks, `cap=4096`, `ttl=50ms`, Mid-6 trimmed): Candidate B `10.041 ms` vs Candidate A `47.497 ms` (`-78.86%`, `10/10` pair wins, Peak RSS `6.92 MB` vs `6.89 MB`, bit-identical decision checksum `675534169162814306`).
