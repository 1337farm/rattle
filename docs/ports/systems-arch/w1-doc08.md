# W1-DOC08: Create `docs/TWO_ARENA_THREAD_SAFETY.md`

- **Work Package:** `WP-1` (`rattle/port/two-arena/`)
- **Primary Crate:** `rattle/port/two-arena/Cargo.toml` (pure-`std`, empty `[dependencies]`, isolated `[workspace]`, `#![forbid(unsafe_code)]`, `#![deny(missing_debug_implementations)]`, `0` `#[allow]`, `0` non-test panics)
- **Normative Anchors:** `docs/rant-self-hosting/TECHNICAL_CONTRACTS.md` §3; `antt/crates/antt-appendvec/src/{lib,index,reserve}.rs`
- **Implemented Invariants:**
  - `PersistentSessionArena` (`src/w1_i01.rs`, `src/w1_i07.rs`, `src/w1_i08.rs`): immutable chunked storage, `#[repr(align(128))] Published(AtomicUsize)` Acquire/Release publication, flat open-addressed power-of-two `Vec<u64>` packing `(occupied:1, hash_tag:31, id:32)` with pre-insert load-factor guard and seeded 8-byte word-at-a-time mixer.
  - `ObligationScratchArena` (`src/w1_i02.rs`, `src/w1_i03.rs`, `src/w1_i04.rs`): 64-byte LE `0xDEADBEEF` head/tail canary redzones, `u64` `checked_add(1)` epoch starting at `1` (poisons without wrapping on `u64::MAX`), power-of-two alignment guard, and fail-closed `TrapHook`.
  - Promotion protocol (`src/w1_i05.rs`, `src/w1_i06.rs`, `src/w1_i11.rs`): epoch check -> canary check -> bounds-checked deep-copy -> re-intern -> Release publication.
- **Verification & ABBA Telemetry:**
  - Unit/Property/Chaos/Variant/Proof gates: `20/20` PASS under `RUSTFLAGS="-D warnings"`, `--offline --locked`, `./scripts/quiet_gate.sh` (`0` bytes stdout/stderr).
  - 10-pair interleaved ABBA (`100,000` promote/reset cycles, Mid-6 trimmed): Candidate B `11.619 ms` vs Candidate A `21.663 ms` (`-46.36%`, `10/10` pair wins, Peak RSS `4.05 MB` vs `5.73 MB`, bit-identical ID checksum `3886452402087478992`).
