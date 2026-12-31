# W5m-DOC18: antt-values: Document edge-case failure diagnostics for `antt/crates/antt-values/src/globals/round.rs`

- **Work Package:** WP-5m (Tier T0 — Wave T0-4)
- **Crate:** `rattle/port/antt-values` (pure-std, empty `[dependencies]`, isolated `[workspace]`, `#![forbid(unsafe_code)]`, `#![deny(missing_debug_implementations)]`, 0 `#[allow]`)
- **Verified Soundness Invariants:** Full-stack atoms_in shadowing fix, EXACT=13 flag folding & sorted Subst, collision-safe Exact<N> with occupied flag, safe De Bruijn boundaries + explicit DeferredArg, deterministic Limit + full shallow_trial rollback
- **ABBA Benchmark Telemetry:** WP5M-ABBA-01: Mid-6 A=29.682ms vs B=18.577ms (-37.41%, 10/10 wins, 0.63MB RSS, exact FNV-1a parity 15024538170737661884)
- **Verification Gate:** `./scripts/quiet_gate.sh env RUSTFLAGS="-D warnings" cargo test --offline --locked --quiet --manifest-path rattle/port/antt-values/Cargo.toml` (exit 0, 0 bytes stdout/stderr)
