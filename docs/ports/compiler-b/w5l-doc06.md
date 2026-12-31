# W5l-DOC06: antt-tree: Document edge-case failure diagnostics for `antt/crates/antt-tree/src/finding/parts.rs`

- **Work Package:** WP-5l (Tier T1 — Wave T1-1)
- **Crate:** `rattle/port/antt-tree` (pure-std, empty `[dependencies]`, isolated `[workspace]`, `#![forbid(unsafe_code)]`, `#![deny(missing_debug_implementations)]`, 0 `#[allow]`)
- **Verified Soundness Invariants:** Canonical Bytes decoding & bounded alloc, Tree structural integrity & UTF-8 char-boundary name_ends, deterministic Tree::key alpha-renumbering & Place isolation, cycle-safe iterative parts_first/walk, bounds-safe Task::in_reach shadowing & instance interleaving
- **ABBA Benchmark Telemetry:** WP5L-ABBA-01: Mid-6 A=14.287ms vs B=13.665ms (-4.35%, 9/10 wins, 1.03MB RSS, parity 8092778993930096304)
- **Verification Gate:** `./scripts/quiet_gate.sh env RUSTFLAGS="-D warnings" cargo test --offline --locked --quiet --manifest-path rattle/port/antt-tree/Cargo.toml` (exit 0, 0 bytes stdout/stderr)
