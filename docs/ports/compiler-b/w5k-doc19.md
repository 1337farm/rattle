# W5k-DOC19: antt-matches: Document API invariants and contracts for `antt/crates/antt-matches/src/model/fixtures.rs`

- **Work Package:** WP-5k (Tier T0 — Wave T0-4)
- **Crate:** `rattle/port/antt-matches` (pure-std, empty `[dependencies]`, isolated `[workspace]`, `#![forbid(unsafe_code)]`, `#![deny(missing_debug_implementations)]`, 0 `#[allow]`)
- **Verified Soundness Invariants:** Copied-vs-uncopied Tally, has_no_part vs labeled record deferral, dependent-index refutation & heads::invertible guards, direct-only absurd split + HIT rotate_left(1) + sticky Stop, hard Meter step/depth limits
- **ABBA Benchmark Telemetry:** WP5K-ABBA-01: Mid-6 A=254.598ms vs B=214.601ms (-15.71%, 10/10 wins, 4.67MB RSS, exact FNV-1a parity across 64 match problems)
- **Verification Gate:** `./scripts/quiet_gate.sh env RUSTFLAGS="-D warnings" cargo test --offline --locked --quiet --manifest-path rattle/port/antt-matches/Cargo.toml` (exit 0, 0 bytes stdout/stderr)
