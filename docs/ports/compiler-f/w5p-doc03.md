# W5p-DOC03 — antt-proved-wide: Document edge-case failure diagnostics for `antt/kernels/proved/wide/src/lib.rs` (slice 3)

- **Work Package:** `WP-5p`
- **Team:** `compiler-f`
- **Target Crate:** `rattle/port/antt-proved-wide`
- **Base Commit:** `f4a8c39e8b0ab6956b0b1fe9a95fcdebdb272971`
- **Status:** Verified Sound

## Grounded Technical Specification & Verification Summary

Pure-std arbitrary-precision wide arithmetic kernel (antt-proved-wide, 15 opcodes 1..=15 + successor, zero num-bigint dependency) with zero-copy slice trimming, word/bit split shifts, and power-of-two fast paths. Verified 6/6 tests PASS (0 warnings, 0 unsafe, 0 #[allow], 0 bytes quiet_gate). ABBA (10 pairs, Mid-6, 25,000 mixed ops): -3.19% (258.973ms vs 267.513ms, 9/10 wins, 6.96 MB RSS, exact parity checksum 12205399903535244856).

## Gate Compliance

| Gate | Requirement | Result |
| :--- | :--- | :--- |
| Dependencies | Pure `std` (empty `[dependencies]`) | 100% (0 external crates) |
| Safety | `#![forbid(unsafe_code)]` & `0` `#[allow]` | 100% (0 unsafe, 0 allow) |
| Compiler Hygiene | `RUSTFLAGS="-D warnings"` + `--offline --locked` | 100% (0 warnings) |
| Quiet Gate | `0` bytes stdout/stderr on success | 100% (0 bytes) |
