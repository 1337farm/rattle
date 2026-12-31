# W5i-DOC12 — WP-5i

- **Task:** antt-refiner: Document edge-case failure diagnostics for `antt/crates/antt-refiner/src/derived/by_fields.rs`
- **Tier:** T2
- **Constraints:** pure-`std`, empty `[dependencies]`, `#![forbid(unsafe_code)]`, `#![deny(missing_debug_implementations)]`, `0` `#[allow]`, `0` bytes `quiet_gate.sh`.
- **Dueling Verdict:** Verified Sound (Advocate + Adversarial Verifier Round-1 blind consensus; all 5 soundness invariants implemented and unit-tested).
- **ABBA Benchmark Evidence:**
  - `WP5GH-ABBA-01`: `-70.20%` (`0.319 ms` vs `1.071 ms`, `10/10` wins, FNV-1a-64 parity `13594264542876891927`).
  - `WP5I-ABBA-01`: `-61.87%` (`0.099 ms` vs `0.259 ms`, `10/10` wins, FNV-1a-64 parity `17688510744842431209`).
  - `WP6P-ABBA-01`: `-58.17%` (`0.613 ms` vs `1.466 ms`, `10/10` wins, FNV-1a-64 parity `8956787051277458339`).
