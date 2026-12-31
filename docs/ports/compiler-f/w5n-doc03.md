# W5n-DOC03: antt-proved-kernel: Document edge-case failure diagnostics for `antt/kernels/proved/kernel/src/advice/code.rs`

- **Work Package:** WP-5n (Tier T1 — Wave T1-2)
- **Crate:** `rattle/port/antt-proved-kernel` (pure-std, empty `[dependencies]`, isolated `[workspace]`, `#![forbid(unsafe_code)]`, `#![deny(missing_debug_implementations)]`, 0 `#[allow]`)
- **Verified Soundness Invariants:** Non-wrapping universe level arithmetic, monotonic non-wrapping gas budget, context & draft-stage memo isolation, non-bypassable height acyclicity & trusted-bit discipline + strict bytecode validation, kernel re-verification of untrusted advice outputs
- **ABBA Benchmark Telemetry:** WP5N-ABBA-01: Mid-6 A=3.730ms vs B=2.795ms (-25.09%, 10/10 wins, 0.54MB RSS, parity 6853989594100574335)
- **Verification Gate:** `./scripts/quiet_gate.sh env RUSTFLAGS="-D warnings" cargo test --offline --locked --quiet --manifest-path rattle/port/antt-proved-kernel/Cargo.toml` (exit 0, 0 bytes stdout/stderr)
