# Working with this repository

Rattle is a Rust-like language whose contracts and proofs are written in AnTT, a proof assistant. Neither is Rust, Lean or Agda, so read the matching skill before you write any.

| To write | Read |
|---|---|
| Rattle code, contracts or proofs (`.rt` files, `specs/`, `proofs/`) | [skills/rattle/SKILL.md](skills/rattle/SKILL.md), then the one below |
| AnTT definitions or proofs (`.antt` files) | [skills/antt/SKILL.md](skills/antt/SKILL.md) |

The compiler has to be [built from source](rattle/README.md#building-from-source) first, which takes hours. Check for `rattle/build/rattle` before you start that.

## Pre-Push Validation Checklist

Run the checks matching the files you touched before pushing to `feat/wasm-target`. Never force-push, and never commit or store tokens in `.git/config`.

### 1. Rust optimizer & verifier (`verifier-rust/`, `buildop-registry/`)
```bash
cargo test --manifest-path verifier-rust/Cargo.toml
cargo build --release --manifest-path verifier-rust/Cargo.toml
./verifier-rust/target/release/rattle_wasm_opt --registry-check buildop-registry
./verifier-rust/target/release/rattle_wasm_opt --buildop verifier-rust/src
```
Keep `diags(err=0 ...)` and avoid adding new `RUST_ALLOC_IN_LOOP` warnings.

### 2. WASM targets & profiling (`examples/*/web/*.wasm`)
```bash
./verifier-rust/target/release/rattle_wasm_opt --profile-wasm examples/urtext-studio-wasm/web/urtext_engine.wasm
./verifier-rust/target/release/rattle_wasm_opt --profile-wasm examples/wasm-dom-showcase/web/rattle_dom_showcase.wasm
./verifier-rust/target/release/rattle_wasm_opt examples/wasm-dom-showcase/web/rattle_dom_showcase.wasm /tmp/out.wasm --work-op-json
```
Default optimization mode stays bit-exact; pass `--allow-f32-recip` only when opt-in non-exact `f32` reciprocal rewrites are approved, and check both `verdict` and `sr_verdict` (`compare_sr`).

### 3. AnTT formal proofs (`plugins/wasm-backend/specs/`, `examples/specs/`)
Keep `antt/rust-toolchain.toml` pinned to `nightly-2026-08-15` (CI caches `antt/target/release/antt` against it). Build once if needed, then verify zero rejections and zero holes:
```bash
(cd antt && cargo build --release -p antt)
(cd plugins/wasm-backend/specs && "$PWD/../../../antt/target/release/antt" check --no-cache src)
(cd examples/specs && "$PWD/../../antt/target/release/antt" check --no-cache src)
./verifier-rust/target/release/rattle_wasm_opt --antt-insights plugins/wasm-backend/specs/src
```
Common import reminders:
- `refl` requires `from std.Path use ◌≡◌, refl`
- `≤` requires `from Prim.Native.Nat use ◌≤◌`

### 4. GitHub Actions workflows (`.github/workflows/*.yml`)
```bash
python3 -c 'import glob, yaml; [yaml.safe_load(open(p)) for p in glob.glob(".github/workflows/*.yml")]; print("YAML OK")'
actionlint .github/workflows/*.yml
```
Wait for `Validate GitHub Workflows` and `Verify AnTT Formal Proofs` to pass after pushing. `.github/workflows/rattle-compiler-release.yml` keys the `rattle-compiler-*` cache strictly on `rattle/bootstrap.sh`, `rattle/bootstrap/steps.sh`, and `antt/rust-toolchain.toml`, falls back to downloading `rattle-toolchain/rattle` from `rattle-compiler-latest` if the Actions cache is evicted, and skips the ~5.5-hour bootstrap whenever `rattle/build/rattle` exists (a full bootstrap only runs if neither exists or those inputs change).
