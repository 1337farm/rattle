# W5a-DOC22: antt-elab: Document API invariants and contracts for `antt/crates/antt-elab/src/elab/forms/grind/told.rs`

- **Work Package:** `WP-5a` (`rattle/port/antt-elab/`, Tier `T5`, Team `compiler-c`)
- **Base Commit:** `431708d29eef55fe7bf6b5570280334550463560`
- **Hard Gates:** `#![forbid(unsafe_code)]`, `#![deny(missing_debug_implementations)]`, empty `[dependencies]`, `0` `#[allow]`, `0` bytes stdout/stderr via `./scripts/quiet_gate.sh` (`5/5` unit tests PASS).
- **Verifier Invariants Enforced:**
  1. Atomic cache write & failure cleanup (`create_new(true)` sibling `.tmp.<pid>.<hex>`, `write_all`, `rename`, cleanup on error).
  2. Exhaustive read, table, and ordering validity on reuse (`ArtifactHeader::valid_for`, `ReadsSection::Complete`, `DefBody::Withheld` treated as missing).
  3. Trusted-admission containment, `"{module}."` prefix isolation, `read_back_with` round-trip verification, exact `holes`/`axioms` bodyless matching, and `took_on_trust` recording.
  4. Build-identity binding (`FORMAT = "ATR4"`, `VERSION = 4`, `SOURCE_STAMP`, unique `unidentified-<pid>-<nanos>-<seq>` fallback) and distinct non-cryptographic `FxHash64` vs `SealDigest` types.
  5. Iteration-order-independent `FxMap`, sorted/deduped `stands` rows, and strictly monotonic `unfold_rank` validation.
- **ABBA Benchmark (`WP5A-ABBA-01`):** Candidate B (reusable scratch `ReadRecorder` + deterministic `FxBuildHasher` name interning) vs Candidate A (per-group `String` clone + `sort_unstable` + fresh `Vec<u8>`): Mid-6 `1.1322 ms` vs `1.2604 ms` (**`-10.17%`**, `10/10` wins, exact FNV-1a-64 parity `4648809194850427819`).
