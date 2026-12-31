# W5c-DOC06: antt-native: Document edge-case failure diagnostics for `antt/crates/antt-native/src/char.rs` (slice 2)

- **Work Package:** `WP-5c` (`rattle/port/antt-native/`, Tier `T4`, Team `compiler-e`)
- **Base Commit:** `0f61e9e62c9b4115df9b76c03cf369c0096276b8`
- **Hard Gates:** `#![forbid(unsafe_code)]`, `#![deny(missing_debug_implementations)]`, empty `[dependencies]`, `0` `#[allow]`, `0` bytes stdout/stderr via `./scripts/quiet_gate.sh` (`5/5` unit tests PASS).
- **Verifier Invariants Enforced:**
  1. Canonical little-endian `Nat` (`0 == []`, no trailing `0x00`), exact `u64` fast-path vs multi-limb parity, total division by zero (`x / 0 == []`, `x % 0 == x`), saturating `MONUS`.
  2. Pre-execution `Nat` cost gating & overflow-free `POW`/`SHIFT_LEFT` (`MAX_POWER_BITS = 1 << 30`, `0^0 == 1`, `0^huge == 0`, `1^huge == 1`, allocation-free `SHIFT_RIGHT` for `>= 2^64`).
  3. Canonical `Char` UTF-8 scalar bijection rejecting empty, multi-scalar, invalid/overlong UTF-8, surrogates `0xD800..=0xDFFF`, `>= 0x110000`, and `>= 2^64`.
  4. Byte-indexed `String` semantics (`LEN`, `COUNT`, `CHAR_AT`, `SLICE` snapping endpoints, `FIND`).
  5. O(1) `CHAR_AT`/`SLICE` UTF-8 boundary checks (at most 3 bytes per endpoint) and `Nat` shift/mask `2^k` equivalence across byte and 64-bit word boundaries.
- **ABBA Benchmark (`WP5C-ABBA-01`):** Candidate B (`Vec<u64>` limbs with `u128` widening + direct pre-sized shift) vs Candidate A (`Vec<u32>` limbs + byte-wise `u16` shift): Mid-6 `2.2113 ms` vs `3.3493 ms` (**`-33.98%`**, `10/10` wins, exact FNV-1a-64 parity `17173323516717677877`).
