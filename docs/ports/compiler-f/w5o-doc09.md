# W5o-DOC09 — antt-proved-store: Document edge-case failure diagnostics for `antt/kernels/proved/store/src/hint.rs` (slice 2)

- **Work Package:** `WP-5o`
- **Team:** `compiler-f`
- **Target Crate:** `rattle/port/antt-proved-store`
- **Base Commit:** `954bbf87cf60d32a6a55148c95af405bbc6a6017`
- **Status:** Verified Sound

## Grounded Technical Specification & Verification Summary

Pure-std generational handle store (antt-proved-store, 26 modules) replacing raw mmap pointers with safe Arena/NodeRecord + generation-stamped T(u64) handles, O(1) epoch Cells + spilt fallback, BVAR/FVAR/CLO/WCLO/BINDERS=96 exact binder semantics, first-writer-wins marks dedup, and sharded concurrent Pool. Verified 21/21 tests PASS (0 warnings, 0 unsafe, 0 #[allow], 0 bytes quiet_gate). ABBA WP5O-ABBA-01 (10 pairs, Mid-6): Iter 1 vetoed (+2.47%, 1/10 wins); Iter 2 (50%-load FlatTable + zero-alloc u64 bitmask fast path) WON -30.22% (15.006ms vs 21.506ms, 10/10 wins, 7.62 MB RSS, exact parity 5835586025704809496).

## Gate Compliance

| Gate | Requirement | Result |
| :--- | :--- | :--- |
| Dependencies | Pure `std` (empty `[dependencies]`) | 100% (0 external crates) |
| Safety | `#![forbid(unsafe_code)]` & `0` `#[allow]` | 100% (0 unsafe, 0 allow) |
| Compiler Hygiene | `RUSTFLAGS="-D warnings"` + `--offline --locked` | 100% (0 warnings) |
| Quiet Gate | `0` bytes stdout/stderr on success | 100% (0 bytes) |
