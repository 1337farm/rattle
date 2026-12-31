# Rant Self-Hosting Technical Contracts (Primary-Source Grounded)

**Status:** Authoritative — Normative Technical Specification (v1.0.0)  
**Pinned Codebase:** `1337farm/rattle@feat/wasm-target` (`ad5c4ffbce4b62885369ac06bec749fd464c49c0`)

---

## 1. Exact Bootstrap & `$image` FFI Seam (`rattle/bootstrap/`)

Verified directly against `rattle/bootstrap/steps.sh`, `rattle/bootstrap.sh`, `rattle/bootstrap/image/`, and `rattle/bootstrap/recheck/`.

### 1.1 Compilation Target, Manifest & Supply-Chain Gate
- **Target triple:** `x86_64-unknown-linux-musl` (`rattle/bootstrap/steps.sh:15`).
- **Workspace & output:** `workspace=build/cargo/image` (`:16`), `image=build/cargo/x86_64-unknown-linux-musl/release/image` (`:17`).
- **Manifest (`rattle/bootstrap/image/Cargo.toml:1-38`):**
  - `cargo-features = ["trim-paths"]` (`:7`), `edition = "2024"` (`:11`), `[lib] path = "facade/src/lib.rs"` (`:13-14`), `[[bin]] name = "image" path = "main.rs"` (`:16-18`).
  - **6 direct `antt-*` dependencies at lines `21–26`** (line 20 is `[dependencies]`): `antt-elab`, `antt-meter`, `antt-native`, `antt-process-sys`, `antt-terms`, `antt-text`.
  - `[profile.release]` (`:31-37`): `lto = "fat"`, `codegen-units = 1`, `trim-paths = "all"`, **`overflow-checks = true`**, **`package.antt-appendvec.debug-assertions = true`**.
- **Lockfile supply-chain gate:** `require_same_crates` (`rattle/bootstrap/steps.sh:48-51`) fails if Cargo adds any `source` or `checksum` line absent from `../antt/Cargo.lock`.
- **Plain-file gate:** `require_plain_files` (`steps.sh:145-150, 225-226`) enforces `-f` and `! -L` on `build/stage2/{antt.shims,rattle.imports}`.

### 1.2 Exact FFI Seam & Undisclosed `for-antt` Allocator/Memory TCB
- **Glue (`rattle/bootstrap/image/main.rs`, 19 lines):** `#![no_main]`, `mod allocator;`, `mod memory;`, `#[path = "antt.shims"] mod shims;`, `#[link(name = "rattle.imports", kind = "static", modifiers = "+verbatim")] unsafe extern "C" {}`, `#[global_allocator] static ALLOCATOR: allocator::Allocator = allocator::Allocator;`.
- **Backend ELF sections:** `.rattle.imports` (`rattle/compiler/backend/abi/ffi/hosted/src/table.rt:18`) and `.rela.rattle.imports` (`:275`).
- **`for-antt` `mimalloc` shim (`rattle/bootstrap/steps.sh:59`):** `build_antt` patches `crates-io.mimalloc` to `rattle/bootstrap/image/for-antt` (`for-antt/lib.rs:6-12`), which wraps:
  - `rattle/bootstrap/image/allocator.rs` (`397` lines): size classes up to `1 MiB`, `64 KiB`–`64 MiB` spans, raw `extern "C"` `mmap` + `madvise(MADV_DONTNEED)`.
  - `rattle/bootstrap/image/memory.rs` (`253` lines): `#[unsafe(no_mangle)] pub unsafe extern "C"` `memcpy`, `memmove`, `memset`, `memcmp`, `bcmp` using SSE2/SSSE3 intrinsics, inline `asm!("")`, and `rep movsb`/`rep stosb` (`LONG = 2048`). Explicitly trusted by AnTT's kernel (`memory.rs:11`).
- **Stage-1 Sandbox Escape Mitigation (`rattle/bootstrap/recheck/README.md:28`):** Cargo runs outside the sandbox on stage-1-generated `antt.shims` and `rattle.imports`. Before Cargo consumes them, `WP-6`/`WP-7` MUST run a strict schema/allowlist sanitizer + SHA-256 pin verifying no arbitrary host file paths or `include_bytes!`/`include_str!`/`#[path]` escapes exist in `antt.shims`.

### 1.3 `recheck.sh` Kernel Gate & Memory Reality
- `rattle/bootstrap/recheck/recheck.sh:39` defaults to `--kernel "${KERNEL:-new}"` (which **skips** `proved`). **Mandatory gate:** every release/fixpoint recheck MUST set **`KERNEL=both`** (`recheck/README.md:15`).
- `recheck.sh:164` enforces zero axioms used on the final listing: `[ "$(grep -c "^-- it rests on .*; axioms: none$" final.listing)" = 2 ]`.
- `recheck.sh:26` sets `--memory-limit 256GiB` and `recheck/README.md:40` notes ~33 GB RAM (~41 GB with `KERNEL=both`) for the final step — Foundation profiling (`F-M02..15`) MUST document empirical RSS vs. any `≤2 GB` target before locking WP-1 budgets.

---

## 2. Normative IPC Wire Specification, Exit-Code Table & DDC Oracle Flow

Supersedes all earlier named-socket / PID-auth sketches in `MASTER_PLAN` §10 and `FOUNDATION_PHASE_PLAN` §3.

### 2.1 Transport & Framing
- **Authoritative DDC channel:** Parent-spawned anonymous `socketpair(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0)` (client = fd `3` in untrusted Rant; server = fd `3` in pinned upstream Rust `judge` oracle compiled outside Rant).
- **Optional local daemon ACL:** `0600` Unix socket inside a `0700` directory (`$XDG_RUNTIME_DIR` or `mkdtemp`) with `SO_PEERCRED.uid == geteuid()` used **solely** for local UID access control — **never** as binary attestation or anti-trusting-trust defense.
- **Framing:** `[u32_be length][UTF-8 canonical JSON payload]`. Valid range: `1 <= length <= 16_777_216` (`16 MiB`). Length `0` or `> 16 MiB` -> immediate `ERR_FRAME_INVALID`, close fd, exit `2`.

### 2.2 Normative Request Envelope (`Client -> Oracle`)
```json
{
  "version": 1,
  "request_id": "<128-bit lowercase hex UUIDv4>",
  "nonce": "<256-bit CSPRNG lowercase hex>",
  "type": "VERIFY",
  "timeout_ms": 30000,
  "payload_sha256": "<64-char lowercase hex SHA-256 of canonical obligation bytes>",
  "obligation": "<base64-encoded canonical proof artifact or obligation>"
}
```
- `type` enum: `"VERIFY" | "PING"`. (`payload_sha256` and `obligation` omitted/`null` only for `"PING"`.)
- `timeout_ms` MUST be within `[100, 300000]`; oracle enforces `min(request.timeout_ms, harness_cap_ms)`.
- `nonce` is checked against a fixed-capacity replay table with TTL and **strict reject-on-full** (`ERR_REPLAY_NONCE` / exit `4`; never evict active nonces).

### 2.3 Normative Response Envelope (`Oracle -> Client`)
```json
{
  "version": 1,
  "request_id": "<echoed request_id>",
  "nonce": "<echoed nonce>",
  "verdict": "ADMITTED",
  "error_code": null,
  "reason": null,
  "proof_receipt_sha256": "<64-char lowercase hex SHA-256 of (request_id + '\n' + nonce + '\n' + (payload_sha256 or 'PING') + '\n' + verdict + '\n' + oracle_binary_sha256)>",
  "oracle_binary_sha256": "<64-char lowercase hex SHA-256 of pinned Rust judge binary>"
}
```
- `verdict` enum: `"ADMITTED" | "REJECTED" | "ERROR"`.
- `error_code` enum: `null | "ERR_VERSION" | "ERR_FRAME_INVALID" | "ERR_JSON_INVALID" | "ERR_AUTH_UID" | "ERR_REPLAY_NONCE" | "ERR_HASH_MISMATCH" | "ERR_TIMEOUT" | "ERR_ORACLE_INTERNAL" | "ERR_RECEIPT_INVALID"`.
- **Strict Fail-Closed Invariant:** Client and parent harness MUST reject any response with `version != 1`, mismatched `request_id`/`nonce`, mismatched `oracle_binary_sha256`, invalid `proof_receipt_sha256`, or `verdict != "ADMITTED"`.

### 2.4 Exact Process Exit-Code Table (All Non-Zero Fail-Closed)

| Exit Code | Symbolic Name | Meaning | Retry Policy |
|---:|---|---|---|
| `0` | `OK_ADMITTED` | All obligations `ADMITTED` with verified receipt & binary hash (`0` bytes stdout/stderr) | N/A (pass) |
| `1` | `EXIT_REJECTED` | Oracle returned `verdict: "REJECTED"` | `0` retries |
| `2` | `EXIT_FRAMING` | Bad length prefix, truncated frame, invalid UTF-8/JSON, `version != 1` | `0` retries |
| `3` | `EXIT_AUTH_FAILED` | `SO_PEERCRED` UID mismatch or `oracle_binary_sha256` mismatch | `0` retries |
| `4` | `EXIT_REPLAY_OR_HASH` | Nonce replay, nonce table full, `payload_sha256` or `proof_receipt_sha256` mismatch | `0` retries |
| `5` | `EXIT_TIMEOUT` | `timeout_ms` out of bounds or exceeded (parent sends `SIGKILL` + reaps child) | `0` retries |
| `6` | `EXIT_ORACLE_ERROR` | `verdict: "ERROR"`, early EOF, crash, or transient `EAGAIN`/`EINTR` | `<= 2` retries on `EAGAIN`/`EINTR` only; `0` on crash/EOF |

---

## 3. Exact Two-Arena Memory Model & 11-Item `TCB_AXIOMS` Registry

### 3.1 Verified `antt-appendvec` Primitives (`antt/crates/antt-appendvec/src/`)
- `#[repr(align(128))] struct Published(AtomicUsize);` (`lib.rs:39-40`): writer publishes via `Ordering::Release` (`lib.rs:296`), readers load via `Ordering::Acquire` (`lib.rs:122`).
- `Region::reserve` (`reserve.rs:16, 145-217`): `PROT_NONE` lazy virtual reservation committed in `64 MiB` (`64 << 20`) chunks via `mprotect(PROT_READ | PROT_WRITE)`, unmapped on `Drop` via `munmap` (`:220-228`).
- `AtomicIndex` (`index.rs:24-26, 197-199`): packs `(occupied:1, hash_tag:31, id:32)` into `AtomicU64` (`max 2,147,483,647` entries, `reserve.rs:77`).
- **New WP-1 Two-Arena Additions:**
  1. `PersistentSessionArena`: long-lived interned module/declaration terms; concurrent promotion uses atomic CAS / sharded-lock deduplicated re-interning with Acquire/Release on `Published(AtomicUsize)`.
  2. `ObligationScratchArena`: reset between obligations with **`arena_epoch: u64`** incremented via `checked_add(1)` (traps/aborts on overflow — never wraps). Every scratch handle carries its creation `u64` epoch; cross-epoch access traps unconditionally; bounded by 64-byte little-endian `0xDEADBEEF` (`[0xEF, 0xBE, 0xAD, 0xDE]` x 16) head and tail canary redzones verified on `resolve()`, `reset()`, and `promote()`.

### 3.2 Audited `TCB_AXIOMS` Registry (11 Axioms Outside AnTT Kernel Proofs)

| Axiom ID | Scope & Primary Source | Trusted Property |
|---|---|---|
| `AX_MMAP_RESERVE` | `antt-appendvec/src/reserve.rs:154-170` | `mmap(PROT_NONE, MAP_PRIVATE\|MAP_ANONYMOUS)` returns fresh, disjoint, page-aligned virtual range or `MAP_FAILED` |
| `AX_MPROTECT_COMMIT` | `antt-appendvec/src/reserve.rs:204-213` | `mprotect(PROT_READ\|PROT_WRITE)` commits zero-initialized pages without altering prior committed bytes |
| `AX_MUNMAP_DROP` | `antt-appendvec/src/reserve.rs:220-228` | `munmap` releases reservation once after final `Arc` drop |
| `AX_RLIMIT_AS` | `antt-appendvec/src/reserve.rs:102,232` | `getrlimit(RLIMIT_AS)` and `sysconf(_SC_PAGESIZE)` return truthful OS limits |
| `AX_ATOMIC_ACQ_REL` | `antt-appendvec/src/lib.rs:122,296`; `index.rs:131,136,161,173` | Release/Acquire atomic ordering establishes happens-before visibility for published slots |
| `AX_SEND_SYNC_UNIQUE_WRITER` | `antt-appendvec/src/lib.rs:55,64,67,179,338` | Non-`Clone` `Writer<T>` uniqueness + `PhantomData<fn(T)->T>` invariance |
| `AX_BOOT_ALLOCATOR` | `rattle/bootstrap/image/allocator.rs:113-164,332-397` | Custom `GlobalAlloc` (`mmap`/`madvise(MADV_DONTNEED)`) returns disjoint, aligned heap blocks |
| `AX_BOOT_MEMORY_OPS` | `rattle/bootstrap/image/memory.rs:11,114-249` | Trusted `extern "C"` SSE/inline-asm `memcpy`, `memmove`, `memset`, `memcmp`, `bcmp` |
| `AX_SHA_NI_EQUIV` | `antt-appendvec/src/sha_ni.rs:18-23` | Runtime-detected SHA-NI compression matches FIPS 180-4 (non-kernel use) |
| `AX_HOST_TOOLCHAIN_RECHECK` | `rattle/bootstrap/steps.sh`, `recheck/recheck.sh:39,164` | Host `rustc`/LLVM/musl/Linux ABI, `antt-core`, `KERNEL=both` + `axioms: none` final listing gate |
| `AX_DDC_ORACLE_EXEC` | `rant-oracle/` + parent harness | OS process isolation (`socketpair`, `SO_PEERCRED`), SHA-256 collision resistance, pinned Rust `judge` binary hash |

---

## 4. Normative `tools/rattle-testkit/` Pure-`std` Contracts

`tools/rattle-testkit/` is a standalone pure-`std` crate (`[dependencies]` empty; strictly outside `tools/rattle-build/Cargo.toml` and `antt/Cargo.lock`). Every WP test harness implements the following compilable Rust (`--edition=2021`, `-D warnings`) contracts:

```rust
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestOutcome {
    Pass,
    Failure { iteration: usize, detail: String },
    Crash { iteration: usize, input_len: usize },
}

pub struct PropertyTest<T> {
    pub name: &'static str,
    pub iterations: usize,
    pub generator: fn(usize) -> T,
    pub check: fn(&T) -> bool,
}

impl<T: std::fmt::Debug> PropertyTest<T> {
    pub fn run(&self) -> TestOutcome {
        for i in 0..self.iterations {
            let input = (self.generator)(i);
            if !(self.check)(&input) {
                return TestOutcome::Failure {
                    iteration: i,
                    detail: format!("{}:{:?}", self.name, input),
                };
            }
        }
        TestOutcome::Pass
    }
}

pub struct Fuzzer {
    pub iterations: usize,
    pub target: fn(&[u8]),
}

impl Fuzzer {
    pub fn run(&self, seed: &[u8]) -> TestOutcome {
        for i in 0..self.iterations {
            let mutated = Self::mutate(seed, i);
            let target = self.target;
            let res = catch_unwind(AssertUnwindSafe(|| target(&mutated)));
            if res.is_err() {
                return TestOutcome::Crash {
                    iteration: i,
                    input_len: mutated.len(),
                };
            }
        }
        TestOutcome::Pass
    }

    pub fn mutate(seed: &[u8], iter: usize) -> Vec<u8> {
        let mut buf = seed.to_vec();
        if buf.is_empty() {
            buf.push((iter & 0xff) as u8);
        } else {
            let idx = iter % buf.len();
            buf[idx] ^= ((iter.wrapping_mul(31).wrapping_add(1)) & 0xff) as u8;
        }
        buf
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FaultKind {
    IpcDisconnect,
    TimeoutExpired,
    OutOfMemory,
    TruncatedFrame,
    BadDigest,
    EpochMismatch,
}

#[derive(Default)]
pub struct FaultRegistry {
    active: BTreeMap<FaultKind, bool>,
}

impl FaultRegistry {
    pub fn inject(&mut self, fault: FaultKind) {
        self.active.insert(fault, true);
    }

    pub fn clear(&mut self, fault: FaultKind) {
        self.active.insert(fault, false);
    }

    pub fn is_active(&self, fault: FaultKind) -> bool {
        self.active.get(&fault).copied().unwrap_or(false)
    }
}

pub struct VariantCase {
    pub id: &'static str,
    pub run: fn() -> bool,
}

pub struct VariantSuite {
    pub cases: Vec<VariantCase>,
}

impl VariantSuite {
    pub fn run_all(&self) -> (usize, usize) {
        let passed = self.cases.iter().filter(|c| (c.run)()).count();
        (passed, self.cases.len())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenMutant {
    pub operator_id: &'static str,
    pub token_index: usize,
    pub original: String,
    pub mutated: String,
}

pub trait Mutator {
    fn generate(&self, tokens: &[&str]) -> Vec<TokenMutant>;
}

pub struct ArithmeticTokenMutator;

impl Mutator for ArithmeticTokenMutator {
    fn generate(&self, tokens: &[&str]) -> Vec<TokenMutant> {
        let mut out = Vec::new();
        for (idx, &tok) in tokens.iter().enumerate() {
            let repl = match tok {
                "+" => Some(("-", "OP_ADD_TO_SUB")),
                "-" => Some(("+", "OP_SUB_TO_ADD")),
                "==" => Some(("!=", "OP_EQ_TO_NE")),
                "<" => Some(("<=", "OP_LT_TO_LE")),
                _ => None,
            };
            if let Some((mutated, op)) = repl {
                out.push(TokenMutant {
                    operator_id: op,
                    token_index: idx,
                    original: tok.to_string(),
                    mutated: mutated.to_string(),
                });
            }
        }
        out
    }
}
```

### 4.1 Upstream External-Crate Pure-`std` Replacement Scope (`WP-5a` / `WP-5j` / `WP-5m`)

Direct `[dependencies]` audit of `antt/crates/*/Cargo.toml` identifies three third-party workspace crates that MUST be replaced with pure-`std` equivalents during porting (never added to `tools/rattle-build/Cargo.toml`):
- **`WP-5a` (`antt-elab`):** `serde_json` → pure-`std` codec modeled on `tools/rattle-build/src/json_codec.rs`.
- **`WP-5j` (`antt-tactics`) & `WP-5m` (`antt-values`):** `libc` (minimal `extern "C"` FFI shims under `rattle/port/` with explicit AnTT proof obligations) and `num-bigint` (pure-`std` arbitrary-precision integer module with 100% unit/property/mutation gates).
- **`[dev-dependencies]` Build Order Note:** `antt-values` (`WP-5m`), `antt-text` (`WP-5e`), `antt-refiner` (`WP-5i`), and `antt-tactics` (`WP-5j`) reference `antt-judge` in `[dev-dependencies]`; splitting `WP-6` so `antt-judge` (`W6-A01..I20`) runs in Tier `T0` ensures `antt-judge` is available for `WP-5*` test harnesses.
