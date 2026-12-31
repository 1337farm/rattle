# W4-DOC03: antt-terms: Document edge-case failure diagnostics for `antt/crates/antt-terms/src/data/as_stated.rs`

- **Work Package:** WP-4 (Tier T1 — Wave T1-1)
- **Crate:** `rattle/port/antt-terms` (pure-std, empty `[dependencies]`, isolated `[workspace]`, `#![forbid(unsafe_code)]`, `#![deny(missing_debug_implementations)]`, 0 `#[allow]`)
- **Verified Soundness Invariants:** Non-wrapping De Bruijn arithmetic + RecTy/Rec shift, DAG acyclicity + SCRATCH=1<<30 isolation, saturated max-plus Level normal form, published::Items visibility & owing withholding, length-framed FixedHasher + StackBudget + iterative fold_cof_by_loop
- **ABBA Benchmark Telemetry:** WP4-ABBA-01: Mid-6 A=17.102ms vs B=16.518ms (-3.41%, 10/10 wins, 1.76MB RSS, parity 730332584264483442)
- **Verification Gate:** `./scripts/quiet_gate.sh env RUSTFLAGS="-D warnings" cargo test --offline --locked --quiet --manifest-path rattle/port/antt-terms/Cargo.toml` (exit 0, 0 bytes stdout/stderr)
