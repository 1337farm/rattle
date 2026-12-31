# W5f-DOC03: antt-bytes: Document edge-case failure diagnostics for `antt/crates/antt-bytes/src/checksum.rs`

- **Work Package:** WP-5f (Tier T1 — Wave T1-1)
- **Crate:** `rattle/port/antt-bytes` (pure-std, empty `[dependencies]`, isolated `[workspace]`, `#![forbid(unsafe_code)]`, `#![deny(missing_debug_implementations)]`, 0 `#[allow]`)
- **Verified Soundness Invariants:** Strict 64/128-bit LEB128 bounds & canonicality, checked usize + upfront remaining-byte bounds, complete structural wire-frame validation, table/child bounds in wire::skim, order-independent ARD2 encode_reads + trailing-byte & reserved-tag rejection
- **ABBA Benchmark Telemetry:** WP5F-ABBA-01: Mid-6 A=35.102ms vs B=12.195ms (-65.26%, 10/10 wins, 0.84MB RSS, parity 6171395294992558720)
- **Verification Gate:** `./scripts/quiet_gate.sh env RUSTFLAGS="-D warnings" cargo test --offline --locked --quiet --manifest-path rattle/port/antt-bytes/Cargo.toml` (exit 0, 0 bytes stdout/stderr)
