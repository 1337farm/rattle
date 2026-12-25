// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

// Pure generic unit & V8 execution tests for `rattle_wasm_opt` (zero app dependencies).

use super::*;
use super::codec::*;
use std::process::Command;

#[test]
fn test_module_level_function_dce_strips_dead_helpers_and_preserves_v8_calls() {
    // Hand-crafted module with:
    // - 1 imported func (idx 0): env.add_one(i32) -> i32
    // - 4 defined funcs:
    //   - def 0 (idx 1): dead_leaf(x) -> x + 99   [UNREACHABLE]
    //   - def 1 (idx 2): live_helper(x) -> call 0(x) * 2
    //   - def 2 (idx 3): dead_caller(x) -> call 1(x) + 1 [UNREACHABLE]
    //   - def 3 (idx 4, exported "entry"): entry(x) -> call 2(x) + 3
    let mut raw = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];
    let push_sec = |id: u8, body: &[u8], out: &mut Vec<u8>| {
        out.push(id);
        write_uleb32(body.len() as u32, out);
        out.extend_from_slice(body);
    };
    // Section 1 (Type): 1 type (i32) -> i32
    push_sec(1, &[1, 0x60, 1, 0x7F, 1, 0x7F], &mut raw);
    // Section 2 (Import): env.add_one : func type 0
    let mut s2 = vec![1];
    s2.extend_from_slice(&[3, b'e', b'n', b'v', 7, b'a', b'd', b'd', b'_', b'o', b'n', b'e', 0x00, 0]);
    push_sec(2, &s2, &mut raw);
    // Section 3 (Function): 4 funcs all type 0
    push_sec(3, &[4, 0, 0, 0, 0], &mut raw);
    // Section 7 (Export): "entry" -> func idx 4
    let s7 = vec![1, 5, b'e', b'n', b't', b'r', b'y', 0x00, 4];
    push_sec(7, &s7, &mut raw);
    // Section 10 (Code): 4 bodies
    let bodies: Vec<Vec<u8>> = vec![
        // def 0 (idx 1, dead): local.get 0; i32.const 99; i32.add; end
        vec![0, 0x20, 0, 0x41, 0xE3, 0x00, 0x6A, 0x0B],
        // def 1 (idx 2, live_helper): local.get 0; call 0; i32.const 2; i32.mul; end
        vec![0, 0x20, 0, 0x10, 0, 0x41, 2, 0x6C, 0x0B],
        // def 2 (idx 3, dead_caller): local.get 0; call 1; i32.const 1; i32.add; end
        vec![0, 0x20, 0, 0x10, 1, 0x41, 1, 0x6A, 0x0B],
        // def 3 (idx 4, entry): local.get 0; call 2; i32.const 3; i32.add; end
        vec![0, 0x20, 0, 0x10, 2, 0x41, 3, 0x6A, 0x0B],
    ];
    let mut s10 = vec![bodies.len() as u8];
    for b in bodies {
        write_uleb32(b.len() as u32, &mut s10);
        s10.extend_from_slice(&b);
    }
    push_sec(10, &s10, &mut raw);

    let (opt, rep) = optimize_wasm_bytes(&raw, &OptConfig::default()).expect("DCE optimize failed");
    assert_eq!(rep.dead_funcs_removed, 2, "expected 2 dead functions stripped");
    assert!(opt.len() < raw.len(), "expected binary shrink after DCE");

    let dir = std::env::temp_dir();
    let dce_p = dir.join("rattle_dce_test.wasm");
    std::fs::write(&dce_p, &opt).unwrap();
    let js = format!(
        r#"
const fs = require('fs');
(async () => {{
  const bytes = fs.readFileSync({dce_p:?});
  const {{ instance }} = await WebAssembly.instantiate(bytes, {{
env: {{ add_one: (x) => (x + 1) | 0 }}
  }});
  const r = instance.exports.entry(10); // (10 + 1) * 2 + 3 = 25
  if (r !== 25) {{ console.error('BAD DCE RESULT', r); process.exit(1); }}
  console.log('DCE_V8_OK');
}})();
"#,
        dce_p = dce_p.to_string_lossy()
    );
    let out = Command::new("node").arg("-e").arg(&js).output().unwrap();
    let _ = std::fs::remove_file(&dce_p);
    assert!(
        out.status.success(),
        "DCE V8 test failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("DCE_V8_OK"));
}

#[test]
fn test_dead_type_compaction_and_const_branch_folding_in_v8() {
    // Module with:
    // - Type 0: (i32, i32) -> i32 [ONLY used by dead_fn -> should be compacted!]
    // - Type 1: (i32) -> i32      [used by exported "compute"]
    // compute(x):
    //   block (result i32)
    //     i32.const 0; br_if 0       // folded away!
    //     local.get 0; i32.const 0; i32.sub; i32.const 0; i32.or // identity elims!
    //     i32.const 6; i32.const 7; i32.mul // const fold -> 42!
    //     i32.add
    //     i32.const 1; br_if 0       // folded to unconditional br 0!
    //     i32.const 999; drop        // dead tail stripped!
    //   end
    let mut raw = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];
    let push_sec = |id: u8, body: &[u8], out: &mut Vec<u8>| {
        out.push(id);
        write_uleb32(body.len() as u32, out);
        out.extend_from_slice(body);
    };
    push_sec(1, &[2, 0x60, 2, 0x7F, 0x7F, 1, 0x7F, 0x60, 1, 0x7F, 1, 0x7F], &mut raw);
    push_sec(3, &[2, 0, 1], &mut raw);
    push_sec(7, &[1, 7, b'c', b'o', b'm', b'p', b'u', b't', b'e', 0x00, 1], &mut raw);
    let dead_body = vec![0, 0x20, 0, 0x20, 1, 0x6A, 0x0B];
    let live_body = vec![
        0,
        0x02, 0x7F, // block (result i32)
          0x41, 0, 0x0D, 0, // i32.const 0; br_if 0
          0x20, 0, 0x41, 0, 0x6B, 0x41, 0, 0x72, // local.get 0; -0; |0
          0x41, 6, 0x41, 7, 0x6C, // 6 * 7
          0x6A, // x + 42
          0x41, 1, 0x0D, 0, // i32.const 1; br_if 0
          0x41, 0xE7, 0x07, 0x21, 0x00, // dead tail
        0x0B,
        0x0B,
    ];
    let mut s10 = vec![2];
    write_uleb32(dead_body.len() as u32, &mut s10);
    s10.extend_from_slice(&dead_body);
    write_uleb32(live_body.len() as u32, &mut s10);
    s10.extend_from_slice(&live_body);
    push_sec(10, &s10, &mut raw);

    let (opt, rep) = optimize_wasm_bytes(&raw, &OptConfig::default()).expect("opt failed");
    assert_eq!(rep.dead_funcs_removed, 1);
    assert_eq!(rep.dead_types_removed, 1);
    assert_eq!(rep.const_branch_folds, 2);
    assert!(rep.const_folds >= 1 && rep.identity_elims >= 2 && rep.dead_tail_insns_removed >= 2);
    assert!(opt.len() < raw.len());

    let dir = std::env::temp_dir();
    let p = dir.join("rattle_dead_type_branch_test.wasm");
    std::fs::write(&p, &opt).unwrap();
    let js = format!(
        r#"
const fs = require('fs');
(async () => {{
  const {{ instance }} = await WebAssembly.instantiate(fs.readFileSync({p:?}));
  const r = instance.exports.compute(8); // 8 + 42 = 50
  if (r !== 50) {{ console.error('BAD RESULT', r); process.exit(1); }}
  console.log('DEAD_TYPE_BRANCH_V8_OK');
}})();
"#,
        p = p.to_string_lossy()
    );
    let out = Command::new("node").arg("-e").arg(&js).output().unwrap();
    let _ = std::fs::remove_file(&p);
    assert!(out.status.success(), "V8 failed:\n{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).contains("DEAD_TYPE_BRANCH_V8_OK"));
}

#[test]
fn test_dedup_types_plus_dce_and_dead_type_compaction_in_v8() {
    // Regression test: module with BOTH duplicate functypes AND an unreachable function
    // holding a unique type. Previously, Pass 1.5 compacted types before Pass 1's dedup
    // remap was applied to Section 3, leaving stale out-of-bounds type indices.
    // - Type 0: (i32) -> i32
    // - Type 1: (i32, i32) -> i32  [ONLY used by dead_fn -> compacted after DCE]
    // - Type 2: (i32) -> i32       [DUPLICATE of Type 0, used by live_helper & entry]
    let mut raw = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];
    let push_sec = |id: u8, body: &[u8], out: &mut Vec<u8>| {
        out.push(id);
        write_uleb32(body.len() as u32, out);
        out.extend_from_slice(body);
    };
    push_sec(
        1,
        &[
            3,
            0x60, 1, 0x7F, 1, 0x7F,
            0x60, 2, 0x7F, 0x7F, 1, 0x7F,
            0x60, 1, 0x7F, 1, 0x7F,
        ],
        &mut raw,
    );
    // Func 0: dead_fn (type 1), Func 1: live_helper (type 2), Func 2: entry (type 2)
    push_sec(3, &[3, 1, 2, 2], &mut raw);
    push_sec(7, &[1, 5, b'e', b'n', b't', b'r', b'y', 0x00, 2], &mut raw);
    let dead_body = vec![0, 0x20, 0, 0x20, 1, 0x6A, 0x0B];
    let helper_body = vec![0, 0x20, 0, 0x41, 3, 0x6C, 0x0B]; // x * 3
    let entry_body = vec![0, 0x20, 0, 0x10, 1, 0x41, 5, 0x6A, 0x0B]; // call helper(x) + 5
    let mut s10 = vec![3];
    for b in [dead_body, helper_body, entry_body] {
        write_uleb32(b.len() as u32, &mut s10);
        s10.extend_from_slice(&b);
    }
    push_sec(10, &s10, &mut raw);

    let (opt, rep) = optimize_wasm_bytes(&raw, &OptConfig::default()).expect("opt failed");
    assert_eq!(rep.types_deduped, 1, "expected 1 duplicate type merged");
    assert_eq!(rep.dead_funcs_removed, 1, "expected 1 dead function removed");
    assert_eq!(rep.dead_types_removed, 1, "expected 1 dead type compacted");

    let dir = std::env::temp_dir();
    let p = dir.join("rattle_dedup_dce_compact_test.wasm");
    std::fs::write(&p, &opt).unwrap();
    let js = format!(
        r#"
const fs = require('fs');
(async () => {{
  const {{ instance }} = await WebAssembly.instantiate(fs.readFileSync({p:?}));
  const r = instance.exports.entry(10); // 10 * 3 + 5 = 35
  if (r !== 35) {{ console.error('BAD RESULT', r); process.exit(1); }}
  console.log('DEDUP_DCE_COMPACT_V8_OK');
}})();
"#,
        p = p.to_string_lossy()
    );
    let out = Command::new("node").arg("-e").arg(&js).output().unwrap();
    let _ = std::fs::remove_file(&p);
    assert!(out.status.success(), "V8 failed:
{}
{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).contains("DEDUP_DCE_COMPACT_V8_OK"));
}

#[test]
fn test_generic_i64_float_cmp_neg_and_select_opts_in_v8() {
    // Build a minimal generic WASM module exercising:
    // - f0(i32, i32) -> i32: i32 cmp negation (`lt_s; eqz` -> `ge_s`), `get; tee`, `tee; set`,
    //   `select` const fold, empty `if`/`else`
    // - f1(i64) -> i64: i64 const fold, identities (+0, *1, &-1), pow2 `mul 8 -> shl 3`, `i64.eq 0 -> i64.eqz`
    // - f2(f32) -> f32: `f32.neg; f32.neg`, `f32.neg; f32.abs`, finite `f32` const fold (`2.0 * 3.5 + 1.0`)
    // - f3(f32) -> i32: IEEE-754 NaN safety — `!(x >= 0.0)` MUST NOT be inverted to `x < 0.0`!
    let mut raw = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];
    let push_sec = |id: u8, payload: &[u8], out: &mut Vec<u8>| {
        out.push(id);
        write_uleb32(payload.len() as u32, out);
        out.extend_from_slice(payload);
    };
    // Section 1: 4 types
    let s1 = vec![
        4,
        0x60, 2, 0x7F, 0x7F, 1, 0x7F, // 0: (i32, i32) -> i32
        0x60, 1, 0x7E, 1, 0x7E,       // 1: (i64) -> i64
        0x60, 1, 0x7D, 1, 0x7D,       // 2: (f32) -> f32
        0x60, 1, 0x7D, 1, 0x7F,       // 3: (f32) -> i32
    ];
    push_sec(1, &s1, &mut raw);
    // Section 3: 4 funcs
    push_sec(3, &[4, 0, 1, 2, 3], &mut raw);
    // Section 7: 4 exports
    let mut s7 = vec![4];
    for (name, idx) in [("f0", 0u8), ("f1", 1), ("f2", 2), ("f3", 3)] {
        s7.push(name.len() as u8);
        s7.extend_from_slice(name.as_bytes());
        s7.push(0x00);
        s7.push(idx);
    }
    push_sec(7, &s7, &mut raw);

    // f0: local.get 0; local.tee 0; local.set 0; local.get 0; if(void) end;
    //     local.get 0; local.get 1; i32.lt_s; i32.eqz;
    //     local.get 0; local.get 1; i32.const 0; select; i32.add
    let f0 = vec![
        0x00,
        0x20, 0x00, 0x22, 0x00, 0x21, 0x00,
        0x20, 0x00, 0x04, 0x40, 0x0B,
        0x20, 0x00, 0x20, 0x01, 0x48, 0x45,
        0x20, 0x00, 0x20, 0x01, 0x41, 0x00, 0x1B,
        0x6A,
        0x0B,
    ];
    // f1: (x + 0) * 8 + (3 + 4) + (x == 0 ? 1 : 0)
    let f1 = vec![
        0x00,
        0x20, 0x00, 0x42, 0x00, 0x7C, 0x42, 0x08, 0x7E,
        0x42, 0x03, 0x42, 0x04, 0x7C, 0x7C,
        0x42, 0x01, 0x7E,
        0x42, 0x7F, 0x83, // i64.const -1; i64.and
        0x20, 0x00, 0x42, 0x00, 0x51, 0xAD, // i64.extend_i32_u(x == 0)
        0x7C,
        0x0B,
    ];
    // f2: f32.neg; f32.neg; f32.neg; f32.abs + (2.0 * 3.5)
    let mut f2 = vec![0x00, 0x20, 0x00, 0x8C, 0x8C, 0x8C, 0x8B];
    f2.push(0x43); f2.extend_from_slice(&2.0_f32.to_le_bytes());
    f2.push(0x43); f2.extend_from_slice(&3.5_f32.to_le_bytes());
    f2.push(0x94); // mul -> 7.0
    f2.push(0x92); // add
    f2.push(0x0B);
    // f3: !(x >= 0.0) -> for NaN must return 1, NOT 0!
    let mut f3 = vec![0x00, 0x20, 0x00, 0x43];
    f3.extend_from_slice(&0.0_f32.to_le_bytes());
    f3.push(0x60); // f32.ge
    f3.push(0x45); // i32.eqz
    f3.push(0x0B);

    let mut s10 = vec![4];
    for body in [f0, f1, f2, f3] {
        write_uleb32(body.len() as u32, &mut s10);
        s10.extend_from_slice(&body);
    }
    push_sec(10, &s10, &mut raw);

    let (opt, rep) = optimize_wasm_bytes(&raw, &OptConfig::default()).expect("opt failed");
    assert!(opt.len() < raw.len(), "expected shrink: {} -> {}", raw.len(), opt.len());
    assert!(rep.cmp_neg_folds >= 1, "expected cmp_neg_folds >= 1: {:?}", rep);
    assert!(rep.float_sign_opts >= 2, "expected float_sign_opts >= 2: {:?}", rep);
    assert!(rep.select_folds >= 1, "expected select_folds >= 1: {:?}", rep);
    assert!(rep.empty_cf_elims >= 1, "expected empty_cf_elims >= 1: {:?}", rep);
    assert!(rep.mul_pow2_to_shl >= 1, "expected i64 mul_pow2_to_shl >= 1: {:?}", rep);

    let raw_p = std::env::temp_dir().join("rattle_generic_opt_raw.wasm");
    let opt_p = std::env::temp_dir().join("rattle_generic_opt_opt.wasm");
    std::fs::write(&raw_p, &raw).unwrap();
    std::fs::write(&opt_p, &opt).unwrap();
    let js = format!(r#"
const fs = require('fs');
(async () => {{
  const {{ instance: r }} = await WebAssembly.instantiate(fs.readFileSync({:?}));
  const {{ instance: o }} = await WebAssembly.instantiate(fs.readFileSync({:?}));
  for (const [a, b] of [[-5, 3], [7, 7], [10, 2]]) {{
if (r.exports.f0(a, b) !== o.exports.f0(a, b)) throw new Error('f0 mismatch');
  }}
  for (const x of [0n, 1n, -9n, 42n]) {{
if (r.exports.f1(x) !== o.exports.f1(x)) throw new Error('f1 mismatch');
  }}
  for (const x of [-4.5, 0.0, 3.25]) {{
if (r.exports.f2(x) !== o.exports.f2(x)) throw new Error('f2 mismatch');
  }}
  for (const x of [-1.0, 0.0, 2.5, NaN]) {{
if (r.exports.f3(x) !== o.exports.f3(x)) throw new Error('f3 NaN safety mismatch for ' + x);
  }}
  if (o.exports.f3(NaN) !== 1) throw new Error('f3(NaN) must be 1');
  console.log('GENERIC_OPT_V8_EXACT_OK');
}})().catch(e => {{ console.error(e); process.exit(1); }});
"#, raw_p, opt_p);
    let out = std::process::Command::new("node").arg("-e").arg(&js).output().expect("node failed");
    assert!(out.status.success(), "V8 check failed: {}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).contains("GENERIC_OPT_V8_EXACT_OK"));
}

#[test]
fn test_generic_dead_store_and_self_bitwise_opts_in_v8() {
    // Build a minimal generic WASM module exercising:
    // - f0(i32) -> i32: dead local.set overwritten by local.tee + self-op (`x - x`, `x ^ x`,
    //   `x == x`, `x & x`, `x | x`) + absorbing elements (`x * 0`, `x & 0`, `x | -1`)
    // - f1(i64) -> i64: i64 self-op (`x ^ x`, `x | x`, `x == x`) + absorbing (`x * 0`, `x | -1`)
    //   + live store across branch (MUST NOT be eliminated!)
    let mut raw = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];
    let push_sec = |id: u8, payload: &[u8], out: &mut Vec<u8>| {
        out.push(id);
        write_uleb32(payload.len() as u32, out);
        out.extend_from_slice(payload);
    };
    let s1 = vec![
        2,
        0x60, 1, 0x7F, 1, 0x7F, // 0: (i32) -> i32
        0x60, 1, 0x7E, 1, 0x7E, // 1: (i64) -> i64
    ];
    push_sec(1, &s1, &mut raw);
    push_sec(3, &[2, 0, 1], &mut raw);
    let mut s7 = vec![2];
    for (name, idx) in [("f0", 0u8), ("f1", 1)] {
        s7.push(name.len() as u8);
        s7.extend_from_slice(name.as_bytes());
        s7.push(0x00);
        s7.push(idx);
    }
    push_sec(7, &s7, &mut raw);

    // f0(p0: i32) with 1 local (l1: i32):
    //   i32.const 99; local.set 1;            // DEAD store -> drop -> erased!
    //   local.get 0; local.tee 1;             // overwrites l1, leaves p0
    //   local.get 1; local.get 1; i32.sub;    // -> 0
    //   i32.add;
    //   local.get 1; local.get 1; i32.eq;     // -> 1
    //   i32.add;
    //   local.get 1; i32.const 0; i32.mul;    // -> 0
    //   i32.add;
    //   local.get 1; i32.const -1; i32.or;    // -> -1
    //   i32.add;                              // total = p0 + 0 + 1 + 0 + (-1) = p0
    //   local.get 1; local.get 1; i32.and;    // -> l1
    //   i32.add;                              // total = 2 * p0
    let f0 = vec![
        0x01, 0x01, 0x7F, // 1 local of i32
        0x41, 0xE3, 0x00, 0x21, 0x01, // i32.const 99; local.set 1 (DEAD)
        0x20, 0x00, 0x22, 0x01,       // local.get 0; local.tee 1
        0x20, 0x01, 0x20, 0x01, 0x6B, 0x6A,
        0x20, 0x01, 0x20, 0x01, 0x46, 0x6A,
        0x20, 0x01, 0x41, 0x00, 0x6C, 0x6A,
        0x20, 0x01, 0x41, 0x7F, 0x72, 0x6A,
        0x20, 0x01, 0x20, 0x01, 0x71, 0x6A,
        0x0B,
    ];

    // f1(p0: i64) with 1 local (l1: i64):
    //   i64.const 7; local.set 1;             // LIVE across if!
    //   local.get 0; i64.eqz; if(void) i64.const 42; local.set 1; end;
    //   local.get 1;
    //   local.get 0; local.get 0; i64.xor; i64.add;     // + 0
    //   local.get 0; i64.const 0; i64.and; i64.add;     // + 0
    //   local.get 0; local.get 0; i64.eq; i64.extend_i32_u; i64.add; // + 1
    //   local.get 0; i64.const -1; i64.or; i64.add;     // + (-1)
    let f1 = vec![
        0x01, 0x01, 0x7E, // 1 local of i64
        0x42, 0x07, 0x21, 0x01,
        0x20, 0x00, 0x50, 0x04, 0x40, 0x42, 0x2A, 0x21, 0x01, 0x0B,
        0x20, 0x01,
        0x20, 0x00, 0x20, 0x00, 0x85, 0x7C,
        0x20, 0x00, 0x42, 0x00, 0x83, 0x7C,
        0x20, 0x00, 0x20, 0x00, 0x51, 0xAD, 0x7C,
        0x20, 0x00, 0x42, 0x7F, 0x84, 0x7C,
        0x0B,
    ];

    let mut s10 = vec![2];
    for body in [f0, f1] {
        write_uleb32(body.len() as u32, &mut s10);
        s10.extend_from_slice(&body);
    }
    push_sec(10, &s10, &mut raw);

    let (opt, rep) = optimize_wasm_bytes(&raw, &OptConfig::default()).expect("opt failed");
    assert!(opt.len() < raw.len(), "expected shrink: {} -> {}", raw.len(), opt.len());
    assert!(rep.dead_stores_removed >= 1, "expected dead_stores_removed >= 1: {:?}", rep);
    assert!(rep.self_op_elims >= 8, "expected self_op_elims >= 8: {:?}", rep);

    let raw_p = std::env::temp_dir().join("rattle_dse_raw.wasm");
    let opt_p = std::env::temp_dir().join("rattle_dse_opt.wasm");
    std::fs::write(&raw_p, &raw).unwrap();
    std::fs::write(&opt_p, &opt).unwrap();
    let js = format!(r#"
const fs = require('fs');
(async () => {{
  const {{ instance: r }} = await WebAssembly.instantiate(fs.readFileSync({:?}));
  const {{ instance: o }} = await WebAssembly.instantiate(fs.readFileSync({:?}));
  for (const x of [-100, -1, 0, 1, 42, 123456]) {{
if (r.exports.f0(x) !== o.exports.f0(x)) throw new Error('f0 mismatch for ' + x);
  }}
  for (const x of [-5n, 0n, 1n, 99n]) {{
if (r.exports.f1(x) !== o.exports.f1(x)) throw new Error('f1 mismatch for ' + x);
  }}
  if (o.exports.f1(0n) !== 42n || o.exports.f1(5n) !== 7n) throw new Error('f1 live store broken');
  console.log('GENERIC_DSE_SELF_OPT_V8_OK');
}})().catch(e => {{ console.error(e); process.exit(1); }});
"#, raw_p, opt_p);
    let out = std::process::Command::new("node").arg("-e").arg(&js).output().expect("node failed");
    assert!(out.status.success(), "V8 check failed: {}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).contains("GENERIC_DSE_SELF_OPT_V8_OK"));
}

#[test]
fn test_generic_copy_const_prop_reassoc_and_write_only_local_in_v8() {
    // Exercises:
    // - f0(p0: i32) -> i32:
    //   * copy propagation (`p0 -> tmp1 -> tmp2`) + write-only local elimination (`tmp1`, `tmp2` deleted!)
    //   * constant propagation (`c = 10; c + 5` -> `15`)
    //   * associative reassociation (`(x + 4) + 8` -> `x + 12`, `(x << 1) << 2` -> `x << 3`)
    // - f1(p0: i32) -> i32:
    //   * copy invalidation soundness: `tmp = p0; p0 = 99; return tmp + p0` MUST return old p0 + 99!
    //   * shift-wrap safety: `(x << 20) << 20` MUST NOT combine to `x << 8` (20+20 >= 32)!
    // - f2(p0: i64) -> i64:
    //   * i64 associative reassociation (`(x + 5) - 5` -> `x`, `(x * 3) * 4` -> `x * 12`)
    let mut raw = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];
    let push_sec = |id: u8, payload: &[u8], out: &mut Vec<u8>| {
        out.push(id);
        write_uleb32(payload.len() as u32, out);
        out.extend_from_slice(payload);
    };
    let s1 = vec![
        2,
        0x60, 1, 0x7F, 1, 0x7F, // 0: (i32) -> i32
        0x60, 1, 0x7E, 1, 0x7E, // 1: (i64) -> i64
    ];
    push_sec(1, &s1, &mut raw);
    push_sec(3, &[3, 0, 0, 1], &mut raw);
    let mut s7 = vec![3];
    for (name, idx) in [("f0", 0u8), ("f1", 1), ("f2", 2)] {
        s7.push(name.len() as u8);
        s7.extend_from_slice(name.as_bytes());
        s7.push(0x00);
        s7.push(idx);
    }
    push_sec(7, &s7, &mut raw);

    // f0(p0): locals l1, l2, l3 (i32)
    //   l1 = p0; l2 = l1; l3 = 10;
    //   return (((l2 + 4) + 8) + ((l2 << 1) << 2)) + (l3 + 5)
    let f0 = vec![
        0x01, 0x03, 0x7F,
        0x20, 0x00, 0x21, 0x01,
        0x20, 0x01, 0x21, 0x02,
        0x41, 0x0A, 0x21, 0x03,
        0x20, 0x02, 0x41, 0x04, 0x6A, 0x41, 0x08, 0x6A,
        0x20, 0x02, 0x41, 0x01, 0x74, 0x41, 0x02, 0x74,
        0x6A,
        0x20, 0x03, 0x41, 0x05, 0x6A,
        0x6A,
        0x0B,
    ];

    // f1(p0): local l1 (i32)
    //   l1 = p0; p0 = 99; return (l1 + p0) + ((l1 << 20) << 20)
    let f1 = vec![
        0x01, 0x01, 0x7F,
        0x20, 0x00, 0x21, 0x01,
        0x41, 0xE3, 0x00, 0x21, 0x00,
        0x20, 0x01, 0x20, 0x00, 0x6A,
        0x20, 0x01, 0x41, 0x14, 0x74, 0x41, 0x14, 0x74,
        0x6A,
        0x0B,
    ];

    // f2(p0: i64): ((p0 + 5) - 5) + ((p0 * 3) * 4)
    let f2 = vec![
        0x00,
        0x20, 0x00, 0x42, 0x05, 0x7C, 0x42, 0x05, 0x7D,
        0x20, 0x00, 0x42, 0x03, 0x7E, 0x42, 0x04, 0x7E,
        0x7C,
        0x0B,
    ];

    let mut s10 = vec![3];
    for body in [f0, f1, f2] {
        write_uleb32(body.len() as u32, &mut s10);
        s10.extend_from_slice(&body);
    }
    push_sec(10, &s10, &mut raw);

    let (opt, rep) = optimize_wasm_bytes(&raw, &OptConfig::default()).expect("opt failed");
    assert!(opt.len() < raw.len(), "expected shrink: {} -> {}", raw.len(), opt.len());
    assert!(rep.local_props >= 3, "expected local_props >= 3: {:?}", rep);
    assert!(rep.assoc_folds >= 4, "expected assoc_folds >= 4: {:?}", rep);
    assert!(rep.dead_locals_removed >= 3, "expected all 3 tmp locals in f0 compacted: {:?}", rep);

    let raw_p = std::env::temp_dir().join("rattle_prop_raw.wasm");
    let opt_p = std::env::temp_dir().join("rattle_prop_opt.wasm");
    std::fs::write(&raw_p, &raw).unwrap();
    std::fs::write(&opt_p, &opt).unwrap();
    let js = format!(r#"
const fs = require('fs');
(async () => {{
  const {{ instance: r }} = await WebAssembly.instantiate(fs.readFileSync({:?}));
  const {{ instance: o }} = await WebAssembly.instantiate(fs.readFileSync({:?}));
  for (const x of [-50, -1, 0, 1, 7, 1024]) {{
if (r.exports.f0(x) !== o.exports.f0(x)) throw new Error('f0 mismatch for ' + x);
if (r.exports.f1(x) !== o.exports.f1(x)) throw new Error('f1 mismatch for ' + x + ': ' + r.exports.f1(x) + ' vs ' + o.exports.f1(x));
  }}
  if (o.exports.f1(5) !== 104) throw new Error('f1(5) expected 104, got ' + o.exports.f1(5));
  for (const x of [-10n, 0n, 1n, 42n]) {{
if (r.exports.f2(x) !== o.exports.f2(x)) throw new Error('f2 mismatch for ' + x);
  }}
  console.log('GENERIC_PROP_REASSOC_V8_OK');
}})().catch(e => {{ console.error(e); process.exit(1); }});
"#, raw_p, opt_p);
    let out = std::process::Command::new("node").arg("-e").arg(&js).output().expect("node failed");
    assert!(out.status.success(), "V8 check failed: {}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).contains("GENERIC_PROP_REASSOC_V8_OK"));
}

#[test]
fn test_generic_structured_cf_and_br_table_opts_in_v8() {
    // Exercises:
    // - f0(p0: i32) -> i32: `i32.eqz; if(i32) 10 else 20 end` -> swapped `if(i32) 20 else 10 end`
    // - f1(p0: i32) -> i32: `i32.const 1; if(i32)` with escaping `br 1` to outer block
    //   (tests unwrap + escaping depth decrement!) + `i32.const 0; if(void) ... end` (erased!)
    // - f2(p0: i32) -> i32: `i32.const 1; if(i32)` with inner `br 0` targeting the `if` itself
    //   (must lower to `block(i32) ... end`, NOT unwrap!)
    // - f3(p0: i32) -> i32: constant-index `br_table` (in-bounds, out-of-bounds, negative u32)
    //   + uniform `br_table [0, 0, 0] 0` -> `drop; br 0`
    let mut raw = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];
    let push_sec = |id: u8, payload: &[u8], out: &mut Vec<u8>| {
        out.push(id);
        write_uleb32(payload.len() as u32, out);
        out.extend_from_slice(payload);
    };
    let s1 = vec![1, 0x60, 1, 0x7F, 1, 0x7F]; // 0: (i32) -> i32
    push_sec(1, &s1, &mut raw);
    push_sec(3, &[4, 0, 0, 0, 0], &mut raw);
    let mut s7 = vec![4];
    for (name, idx) in [("f0", 0u8), ("f1", 1), ("f2", 2), ("f3", 3)] {
        s7.push(name.len() as u8);
        s7.extend_from_slice(name.as_bytes());
        s7.push(0x00);
        s7.push(idx);
    }
    push_sec(7, &s7, &mut raw);

    // f0: local.get 0; i32.eqz; if(i32) i32.const 10 else i32.const 20 end
    let f0 = vec![
        0x00,
        0x20, 0x00, 0x45,
        0x04, 0x7F, 0x41, 0x0A, 0x05, 0x41, 0x14, 0x0B,
        0x0B,
    ];

    // f1: block(i32)
    //       i32.const 0; if(void) unreachable end;        // dead if -> erased
    //       i32.const 1; if(i32)
    //         local.get 0; i32.const 5; i32.gt_s; if(void) i32.const 99; br 2; end; // escapes to outer block!
    //         local.get 0; i32.const 1; i32.add
    //       else
    //         i32.const 0
    //       end
    //     end
    let f1 = vec![
        0x00,
        0x02, 0x7F,
          0x41, 0x00, 0x04, 0x40, 0x00, 0x0B,
          0x41, 0x01, 0x04, 0x7F,
            0x20, 0x00, 0x41, 0x05, 0x4A, 0x04, 0x40, 0x41, 0xE3, 0x00, 0x0C, 0x02, 0x0B,
            0x20, 0x00, 0x41, 0x01, 0x6A,
          0x05,
            0x41, 0x00,
          0x0B,
        0x0B,
        0x0B,
    ];

    // f2: i32.const 1; if(i32)
    //       i32.const 77; local.get 0; br_if 0; drop; i32.const 33
    //     else
    //       i32.const 0
    //     end
    let f2 = vec![
        0x00,
        0x41, 0x01, 0x04, 0x7F,
          0x41, 0xCD, 0x00, 0x20, 0x00, 0x0D, 0x00, 0x1A, 0x41, 0x21,
        0x05,
          0x41, 0x00,
        0x0B,
        0x0B,
    ];

    // f3:
    //   part1: block(void) block(void) i32.const 1; br_table [0, 1] 0; end; i32.const 10; return; end;
    //   part2: block(void) local.get 0; br_table [0, 0, 0] 0; end;
    //   part3: block(void) block(void) i32.const -1; br_table [0, 0] 1; end; i32.const 20; return; end;
    //   i32.const 42
    let f3 = vec![
        0x00,
        0x02, 0x40, 0x02, 0x40, 0x41, 0x01, 0x0E, 0x02, 0x00, 0x01, 0x00, 0x0B, 0x41, 0x0A, 0x0F, 0x0B,
        0x02, 0x40, 0x20, 0x00, 0x0E, 0x03, 0x00, 0x00, 0x00, 0x00, 0x0B,
        0x02, 0x40, 0x02, 0x40, 0x41, 0x7F, 0x0E, 0x02, 0x00, 0x00, 0x01, 0x0B, 0x41, 0x14, 0x0F, 0x0B,
        0x41, 0x2A,
        0x0B,
    ];

    let mut s10 = vec![4];
    for body in [f0, f1, f2, f3] {
        write_uleb32(body.len() as u32, &mut s10);
        s10.extend_from_slice(&body);
    }
    push_sec(10, &s10, &mut raw);

    let (opt, rep) = optimize_wasm_bytes(&raw, &OptConfig::default()).expect("opt failed");
    assert!(opt.len() < raw.len(), "expected shrink: {} -> {}", raw.len(), opt.len());
    assert!(rep.cf_folds >= 7, "expected cf_folds >= 7: {:?}", rep);

    let raw_p = std::env::temp_dir().join("rattle_cf_raw.wasm");
    let opt_p = std::env::temp_dir().join("rattle_cf_opt.wasm");
    std::fs::write(&raw_p, &raw).unwrap();
    std::fs::write(&opt_p, &opt).unwrap();
    let js = format!(r#"
const fs = require('fs');
(async () => {{
  const {{ instance: r }} = await WebAssembly.instantiate(fs.readFileSync({:?}));
  const {{ instance: o }} = await WebAssembly.instantiate(fs.readFileSync({:?}));
  for (const x of [-5, 0, 1, 5, 6, 10]) {{
for (const fn of ['f0', 'f1', 'f2', 'f3']) {{
  if (r.exports[fn](x) !== o.exports[fn](x)) {{
    throw new Error(fn + '(' + x + ') mismatch: ' + r.exports[fn](x) + ' vs ' + o.exports[fn](x));
  }}
}}
  }}
  if (o.exports.f1(6) !== 99 || o.exports.f1(3) !== 4) throw new Error('f1 semantics error');
  if (o.exports.f2(1) !== 77 || o.exports.f2(0) !== 33) throw new Error('f2 semantics error');
  if (o.exports.f3(0) !== 42) throw new Error('f3 semantics error');
  console.log('GENERIC_CF_BR_TABLE_V8_OK');
}})().catch(e => {{ console.error(e); process.exit(1); }});
"#, raw_p, opt_p);
    let out = std::process::Command::new("node").arg("-e").arg(&js).output().expect("node failed");
    assert!(out.status.success(), "V8 check failed: {}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).contains("GENERIC_CF_BR_TABLE_V8_OK"));

}

use super::ir::{decode_insns, Insn};
use super::passes::{bytecode_rewrite_pass, canonicalize_neg_fp_adds, hot_local_renumber, pool_constants, shrink_singleton_v128_zeros, simd_rewrite_pass, tail_branch_cleanup_pass, unused_block_elim_pass};
#[test]
fn test_simd_bitwise_const_fold_and_identities() {
let mut rep = OptReport::default();
let a = [0x0Fu8; 16];
let b = [0x33u8; 16];
let mut insns = vec![
    Insn::V128Const(a),
    Insn::V128Const(b),
    Insn::SimdOp(81), // v128.xor -> 0x3C
    Insn::SimdOp(77), // v128.not -> 0xC3
    Insn::SimdOp(77), // v128.not -> 0x3C
    Insn::V128Const([0u8; 16]),
    Insn::SimdOp(80), // v128.or 0 -> identity
    Insn::V128Const([0xFFu8; 16]),
    Insn::SimdOp(78), // v128.and ~0 -> identity
    Insn::V128Const([0u8; 16]),
    Insn::SimdOp(79), // v128.andnot 0 -> identity
    Insn::Simple(0x0B),
];
while simd_rewrite_pass(&mut insns, &mut rep) {}
assert_eq!(insns, vec![Insn::V128Const([0x3Cu8; 16]), Insn::Simple(0x0B)]);
assert_eq!(rep.simd_const_folds, 1);
assert_eq!(rep.simd_logic_opts, 1);
assert_eq!(rep.simd_ident_elims, 3);
}

#[test]
fn test_simd_bitselect_and_xor_all_ones() {
let mut rep = OptReport::default();
let mut insns = vec![
    Insn::V128Const([0xAAu8; 16]),
    Insn::V128Const([0x55u8; 16]),
    Insn::V128Const([0x0Fu8; 16]),
    Insn::SimdOp(82), // bitselect: (0xAA & 0x0F) | (0x55 & 0xF0) = 0x5A
    Insn::Simple(0x0B),
];
assert!(simd_rewrite_pass(&mut insns, &mut rep));
assert_eq!(insns, vec![Insn::V128Const([0x5Au8; 16]), Insn::Simple(0x0B)]);
assert_eq!(rep.simd_const_folds, 1);

let mut insns2 = vec![
    Insn::U32(0x20, 0),
    Insn::V128Const([0xFFu8; 16]),
    Insn::SimdOp(81), // x ^ ~0 -> x; v128.not
    Insn::Simple(0x0B),
];
assert!(simd_rewrite_pass(&mut insns2, &mut rep));
assert_eq!(insns2, vec![Insn::U32(0x20, 0), Insn::SimdOp(77), Insn::Simple(0x0B)]);
assert_eq!(rep.simd_logic_opts, 1);
}

#[test]
fn test_simd_self_ops_shuffle_sign_and_splat_extract() {
let mut rep = OptReport::default();
let id_lanes: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
let mut insns = vec![
    Insn::U32(0x20, 0),
    Insn::U32(0x20, 0),
    Insn::SimdOp(78), // x & x -> x
    Insn::U32(0x20, 0),
    Insn::SimdShuffle(id_lanes), // shuffle(x, x, 0..15) -> x
    Insn::SimdOp(161), // f32x4.neg
    Insn::SimdOp(161), // f32x4.neg -> nothing
    Insn::SimdOp(161), // f32x4.neg
    Insn::SimdOp(160), // f32x4.abs -> f32x4.abs
    Insn::SimdOp(160), // f32x4.abs -> f32x4.abs
    Insn::Simple(0x0B),
];
while simd_rewrite_pass(&mut insns, &mut rep) {}
assert_eq!(insns, vec![Insn::U32(0x20, 0), Insn::SimdOp(160), Insn::Simple(0x0B)]);
assert_eq!(rep.simd_logic_opts, 1);
assert_eq!(rep.simd_shuffle_elims, 1);
assert!(rep.simd_sign_opts >= 2);

let mut insns2 = vec![
    Insn::U32(0x20, 0),
    Insn::SimdOp(19),      // f32x4.splat
    Insn::SimdLane(31, 2), // f32x4.extract_lane 2
    Insn::Simple(0x0B),
];
assert!(simd_rewrite_pass(&mut insns2, &mut rep));
assert_eq!(insns2, vec![Insn::U32(0x20, 0), Insn::Simple(0x0B)]);
assert_eq!(rep.simd_splat_folds, 1);
}

#[test]
fn test_simd_self_xor_and_singleton_zero_shrink() {
let mut rep = OptReport::default();
let mut insns = vec![
    Insn::U32(0x20, 0),
    Insn::U32(0x20, 0),
    Insn::SimdOp(81), // x ^ x -> v128.const 0
    Insn::Simple(0x0B),
];
assert!(simd_rewrite_pass(&mut insns, &mut rep));
assert_eq!(insns, vec![Insn::V128Const([0u8; 16]), Insn::Simple(0x0B)]);
shrink_singleton_v128_zeros(&mut insns, &mut rep);
assert_eq!(
    insns,
    vec![Insn::I32Const(0), Insn::SimdOp(17), Insn::Simple(0x0B)]
);
assert_eq!(rep.simd_splat_folds, 1);
}

#[test]
fn test_simd_v128_const_roundtrip_and_pool() {
let mut rep = OptReport::default();
let mut locals = Vec::new();
let c = [0x42u8; 16];
let mut insns = vec![
    Insn::V128Const(c),
    Insn::V128Const(c),
    Insn::SimdOp(80), // v128.or
    Insn::Simple(0x0B),
];
// Verify encode/decode round-trip preserves exact bytes
let mut buf = Vec::new();
for insn in &insns {
    insn.encode(&mut buf);
}
let decoded = decode_insns(&buf).expect("SIMD roundtrip decode");
assert_eq!(decoded, insns);

// Verify v128.const pooling (18B * 2 -> header + prologue + 2 * 2B)
pool_constants(0, &mut locals, &mut insns, &mut rep);
assert_eq!(rep.consts_pooled, 1);
assert_eq!(locals, vec![(1, 0x7B)]);
}


#[test]
fn test_div_rem_u_pow2_strength_reduction() {
    let mut rep = OptReport::default();
    let mut insns = vec![
        Insn::U32(0x20, 0),
        Insn::I32Const(16),
        Insn::Simple(0x6E), // i32.div_u 16 -> shr_u 4
        Insn::I32Const(8),
        Insn::Simple(0x70), // i32.rem_u 8 -> and 7
        Insn::I32Const(3),
        Insn::Simple(0x6E), // i32.div_u 3 -> unchanged
        Insn::U32(0x20, 1),
        Insn::I64Const(64),
        Insn::Simple(0x80), // i64.div_u 64 -> shr_u 6
        Insn::I64Const(32),
        Insn::Simple(0x82), // i64.rem_u 32 -> and 31
        Insn::Simple(0x0B),
    ];
    assert!(bytecode_rewrite_pass(&mut insns, false, &mut rep));
    assert_eq!(
        insns,
        vec![
            Insn::U32(0x20, 0),
            Insn::I32Const(4),
            Insn::Simple(0x76),
            Insn::I32Const(7),
            Insn::Simple(0x71),
            Insn::I32Const(3),
            Insn::Simple(0x6E),
            Insn::U32(0x20, 1),
            Insn::I64Const(6),
            Insn::Simple(0x88),
            Insn::I64Const(31),
            Insn::Simple(0x83),
            Insn::Simple(0x0B),
        ]
    );
    assert_eq!(rep.div_pow2_opts, 4);
}

#[test]
fn test_fp_div_pow2_exact_reciprocal() {
    let mut rep = OptReport::default();
    let mut insns = vec![
        Insn::U32(0x20, 0),
        Insn::F32Const((-2.0f32).to_le_bytes()),
        Insn::Simple(0x95), // f32.div (-2.0) -> f32.mul (-0.5)
        Insn::F32Const((3.0f32).to_le_bytes()),
        Insn::Simple(0x95), // non-pow2 -> unchanged
        Insn::U32(0x20, 1),
        Insn::F64Const((4.0f64).to_le_bytes()),
        Insn::Simple(0xA3), // f64.div 4.0 -> f64.mul 0.25
        Insn::F64Const(f64::from_bits(0x7FE0_0000_0000_0000).to_le_bytes()), // exp=2046 (unsafe)
        Insn::Simple(0xA3), // unchanged
        Insn::Simple(0x0B),
    ];
    assert!(bytecode_rewrite_pass(&mut insns, false, &mut rep));
    assert_eq!(
        insns,
        vec![
            Insn::U32(0x20, 0),
            Insn::F32Const((-0.5f32).to_le_bytes()),
            Insn::Simple(0x94),
            Insn::F32Const((3.0f32).to_le_bytes()),
            Insn::Simple(0x95),
            Insn::U32(0x20, 1),
            Insn::F64Const((0.25f64).to_le_bytes()),
            Insn::Simple(0xA2),
            Insn::F64Const(f64::from_bits(0x7FE0_0000_0000_0000).to_le_bytes()),
            Insn::Simple(0xA3),
            Insn::Simple(0x0B),
        ]
    );
    assert_eq!(rep.fdiv_pow2_opts, 2);
}

#[test]
fn test_unused_block_elim_and_depth_shift() {
    let mut rep = OptReport::default();
    let mut insns = vec![
        Insn::Block(0x02, vec![0x40]), // outer block (targeted)
        Insn::Block(0x02, vec![0x40]), // inner block (unused!)
        Insn::U32(0x20, 0),
        Insn::U32(0x0D, 1),            // br_if 1 -> targets outer block
        Insn::Simple(0x0B),            // end inner
        Insn::Simple(0x0B),            // end outer
        Insn::Simple(0x0B),            // end func
    ];
    assert!(unused_block_elim_pass(&mut insns, &mut rep));
    assert_eq!(rep.unused_blocks_removed, 1);
    assert_eq!(
        insns,
        vec![
            Insn::Block(0x02, vec![0x40]),
            Insn::U32(0x20, 0),
            Insn::U32(0x0D, 0), // decremented from 1 to 0
            Insn::Simple(0x0B),
            Insn::Simple(0x0B),
        ]
    );
    // Outer block is now targeted -> must NOT be removed
    assert!(!unused_block_elim_pass(&mut insns, &mut rep));
}

#[test]
fn test_hot_local_renumber_reduces_bytes() {
    let mut rep = OptReport::default();
    let mut locals = vec![(140u32, 0x7Fu8)]; // 140 i32 locals (indices 0..140)
    let mut insns: Vec<Insn> = Vec::new();
    // Access high local #135 fifty times, low local #2 once
    for _ in 0..50 {
        insns.push(Insn::U32(0x20, 135));
    }
    insns.push(Insn::U32(0x20, 2));
    insns.push(Insn::Simple(0x0B));

    hot_local_renumber(0, &mut locals, &mut insns, &mut rep);
    assert!(rep.renumber_bytes_saved >= 49);
    // Hottest local must now be index 0 (1-byte ULEB128)
    assert_eq!(insns[0], Insn::U32(0x20, 0));
    assert_eq!(insns[50], Insn::U32(0x20, 1));
}

#[test]
fn test_fp_sqrt_const_fold() {
    let mut rep = OptReport::default();
    let mut insns = vec![
        Insn::F32Const((9.0f32).to_le_bytes()),
        Insn::Simple(0x91), // f32.sqrt -> 3.0
        Insn::F64Const((16.0f64).to_le_bytes()),
        Insn::Simple(0x9F), // f64.sqrt -> 4.0
        Insn::F32Const((-1.0f32).to_le_bytes()),
        Insn::Simple(0x91), // negative -> unchanged (NaN)
        Insn::Simple(0x0B),
    ];
    assert!(bytecode_rewrite_pass(&mut insns, false, &mut rep));
    assert_eq!(
        insns,
        vec![
            Insn::F32Const((3.0f32).to_le_bytes()),
            Insn::F64Const((4.0f64).to_le_bytes()),
            Insn::F32Const((-1.0f32).to_le_bytes()),
            Insn::Simple(0x91),
            Insn::Simple(0x0B),
        ]
    );
    assert_eq!(rep.const_folds, 2);
}

#[test]
fn test_rattle_f32_sqrt_intrinsic_lowering_and_v8_exec() {
    // Build a minimal WASM module:
    //   func 0 (exported "__rattle_f32_sqrt"): (f32) -> f32 { local.get 0 }
    //   func 1 (exported "caller"): (f32) -> f32 { local.get 0; call 0 }
    // Verify rattle_wasm_opt lowers `call 0` to `f32.sqrt` (0x91) and executes exactly in V8.
    let mut wasm = Vec::new();
    wasm.extend_from_slice(b"\x00asm\x01\x00\x00\x00");
    // Type section (1): 1 type: (f32) -> (f32)
    wasm.extend_from_slice(&[0x01, 0x06, 0x01, 0x60, 0x01, 0x7D, 0x01, 0x7D]);
    // Function section (3): 2 funcs, both type 0
    wasm.extend_from_slice(&[0x03, 0x03, 0x02, 0x00, 0x00]);
    // Export section (7): "__rattle_f32_sqrt" -> 0, "caller" -> 1
    let mut exp = vec![0x02];
    exp.push(17); exp.extend_from_slice(b"__rattle_f32_sqrt"); exp.push(0x00); exp.push(0x00);
    exp.push(6);  exp.extend_from_slice(b"caller");            exp.push(0x00); exp.push(0x01);
    wasm.push(0x07); wasm.push(exp.len() as u8); wasm.extend_from_slice(&exp);
    // Code section (10)
    let f0 = [0x00u8, 0x20, 0x00, 0x0B];
    let f1 = [0x00u8, 0x20, 0x00, 0x10, 0x00, 0x0B];
    let mut code = vec![0x02, f0.len() as u8];
    code.extend_from_slice(&f0);
    code.push(f1.len() as u8);
    code.extend_from_slice(&f1);
    wasm.push(0x0A); wasm.push(code.len() as u8); wasm.extend_from_slice(&code);

    let (opt, rep) = crate::wasm_opt::optimize_wasm_bytes(&wasm, &OptConfig::default()).unwrap();
    assert_eq!(rep.intrinsics_lowered, 1);
    assert!(opt.len() < wasm.len());

    let p = "/tmp/test_sqrt_intr_opt.wasm";
    std::fs::write(p, &opt).unwrap();
    let js = format!(r#"
const fs = require('fs');
const b = fs.readFileSync('{}');
WebAssembly.instantiate(b, {{}}).then(({{instance}}) => {{
  const r = instance.exports.caller(2.0);
  if (Math.abs(r - Math.SQRT2) > 1e-7) throw new Error('bad sqrt: ' + r);
  if (instance.exports.caller(9.0) !== 3.0) throw new Error('bad sqrt 9');
  console.log('SQRT_INTR_V8_OK');
}}).catch(e => {{ console.error(e); process.exit(1); }});
"#, p);
    let out = std::process::Command::new("node").arg("-e").arg(&js).output().expect("node failed");
    assert!(out.status.success(), "V8 failed: {}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).contains("SQRT_INTR_V8_OK"));
}

#[test]
fn test_wave2_fp_algebraic_and_sign_rules() {
    let mut rep = OptReport::default();
    let mut insns = vec![
        Insn::U32(0x20, 0),
        Insn::F32Const((-1.0f32).to_le_bytes()),
        Insn::Simple(0x94), // x * -1.0 -> f32.neg
        Insn::F32Const((1.0f32).to_le_bytes()),
        Insn::Simple(0x94), // * 1.0 -> identity
        Insn::F32Const((-0.0f32).to_le_bytes()),
        Insn::Simple(0x92), // + (-0.0) -> identity
        Insn::F32Const((0.0f32).to_le_bytes()),
        Insn::Simple(0x93), // - (+0.0) -> identity
        Insn::F32Const((3.0f32).to_le_bytes()),
        Insn::Simple(0x94), // neg(x) * 3.0 -> x * -3.0
        Insn::Simple(0x0B),
    ];
    while bytecode_rewrite_pass(&mut insns, false, &mut rep) {}
    assert_eq!(
        insns,
        vec![
            Insn::U32(0x20, 0),
            Insn::F32Const((-3.0f32).to_le_bytes()),
            Insn::Simple(0x94),
            Insn::Simple(0x0B),
        ]
    );
    assert_eq!(rep.float_sign_opts, 2);
    assert_eq!(rep.identity_elims, 3);
}

#[test]
fn test_wave2_mul2_shl_shr_and_unsigned_bounds() {
    let mut rep = OptReport::default();
    let mut insns = vec![
        Insn::U32(0x20, 0),
        Insn::F32Const((2.0f32).to_le_bytes()),
        Insn::Simple(0x94), // get 0 * 2.0 -> get 0 + get 0
        Insn::U32(0x20, 1),
        Insn::I32Const(8),
        Insn::Simple(0x74),
        Insn::I32Const(8),
        Insn::Simple(0x76), // (x << 8) >>u 8 -> x & 0x00FF_FFFF
        Insn::I32Const(0),
        Insn::Simple(0x49), // <u 0 -> drop; 0
        Insn::Simple(0x0B),
    ];
    while bytecode_rewrite_pass(&mut insns, false, &mut rep) {}
    assert_eq!(
        insns,
        vec![
            Insn::U32(0x20, 0),
            Insn::U32(0x20, 0),
            Insn::Simple(0x92),
            Insn::U32(0x20, 1),
            Insn::I32Const(0x00FF_FFFF),
            Insn::Simple(0x71),
            Insn::Simple(0x1A),
            Insn::I32Const(0),
            Insn::Simple(0x0B),
        ]
    );
    assert_eq!(rep.float_sign_opts, 1);
    assert_eq!(rep.assoc_folds, 1);
}

#[test]
fn test_wave2_canonicalize_neg_fp_adds_merges_pool() {
    let mut rep = OptReport::default();
    let mut locals = Vec::new();
    let mut insns = vec![
        Insn::U32(0x20, 0),
        Insn::F32Const((3.14159f32).to_le_bytes()),
        Insn::Simple(0x92),
        Insn::F32Const((-3.14159f32).to_le_bytes()),
        Insn::Simple(0x92),
        Insn::F32Const((3.14159f32).to_le_bytes()),
        Insn::Simple(0x92),
        Insn::F32Const((-3.14159f32).to_le_bytes()),
        Insn::Simple(0x92),
        Insn::Simple(0x0B),
    ];
    canonicalize_neg_fp_adds(&mut insns, &mut rep);
    assert_eq!(rep.float_sign_opts, 2);
    pool_constants(1, &mut locals, &mut insns, &mut rep);
    // All 3 sites share 1 single f32 pooled constant local!
    assert_eq!(rep.consts_pooled, 1);
    assert_eq!(locals, vec![(1, 0x7D)]);
}

#[test]
fn test_wave3_fp_min_max_copysign_and_nearest() {
    let mut rep = OptReport::default();
    let mut insns = vec![
        Insn::F32Const((2.5f32).to_le_bytes()),
        Insn::Simple(0x90), // nearest(2.5) = 2.0 (tie to even)
        Insn::F32Const((3.5f32).to_le_bytes()),
        Insn::Simple(0x90), // nearest(3.5) = 4.0 (tie to even)
        Insn::Simple(0x96), // min(2.0, 4.0) = 2.0
        Insn::F32Const((-0.0f32).to_le_bytes()),
        Insn::Simple(0x98), // copysign(2.0, -0.0) = -2.0
        Insn::U32(0x20, 0),
        Insn::U32(0x20, 0),
        Insn::Simple(0x97), // max(x, x) -> x
        Insn::Simple(0x0B),
    ];
    while bytecode_rewrite_pass(&mut insns, false, &mut rep) {}
    assert_eq!(
        insns,
        vec![
            Insn::F32Const((-2.0f32).to_le_bytes()),
            Insn::U32(0x20, 0),
            Insn::Simple(0x0B),
        ]
    );
    assert_eq!(rep.const_folds, 4);
    assert_eq!(rep.self_op_elims, 1);
}

#[test]
fn test_wave3_select_same_arm_and_eqz_swap() {
    let mut rep = OptReport::default();
    let mut insns = vec![
        Insn::U32(0x20, 0),
        Insn::U32(0x20, 0),
        Insn::U32(0x20, 2),
        Insn::Simple(0x1B), // select(x, x, c) -> x
        Insn::U32(0x20, 1),
        Insn::U32(0x20, 2),
        Insn::U32(0x20, 3),
        Insn::Simple(0x45),
        Insn::Simple(0x1B), // select(y, z, eqz(c)) -> select(z, y, c)
        Insn::Simple(0x0B),
    ];
    while bytecode_rewrite_pass(&mut insns, false, &mut rep) {}
    assert_eq!(
        insns,
        vec![
            Insn::U32(0x20, 0),
            Insn::U32(0x20, 2),
            Insn::U32(0x20, 1),
            Insn::U32(0x20, 3),
            Insn::Simple(0x1B),
            Insn::Simple(0x0B),
        ]
    );
    assert_eq!(rep.select_folds, 2);
}

#[test]
fn test_wave4_const_cmp_and_double_eqz_select() {
    let mut rep = OptReport::default();
    let mut insns = vec![
        Insn::I32Const(5),
        Insn::I32Const(10),
        Insn::Simple(0x48), // 5 <s 10 -> 1
        Insn::I32Const(-1),
        Insn::I32Const(1),
        Insn::Simple(0x49), // 0xFFFF_FFFF <u 1 -> 0
        Insn::I64Const(7),
        Insn::I64Const(7),
        Insn::Simple(0x51), // 7 == 7 -> 1
        Insn::Simple(0x45),
        Insn::Simple(0x45),
        Insn::Simple(0x1B), // eqz; eqz; select -> select
        Insn::Simple(0x0B),
    ];
    while bytecode_rewrite_pass(&mut insns, false, &mut rep) {}
    assert_eq!(insns, vec![Insn::I32Const(1), Insn::Simple(0x0B)]);
    assert_eq!(rep.const_folds, 3);
    assert_eq!(rep.select_folds, 1);

    let mut rep2 = OptReport::default();
    let mut insns2 = vec![
        Insn::U32(0x20, 0),
        Insn::U32(0x20, 1),
        Insn::U32(0x20, 2),
        Insn::Simple(0x45),
        Insn::Simple(0x45),
        Insn::Simple(0x1B), // eqz; eqz; select -> select
        Insn::Simple(0x0B),
    ];
    while bytecode_rewrite_pass(&mut insns2, false, &mut rep2) {}
    assert_eq!(
        insns2,
        vec![
            Insn::U32(0x20, 0),
            Insn::U32(0x20, 1),
            Insn::U32(0x20, 2),
            Insn::Simple(0x1B),
            Insn::Simple(0x0B),
        ]
    );
    assert_eq!(rep2.branch_cond_opts, 1);
}

#[test]
fn test_wave5_bitcount_rotate_conv_and_reinterpret_roundtrips() {
    let mut rep = OptReport::default();
    let mut insns = vec![
        Insn::I32Const(0x0000_00F0),
        Insn::Simple(0x69), // popcnt -> 4
        Insn::Simple(0xB2), // f32.convert_i32_s -> 4.0f32
        Insn::Simple(0xBB), // f64.promote_f32 -> 4.0f64
        Insn::U32(0x20, 0),
        Insn::Simple(0xBC), // i32.reinterpret_f32
        Insn::Simple(0xBE), // f32.reinterpret_i32 -> identity
        Insn::Simple(0x0B),
    ];
    while bytecode_rewrite_pass(&mut insns, false, &mut rep) {}
    assert_eq!(
        insns,
        vec![
            Insn::F64Const((4.0f64).to_le_bytes()),
            Insn::U32(0x20, 0),
            Insn::Simple(0x0B),
        ]
    );
    assert_eq!(rep.const_folds, 3);
    assert_eq!(rep.identity_elims, 1);
}

#[test]
fn test_wave6_tail_br_zero_and_return_cleanup() {
    let mut rep = OptReport::default();
    let mut insns = vec![
        Insn::Block(0x02, vec![0x40]),
        Insn::U32(0x20, 0),
        Insn::U32(0x0C, 0), // redundant br 0 before block end -> dropped
        Insn::Simple(0x0B),
        Insn::Block(0x03, vec![0x40]),
        Insn::U32(0x0C, 0), // loop back-edge br 0 -> MUST BE KEPT!
        Insn::Simple(0x0B),
        Insn::Simple(0x0F), // redundant return before func end -> dropped
        Insn::Simple(0x0B),
    ];
    assert!(tail_branch_cleanup_pass(&mut insns, &mut rep));
    assert_eq!(rep.cf_folds, 2);
    assert_eq!(
        insns,
        vec![
            Insn::Block(0x02, vec![0x40]),
            Insn::U32(0x20, 0),
            Insn::Simple(0x0B),
            Insn::Block(0x03, vec![0x40]),
            Insn::U32(0x0C, 0),
            Insn::Simple(0x0B),
            Insn::Simple(0x0B),
        ]
    );
}

#[test]
fn test_wave7_if_empty_arm_and_pure_drop() {
    let mut rep = OptReport::default();
    let mut insns = vec![
        // if (0x40) <empty> else (local.get 0; drop) end -> eqz; if (0x40) (local.get 0; drop) end
        Insn::U32(0x20, 0),
        Insn::Block(0x04, vec![0x40]),
        Insn::Simple(0x05),
        Insn::U32(0x20, 1),
        Insn::Simple(0x1A),
        Insn::Simple(0x0B),
        // if (0x40) (local.get 1; drop) else <empty> end -> if (0x40) (local.get 1; drop) end
        Insn::U32(0x20, 0),
        Insn::Block(0x04, vec![0x40]),
        Insn::U32(0x20, 1),
        Insn::Simple(0x1A),
        Insn::Simple(0x05),
        Insn::Simple(0x0B),
        // pure binop + drop -> removed
        Insn::I32Const(3),
        Insn::I32Const(4),
        Insn::Simple(0x6A),
        Insn::Simple(0x1A),
        // pure unop + drop -> removed
        Insn::U32(0x20, 0),
        Insn::Simple(0x45),
        Insn::Simple(0x1A),
        Insn::Simple(0x0B),
    ];
    while super::passes::if_empty_arm_cleanup_pass(&mut insns, &mut rep)
        || super::passes::pure_drop_cleanup_pass(&mut insns, &mut rep)
    {}
    assert_eq!(
        insns,
        vec![
            Insn::U32(0x20, 0),
            Insn::Simple(0x45),
            Insn::Block(0x04, vec![0x40]),
            Insn::U32(0x20, 1),
            Insn::Simple(0x1A),
            Insn::Simple(0x0B),
            Insn::U32(0x20, 0),
            Insn::Block(0x04, vec![0x40]),
            Insn::U32(0x20, 1),
            Insn::Simple(0x1A),
            Insn::Simple(0x0B),
            Insn::Simple(0x0B),
        ]
    );
    assert_eq!(rep.cf_folds, 2);
    assert_eq!(rep.dead_stores_removed, 2);
}

#[test]
fn test_wave7_global_const_pool_and_v8_exec() {
    // Module with two exported functions that share an f32 constant (3.1415927) twice each (4 uses total)
    let pi_bytes = 3.1415927f32.to_le_bytes();
    let mut wasm = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];
    // Type section (1): () -> f32
    let sec1 = vec![0x01, 0x60, 0x00, 0x01, 0x7D];
    wasm.push(1);
    wasm.push(sec1.len() as u8);
    wasm.extend_from_slice(&sec1);
    // Function section (3): 2 funcs of type 0
    let sec3 = vec![0x02, 0x00, 0x00];
    wasm.push(3);
    wasm.push(sec3.len() as u8);
    wasm.extend_from_slice(&sec3);
    // Export section (7): "a" -> 0, "b" -> 1
    let sec7 = vec![0x02, 0x01, b'a', 0x00, 0x00, 0x01, b'b', 0x00, 0x01];
    wasm.push(7);
    wasm.push(sec7.len() as u8);
    wasm.extend_from_slice(&sec7);
    // Code section (10): each returns pi + pi
    let mut body = vec![0x00, 0x43];
    body.extend_from_slice(&pi_bytes);
    body.push(0x43);
    body.extend_from_slice(&pi_bytes);
    body.push(0x92); // f32.add
    body.push(0x0B); // end
    let mut sec10 = vec![0x02];
    sec10.push(body.len() as u8);
    sec10.extend_from_slice(&body);
    sec10.push(body.len() as u8);
    sec10.extend_from_slice(&body);
    wasm.push(10);
    wasm.push(sec10.len() as u8);
    wasm.extend_from_slice(&sec10);

    let cfg = OptConfig {
        bytecode_opt: false, // keep pi + pi un-folded so global pooler sees 4 uses
        ..OptConfig::default()
    };
    let (opt, rep) = optimize_wasm_bytes(&wasm, &cfg).expect("optimize");
    assert!(rep.consts_pooled >= 1, "expected global constant pooling, got {:?}", rep);
    assert!(opt.len() <= wasm.len(), "optimized {} > raw {}", opt.len(), wasm.len());
}

#[test]
fn test_wave8_immutable_global_copy_prop_eliminates_prologue() {
    // Module with 1 immutable f32 global (0) copied into local 0, read twice, returned as sum.
    let c_bytes = 2.5f32.to_le_bytes();
    let mut wasm = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];
    // Type section (1): () -> f32
    let sec1 = vec![0x01, 0x60, 0x00, 0x01, 0x7D];
    wasm.push(1); wasm.push(sec1.len() as u8); wasm.extend_from_slice(&sec1);
    // Function section (3): 1 func of type 0
    let sec3 = vec![0x01, 0x00];
    wasm.push(3); wasm.push(sec3.len() as u8); wasm.extend_from_slice(&sec3);
    // Global section (6): 1 immutable f32 global = 2.5
    let mut sec6 = vec![0x01, 0x7D, 0x00, 0x43];
    sec6.extend_from_slice(&c_bytes);
    sec6.push(0x0B);
    wasm.push(6); wasm.push(sec6.len() as u8); wasm.extend_from_slice(&sec6);
    // Export section (7): "f" -> func 0
    let sec7 = vec![0x01, 0x01, b'f', 0x00, 0x00];
    wasm.push(7); wasm.push(sec7.len() as u8); wasm.extend_from_slice(&sec7);
    // Code section (10): 1 f32 local; global.get 0; local.set 0; i32.const 0; drop (barrier -> non-adj); local.get 0; local.get 0; f32.add; end
    let body = vec![
        0x01, 0x01, 0x7D,
        0x23, 0x00, // global.get 0
        0x21, 0x00, // local.set 0
        0x43, 0x00, 0x00, 0x80, 0x3F, // f32.const 1.0
        0x20, 0x00, // local.get 0
        0x92,       // f32.add
        0x20, 0x00, // local.get 0
        0x92,       // f32.add
        0x0B,       // end
    ];
    let mut sec10 = vec![0x01, body.len() as u8];
    sec10.extend_from_slice(&body);
    wasm.push(10); wasm.push(sec10.len() as u8); wasm.extend_from_slice(&sec10);

    let (opt, rep) = optimize_wasm_bytes(&wasm, &OptConfig::default()).expect("optimize");
    assert!(rep.local_props >= 1, "expected global copy prop, got {:?}", rep);
    assert!(rep.dead_locals_removed >= 1, "expected local slot freed, got {:?}", rep);
    assert!(opt.len() < wasm.len(), "expected strict shrink: {} vs {}", opt.len(), wasm.len());
}

#[test]
fn test_strip_custom_preserves_rattle_sab_layout_and_replaces_without_duplication() {
    use super::sab_layout::{
        append_sab_custom_section, decode_rsab_payload, pack_slots, parse_manifest,
        SAB_SECTION_NAME,
    };

    // Minimal valid WASM module: () -> i32 returning 7
    let mut raw = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];
    let push_sec = |id: u8, body: &[u8], out: &mut Vec<u8>| {
        out.push(id);
        write_uleb32(body.len() as u32, out);
        out.extend_from_slice(body);
    };
    push_sec(1, &[1, 0x60, 0, 1, 0x7F], &mut raw);
    push_sec(3, &[1, 0], &mut raw);
    push_sec(7, &[1, 1, b'f', 0x00, 0], &mut raw);
    push_sec(10, &[1, 4, 0, 0x41, 7, 0x0B], &mut raw);
    // Add an unrelated custom section ("producers") that MUST be stripped
    let mut prod_body = Vec::new();
    let prod_name = b"producers";
    write_uleb32(prod_name.len() as u32, &mut prod_body);
    prod_body.extend_from_slice(prod_name);
    prod_body.extend_from_slice(b"dummy");
    push_sec(0, &prod_body, &mut raw);

    // Attach initial RSAB v1 custom section (2 slots)
    let m1 = parse_manifest("1 stats f32 12\n2 bell i32 1 atomic\n").unwrap();
    let d1 = pack_slots(&m1).unwrap();
    let with_rsab = append_sab_custom_section(&raw, &d1.entries).unwrap();

    // Optimize with strip_custom = true: must strip "producers" and preserve "rattle_sab_layout"
    let (opt, rep) = optimize_wasm_bytes(&with_rsab, &OptConfig::default()).expect("opt failed");
    assert_eq!(rep.custom_sections_stripped, 1, "expected only non-RSAB custom section stripped");

    let extract_rsab_sections = |bytes: &[u8]| -> Vec<Vec<u8>> {
        let mut found = Vec::new();
        let mut i = 8usize;
        while i < bytes.len() {
            let sid = bytes[i];
            i += 1;
            let slen = read_uleb32(bytes, &mut i).unwrap() as usize;
            let payload = &bytes[i..i + slen];
            i += slen;
            if sid == 0 {
                let mut p = 0usize;
                let nlen = read_uleb32(payload, &mut p).unwrap() as usize;
                let name = &payload[p..p + nlen];
                if name == SAB_SECTION_NAME.as_bytes() {
                    found.push(payload[p + nlen..].to_vec());
                } else {
                    panic!("unexpected custom section survived strip_custom: {:?}", std::str::from_utf8(name));
                }
            }
        }
        found
    };

    let secs1 = extract_rsab_sections(&opt);
    assert_eq!(secs1.len(), 1, "expected exactly 1 preserved rattle_sab_layout section");
    let decoded1 = decode_rsab_payload(&secs1[0], Some(d1.total_bytes)).unwrap();
    assert_eq!(decoded1, d1.entries);

    // Re-running append_sab_custom_section with a smaller manifest must REPLACE, not duplicate
    let m2 = parse_manifest("99 bell i32 1 atomic\n").unwrap();
    let d2 = pack_slots(&m2).unwrap();
    let replaced = append_sab_custom_section(&opt, &d2.entries).unwrap();
    let secs2 = extract_rsab_sections(&replaced);
    assert_eq!(secs2.len(), 1, "re-running --slots must replace rather than duplicate rattle_sab_layout");
    let decoded2 = decode_rsab_payload(&secs2[0], Some(d2.total_bytes)).unwrap();
    assert_eq!(decoded2, d2.entries);
}

#[test]
fn test_wave9_bool_norm_cleanup() {
    use super::passes::bool_norm_cleanup_pass;
    // 1. i32.const 0; i32.eq -> i32.eqz (-2 B, -1 op)
    let mut r = OptReport::default();
    let mut insns = vec![
        Insn::U32(0x20, 0),
        Insn::I32Const(0),
        Insn::Simple(0x46),
        Insn::Simple(0x0B),
    ];
    assert!(bool_norm_cleanup_pass(&mut insns, &mut r));
    assert_eq!(insns, vec![Insn::U32(0x20, 0), Insn::Simple(0x45), Insn::Simple(0x0B)]);
    assert_eq!(r.eqz_rewrites, 1);

    // 2. <bool_prod>; i32.const 0; i32.ne -> <bool_prod> (-3 B, -2 ops)
    let mut r2 = OptReport::default();
    let mut insns2 = vec![
        Insn::U32(0x20, 0),
        Insn::U32(0x20, 1),
        Insn::Simple(0x48), // i32.lt_s (bool producer)
        Insn::I32Const(0),
        Insn::Simple(0x47), // i32.ne
        Insn::Simple(0x0B),
    ];
    assert!(bool_norm_cleanup_pass(&mut insns2, &mut r2));
    assert_eq!(
        insns2,
        vec![Insn::U32(0x20, 0), Insn::U32(0x20, 1), Insn::Simple(0x48), Insn::Simple(0x0B)]
    );

    // 3. <bool_prod>; i32.eqz; i32.eqz -> <bool_prod> (-2 B, -2 ops)
    let mut r3 = OptReport::default();
    let mut insns3 = vec![
        Insn::U32(0x20, 0),
        Insn::Simple(0x45), // i32.eqz (bool producer)
        Insn::Simple(0x45),
        Insn::Simple(0x45),
        Insn::Simple(0x0B),
    ];
    assert!(bool_norm_cleanup_pass(&mut insns3, &mut r3));
    assert_eq!(insns3, vec![Insn::U32(0x20, 0), Insn::Simple(0x45), Insn::Simple(0x0B)]);

    // 4. i32.const 0; i32.ne; select -> select (-3 B, -2 ops) for ANY i32
    let mut r4 = OptReport::default();
    let mut insns4 = vec![
        Insn::U32(0x20, 0),
        Insn::U32(0x20, 1),
        Insn::U32(0x20, 2),
        Insn::I32Const(0),
        Insn::Simple(0x47),
        Insn::Simple(0x1B),
        Insn::Simple(0x0B),
    ];
    assert!(bool_norm_cleanup_pass(&mut insns4, &mut r4));
    assert_eq!(
        insns4,
        vec![
            Insn::U32(0x20, 0),
            Insn::U32(0x20, 1),
            Insn::U32(0x20, 2),
            Insn::Simple(0x1B),
            Insn::Simple(0x0B),
        ]
    );

    // 5. Soundness guard: non-bool i32 followed by eqz; eqz must NOT be removed
    let mut r5 = OptReport::default();
    let mut insns5 = vec![
        Insn::U32(0x20, 0),
        Insn::Simple(0x45),
        Insn::Simple(0x45),
        Insn::Simple(0x0B),
    ];
    assert!(!bool_norm_cleanup_pass(&mut insns5, &mut r5));
    assert_eq!(insns5.len(), 4);
}

#[test]
fn test_work_op_static_size_and_counts() {
    use super::work_op::{analyze_wasm_work_op, WorkOp};
    assert_eq!(core::mem::size_of::<WorkOp>(), WorkOp::BYTE_SIZE);
    assert_eq!(core::mem::align_of::<WorkOp>(), 8);
    let a = WorkOp { branches: 1, mem_ops: 2, ..WorkOp::default() };
    let b = WorkOp { branches: 2, mem_ops: 2, ..WorkOp::default() };
    let c = WorkOp { branches: 1, mem_ops: 3, ..WorkOp::default() };
    assert!(a.dominates(&b));
    assert!(!b.dominates(&a));
    assert!(!a.dominates(&a));
    assert!(!b.dominates(&c));
    assert!(!c.dominates(&b));
    let mut w = WorkOp::default();
    w.branches = 5;
    w.domain = [1, 2, 3, 4];
    assert_eq!(w.to_words(), [5, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 4]);

    let urtext_wasm = std::fs::read("../examples/urtext-studio-wasm/web/urtext_engine.wasm").unwrap();
    let op = analyze_wasm_work_op(&urtext_wasm).unwrap();
    assert_eq!(op.branches, 59);
    assert_eq!(op.mem_ops, 92);
    assert_eq!(op.int_divs, 0);
    assert_eq!(op.fp_ops, 138);
    assert_eq!(op.fp_trans, 10);
    assert_eq!(op.calls, 0);
    assert_eq!(op.alloc_ops, 0);
}

#[test]
fn test_sab_layout_pack_decode_alignment_and_overlap_checks() {
    use super::sab_layout::{
        decode_rsab_payload, encode_rsab_payload, validate_entries, SabElemType, SabEntry,
        SAB_FLAG_ALIAS,
    };
    let slots = vec![
        SabEntry { id: 0, byte_offset: 0x0000, len: 16, elem_type: SabElemType::I32, flags: 0, reserved: 0 },
        SabEntry { id: 1, byte_offset: 0x0100, len: 512, elem_type: SabElemType::F32, flags: 0, reserved: 0 },
        SabEntry { id: 2, byte_offset: 0x0100, len: 512, elem_type: SabElemType::I32, flags: SAB_FLAG_ALIAS, reserved: 0 },
        SabEntry { id: 3, byte_offset: 0x2C000, len: 0xA000, elem_type: SabElemType::U16, flags: 0, reserved: 0 },
    ];
    assert!(validate_entries(&slots, Some(4 * 65536)).is_ok());
    let packed = encode_rsab_payload(&slots);
    assert_eq!(packed.len(), 8 + 4 * 16);
    assert_eq!(decode_rsab_payload(&packed, Some(4 * 65536)).unwrap(), slots);

    // Reject unaligned
    let bad_align = vec![SabEntry { id: 9, byte_offset: 2, len: 4, elem_type: SabElemType::F32, flags: 0, reserved: 0 }];
    assert!(validate_entries(&bad_align, Some(65536)).is_err());

    // Reject overlap without SAB_FLAG_ALIAS
    let bad_overlap = vec![
        SabEntry { id: 1, byte_offset: 0x0100, len: 8, elem_type: SabElemType::F32, flags: 0, reserved: 0 },
        SabEntry { id: 2, byte_offset: 0x0110, len: 8, elem_type: SabElemType::F32, flags: 0, reserved: 0 },
    ];
    assert!(validate_entries(&bad_overlap, Some(65536)).is_err());

    // Reject overflow past max_bytes
    let bad_bound = vec![SabEntry { id: 3, byte_offset: 0x0100, len: 64, elem_type: SabElemType::F32, flags: 0, reserved: 0 }];
    assert!(validate_entries(&bad_bound, Some(0x0180)).is_err());
}

#[test]
fn test_rattle_sab_layout_custom_section_preserved_while_other_custom_stripped() {
    use super::sab_layout::{decode_rsab_payload, encode_rsab_payload, SabElemType, SabEntry, SAB_SECTION_NAME};
    let mut raw = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];
    // Dummy custom section (should be stripped)
    let dummy_name = b"dummy_meta";
    let dummy_len = 1 + dummy_name.len() + 2;
    raw.push(0);
    raw.push(dummy_len as u8);
    raw.push(dummy_name.len() as u8);
    raw.extend_from_slice(dummy_name);
    raw.extend_from_slice(&[1, 2]);
    // RSAB custom section (must be preserved)
    let slots = [SabEntry { id: 0, byte_offset: 0, len: 16, elem_type: SabElemType::I32, flags: 0, reserved: 0 }];
    let desc = encode_rsab_payload(&slots);
    let name = SAB_SECTION_NAME.as_bytes();
    let sec_len = 1 + name.len() + desc.len();
    raw.push(0);
    raw.push(sec_len as u8);
    raw.push(name.len() as u8);
    raw.extend_from_slice(name);
    raw.extend_from_slice(&desc);

    let (opt, rep) = optimize_wasm_bytes(&raw, &OptConfig::default()).unwrap();
    assert_eq!(rep.custom_sections_stripped, 1);
    assert!(opt.windows(name.len()).any(|w| w == name));
    assert!(!opt.windows(dummy_name.len()).any(|w| w == dummy_name));
    assert_eq!(decode_rsab_payload(&desc, Some(65536)).unwrap(), slots);
}

#[test]
fn test_work_op_decoder_bugfixes_atomic_fence_and_fc_tables() {
    use super::work_op::analyze_wasm_work_op_extended;
    // Helper: wrap a single function body inside a minimal valid WASM module
    fn wrap_body(body_ops: &[u8]) -> Vec<u8> {
        let mut m = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];
        let mut func_body = vec![0x00]; // 0 local decls
        func_body.extend_from_slice(body_ops);
        func_body.push(0x0B); // end
        let mut code_sec = vec![0x01]; // 1 function
        code_sec.push(func_body.len() as u8);
        code_sec.extend_from_slice(&func_body);
        m.push(10); // Code section id
        m.push(code_sec.len() as u8);
        m.extend_from_slice(&code_sec);
        m
    }

    // 1. 0xFE 0x03 0x00 (atomic.fence: NO memarg) followed by i32.div_s (0x6D) + br 0 (0x0C 0x00)
    let m1 = wrap_body(&[0xFE, 0x03, 0x00, 0x6D, 0x0C, 0x00]);
    let (op1, ext1) = analyze_wasm_work_op_extended(&m1).unwrap();
    assert_eq!(op1.mem_ops, 1);
    assert_eq!(op1.int_divs, 1);
    assert_eq!(op1.branches, 1);
    assert_eq!(ext1.atomic_ops, 1);

    // 2. 0xFC 12 (table.init, 2 immediates) + 0xFC 14 (table.copy, 2 immediates) + f32.sqrt (0x91)
    let m2 = wrap_body(&[0xFC, 12, 0x00, 0x00, 0xFC, 14, 0x00, 0x00, 0x91]);
    let (op2, ext2) = analyze_wasm_work_op_extended(&m2).unwrap();
    assert_eq!(op2.fp_trans, 1);
    assert_eq!(ext2.table_ops, 2);

    // 3. Truncated v128.const (0xFD 12 + only 4 bytes) must return Err, not silently clamp
    let m3 = wrap_body(&[0xFD, 12, 1, 2, 3, 4]);
    assert!(analyze_wasm_work_op_extended(&m3).is_err());
}

#[test]
fn test_work_op_extended_and_browser_work_op_256b_and_static_web() {
    use super::work_op::{
        analyze_wasm_work_op_extended, analyze_web_static, BrowserWorkOp, WorkOp, WorkOpVerdict,
    };

    // Extended scan on urtext_engine.wasm keeps scalar WorkOp identical & captures SIMD/loops
    let urtext_wasm =
        std::fs::read("../examples/urtext-studio-wasm/web/urtext_engine.wasm").unwrap();
    let (op, ext) = analyze_wasm_work_op_extended(&urtext_wasm).unwrap();
    assert_eq!(op.branches, 59);
    assert_eq!(op.mem_ops, 92);
    assert_eq!(op.fp_ops, 138);
    assert_eq!(op.fp_trans, 10);
    assert_eq!(ext.total_insns, 2390);
    assert_eq!(ext.local_ops + ext.global_ops, 999);
    assert!(ext.simd_ops > 0);
    assert!(ext.loop_blocks > 0);
    assert!(ext.max_loop_depth >= 1);
    assert!(ext.weighted_mem_ops >= op.mem_ops);

    // BrowserWorkOp frozen 256-byte #[repr(C)] layout + Pareto verdicts + projection + JSON
    assert_eq!(core::mem::size_of::<BrowserWorkOp>(), BrowserWorkOp::BYTE_SIZE);
    assert_eq!(core::mem::align_of::<BrowserWorkOp>(), 8);
    let mut base = BrowserWorkOp::from_work_op(&op);
    base.svg_alloc_ops = 262_824;
    base.dom_attr_ops = 1_100_000;
    base.skia_command_ops = 713;
    let mut cand = base;
    cand.svg_alloc_ops = 219_003;
    assert_eq!(cand.compare(&base), WorkOpVerdict::Dominates);
    assert!(cand.dominates(&base));
    assert!(cand.non_regressing(&base));
    assert_eq!(base.compare(&cand), WorkOpVerdict::Regressed);
    assert_eq!(base.compare(&base), WorkOpVerdict::Equal);
    let mut trade = cand;
    trade.skia_command_ops = 800;
    assert_eq!(trade.compare(&base), WorkOpVerdict::Tradeoff);

    // JSON round-trip & rejection of invalid inputs
    let j = cand.to_json();
    assert_eq!(BrowserWorkOp::from_json(&j).unwrap(), cand);
    let wrapped = format!("{{\"schema\":\"v2\",\"browser_work_op\":{j}}}");
    assert_eq!(BrowserWorkOp::from_json(&wrapped).unwrap(), cand);
    assert!(BrowserWorkOp::from_json("{\"svg_alloc_ops\":-1}").is_err());

    // Projection into 96-byte WorkOp preserves L0 & saturates cleanly
    let mut max_b = BrowserWorkOp::default();
    max_b.svg_alloc_ops = u64::MAX;
    max_b.html_alloc_ops = 10;
    let proj: WorkOp = max_b.to_work_op();
    assert_eq!(proj.domain[1], u64::MAX);

    // Zero-execution static HTML/CSS/JS analyzer on Urtext Studio index.html
    let html = std::fs::read_to_string("../examples/urtext-studio-wasm/web/index.html").unwrap();
    let st = analyze_web_static(&html);
    assert!(st.html_elements >= 250);
    assert!(st.css_rules >= 100);
    assert!(st.js_el_calls >= 250);
    assert!(st.js_el_static_attrs >= 1000);
    assert_eq!(st.js_raf_calls, 0, "Zero-rAF static invariant violated!");
}

#[test]
fn test_clean_room_cdp_ws_accept_json_and_ridge_loocv() {
    use super::cdp_workop::{fit_ridge_loocv, parse_json, ws_accept_key};

    // Official RFC 6455 Section 1.3 handshake test vector
    assert_eq!(
        ws_accept_key("dGhlIHNhbXBsZSBub25jZQ=="),
        "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
    );

    // Clean-room JSON parser
    let v = parse_json(r#"{"id":7,"result":{"value":{"ok":true,"n":42,"arr":[1,2,3]}}}"#).unwrap();
    assert_eq!(v.get("id").and_then(|x| x.as_u64()), Some(7));
    let val = v.get("result").and_then(|x| x.get("value")).unwrap();
    assert_eq!(val.get("ok").and_then(|x| x.as_bool()), Some(true));
    assert_eq!(val.get("n").and_then(|x| x.as_u64()), Some(42));
    assert_eq!(val.get("arr").and_then(|x| x.as_arr()).map(|a| a.len()), Some(3));

    // Pure-Rust weighted Ridge LOO-CV on exact linear relationship y = 10 + 4*x1 + 2*x2
    let x = vec![
        vec![1.0, 1.0, 2.0],
        vec![1.0, 3.0, 1.0],
        vec![1.0, 5.0, 4.0],
        vec![1.0, 7.0, 3.0],
        vec![1.0, 10.0, 6.0],
        vec![1.0, 14.0, 2.0],
        vec![1.0, 20.0, 8.0],
    ];
    let y: Vec<f64> = x.iter().map(|r| 10.0 + 4.0 * r[1] + 2.0 * r[2]).collect();
    let fit = fit_ridge_loocv(&x, &y).unwrap();
    assert!(fit.r2 > 0.9999, "expected R2 > 0.9999, got {}", fit.r2);
    assert!(fit.loo_mape_pct < 0.5, "expected LOO MAPE < 0.5%, got {}", fit.loo_mape_pct);
}

#[test]
fn test_platform_work_op_256b_shader_and_project_static_scan() {
    use super::platform_workop::{analyze_project_static, analyze_shader_static, PlatformWorkOp};
    use super::work_op::{WorkOp, WorkOpVerdict};
    use std::path::Path;

    // 1. Frozen 256-byte #[repr(C)] layout, Pareto verdicts, saturating projection, JSON codec
    assert_eq!(core::mem::size_of::<PlatformWorkOp>(), PlatformWorkOp::BYTE_SIZE);
    assert_eq!(core::mem::align_of::<PlatformWorkOp>(), 8);
    let mut base = PlatformWorkOp::default();
    base.webgl_draw_ops = 120;
    base.webgpu_cmd_ops = 48;
    base.webgl_upload_bytes = 65_536;
    base.webgpu_upload_bytes = 131_072;
    base.audio_node_ops = 14;
    base.reflow_getter_ops = 9;
    base.indexeddb_ops = 5;

    let mut cand = base;
    cand.webgl_draw_ops = 90;
    assert_eq!(cand.compare(&base), WorkOpVerdict::Dominates);
    assert!(cand.dominates(&base));
    assert!(cand.non_regressing(&base));
    assert_eq!(base.compare(&cand), WorkOpVerdict::Regressed);
    assert_eq!(base.compare(&base), WorkOpVerdict::Equal);

    let mut trade = cand;
    trade.reflow_getter_ops = 12;
    assert_eq!(trade.compare(&base), WorkOpVerdict::Tradeoff);

    // JSON round-trip (direct and wrapped) + negative rejection
    let j = cand.to_json();
    assert_eq!(PlatformWorkOp::from_json(&j).unwrap(), cand);
    let wrapped = format!("{{\"schema\":\"rattle.full_work_op.v3\",\"platform_work_op\":{j}}}");
    assert_eq!(PlatformWorkOp::from_json(&wrapped).unwrap(), cand);
    assert!(PlatformWorkOp::from_json("{\"webgl_draw_ops\":-1}").is_err());

    // Projection into frozen 96-byte WorkOp saturates cleanly without overflow
    let mut max_p = PlatformWorkOp::default();
    max_p.webgl_upload_bytes = u64::MAX;
    max_p.webgpu_upload_bytes = 42;
    max_p.webgpu_cmd_ops = u64::MAX;
    max_p.webgl_draw_ops = 7;
    let proj: WorkOp = max_p.to_work_op();
    assert_eq!(proj.alloc_bytes, u64::MAX);
    assert_eq!(proj.domain[0], u64::MAX);

    // 2. Static WGSL shader analyzer (ignores comments, counts entry points, loops, textures, barriers, transcendentals)
    let wgsl = r#"
        // sin(x) in comment must be ignored
        /* for (var k = 0; k < 10; k++) { workgroupBarrier(); } */
        @compute @workgroup_size(64)
        fn cs_main(@builtin(global_invocation_id) id: vec3<u32>) {
            for (var i: u32 = 0u; i < 8u; i = i + 1u) {
                if (i > 2u) {
                    let s = textureLoad(tex0, vec2<i32>(0, 0), 0);
                    let v = sin(s.x) + sqrt(s.y);
                    workgroupBarrier();
                }
            }
        }
        @fragment
        fn fs_main() -> @location(0) vec4<f32> {
            return textureSample(tex1, samp, vec2<f32>(0.5, 0.5));
        }
    "#;
    let sh = analyze_shader_static(wgsl);
    assert_eq!(sh.shader_files, 1);
    assert_eq!(sh.entry_points, 2);
    assert_eq!(sh.loops, 1);
    assert_eq!(sh.branches, 1);
    assert_eq!(sh.texture_ops, 2);
    assert_eq!(sh.barrier_ops, 1);
    assert_eq!(sh.transcendental_ops, 2);

    // 3. Recursive static project scan on Urtext Studio web directory
    let proj = analyze_project_static(Path::new("../examples/urtext-studio-wasm/web")).unwrap();
    assert!(proj.html_files >= 1);
    assert!(proj.js_ts_files >= 1);
    assert!(proj.wasm_files >= 1);
    assert_eq!(proj.web.js_raf_calls, 0, "Zero-rAF project invariant violated!");
    assert!(proj.platform_sinks.audio_sinks > 0);
    assert!(proj.platform_sinks.worker_and_atomics_sinks > 0);
    assert!(proj.wasm_ext.total_insns >= 2390);
    let pj = proj.to_json();
    assert!(pj.contains("\"platform_sinks\"") && pj.contains("\"shader\"") && pj.contains("\"wasm_extended\""));
}

#[test]
fn test_wave106_audit_remediations_utf8_surrogates_direct_scan_and_ridge_guards() {
    use super::cdp_workop::{fit_ridge_loocv, parse_json, JsonVal};
    use super::platform_workop::analyze_project_static;
    use super::work_op::analyze_web_static;
    use std::path::Path;

    // 1. JSON parser: reject trailing garbage, decode UTF-16 surrogate pair (\uD834\uDD1E = U+1D11E '𝄞'), finite u64 guard
    assert!(parse_json("123 trailing").is_err());
    assert!(parse_json("{\"a\":1} extra").is_err());
    let clef = parse_json(r#"{"clef":"\uD834\uDD1E","ok":true}"#).unwrap();
    assert_eq!(clef.get("clef").and_then(|v| v.as_str()), Some("\u{1D11E}"));
    assert_eq!(JsonVal::Num(f64::INFINITY).as_u64(), None);
    assert_eq!(JsonVal::Num(f64::NAN).as_u64(), None);
    assert_eq!(JsonVal::Num(-1.0).as_u64(), None);
    assert_eq!(JsonVal::Num(42.0).as_u64(), Some(42));

    // 2. Direct project scan: zero phantom HTML nodes from .js/.mjs/.css files
    // (copy top-level web bundle files so compiled .svg benchmark fixtures in subdirs do not skew HTML count)
    let web_root = Path::new("../examples/urtext-studio-wasm/web");
    let single_html =
        analyze_web_static(&std::fs::read_to_string(web_root.join("index.html")).unwrap());
    let web_tmp = std::env::temp_dir().join("rattle_w106_urtext_web_bundle");
    let _ = std::fs::remove_dir_all(&web_tmp);
    std::fs::create_dir_all(&web_tmp).unwrap();
    for entry in std::fs::read_dir(web_root).unwrap().flatten() {
        let ep = entry.path();
        if ep.is_file() {
            let ext = ep.extension().and_then(|s| s.to_str()).unwrap_or("");
            if matches!(ext, "html" | "htm" | "js" | "mjs" | "css") {
                std::fs::copy(&ep, web_tmp.join(ep.file_name().unwrap())).unwrap();
            }
        }
    }
    let proj = analyze_project_static(&web_tmp).unwrap();
    let _ = std::fs::remove_dir_all(&web_tmp);
    assert_eq!(
        proj.web.html_elements, single_html.html_elements,
        "direct .js/.mjs/.css scan must not add phantom HTML nodes"
    );

    // 3. Multi-byte UTF-8 musical glyphs + literal "</script>" in JS + HTML prose false-positive isolation
    let tmp = std::env::temp_dir().join("rattle_w106_audit_test");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::write(
        tmp.join("page.html"),
        "<html><body><p>Worker fetch caches localStorage</p><script>const s = '𝄞♩♭♯'; // AudioContext\n</script></body></html>",
    )
    .unwrap();
    std::fs::write(
        tmp.join("app.js"),
        "const tag = '</script>'; const g = '𝄞'; const c = document.createElement('div');\n",
    )
    .unwrap();
    let p_tmp = analyze_project_static(&tmp).unwrap();
    assert_eq!(p_tmp.web.html_elements, 4, "exact 4 HTML tags (html,body,p,script), zero from app.js");
    assert_eq!(p_tmp.web.js_create_element, 1, "literal '</script>' in app.js must not truncate JS scan");
    assert_eq!(p_tmp.platform_sinks.worker_and_atomics_sinks, 0, "HTML prose must not trigger JS sinks");
    assert_eq!(p_tmp.platform_sinks.net_and_stream_sinks, 0, "HTML prose must not trigger net sinks");
    assert_eq!(p_tmp.platform_sinks.storage_and_idb_sinks, 0, "HTML prose must not trigger storage sinks");
    assert_eq!(p_tmp.platform_sinks.audio_sinks, 0, "commented AudioContext must not trigger audio sinks");
    let _ = std::fs::remove_dir_all(&tmp);

    // 4. Ridge solver guards: reject ragged matrices and non-finite inputs cleanly (zero panic)
    let ragged = vec![vec![1.0, 2.0], vec![1.0], vec![1.0, 4.0]];
    assert!(fit_ridge_loocv(&ragged, &[1.0, 2.0, 3.0]).is_none());
    let with_nan = vec![vec![1.0, f64::NAN], vec![1.0, 2.0], vec![1.0, 3.0]];
    assert!(fit_ridge_loocv(&with_nan, &[1.0, 2.0, 3.0]).is_none());
}

#[test]
fn test_wave107_overflow_free_decoder_br_table_o1_guard_and_loop_cap6() {
    use super::work_op::{analyze_wasm_work_op_extended, BrowserWorkOp};

    // Helper: wrap a single function body inside a valid WASM module
    let wrap_body = |insns: &[u8]| -> Vec<u8> {
        let mut wasm = b"\x00asm\x01\x00\x00\x00".to_vec();
        wasm.extend_from_slice(&[0x01, 0x04, 0x01, 0x60, 0x00, 0x00]); // Type () -> ()
        wasm.extend_from_slice(&[0x03, 0x02, 0x01, 0x00]); // Function 0 -> type 0
        let mut body = vec![0x00]; // 0 local decls
        body.extend_from_slice(insns);
        body.push(0x0B); // end
        let mut code = vec![0x01]; // 1 body
        // ULEB32 body len
        let mut bl = body.len() as u32;
        loop {
            let mut b = (bl & 0x7F) as u8;
            bl >>= 7;
            if bl != 0 {
                b |= 0x80;
            }
            code.push(b);
            if bl == 0 {
                break;
            }
        }
        code.extend_from_slice(&body);
        wasm.push(0x0A); // Code section
        let mut cl = code.len() as u32;
        loop {
            let mut b = (cl & 0x7F) as u8;
            cl >>= 7;
            if cl != 0 {
                b |= 0x80;
            }
            wasm.push(b);
            if cl == 0 {
                break;
            }
        }
        wasm.extend_from_slice(&code);
        wasm
    };

    // 1. Crafted br_table with n = 0x0FFF_FFFF (268M targets) must fail in O(1), not loop
    let crafted_br_table = wrap_body(&[0x0E, 0xFF, 0xFF, 0xFF, 0x7F, 0x00]);
    assert!(analyze_wasm_work_op_extended(&crafted_br_table).is_err());

    // 2. Depth-8 nested loop caps weight at 10^6 = 1_000_000 (exact match to WorkOp.antt Section 8)
    let mut nested = Vec::new();
    for _ in 0..8 {
        nested.extend_from_slice(&[0x03, 0x40]); // loop void
    }
    nested.extend_from_slice(&[0x28, 0x02, 0x00]); // 1 x i32.load
    for _ in 0..8 {
        nested.push(0x0B); // end loop
    }
    let (op, ext) = analyze_wasm_work_op_extended(&wrap_body(&nested)).unwrap();
    assert_eq!(op.mem_ops, 1);
    assert_eq!(ext.max_loop_depth, 8);
    assert_eq!(ext.weighted_mem_ops, 1_000_000);

    // 3. Wrapper JSON missing ':' after key must be rejected
    assert!(BrowserWorkOp::from_json("{\"browser_work_op\" {}}").is_err());
}

#[test]
fn test_wave108_buildop_deep_loops_tarjan_scc_recursion_unbounded_and_shader_defects() {
    use super::build_op::{
        analyze_call_graph, analyze_js_build_op, analyze_shader_build_op, analyze_wasm_build_op,
        BuildOpReport,
    };

    // 1. Iterative Tarjan SCC: node 0 self-loop, {1,2,3} mutual cycle, 4->5->6->7 DAG (depth 3)
    let adj = vec![
        vec![0],    // 0 -> 0 (direct)
        vec![2],    // 1 -> 2
        vec![3],    // 2 -> 3
        vec![1, 4], // 3 -> 1 (mutual SCC {1,2,3}), 3 -> 4
        vec![5],    // 4 -> 5
        vec![6],    // 5 -> 6
        vec![7],    // 6 -> 7
        vec![],     // 7
    ];
    let cg = analyze_call_graph(&adj);
    assert_eq!(cg.direct_recursive, vec![0]);
    assert_eq!(cg.mutual_sccs, vec![vec![1, 2, 3]]);
    assert_eq!(cg.max_dag_depth, 4); // {1,2,3} -> 4 -> 5 -> 6 -> 7

    // Helper: build a valid WASM module with N () -> () functions
    let build_wasm_funcs = |bodies: &[Vec<u8>]| -> Vec<u8> {
        let mut wasm = b"\x00asm\x01\x00\x00\x00".to_vec();
        wasm.extend_from_slice(&[0x01, 0x04, 0x01, 0x60, 0x00, 0x00]); // 1 type () -> ()
        let mut fsec = vec![bodies.len() as u8];
        for _ in bodies {
            fsec.push(0x00);
        }
        wasm.push(0x03);
        wasm.push(fsec.len() as u8);
        wasm.extend_from_slice(&fsec);

        let mut csec = vec![bodies.len() as u8];
        for b in bodies {
            let mut full = vec![0x00]; // 0 locals
            full.extend_from_slice(b);
            full.push(0x0B); // end
            csec.push(full.len() as u8);
            csec.extend_from_slice(&full);
        }
        wasm.push(0x0A);
        let mut cl = csec.len() as u32;
        loop {
            let mut byte = (cl & 0x7F) as u8;
            cl >>= 7;
            if cl != 0 {
                byte |= 0x80;
            }
            wasm.push(byte);
            if cl == 0 {
                break;
            }
        }
        wasm.extend_from_slice(&csec);
        wasm
    };

    // 2. WASM: fn0 = depth-18 nested loops + unbounded inner loop (br 0, zero outward exits) + memory.grow in loop
    //          fn1 = direct recursion (call 1)
    //          fn2 <-> fn3 = mutual recursion (call 3 / call 2)
    let mut fn0 = Vec::new();
    for _ in 0..18 {
        fn0.extend_from_slice(&[0x03, 0x40]); // loop
    }
    fn0.extend_from_slice(&[0x41, 0x01, 0x40, 0x00, 0x1A]); // i32.const 1; memory.grow 0; drop
    fn0.extend_from_slice(&[0x0C, 0x00]); // br 0 (back-edge only -> unbounded!)
    for _ in 0..18 {
        fn0.push(0x0B);
    }
    let fn1 = vec![0x10, 0x01]; // call 1
    let fn2 = vec![0x10, 0x03]; // call 3
    let fn3 = vec![0x10, 0x02]; // call 2

    let mut rep = BuildOpReport::default();
    analyze_wasm_build_op(&build_wasm_funcs(&[fn0, fn1, fn2, fn3]), "synth.wasm", &mut rep).unwrap();
    assert_eq!(rep.summary.wasm_max_loop_depth, 18);
    assert_eq!(rep.summary.wasm_loop_depth_hist, [1; 16]);
    assert_eq!(rep.summary.wasm_loops_depth_ge_16, 2);
    assert_eq!(rep.summary.wasm_unbounded_loops, 1);
    assert_eq!(rep.summary.wasm_mem_grow_in_loops, 1);
    assert_eq!(rep.summary.wasm_direct_recursion, 1);
    assert_eq!(rep.summary.wasm_mutual_recursion_sccs, 1);
    assert!(rep.diagnostics.iter().any(|d| d.code == "WASM_UNBOUNDED_LOOP" && !d.remediation.is_empty()));
    assert!(rep.diagnostics.iter().any(|d| d.code == "WASM_DIRECT_RECURSION"));
    assert!(rep.diagnostics.iter().any(|d| d.code == "WASM_MUTUAL_RECURSION"));
    assert!(rep.diagnostics.iter().any(|d| d.code == "WASM_DEEP_LOOP_NESTING"));

    // 3. JS/TS: direct recursion, mutual recursion, unbounded while(true), rAF violation, reflow & DOM alloc in loop
    let js = r#"
        function fact(n) { return n <= 1 ? 1 : n * fact(n - 1); }
        function isEven(n) { return n === 0 ? true : isOdd(n - 1); }
        function isOdd(n) { return n === 0 ? false : isEven(n - 1); }
        function badUi(el) {
            requestAnimationFrame(() => {});
            while (true) { el.offsetWidth; el.style.width = '1px'; document.createElement('div'); }
        }
    "#;
    let mut jrep = BuildOpReport::default();
    analyze_js_build_op(js, "bad.js", &mut jrep);
    assert_eq!(jrep.summary.js_direct_recursion, 1);
    assert_eq!(jrep.summary.js_mutual_recursion_sccs, 1);
    assert_eq!(jrep.summary.js_unbounded_loops, 1);
    assert_eq!(jrep.summary.js_raf_violations, 1);
    assert_eq!(jrep.summary.js_reflow_in_loops, 1);
    assert_eq!(jrep.summary.js_dom_alloc_in_loops, 1);

    // 4. WGSL shader: unbounded `loop {}` + `workgroupBarrier()` inside `if` branch
    let wgsl = r#"
        @compute @workgroup_size(64)
        fn main() {
            if (x > 0u) {
                workgroupBarrier();
            }
            loop {
                a = a + 1u;
            }
        }
    "#;
    let mut srep = BuildOpReport::default();
    analyze_shader_build_op(wgsl, "bad.wgsl", &mut srep);
    assert_eq!(srep.summary.shader_barrier_in_branch, 1);
    assert_eq!(srep.summary.shader_unbounded_loops, 1);
    let json = srep.to_json();
    assert!(json.contains("\"SHADER_BARRIER_IN_BRANCH\"") && json.contains("\"remediation\""));
}

#[test]
fn test_wave113_audit_regressions_br_if_masking_rust_py_and_registry_diff() {
    use super::build_op::{analyze_js_build_op, analyze_wasm_build_op, BuildOpReport};
    use super::build_op_ext::{analyze_python_build_op, analyze_rattle_build_op, analyze_rust_build_op};
    use super::registry::diff_built_specs;

    // 1. WASM `loop { br_if 0 } end` (LLVM do-while fallthrough) MUST NOT trigger WASM_UNBOUNDED_LOOP
    let wasm_br_if = vec![
        0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00,
        0x01, 0x04, 0x01, 0x60, 0x00, 0x00, // type () -> ()
        0x03, 0x02, 0x01, 0x00, // 1 func
        0x0a, 0x0b, 0x01, 0x09, 0x00, // code: 1 body, 0 locals
        0x03, 0x40, // loop void
        0x41, 0x00, // i32.const 0
        0x0d, 0x00, // br_if 0 (conditional fallthrough!)
        0x0b,       // end loop
        0x0b,       // end func
    ];
    let mut rep_ok = BuildOpReport::default();
    assert!(analyze_wasm_build_op(&wasm_br_if, "llvm_loop.wasm", &mut rep_ok).is_ok());
    assert_eq!(rep_ok.summary.wasm_unbounded_loops, 0);

    // 2. WASM `loop { br 0 } end` (unconditional back-edge, zero exits) MUST trigger WASM_UNBOUNDED_LOOP
    let wasm_uncond = vec![
        0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00,
        0x01, 0x04, 0x01, 0x60, 0x00, 0x00,
        0x03, 0x02, 0x01, 0x00,
        0x0a, 0x09, 0x01, 0x07, 0x00,
        0x03, 0x40,
        0x0c, 0x00, // br 0 (unconditional!)
        0x0b,
        0x0b,
    ];
    let mut rep_bad = BuildOpReport::default();
    assert!(analyze_wasm_build_op(&wasm_uncond, "spin.wasm", &mut rep_bad).is_ok());
    assert_eq!(rep_bad.summary.wasm_unbounded_loops, 1);

    // 3. JS string literal containing `requestAnimationFrame` MUST NOT trigger JS_RAF_VIOLATION
    let mut jrep = BuildOpReport::default();
    analyze_js_build_op(
        "const hook = \"window.requestAnimationFrame\"; navigator.hid.requestDevice({});",
        "bench.mjs",
        &mut jrep,
    );
    assert_eq!(jrep.summary.js_raf_violations, 0);
    assert_eq!(jrep.summary.chrome_only_apis, 1);

    // 4. Rust (.rs), Rattle (.rt), Python (.py) frontends
    let mut rrep = BuildOpReport::default();
    analyze_rust_build_op("fn a(x: Option<u32>) { x.unwrap(); loop {} }", "lib.rs", &mut rrep);
    assert_eq!(rrep.summary.rust_panic_calls, 1);
    assert_eq!(rrep.summary.rust_unbounded_loops, 1);

    let mut rtrep = BuildOpReport::default();
    analyze_rattle_build_op("fn f() { loop { break; } }", "ok.rt", &mut rtrep);
    assert_eq!(rtrep.summary.rattle_funcs, 1);
    assert_eq!(rtrep.summary.rattle_unbounded_loops, 0);

    let mut prep = BuildOpReport::default();
    analyze_python_build_op("def rec():\n    return rec()\nwhile True:\n    x = 1\n", "a.py", &mut prep);
    assert_eq!(prep.summary.python_direct_recursion, 1);
    assert_eq!(prep.summary.python_unbounded_loops, 1);

    // 5. Registry diff detects rule severity escalation as major/breaking
    let old_s = r#"{"facts":[],"rules":[{"code":"R1","severity":"Warn","triggers":[],"remediation":"a"}]}"#;
    let new_s = r#"{"facts":[],"rules":[{"code":"R1","severity":"Error","triggers":[],"remediation":"a"}]}"#;
    let diff = diff_built_specs(old_s, new_s).expect("diff ok");
    assert!(diff.contains("\"recommended_bump\":\"major\""));
    assert!(diff.contains("\"rule:R1\""));
}

#[test]
fn test_audit_iteration_json_depth_and_callsite_precision() {
    use super::build_op::BuildOpReport;
    use super::build_op_ext::{analyze_python_build_op, analyze_rust_build_op};
    use super::cdp_workop::parse_json;

    // 1. JsonParser enforces MAX_JSON_DEPTH (128) cleanly without stack overflow.
    let deep = format!("{}{}", "[".repeat(130), "]".repeat(130));
    let err = parse_json(&deep).expect_err("deeply nested JSON must fail cleanly");
    assert!(err.contains("depth limit"), "unexpected error: {err}");

    let ok_nested = format!("{}{}", "[".repeat(64), "]".repeat(64));
    assert!(parse_json(&ok_nested).is_ok());

    // 2. Rust call-site scanner ignores `s.as_str()` and `TcpStream::connect()`,
    //    while still flagging `self.foo()` and `Self::bar()`.
    let mut rrep = BuildOpReport::default();
    analyze_rust_build_op(
        "impl X {\n\
           fn as_str(&self, s: &String) -> &str { s.as_str() }\n\
           fn connect() { TcpStream::connect(\"127.0.0.1:80\"); }\n\
           fn self_rec(&self) { self.self_rec(); }\n\
           fn assoc_rec() { Self::assoc_rec(); }\n\
         }\n",
        "prec.rs",
        &mut rrep,
    );
    assert_eq!(
        rrep.summary.rust_direct_recursion, 2,
        "expected only self_rec and assoc_rec to be flagged, got {:?}",
        rrep.diagnostics
    );

    // 3. Python frontend ignores `super().__init__()`, `self._ws.close()`, `def eval()`,
    //    and `cdp.eval(...)`, while still flagging bare `eval(...)` / `exec(...)`.
    let mut prep = BuildOpReport::default();
    analyze_python_build_op(
        "class A:\n\
           def __init__(self):\n\
               super().__init__()\n\
           def close(self):\n\
               self._ws.close()\n\
           def eval(self, expr):\n\
               return expr\n\
         cdp.eval('1+1')\n",
        "clean.py",
        &mut prep,
    );
    assert_eq!(prep.summary.python_direct_recursion, 0);
    assert_eq!(prep.summary.python_dynamic_eval, 0);

    let mut prep_bad = BuildOpReport::default();
    analyze_python_build_op("x = eval('1+1')\nexec('pass')\n", "bad.py", &mut prep_bad);
    assert_eq!(prep_bad.summary.python_dynamic_eval, 2);
}

#[test]
fn test_wave120_spec_ingest_idl_css_pdl() {
    use super::cdp_workop::parse_json;
    use super::spec_ingest::{ingest_spec, render_facts_json, to_snake_case, SpecKind};

    assert_eq!(to_snake_case("LayerTree"), "layer_tree");
    assert_eq!(to_snake_case("setAutoAttach"), "set_auto_attach");
    assert_eq!(to_snake_case("CSSStyleSheet"), "css_style_sheet");
    assert!(SpecKind::parse("unknown").is_err());

    let idl = r#"
        // [AllowShared] interface FakeComment {}
        /* [CEReactions] interface FakeBlock {} */
        [Exposed=(Window, Worker, AudioWorklet), AllowShared, RuntimeEnabled=SharedMem]
        interface AudioData : EventTarget {
            readonly attribute unsigned long sampleRate;
        };
    "#;
    let idl_facts = ingest_spec(SpecKind::Idl, idl).expect("idl ok");
    assert_eq!(idl_facts.len(), 1);
    assert_eq!(idl_facts[0].id, "blink.idl.audio_data");
    assert_eq!(idl_facts[0].status, "experimental");
    assert_eq!(idl_facts[0].cost_class, "sab_zero_copy");
    assert_eq!(idl_facts[0].exposed_in, vec!["AudioWorklet", "Window", "Worker"]);
    assert_eq!(idl_facts[0].semantic_hash.len(), 16);

    let css = r#"{
        // layout + compositor
        "data": [
            { "name": "offset-width", "layout_trigger": true, /* comment */ },
            { "name": "transform", "compositor_only": true, "note": "http://example.com /* keep */", },
        ],
    }"#;
    let css_facts = ingest_spec(SpecKind::CssJson5, css).expect("css ok");
    assert_eq!(css_facts.len(), 2);
    assert_eq!(css_facts[0].id, "blink.css.offset_width");
    assert_eq!(css_facts[0].cost_class, "forced_reflow");
    assert_eq!(css_facts[1].id, "blink.css.transform");
    assert_eq!(css_facts[1].cost_class, "compositor_thread");
    assert!(ingest_spec(SpecKind::CssJson5, "/* unterminated").is_err());

    let pdl = r#"
        # sample
        experimental domain LayerTree
            command snapshotCommandLog
            deprecated event layerTreeDidChange
    "#;
    let pdl_facts = ingest_spec(SpecKind::Pdl, pdl).expect("pdl ok");
    assert_eq!(pdl_facts.len(), 2);
    assert_eq!(pdl_facts[0].id, "cdp.layer_tree.layer_tree_did_change");
    assert_eq!(pdl_facts[0].status, "deprecated");
    assert_eq!(pdl_facts[1].id, "cdp.layer_tree.snapshot_command_log");
    assert_eq!(pdl_facts[1].status, "experimental");
    assert!(ingest_spec(SpecKind::Pdl, "command orphan\n").is_err());

    let rendered = render_facts_json(&pdl_facts);
    let parsed = parse_json(&rendered).expect("rendered json valid");
    assert!(parsed.get("facts").is_some());
}

#[test]
fn test_wave121_py_blocking_precision() {
    use super::build_op::BuildOpReport;
    use super::build_op_ext::analyze_python_build_op;

    let mut clean = BuildOpReport::default();
    analyze_python_build_op(
        "for u in urls:\n    data = urllib.request.urlopen(u)\n",
        "net.py",
        &mut clean,
    );
    assert!(
        clean.diagnostics.iter().all(|d| d.code != "PY_BLOCKING_IN_LOOP"),
        "urlopen() should not match bare open()"
    );

    let mut bad = BuildOpReport::default();
    analyze_python_build_op(
        "for p in paths:\n    f = open(p)\n",
        "io.py",
        &mut bad,
    );
    assert!(
        bad.diagnostics.iter().any(|d| d.code == "PY_BLOCKING_IN_LOOP"),
        "bare open() in loop must still trigger PY_BLOCKING_IN_LOOP"
    );
}

#[test]
fn test_wave122_ingest_to_diff_roundtrip() {
    use super::registry::diff_built_specs;
    use super::spec_ingest::{ingest_spec, render_facts_json, SpecKind};

    let base_pdl = "domain Target\n  command setAutoAttach\n";
    let base_json = render_facts_json(&ingest_spec(SpecKind::Pdl, base_pdl).expect("base pdl"));

    // 1. Comments/whitespace only -> recommended_bump: none
    let reformatted_pdl = "# comment\n\ndomain Target\n    command setAutoAttach\n";
    let reformatted_json =
        render_facts_json(&ingest_spec(SpecKind::Pdl, reformatted_pdl).expect("reformatted pdl"));
    let diff_none = diff_built_specs(&base_json, &reformatted_json).expect("diff none");
    assert!(diff_none.contains("\"recommended_bump\":\"none\""), "got: {diff_none}");

    // 2. Adding a command -> recommended_bump: minor
    let added_pdl = "domain Target\n  command setAutoAttach\n  command attachToTarget\n";
    let added_json = render_facts_json(&ingest_spec(SpecKind::Pdl, added_pdl).expect("added pdl"));
    let diff_minor = diff_built_specs(&base_json, &added_json).expect("diff minor");
    assert!(diff_minor.contains("\"recommended_bump\":\"minor\""), "got: {diff_minor}");
    assert!(diff_minor.contains("cdp.target.attach_to_target"), "got: {diff_minor}");

    // 3. Status change -> lifecycle[]
    let dep_pdl = "domain Target\n  deprecated command setAutoAttach\n";
    let dep_json = render_facts_json(&ingest_spec(SpecKind::Pdl, dep_pdl).expect("dep pdl"));
    let diff_life = diff_built_specs(&base_json, &dep_json).expect("diff lifecycle");
    assert!(diff_life.contains("\"id\":\"cdp.target.set_auto_attach\",\"from\":\"standard\",\"to\":\"deprecated\""), "got: {diff_life}");

    // 4. WebIDL semantic cost_class change -> breaking[] (major)
    let idl_a = render_facts_json(
        &ingest_spec(SpecKind::Idl, "[Exposed=Window]\ninterface Foo {};\n").expect("idl a"),
    );
    let idl_b = render_facts_json(
        &ingest_spec(SpecKind::Idl, "[Exposed=Window, CEReactions]\ninterface Foo {};\n")
            .expect("idl b"),
    );
    let diff_major = diff_built_specs(&idl_a, &idl_b).expect("diff major");
    assert!(diff_major.contains("\"recommended_bump\":\"major\""), "got: {diff_major}");
    assert!(diff_major.contains("\"breaking\":[\"blink.idl.foo\"]"), "got: {diff_major}");
}

#[test]
fn test_wave125_json_parser_iterative_edge_cases() {
    use super::cdp_workop::{parse_json, JsonVal};

    // Mixed empty & nested containers
    let v = parse_json(r#"{"a":[],"b":{},"c":[1,{"d":[true,false,null,"ok"]}],"sym":"\uD834\uDD1E"}"#)
        .expect("mixed json ok");
    assert_eq!(v.get("sym").and_then(|x| x.as_str()), Some("𝄞"));
    assert!(matches!(v.get("a"), Some(JsonVal::Arr(a)) if a.is_empty()));
    assert!(matches!(v.get("b"), Some(JsonVal::Obj(o)) if o.is_empty()));

    // Boundary depth 128 OK, 129 rejected
    let ok128 = format!("{}{}", "[".repeat(128), "]".repeat(128));
    assert!(parse_json(&ok128).is_ok());
    let bad129 = format!("{}{}", "[".repeat(129), "]".repeat(129));
    assert!(parse_json(&bad129).is_err());

    // Malformed payloads rejected cleanly
    for bad in ["[1,]", "{\"a\":1,}", "[1", "{\"a\":1", "{\"a\" 1}", "tru", "nul"] {
        assert!(parse_json(bad).is_err(), "expected error for: {bad}");
    }
}

#[test]
fn test_wave126_registry_rejects_bad_axis_hash_and_severity() {
    use super::registry::check_registry;
    use std::fs;
    use std::path::PathBuf;

    let base = PathBuf::from(format!("/tmp/rattle_w126_reg_{}", std::process::id()));
    let write_pack = |axis: &str, hash: &str, sev: &str, rem: &str, expect_key: &str| {
        let pdir = base.join("packs/languages/sample");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(pdir.join("fixtures")).expect("mkdir");
        fs::write(
            pdir.join("pack.json"),
            format!(
                r#"{{"schema":"buildop.pack.v1","id":"languages/sample","axis":"{axis}","version":"1.0.0","license":"LicenseRef-DanielWhite-Mandatory-Attribution-1.0","attribution_url":"https://github.com/1337farm/licensing","extends":[],"proof_refs":[]}}"#
            ),
        ).expect("write pack");
        fs::write(
            pdir.join("facts.json"),
            format!(
                r#"{{"facts":[{{"id":"s.f1","status":"standard","since":"1","exposed_in":["Window"],"cost_class":"c","semantic_hash":"{hash}"}}]}}"#
            ),
        ).expect("write facts");
        fs::write(
            pdir.join("rules.json"),
            format!(
                r#"{{"rules":[{{"code":"S_R1","severity":"{sev}","triggers":["s.f1"],"remediation":"{rem}"}}]}}"#
            ),
        ).expect("write rules");
        fs::write(pdir.join("AGENT.md"), "# sample\n").expect("write agent");
        fs::write(
            pdir.join("fixtures/expect.json"),
            format!(r#"{{"cases":[{{"name":"c1","input":"x",{expect_key}}}]}}"#),
        ).expect("write fixtures");
    };

    // Valid baseline passes
    write_pack("language", "0123456789abcdef", "Warn", "fix it", r#""expect_present":"S_R1""#);
    assert!(check_registry(&base).is_ok());

    // Invalid axis rejected
    write_pack("invalid_axis", "0123456789abcdef", "Warn", "fix it", r#""expect_present":"S_R1""#);
    assert!(check_registry(&base).expect_err("bad axis").contains("axis"));

    // Invalid semantic_hash (uppercase / short) rejected
    write_pack("language", "0123456789ABCDEF", "Warn", "fix it", r#""expect_present":"S_R1""#);
    assert!(check_registry(&base).expect_err("bad hash").contains("semantic_hash"));

    // Invalid severity rejected
    write_pack("language", "0123456789abcdef", "Fatal", "fix it", r#""expect_present":"S_R1""#);
    assert!(check_registry(&base).expect_err("bad sev").contains("severity"));

    // Empty remediation rejected
    write_pack("language", "0123456789abcdef", "Warn", "  ", r#""expect_present":"S_R1""#);
    assert!(check_registry(&base).expect_err("empty rem").contains("remediation"));

    // Missing expect_present/expect_absent rejected
    write_pack("language", "0123456789abcdef", "Warn", "fix it", r#""note":"none""#);
    assert!(check_registry(&base).expect_err("missing expect").contains("expect_present"));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn test_wave127_hot_alloc_ignores_cold_err_paths() {
    use super::build_op::BuildOpReport;
    use super::build_op_ext::analyze_rust_build_op;

    let mut cold = BuildOpReport::default();
    analyze_rust_build_op(
        "fn f(xs: &[u32]) -> Result<(), String> {\n\
           for x in xs {\n\
             if *x == 0 {\n\
               return Err(format!(\"bad {x}\"));\n\
             }\n\
           }\n\
           Ok(())\n\
         }\n",
        "cold.rs",
        &mut cold,
    );
    assert_eq!(cold.summary.rust_alloc_in_loops, 0);

    let mut hot = BuildOpReport::default();
    analyze_rust_build_op(
        "fn g(xs: &[u32]) {\n\
           let mut out = String::new();\n\
           for x in xs {\n\
             out.push_str(&x.to_string());\n\
           }\n\
         }\n",
        "hot.rs",
        &mut hot,
    );
    assert!(hot.summary.rust_alloc_in_loops >= 1);
}

#[test]
fn test_wave129_zero_alloc_render_and_match_err_precision() {
    use super::build_op::BuildOpReport;
    use super::build_op_ext::analyze_rust_build_op;
    use super::cdp_workop::parse_json;
    use super::spec_ingest::{ingest_spec, render_facts_json, SpecKind};

    // Zero-alloc render_facts_json round-trips cleanly including quotes/control chars
    let facts = ingest_spec(
        SpecKind::Pdl,
        "domain Target\n  command setAutoAttach\n  deprecated event detachedFromTarget\n",
    )
    .expect("pdl ok");
    let json = render_facts_json(&facts);
    let parsed = parse_json(&json).expect("valid json");
    assert_eq!(parsed.get("facts").and_then(|v| v.as_arr()).map(|a| a.len()), Some(2));

    // Match-arm cold Err returns should not trigger RUST_ALLOC_IN_LOOP
    let mut rep = BuildOpReport::default();
    analyze_rust_build_op(
        "fn f(xs: &[u8]) -> Result<(), String> {\n\
           for &x in xs {\n\
             match x {\n\
               0 => {}\n\
               other => return Err(format!(\"bad {other}\")),\n\
             }\n\
           }\n\
           Ok(())\n\
         }\n",
        "match_err.rs",
        &mut rep,
    );
    assert_eq!(rep.summary.rust_alloc_in_loops, 0);

    // Multi-line .map_err cold closure must not trigger RUST_ALLOC_IN_LOOP, while hot format! must
    let mut rep_ml = BuildOpReport::default();
    analyze_rust_build_op(
        "fn g(xs: &[&str]) -> Result<Vec<u8>, String> {
\
           let mut out = Vec::new();
\
           for x in xs {
\
             let b = std::fs::read(x).map_err(|e| {
\
               format!(\"read {x}: {e}\")
\
             })?;
\
             out.extend_from_slice(&b);
\
           }
\
           Ok(out)
\
         }
",
        "multiline_map_err.rs",
        &mut rep_ml,
    );
    assert_eq!(rep_ml.summary.rust_alloc_in_loops, 0);

    let mut rep_hot = BuildOpReport::default();
    analyze_rust_build_op(
        "fn h(xs: &[&str]) -> Vec<String> {
\
           let mut out = Vec::new();
\
           for x in xs {
\
             out.push(format!(\"item:{x}\"));
\
           }
\
           out
\
         }
",
        "hot_format.rs",
        &mut rep_hot,
    );
    assert_eq!(rep_hot.summary.rust_alloc_in_loops, 1);
}

#[test]
fn test_web_and_tools_ops_coverage() {
    use super::build_op::{analyze_js_build_op, BuildOpReport};
    use super::build_op_ext::{analyze_css_build_op, analyze_html_build_op};

    // 1. JS dynamic eval, document.write, and sync XHR
    let mut js_bad = BuildOpReport::default();
    analyze_js_build_op(
        r#"
function bad(code, url) {
  const fn = new Function("return 1");
  eval(code);
  document.write("<p>hi</p>");
  const xhr = new XMLHttpRequest();
  xhr.open("GET", url, false);
  return fn();
}
"#,
        "bad.js",
        &mut js_bad,
    );
    assert_eq!(js_bad.summary.js_dynamic_eval, 2, "expected eval + new Function");
    assert_eq!(js_bad.summary.js_document_write, 1);
    assert_eq!(js_bad.summary.js_sync_xhr, 1);
    assert!(js_bad.diagnostics.iter().any(|d| d.code == "JS_DYNAMIC_EVAL"));
    assert!(js_bad.diagnostics.iter().any(|d| d.code == "JS_DOCUMENT_WRITE"));
    assert!(js_bad.diagnostics.iter().any(|d| d.code == "JS_SYNC_XHR"));

    // Clean JS: string literals & async XHR must not trigger false positives
    let mut js_clean = BuildOpReport::default();
    analyze_js_build_op(
        r#"
function good(url) {
  const msg = "eval(x) new Function() document.write()";
  const xhr = new XMLHttpRequest();
  xhr.open("GET", url, true);
  return msg;
}
"#,
        "good.js",
        &mut js_clean,
    );
    assert_eq!(js_clean.summary.js_dynamic_eval, 0);
    assert_eq!(js_clean.summary.js_document_write, 0);
    assert_eq!(js_clean.summary.js_sync_xhr, 0);

    // 2. CSS @import waterfall, transition: all, layout property inside @keyframes
    let mut css_bad = BuildOpReport::default();
    analyze_css_build_op(
        r#"
@import url("other.css");
.card {
  transition: all 0.2s ease;
}
@keyframes slide {
  from { left: 0px; width: 10px; }
  to { left: 100px; width: 20px; }
"#,
        "bad.css",
        &mut css_bad,
    );
    assert_eq!(css_bad.summary.css_files, 1);
    assert_eq!(css_bad.summary.css_perf_issues, 3);
    assert!(css_bad.diagnostics.iter().any(|d| d.code == "CSS_IMPORT_WATERFALL"));
    assert!(css_bad.diagnostics.iter().any(|d| d.code == "CSS_TRANSITION_ALL"));
    assert!(css_bad.diagnostics.iter().any(|d| d.code == "CSS_LAYOUT_ANIMATION"));

    // Clean CSS: comments masked & compositor-only @keyframes
    let mut css_clean = BuildOpReport::default();
    analyze_css_build_op(
        r#"
/* @import url("ignored.css"); */
.card {
  transition: transform 0.2s ease, opacity 0.2s ease;
}
@keyframes fade {
  from { opacity: 0; transform: translateX(0); }
  to { opacity: 1; transform: translateX(10px); }
"#,
        "good.css",
        &mut css_clean,
    );
    assert_eq!(css_clean.summary.css_files, 1);
    assert_eq!(css_clean.summary.css_perf_issues, 0);

    // 3. HTML blocking script, inline event handler, inline <style> & <script> forwarding, JSON skip
    let mut html_bad = BuildOpReport::default();
    analyze_html_build_op(
        r#"
<html>
<head>
  <script src="blocking.js"></script>
  <script defer src="ok.js"></script>
  <script type="module" src="mod.js"></script>
  <style>
    .x { transition: all 0.3s; }
  </style>
</head>
<body>
  <button onclick="doIt()">Go</button>
  <!-- <button onload="ignored()">Commented</button> -->
  <script type="application/json">{"raw": "eval(1)"}</script>
  <script>eval("1");</script>
</body>
</html>
"#,
        "index.html",
        &mut html_bad,
    );
    assert_eq!(html_bad.summary.html_files, 1);
    assert_eq!(html_bad.summary.html_blocking_scripts, 1);
    assert_eq!(html_bad.summary.html_inline_handlers, 1);
    assert_eq!(html_bad.summary.css_perf_issues, 1);
    assert_eq!(html_bad.summary.js_dynamic_eval, 1);
    assert!(html_bad.diagnostics.iter().any(|d| d.code == "HTML_BLOCKING_SCRIPT"));
    assert!(html_bad.diagnostics.iter().any(|d| d.code == "HTML_INLINE_EVENT_HANDLER"));
    assert!(html_bad.diagnostics.iter().any(|d| d.code == "CSS_TRANSITION_ALL"));
    assert!(html_bad.diagnostics.iter().any(|d| d.code == "JS_DYNAMIC_EVAL"));
    let json = html_bad.to_json();
    assert!(json.contains("\"js_dynamic_eval\":1"));
    assert!(json.contains("\"js_document_write\":0"));
    assert!(json.contains("\"js_sync_xhr\":0"));
    assert!(json.contains("\"css_files\":1"));
    assert!(json.contains("\"css_perf_issues\":1"));
    assert!(json.contains("\"html_blocking_scripts\":1"));
    assert!(json.contains("\"html_inline_handlers\":1"));
}

#[test]
fn test_iterate_plan_and_cycle_deltas() {
    use super::build_op::{analyze_js_build_op, BuildOpReport};
    use super::build_op_ext::{analyze_css_build_op, analyze_html_build_op};
    use super::iterate::{build_iterate_plan, parse_baseline_json};

    // Cycle 1: multiple web/tool issues across HTML, CSS, JS
    let mut rep1 = BuildOpReport::default();
    analyze_html_build_op(
        r#"<html><head><script src="a.js"></script></head><body><button onclick="x()">X</button></body></html>"#,
        "index.html",
        &mut rep1,
    );
    analyze_css_build_op("@import url('x.css');\n.a { transition: all 0.2s; }\n", "style.css", &mut rep1);
    analyze_js_build_op("eval('1'); document.write('x');", "app.js", &mut rep1);

    let p1 = build_iterate_plan(&rep1, None, 5);
    assert_eq!(p1.cycle, 1);
    assert!(!p1.floor_reached);
    assert!(p1.total_flow_cost > 0);
    assert!(!p1.can_do_now.is_empty());
    assert!(!p1.hotspots.is_empty());
    let json1 = p1.to_json();
    assert!(json1.contains("\"schema\":\"rattle.iterate.v1\""));

    // Cycle 2: fix HTML & JS issues; CSS remains -> negative cost_delta & resolved_codes populated
    let baseline = parse_baseline_json(&json1).expect("parse baseline json1");
    let mut rep2 = BuildOpReport::default();
    analyze_css_build_op(".a { transition: all 0.2s; }\n", "style.css", &mut rep2);
    let p2 = build_iterate_plan(&rep2, Some(&baseline), 5);
    assert_eq!(p2.cycle, 2);
    assert!(p2.has_baseline);
    assert!(p2.cost_delta < 0, "expected flow cost drop, got {}", p2.cost_delta);
    assert!(p2.resolved_codes.contains(&"JS_DYNAMIC_EVAL".to_string()));
    assert!(p2.resolved_codes.contains(&"HTML_BLOCKING_SCRIPT".to_string()));
    assert!(!p2.plateaued);
}

#[test]
fn test_iterate_v2_waves_tooling_downgrade_and_partial_deltas() {
    use super::build_op::{analyze_js_build_op, BuildOpReport};
    use super::iterate::{build_iterate_plan, parse_baseline_json};

    // Tooling script NODE_SYNC_IO gets downgraded vs runtime app NODE_SYNC_IO
    let mut rep1 = BuildOpReport::default();
    analyze_js_build_op("const a = fs.readFileSync('x');", "app/loader.js", &mut rep1);
    analyze_js_build_op("const b = fs.readFileSync('y');", "scripts/bench.mjs", &mut rep1);
    analyze_js_build_op("const c = fs.readFileSync('z');", "tests/check.test.mjs", &mut rep1);

    let p1 = build_iterate_plan(&rep1, None, 8);
    assert!(p1.runtime_flow_cost > p1.tooling_flow_cost, "runtime={} tooling={}", p1.runtime_flow_cost, p1.tooling_flow_cost);
    assert_eq!(p1.can_do_now.len(), 1, "only runtime app/loader.js should be do_now");
    assert!(p1.waves.iter().any(|w| w.batch == "scripts-and-tests" && w.action == "evaluate"));
    let json1 = p1.to_json();
    assert!(json1.contains("\"waves\":["));

    // Cycle 2: fix app/loader.js -> NODE_SYNC_IO drops 3 -> 2 (improved_codes, not resolved yet)
    let base = parse_baseline_json(&json1).expect("parse baseline");
    let mut rep2 = BuildOpReport::default();
    analyze_js_build_op("const b = fs.readFileSync('y');", "scripts/bench.mjs", &mut rep2);
    analyze_js_build_op("const c = fs.readFileSync('z');", "tests/check.test.mjs", &mut rep2);
    let p2 = build_iterate_plan(&rep2, Some(&base), 8);
    assert_eq!(p2.cycle, 2);
    assert!(p2.improved_codes.contains(&"NODE_SYNC_IO:3->2".to_string()), "got {:?}", p2.improved_codes);
    assert!(!p2.regressed);
    assert!(p2.can_do_now.is_empty(), "runtime do_now floor reached after fixing app/loader.js");

    // Cycle 3: regression check
    let base2 = parse_baseline_json(&p2.to_json()).expect("parse baseline 2");
    let p3 = build_iterate_plan(&rep1, Some(&base2), 8);
    assert!(p3.regressed);
    assert!(p3.regressed_codes.contains(&"NODE_SYNC_IO:2->3".to_string()), "got {:?}", p3.regressed_codes);
}

#[test]
fn test_precision_eval_method_and_rust_err_exit_alloc() {
    use super::build_op::{analyze_js_build_op, BuildOpReport};
    use super::build_op_ext::analyze_rust_build_op;

    // JS: `async eval(...)` and `cdp.eval(...)` must not trigger JS_DYNAMIC_EVAL
    let mut js_ok = BuildOpReport::default();
    analyze_js_build_op(
        "class CDP { async eval(expr) { return expr; } }\nasync function run(cdp) { return await cdp.eval('1'); }\n",
        "scripts/bench_cdp.mjs",
        &mut js_ok,
    );
    assert_eq!(js_ok.summary.js_dynamic_eval, 0, "method decl/call eval should not trigger");

    // Rust: `return Err(format!(...))` exits the loop and must not trigger RUST_ALLOC_IN_LOOP
    let mut rs_ok = BuildOpReport::default();
    analyze_rust_build_op(
        "fn scan(xs: &[u8]) -> Result<(), String> {\n  for &x in xs {\n    if x == 0 {\n      return Err(format!(\"bad {x}\"));\n    }\n  }\n  Ok(())\n}\n",
        "decoder.rs",
        &mut rs_ok,
    );
    assert_eq!(rs_ok.summary.rust_alloc_in_loops, 0, "cold return Err(format!(...)) should not trigger");
}

#[test]
fn test_wasm_loop_br_inside_if_is_not_unbounded() {
    use super::build_op::{analyze_wasm_build_op, BuildOpReport};

    // Minimal valid WASM module with 1 function:
    //   loop (void)
    //     i32.const 1
    //     if (void)
    //       br 1      ;; conditional back-edge inside `if`, NOT unconditional infinite loop
    //     end
    //   end
    //   end
    let wasm = [
        0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00, // magic + version
        0x01, 0x04, 0x01, 0x60, 0x00, 0x00,             // type section: () -> ()
        0x03, 0x02, 0x01, 0x00,                         // func section: 1 func of type 0
        0x0A, 0x0E, 0x01,                               // code section: 1 body
        0x0C, 0x00,                                     // body len 10, 0 locals
        0x03, 0x40,                                     // loop
        0x41, 0x01,                                     //   i32.const 1
        0x04, 0x40,                                     //   if
        0x0C, 0x01,                                     //     br 1
        0x0B,                                           //   end (if)
        0x0B,                                           // end (loop)
        0x0B,                                           // end (func)
    ];
    let mut rep = BuildOpReport::default();
    analyze_wasm_build_op(&wasm, "cond_if.wasm", &mut rep).expect("analyze cond_if.wasm");
    assert_eq!(rep.summary.wasm_unbounded_loops, 0, "br inside `if` must not be flagged unbounded");
}

#[test]
fn test_wasm_loop_block_bypass_vs_true_infinite_loop() {
    use super::build_op::{analyze_wasm_build_op, BuildOpReport};

    // Bounded: loop { block { i32.const 1; br_if 0; br 1 } } (br_if 0 bypasses br 1 and falls through end)
    let bounded = [
        0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00,
        0x01, 0x04, 0x01, 0x60, 0x00, 0x00,
        0x03, 0x02, 0x01, 0x00,
        0x0A, 0x10, 0x01,
        0x0E, 0x00,
        0x03, 0x40, // loop
        0x02, 0x40, //   block
        0x41, 0x01, //     i32.const 1
        0x0D, 0x00, //     br_if 0 (bypasses br 1)
        0x0C, 0x01, //     br 1 (restarts loop only if br_if not taken)
        0x0B,       //   end (block)
        0x0B,       // end (loop -> fallthrough exit)
        0x0B,       // end (func)
    ];
    let mut rep_ok = BuildOpReport::default();
    analyze_wasm_build_op(&bounded, "bounded_bypass.wasm", &mut rep_ok).expect("bounded");
    assert_eq!(rep_ok.summary.wasm_unbounded_loops, 0, "block-bypassed br must not be flagged unbounded");

    // True infinite: loop { br 0 }
    let infinite = [
        0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00,
        0x01, 0x04, 0x01, 0x60, 0x00, 0x00,
        0x03, 0x02, 0x01, 0x00,
        0x0A, 0x09, 0x01,
        0x07, 0x00,
        0x03, 0x40, // loop
        0x0C, 0x00, //   br 0
        0x0B,       // end (loop)
        0x0B,       // end (func)
    ];
    let mut rep_bad = BuildOpReport::default();
    analyze_wasm_build_op(&infinite, "infinite.wasm", &mut rep_bad).expect("infinite");
    assert_eq!(rep_bad.summary.wasm_unbounded_loops, 1, "bare loop {{ br 0 }} must still be flagged");
}

#[test]
fn regression_profile_real_urtext_and_showcase() {
    use super::profile::profile_wasm_bytes;

    let urtext = std::fs::read("../examples/urtext-studio-wasm/web/urtext_engine.wasm").unwrap();
    let ur = profile_wasm_bytes(&urtext).expect("urtext profile");
    assert_eq!(ur.total_bytes, 5549);
    assert_eq!(ur.function_count, 10);
    assert_eq!(ur.total_insns, 2390);
    assert_eq!(ur.repeated_addr_patterns, 9);
    assert_eq!(ur.live_redundant_addr_calcs, 0);
    assert_eq!(ur.set_end_get_same, 9);
    assert_eq!(ur.f32_div_ops, 8);
    assert_eq!(ur.f32_div_const_local_sites, 0);
    assert!(ur.f32_div_const_locals.is_empty());
    let ur_json = ur.to_json();
    assert!(ur_json.contains("\"live_redundant_addr_calcs\":0"));
    assert!(ur_json.contains("\"f32_div_const_local_sites\":0"));

    let showcase =
        std::fs::read("../examples/wasm-dom-showcase/web/rattle_dom_showcase.wasm").unwrap();
    let sc = profile_wasm_bytes(&showcase).expect("showcase profile");
    assert_eq!(sc.total_bytes, 13101);
    assert_eq!(sc.function_count, 21);
    assert_eq!(sc.total_insns, 6446);
    assert_eq!(sc.repeated_addr_patterns, 37);
    assert_eq!(sc.live_redundant_addr_calcs, 0);
    assert_eq!(sc.set_end_get_same, 6);
    assert_eq!(sc.f32_div_ops, 65);
    assert_eq!(sc.f32_div_const_local_sites, 40);
    assert_eq!(sc.f32_div_const_locals.len(), 2);
    assert_eq!(sc.f32_div_const_locals[0].func_name, "step_boids_flock");
    assert_eq!(sc.f32_div_const_locals[0].local_index, 80);
    assert_eq!(sc.f32_div_const_locals[0].use_count, 36);
    assert_eq!(sc.f32_div_const_locals[0].value, 32767.5);
    assert!(!sc.f32_div_const_locals[0].is_pow2);
    assert_eq!(sc.f32_div_const_locals[1].func_name, "seed_boids");
    assert_eq!(sc.f32_div_const_locals[1].local_index, 11);
    assert_eq!(sc.f32_div_const_locals[1].use_count, 4);
    assert_eq!(sc.f32_div_const_locals[1].value, 32767.5);
    assert!(!sc.f32_div_const_locals[1].is_pow2);
}

#[test]
fn regression_fdiv_recip_default_vs_optin_showcase() {
    use super::profile::profile_wasm_bytes;
    use super::work_op::{analyze_wasm_work_op, WorkOpVerdict};

    let showcase =
        std::fs::read("../examples/wasm-dom-showcase/web/rattle_dom_showcase.wasm").unwrap();
    let w_before = analyze_wasm_work_op(&showcase).expect("work_op before");

    // Default mode MUST stay bit-exact and leave all 28 non-pow2 f32.div sites untouched.
    let (opt_def, rep_def) =
        optimize_wasm_bytes(&showcase, &OptConfig::default()).expect("default opt");
    assert_eq!(opt_def.len(), 13101);
    assert_eq!(rep_def.if_clamps_to_select, 0);
    assert_eq!(rep_def.fdiv_const_local_opts, 0);
    let w_def = analyze_wasm_work_op(&opt_def).expect("work_op default");
    assert_eq!(w_def.fp_ops, 988);
    assert_eq!(w_def.fp_trans, 75);
    assert_eq!(w_def.compare(&w_before), WorkOpVerdict::Equal);
    assert_eq!(w_def.compare_sr(&w_before), WorkOpVerdict::Equal);
    let p_def = profile_wasm_bytes(&opt_def).expect("profile default");
    assert_eq!(p_def.f32_div_ops, 65);
    assert_eq!(p_def.f32_div_const_local_sites, 40);

    // Opt-in --allow-f32-recip rewrites all 40 sites in place (0 extra bytes/locals)
    // and strictly dominates under the strength-reduction basis compare_sr().
    let cfg_rec = OptConfig {
        allow_f32_recip: true,
        ..OptConfig::default()
    };
    let (opt_rec, rep_rec) = optimize_wasm_bytes(&showcase, &cfg_rec).expect("recip opt");
    assert_eq!(opt_rec.len(), 13101);
    assert_eq!(rep_rec.if_clamps_to_select, 0);
    assert_eq!(rep_rec.fdiv_const_local_opts, 40);
    let w_rec = analyze_wasm_work_op(&opt_rec).expect("work_op recip");
    assert_eq!(w_rec.fp_ops, 1028);
    assert_eq!(w_rec.fp_trans, 35);
    assert_eq!(w_rec.compare(&w_before), WorkOpVerdict::Tradeoff);
    assert_eq!(w_rec.compare_sr(&w_before), WorkOpVerdict::Dominates);
    assert!(w_rec.dominates_sr(&w_before));
    assert!(w_rec.non_regressing_sr(&w_before));
    assert_eq!(w_before.compare_sr(&w_rec), WorkOpVerdict::Regressed);
    let p_rec = profile_wasm_bytes(&opt_rec).expect("profile recip");
    assert_eq!(p_rec.f32_div_ops, 25);
    assert_eq!(p_rec.f32_div_const_local_sites, 0);
}

#[test]
fn regression_fdiv_recip_urtext_noop() {
    use super::work_op::{analyze_wasm_work_op, WorkOpVerdict};

    let urtext = std::fs::read("../examples/urtext-studio-wasm/web/urtext_engine.wasm").unwrap();
    let w_before = analyze_wasm_work_op(&urtext).expect("work_op before");
    let cfg_rec = OptConfig {
        allow_f32_recip: true,
        ..OptConfig::default()
    };
    let (out, rep) = optimize_wasm_bytes(&urtext, &cfg_rec).expect("urtext recip opt");
    assert_eq!(rep.fdiv_const_local_opts, 0);
    assert_eq!(rep.if_clamps_to_select, 7);
    assert_eq!(out.len(), 5535);
    let w_after = analyze_wasm_work_op(&out).expect("work_op after");
    assert_eq!(w_after.compare_sr(&w_before), WorkOpVerdict::Equal);
}

#[test]
fn regression_work_op_compare_sr_exhaustive_axioms() {
    use super::work_op::{WorkOp, WorkOpVerdict};

    let flip = |v: WorkOpVerdict| match v {
        WorkOpVerdict::Equal => WorkOpVerdict::Equal,
        WorkOpVerdict::Dominates => WorkOpVerdict::Regressed,
        WorkOpVerdict::Regressed => WorkOpVerdict::Dominates,
        WorkOpVerdict::Tradeoff => WorkOpVerdict::Tradeoff,
    };

    let mut nodes = Vec::new();
    for f in 0u64..=4 {
        for t in 0u64..=4 {
            nodes.push(WorkOp {
                fp_ops: f,
                fp_trans: t,
                ..WorkOp::default()
            });
        }
    }

    // Reflexivity, flip symmetry, raw-dominance preservation, and div->mul dominance
    for a in &nodes {
        assert_eq!(a.compare_sr(a), WorkOpVerdict::Equal);
        for b in &nodes {
            let ab = a.compare_sr(b);
            let ba = b.compare_sr(a);
            assert_eq!(ab, flip(ba), "flip symmetry violated for {a:?} vs {b:?}");
            if a.dominates(b) {
                assert!(
                    a.dominates_sr(b),
                    "raw dominance not preserved for {a:?} vs {b:?}"
                );
            }
            if a.fp_ops + a.fp_trans == b.fp_ops + b.fp_trans && a.fp_trans < b.fp_trans {
                assert_eq!(ab, WorkOpVerdict::Dominates);
            }
        }
    }

    // Transitivity over a representative subset (f, t in 0..=2)
    let small: Vec<_> = nodes
        .iter()
        .filter(|n| n.fp_ops <= 2 && n.fp_trans <= 2)
        .copied()
        .collect();
    for a in &small {
        for b in &small {
            if !a.dominates_sr(b) {
                continue;
            }
            for c in &small {
                if b.dominates_sr(c) {
                    assert!(
                        a.dominates_sr(c),
                        "transitivity violated for {a:?}, {b:?}, {c:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn regression_profile_wasm_invalid_and_minimal_inputs() {
    use super::profile::profile_wasm_bytes;

    // Empty, bad magic, wrong version, truncated section length
    assert!(profile_wasm_bytes(&[]).is_err());
    assert!(profile_wasm_bytes(b"\x00asm\x02\x00\x00\x00").is_err());
    assert!(profile_wasm_bytes(b"notwasm!").is_err());
    assert!(profile_wasm_bytes(b"\x00asm\x01\x00\x00\x00\x0a\x10\x01").is_err());

    // Valid empty module (header only, no Code section)
    let empty = profile_wasm_bytes(b"\x00asm\x01\x00\x00\x00").expect("minimal module");
    assert_eq!(empty.total_bytes, 8);
    assert_eq!(empty.code_bytes, 0);
    assert_eq!(empty.function_count, 0);
    assert_eq!(empty.total_insns, 0);
    assert_eq!(empty.live_redundant_addr_calcs, 0);
    assert_eq!(empty.f32_div_const_local_sites, 0);
    assert!(empty.to_json().contains("\"function_count\":0"));
}

#[test]
fn regression_fdiv_const_local_exact_pow2_full_module_default_mode() {
    use super::profile::profile_wasm_bytes;
    use super::work_op::{analyze_wasm_work_op, WorkOpVerdict};

    let mut wasm = vec![0x00, b'a', b's', b'm', 0x01, 0x00, 0x00, 0x00];
    // Type: (f32) -> (f32)
    wasm.extend_from_slice(&[1, 6, 1, 0x60, 1, 0x7d, 1, 0x7d]);
    // Func: type 0
    wasm.extend_from_slice(&[3, 2, 1, 0]);
    // Export "scale" -> func 0
    wasm.extend_from_slice(&[7, 9, 1, 5, b's', b'c', b'a', b'l', b'e', 0, 0]);
    // Body: 1 f32 local (idx 1), set to 32768.0 (exact pow2), return param0 / local1
    let mut body = vec![1, 1, 0x7d, 0x43];
    body.extend_from_slice(&32768.0f32.to_le_bytes());
    body.extend_from_slice(&[0x21, 1, 0x20, 0, 0x20, 1, 0x95, 0x0b]);
    let mut code = vec![1, body.len() as u8];
    code.extend_from_slice(&body);
    wasm.push(10);
    wasm.push(code.len() as u8);
    wasm.extend_from_slice(&code);

    let before_prof = profile_wasm_bytes(&wasm).expect("before profile");
    assert_eq!(before_prof.f32_div_const_local_sites, 1);
    assert!(before_prof.f32_div_const_locals[0].is_pow2);

    let w_before = analyze_wasm_work_op(&wasm).expect("before work_op");
    // Default bit-exact mode MUST still rewrite exact pow2 const local!
    let (out, rep) = optimize_wasm_bytes(&wasm, &OptConfig::default()).expect("default opt");
    assert_eq!(rep.fdiv_const_local_opts, 1);
    let w_after = analyze_wasm_work_op(&out).expect("after work_op");
    assert_eq!(w_after.compare(&w_before), WorkOpVerdict::Tradeoff);
    assert_eq!(w_after.compare_sr(&w_before), WorkOpVerdict::Dominates);

    let after_prof = profile_wasm_bytes(&out).expect("after profile");
    assert_eq!(after_prof.f32_div_ops, 0);
    assert_eq!(after_prof.f32_div_const_local_sites, 0);
}

#[test]
fn test_count_hot_rust_allocs_skips_inline_map_err_and_ok_or_else() {
    use super::build_op::BuildOpReport;
    use super::build_op_ext::analyze_rust_build_op;

    let mut rep = BuildOpReport::default();
    analyze_rust_build_op(
        "fn parse(items: &[&str]) -> Result<Vec<f64>, String> {\n\
           let mut out = Vec::with_capacity(items.len());\n\
           for s in items {\n\
             let n = s.parse::<f64>().map_err(|_| format!(\"bad {s}\"))?;\n\
             let v = Some(n).ok_or_else(|| \"none\".to_string())?;\n\
             out.push(v);\n\
           }\n\
           Ok(out)\n\
         }\n",
        "inline_err.rs",
        &mut rep,
    );
    assert_eq!(rep.summary.rust_alloc_in_loops, 0, "inline .map_err/.ok_or_else cold closures must not trigger");
}

#[test]
fn test_js_closure_aware_direct_recursion() {
    let cases_no_rec = [
        ("addEventListener inside forEach", r#"
            function syncMagnets() {
                items.forEach((m, idx) => {
                    el.addEventListener("pointerdown", (ev) => {
                        syncMagnets();
                    });
                });
            }
        "#),
        ("property handler arrow", r#"
            function syncUi() {
                el.onclick = () => { syncUi(); };
            }
        "#),
        ("promise.then concise arrow", r#"
            function syncUi() {
                Promise.resolve().then(() => syncUi());
            }
        "#),
        ("anonymous function callback", r#"
            function syncUi() {
                registerLater(function() { syncUi(); });
            }
        "#),
        ("bare-param arrow callback", r#"
            function syncUi() {
                observer.observe(ev => { syncUi(); });
            }
        "#),
        ("async arrow callback", r#"
            function syncUi() {
                requestIdleCallback(async () => { await syncUi(); });
            }
        "#),
    ];
    for (name, js) in cases_no_rec {
        let mut rep = super::build_op::BuildOpReport::default();
        super::build_op::analyze_js_build_op(js, name, &mut rep);
        assert_eq!(
            rep.summary.js_direct_recursion, 0,
            "{name}: deferred closure must not be flagged as direct recursion"
        );
    }

    let cases_yes_rec = [
        ("direct call", r#"
            function walk(n) {
                if (n > 0) { walk(n - 1); }
            }
        "#),
        ("eager arg inside setTimeout", r#"
            function walk(n) {
                if (n > 0) { setTimeout(walk(n - 1), 10); }
            }
        "#),
        ("eager arg inside addEventListener", r#"
            function walk(n) {
                el.addEventListener("click", makeHandler(walk(n - 1)));
            }
        "#),
        ("sync forEach callback", r#"
            function walk(node) {
                node.children.forEach((c) => { walk(c); });
            }
        "#),
        ("sync map concise arrow", r#"
            function walk(node) {
                return node.children.map(c => walk(c));
            }
        "#),
        ("arrow IIFE", r#"
            function walk(n) {
                if (n > 0) { (() => { walk(n - 1); })(); }
            }
        "#),
        ("function IIFE", r#"
            function walk(n) {
                if (n > 0) { (function() { walk(n - 1); })(); }
            }
        "#),
    ];
    for (name, js) in cases_yes_rec {
        let mut rep = super::build_op::BuildOpReport::default();
        super::build_op::analyze_js_build_op(js, name, &mut rep);
        assert_eq!(
            rep.summary.js_direct_recursion, 1,
            "{name}: synchronous call path must be flagged as direct recursion"
        );
    }
}

#[test]
fn regression_if_clamp_to_select_rules_and_guards() {
    use super::ir::Insn;
    use super::passes::if_clamp_to_select_pass;
    use super::OptReport;

    // Rule 1: `local.get 3; local.get 11; f32.ge; i32.eqz; if(void); local.get 11; local.set 3; end; local.get 3`
    let mut r1 = vec![
        Insn::U32(0x20, 3),
        Insn::U32(0x20, 11),
        Insn::Simple(0x60), // f32.ge
        Insn::Simple(0x45), // i32.eqz
        Insn::Block(0x04, vec![0x40]),
        Insn::U32(0x20, 11),
        Insn::U32(0x21, 3),
        Insn::Simple(0x0B),
        Insn::U32(0x20, 3),
    ];
    let mut rep1 = OptReport::default();
    assert!(if_clamp_to_select_pass(&mut r1, &mut rep1));
    assert_eq!(rep1.if_clamps_to_select, 1);
    assert_eq!(
        r1,
        vec![
            Insn::U32(0x20, 3),
            Insn::U32(0x20, 11),
            Insn::U32(0x20, 3),
            Insn::U32(0x20, 11),
            Insn::Simple(0x60),
            Insn::Simple(0x1B),
            Insn::U32(0x22, 3),
        ]
    );

    // Rule 2: `local.get 0; i32.const 0; i32.lt_s; if(void); i32.const 0; local.set 0; end; local.get 0`
    let mut r2 = vec![
        Insn::U32(0x20, 0),
        Insn::I32Const(0),
        Insn::Simple(0x48), // i32.lt_s
        Insn::Block(0x04, vec![0x40]),
        Insn::I32Const(0),
        Insn::U32(0x21, 0),
        Insn::Simple(0x0B),
        Insn::U32(0x20, 0),
    ];
    let mut rep2 = OptReport::default();
    assert!(if_clamp_to_select_pass(&mut r2, &mut rep2));
    assert_eq!(rep2.if_clamps_to_select, 1);
    assert_eq!(r2.len(), 7);
    assert_eq!(r2[5], Insn::Simple(0x1B));
    assert_eq!(r2[6], Insn::U32(0x22, 0));

    // Rule 3: `local.tee 13; i32.const 0; i32.lt_s; if(void); i32.const 0; local.set 13; end; local.get 13`
    let mut r3 = vec![
        Insn::U32(0x22, 13),
        Insn::I32Const(0),
        Insn::Simple(0x48),
        Insn::Block(0x04, vec![0x40]),
        Insn::I32Const(0),
        Insn::U32(0x21, 13),
        Insn::Simple(0x0B),
        Insn::U32(0x20, 13),
    ];
    let mut rep3 = OptReport::default();
    assert!(if_clamp_to_select_pass(&mut r3, &mut rep3));
    assert_eq!(rep3.if_clamps_to_select, 1);
    assert_eq!(r3.len(), 8);
    assert_eq!(r3[0], Insn::U32(0x21, 13));
    assert_eq!(r3[6], Insn::Simple(0x1B));
    assert_eq!(r3[7], Insn::U32(0x22, 13));

    // Guard: non-void `if` or mismatched local must NOT be rewritten.
    let mut bad = vec![
        Insn::U32(0x20, 0),
        Insn::I32Const(0),
        Insn::Simple(0x48),
        Insn::Block(0x04, vec![0x7F]), // non-void
        Insn::I32Const(0),
        Insn::U32(0x21, 0),
        Insn::Simple(0x0B),
        Insn::U32(0x20, 0),
    ];
    let mut rep_bad = OptReport::default();
    assert!(!if_clamp_to_select_pass(&mut bad, &mut rep_bad));
    assert_eq!(rep_bad.if_clamps_to_select, 0);

    let mut bad_local = vec![
        Insn::U32(0x20, 0),
        Insn::I32Const(0),
        Insn::Simple(0x48),
        Insn::Block(0x04, vec![0x40]),
        Insn::I32Const(0),
        Insn::U32(0x21, 1), // different local
        Insn::Simple(0x0B),
        Insn::U32(0x20, 1),
    ];
    let mut rep_bl = OptReport::default();
    assert!(!if_clamp_to_select_pass(&mut bad_local, &mut rep_bl));
    assert_eq!(rep_bl.if_clamps_to_select, 0);
}

#[test]
fn test_js_es6_const_arrow_recursion_and_mutual_recursion() {
    let mut rep_dir = super::build_op::BuildOpReport::default();
    let js_dir = r#"
        const walk = (n) => {
            if (n > 0) { walk(n - 1); }
        };
        const helper = function(x) {
            return x > 0 ? helper(x - 1) : 0;
        };
        const deferred = () => {
            el.addEventListener("click", () => { deferred(); });
        };
    "#;
    super::build_op::analyze_js_build_op(js_dir, "es6_dir.js", &mut rep_dir);
    assert_eq!(rep_dir.summary.js_funcs, 3);
    assert_eq!(
        rep_dir.summary.js_direct_recursion, 2,
        "const arrow + const function expression recursion must both be detected, while deferred listener must not"
    );

    let mut rep_mut = super::build_op::BuildOpReport::default();
    let js_mut = r#"
        const ping = (n) => n > 0 ? pong(n - 1) : 0;
        const pong = (n) => n > 0 ? ping(n - 1) : 0;
    "#;
    super::build_op::analyze_js_build_op(js_mut, "es6_mut.js", &mut rep_mut);
    assert_eq!(rep_mut.summary.js_mutual_recursion_sccs, 1);
}

#[test]
fn test_js_closure_scoped_loop_depth_and_dom_alloc() {
    let mut rep_def = super::build_op::BuildOpReport::default();
    let js_def = r#"
        for (let i = 0; i < btns.length; i++) {
            btns[i].addEventListener("click", () => {
                const r = el.getBoundingClientRect();
                const d = document.createElement("div");
                for (let a = 0; a < 2; a++) {
                    for (let b = 0; b < 2; b++) {
                        for (let c = 0; c < 2; c++) {
                            sum += r.width + a + b + c;
                        }
                    }
                }
            });
        }
    "#;
    super::build_op::analyze_js_build_op(js_def, "deferred_in_loop.js", &mut rep_def);
    assert_eq!(rep_def.summary.js_reflow_in_loops, 0, "deferred click handler must not inherit registration loop depth");
    assert_eq!(rep_def.summary.js_dom_alloc_in_loops, 0, "deferred click handler must not count as DOM alloc in loop");
    assert_eq!(rep_def.summary.js_max_loop_depth, 3, "inner 3-deep loop inside deferred handler must not add outer loop depth");

    let mut rep_sync = super::build_op::BuildOpReport::default();
    let js_sync = r#"
        for (let i = 0; i < rows.length; i++) {
            rows[i].cells.forEach(() => {
                const d = document.createElement("span");
                const r = d.getBoundingClientRect();
                d.style.width = r.width + "px";
            });
        }
    "#;
    super::build_op::analyze_js_build_op(js_sync, "sync_in_loop.js", &mut rep_sync);
    assert_eq!(rep_sync.summary.js_dom_alloc_in_loops, 1, "synchronous forEach inside loop must still flag DOM alloc");
    assert_eq!(rep_sync.summary.js_reflow_in_loops, 1, "synchronous forEach inside loop must still flag forced reflow");
}

#[test]
fn test_js_method_call_same_name_not_direct_recursion() {
    let mut rep = super::build_op::BuildOpReport::default();
    let js = r#"
        const stop = (rel) => {
            for (const o of oscs) {
                o.stop(rel);
                o?.stop(rel);
            }
        };
    "#;
    super::build_op::analyze_js_build_op(js, "method_stop.js", &mut rep);
    assert_eq!(
        rep.summary.js_direct_recursion, 0,
        "member calls like o.stop() / o?.stop() must not collide with free function stop()"
    );
}

#[test]
fn test_wave139_live_chromium_json5_keys_and_pdl_includes() {
    use super::spec_ingest::{ingest_spec, ingest_spec_file, SpecKind};

    // Unquoted JSON5 keys + live Blink fields (compositable, layout_dependent, runtime_flag)
    let json5 = r#"{
        parameters: { layout_dependent: { default: false } },
        data: [
            { name: "transform", compositable: true, layout_dependent: true, note: "a:b, {c}" },
            { name: "width", invalidate: ["layout", "paint"] },
            { name: "color", invalidate: ["paint"] },
            { name: "custom-exp", runtime_flag: "CustomExp", },
        ],
    }"#;
    let css = ingest_spec(SpecKind::CssJson5, json5).expect("json5 unquoted keys parse");
    assert_eq!(css.len(), 4);
    assert_eq!(css[0].id, "blink.css.color");
    assert_eq!(css[0].cost_class, "paint_invalidation");
    assert_eq!(css[1].id, "blink.css.custom_exp");
    assert_eq!(css[1].status, "experimental");
    assert_eq!(css[1].cost_class, "unspecified");
    assert_eq!(css[2].id, "blink.css.transform");
    assert_eq!(css[2].cost_class, "compositor_thread");
    assert_eq!(css[3].id, "blink.css.width");
    assert_eq!(css[3].cost_class, "forced_reflow");

    // PDL include expansion + path-traversal rejection
    let dir = std::env::temp_dir().join(format!("rattle_pdl_inc_{}", std::process::id()));
    let dom_dir = dir.join("domains");
    std::fs::create_dir_all(&dom_dir).expect("mkdir");
    std::fs::write(
        dir.join("browser.pdl"),
        "version\n  major 1\ninclude domains/Mini.pdl\n",
    )
    .expect("write manifest");
    std::fs::write(
        dom_dir.join("Mini.pdl"),
        "domain Mini\n  command ping\n  event pong\n",
    )
    .expect("write domain");
    let (cnt, json) = ingest_spec_file(SpecKind::Pdl, &dir.join("browser.pdl")).expect("pdl include ok");
    assert_eq!(cnt, 2);
    assert!(json.contains("cdp.mini.ping") && json.contains("cdp.mini.pong"));

    std::fs::write(dir.join("bad.pdl"), "include ../escape.pdl\n").expect("write bad manifest");
    assert!(ingest_spec_file(SpecKind::Pdl, &dir.join("bad.pdl")).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_wave145_css_blink_extra_fields_shorthands_and_aliases() {
    use super::spec_ingest::{ingest_spec, SpecKind};

    let json5 = r#"{
        data: [
            { name: "margin-top", invalidate: ["layout"] },
            { name: "margin-alias", alias_for: "margin-shorthand" },
            { name: "margin-shorthand", longhands: ["color", "margin-top"] },
            { name: "color", invalidate: ["color"] },
            { name: "font-size" },
            { name: "background-repeat" },
            { name: "animation-name" },
            { name: "cursor" },
            { name: "syntax", is_descriptor: true },
            { name: "cycle-a", alias_for: "cycle-b" },
            { name: "cycle-b", alias_for: "cycle-a" },
        ],
    }"#;
    let facts = ingest_spec(SpecKind::CssJson5, json5).expect("wave145 css json5 parse");
    let by_id = |k: &str| facts.iter().find(|f| f.id == k).map(|f| f.cost_class.as_str());
    assert_eq!(by_id("blink.css.margin_top"), Some("forced_reflow"));
    assert_eq!(by_id("blink.css.color"), Some("paint_invalidation"));
    assert_eq!(by_id("blink.css.margin_shorthand"), Some("forced_reflow"));
    assert_eq!(by_id("blink.css.margin_alias"), Some("forced_reflow"));
    assert_eq!(by_id("blink.css.font_size"), Some("forced_reflow"));
    assert_eq!(by_id("blink.css.background_repeat"), Some("paint_invalidation"));
    assert_eq!(by_id("blink.css.animation_name"), Some("no_visual_diff"));
    assert_eq!(by_id("blink.css.cursor"), Some("no_visual_diff"));
    assert_eq!(by_id("blink.css.syntax"), Some("descriptor_only"));
    assert_eq!(by_id("blink.css.cycle_a"), Some("unspecified"));
    assert_eq!(by_id("blink.css.cycle_b"), Some("unspecified"));
}

#[test]
fn test_wave146_diff_built_specs_independent_fields() {
    let old_json = r#"{"facts":[
        {"id":"blink.css.foo","status":"experimental","cost_class":"paint_invalidation","semantic_hash":"1111111111111111"},
        {"id":"blink.css.gone","status":"standard","cost_class":"forced_reflow","semantic_hash":"2222222222222222"}
    ]}"#;
    let new_json = r#"{"facts":[
        {"id":"blink.css.foo","status":"standard","cost_class":"compositor_thread","semantic_hash":"3333333333333333"},
        {"id":"blink.css.added","status":"standard","cost_class":"unspecified","semantic_hash":"4444444444444444"}
    ]}"#;
    let diff = super::registry::diff_built_specs(old_json, new_json).expect("diff ok");
    assert!(diff.contains(r#""recommended_bump":"major""#), "got: {diff}");
    assert!(diff.contains(r#""added":1"#), "got: {diff}");
    assert!(diff.contains(r#""removed":1"#), "got: {diff}");
    assert!(diff.contains(r#""changed_status":1"#), "got: {diff}");
    assert!(diff.contains(r#""changed_cost_class":1"#), "got: {diff}");
    assert!(diff.contains(r#""changed_semantic_hash":1"#), "got: {diff}");
    assert!(diff.contains(r#""cost_class_changes":[{"id":"blink.css.foo","from":"paint_invalidation","to":"compositor_thread"}]"#), "got: {diff}");
}

#[test]
fn test_wave147_css_relational_lpg_refs_and_no_visual_rank() {
    use super::spec_ingest::{ingest_spec, SpecKind};

    let json5 = r#"{
        data: [
            { name: "margin-left", invalidate: ["layout"], logical_property_group: { name: "margin" } },
            { name: "margin-inline-start", logical_property_group: { name: "margin" } },
            { name: "contain-intrinsic-size", invalidate: ["layout"] },
            { name: "contain-intrinsic-inline-size", logical_property_group: { name: "contain-intrinsic-size" } },
            { name: "-webkit-writing-mode", surrogate_for: "writing-mode" },
            { name: "writing-mode", invalidate: ["layout"] },
            { name: "-internal-visited-fill", visited_property_for: "fill" },
            { name: "fill", invalidate: ["paint"] },
            { name: "animation", longhands: ["animation-name", "animation-duration"] },
            { name: "animation-name" },
            { name: "animation-duration" },
        ],
    }"#;
    let facts = ingest_spec(SpecKind::CssJson5, json5).expect("wave147 css json5 parse");
    let by_id = |k: &str| facts.iter().find(|f| f.id == k).map(|f| f.cost_class.as_str());
    assert_eq!(by_id("blink.css.margin_inline_start"), Some("forced_reflow"));
    assert_eq!(by_id("blink.css.contain_intrinsic_inline_size"), Some("forced_reflow"));
    assert_eq!(by_id("blink.css.webkit_writing_mode"), Some("forced_reflow"));
    assert_eq!(by_id("blink.css.internal_visited_fill"), Some("paint_invalidation"));
    assert_eq!(by_id("blink.css.animation"), Some("no_visual_diff"));
}

#[test]
fn test_ops_snapshot_roundtrip_and_diff_verdicts() {
    use super::ops_snapshot::{diff_ops_snapshots, parse_ops_snapshot_json, OpsSnapshot, WasmOpsEntry};
    use std::collections::BTreeMap;

    let mut b_bo = BTreeMap::new();
    b_bo.insert("warnings".to_string(), 3);
    b_bo.insert("js_direct_recursion".to_string(), 1);
    let mut b_diag = BTreeMap::new();
    b_diag.insert("JS_DIRECT_RECURSION".to_string(), 1);
    b_diag.insert("JS_DEEP_LOOP_NESTING".to_string(), 2);

    let base = OpsSnapshot {
        target: "demo".to_string(),
        buildop: b_bo,
        diag_counts: b_diag,
        wasm_modules: vec![WasmOpsEntry {
            path: "engine.wasm".to_string(),
            fnv1a64: "0000000000000001".to_string(),
            total_bytes: 2000,
            code_bytes: 1800,
            import_func_count: 0,
            function_count: 10,
            total_insns: 500,
            total_locals: 40,
            local_ops: 120,
            global_ops: 5,
            mem_ops: 30,
            fp_ops: 20,
            f32_div_ops: 4,
            simd_ops: 0,
            loop_blocks: 3,
            branches: 12,
            repeated_addr_patterns: 2,
            live_redundant_addr_calcs: 1,
            set_end_get_same: 3,
            f32_div_const_local_sites: 1,
        }],
    };

    let json = base.to_json();
    let parsed = parse_ops_snapshot_json(&json).expect("roundtrip parse");
    assert_eq!(parsed, base);

    let mut cand = base.clone();
    cand.buildop.insert("warnings".to_string(), 2);
    cand.buildop.insert("js_direct_recursion".to_string(), 0);
    cand.diag_counts.remove("JS_DIRECT_RECURSION");
    cand.wasm_modules[0].fnv1a64 = "0000000000000002".to_string();
    cand.wasm_modules[0].total_bytes = 1950;
    cand.wasm_modules[0].f32_div_ops = 2;

    let d_imp = diff_ops_snapshots(&base, &cand);
    assert_eq!(d_imp.verdict, "improved");
    assert!(!d_imp.regressed);
    assert_eq!(d_imp.diag_resolved, vec!["JS_DIRECT_RECURSION"]);
    assert!(d_imp.wasm_deltas[0].hash_changed);

    let d_reg = diff_ops_snapshots(&cand, &base);
    assert_eq!(d_reg.verdict, "regressed");
    assert!(d_reg.regressed);
    assert_eq!(d_reg.diag_added, vec!["JS_DIRECT_RECURSION"]);

    let d_eq = diff_ops_snapshots(&base, &base);
    assert_eq!(d_eq.verdict, "unchanged");
    assert!(!d_eq.regressed);
}

#[test]
fn test_fix_plan_patterns_confidence_and_negative_nancy_guards() {
    use super::fix_plan::{filter_non_overlapping_edits, scan_rust_fix_plan_source, FixConfidence};

    let src = r#"
#[derive(Debug, Clone)]
pub enum SmallAxis {
    X,
    Y(u32),
}

#[derive(Debug, Clone)]
pub enum NonCopyPayload {
    Text(String),
    Struct { a: u32 },
}

fn hot(beads: &[Bead], pool: &mut Vec<Vec<u8>>, contours: &[Vec<u8>], buckets: &mut [Vec<Vec<u8>>]) {
    // comment with .cloned() and Vec::new() must be ignored
    for i in 0..beads.len() {
        let mut b = beads[i].clone();
        let buf = pool.pop().unwrap_or_else(|| contours[i].clone());
        buckets[0].push(contours[i].clone());
        let mut scratch = Vec::new();
        let _ = opt.get(&i).cloned();
        let _ = (b, buf, scratch);
    }
}
"#;
    let mut loop_lines = Vec::new();
    let mut raw = Vec::new();
    scan_rust_fix_plan_source(src, "sample.rs", &mut loop_lines, &mut raw);
    let (edits, skipped) = filter_non_overlapping_edits(raw);
    assert_eq!(skipped, 0, "distinct lines must not overlap");

    let by_rule = |r: &str| edits.iter().filter(|e| e.rule == r).collect::<Vec<_>>();

    // derive_copy_enum must flag ONLY SmallAxis (NOT NonCopyPayload)
    let dc = by_rule("derive_copy_enum");
    assert_eq!(dc.len(), 1);
    assert_eq!(dc[0].confidence, FixConfidence::SafeAuto);
    assert_eq!(dc[0].replacement, "Copy, Debug, Clone");

    // Pattern 1: clone-to-mutate-then-push (review_patch, in_loop=true)
    let p1 = by_rule("clone_mutate_push");
    assert_eq!(p1.len(), 1);
    assert_eq!(p1[0].confidence, FixConfidence::ReviewPatch);
    assert!(p1[0].in_loop);

    // Pattern 2: pool fallback clone (review_patch, in_loop=true)
    let p2 = by_rule("pool_pop_clone_fallback");
    assert_eq!(p2.len(), 1);
    assert_eq!(p2[0].confidence, FixConfidence::ReviewPatch);
    assert!(p2[0].in_loop);

    // Pattern 3: side-bucket clone push (review_patch, in_loop=true)
    let p3 = by_rule("side_bucket_clone_push");
    assert_eq!(p3.len(), 1);
    assert_eq!(p3[0].confidence, FixConfidence::ReviewPatch);
    assert!(p3[0].in_loop);

    // Loop-local Vec::new() hoist MUST be review_patch (NOT safe_auto)
    let p4 = by_rule("loop_vec_new_hoist");
    assert_eq!(p4.len(), 1);
    assert_eq!(p4[0].confidence, FixConfidence::ReviewPatch);
    assert!(p4[0].in_loop);

    // .cloned() -> .copied() MUST be rustc_gated (NOT safe_auto)
    let p5 = by_rule("cloned_to_copied");
    assert_eq!(p5.len(), 1);
    assert_eq!(p5[0].confidence, FixConfidence::RustcGated);
    assert_eq!(p5[0].original, ".cloned()");
    assert_eq!(p5[0].replacement, ".copied()");
    assert!(p5[0].in_loop);

    // Verify exact byte-span staleness invariant on every edit
    for e in &edits {
        assert_eq!(&src[e.start_byte..e.end_byte], e.original.as_str());
    }
}

#[test]
fn test_fix_plan_overlap_guard() {
    use super::fix_plan::{filter_non_overlapping_edits, FixConfidence, FixEdit};
    let e1 = FixEdit {
        file: "a.rs".into(),
        line: 1,
        start_byte: 10,
        end_byte: 30,
        rule: "r1",
        confidence: FixConfidence::ReviewPatch,
        in_loop: true,
        original: "x".into(),
        replacement: "".into(),
        reason: "".into(),
        risk: "",
    };
    let mut e2 = e1.clone();
    e2.start_byte = 15;
    e2.end_byte = 25;
    let (kept, skipped) = filter_non_overlapping_edits(vec![e1, e2]);
    assert_eq!(kept.len(), 1);
    assert_eq!(skipped, 1);
}

#[test]
fn test_fix_plan_crlf_multi_cloned_and_generic_enum_guards() {
    use super::fix_plan::{filter_non_overlapping_edits, scan_rust_fix_plan_source};

    let src = "#[derive(Debug, Clone)]\r\npub enum GenericTag<T> {\r\n    A,\r\n    B,\r\n}\r\nfn f(a: Option<&u32>, b: Option<&u32>) {\r\n    let _ = (a.cloned(), b.cloned());\r\n}\r\n";
    let mut loop_lines = Vec::new();
    let mut raw = Vec::new();
    scan_rust_fix_plan_source(src, "crlf.rs", &mut loop_lines, &mut raw);
    let (edits, skipped) = filter_non_overlapping_edits(raw);
    assert_eq!(skipped, 0);

    // Generic enum must NOT be suggested for derive(Copy)
    assert_eq!(edits.iter().filter(|e| e.rule == "derive_copy_enum").count(), 0);

    // Both `.cloned()` calls on the same CRLF line must be found with exact byte spans
    let cloned: Vec<_> = edits.iter().filter(|e| e.rule == "cloned_to_copied").collect();
    assert_eq!(cloned.len(), 2);
    for e in &cloned {
        assert_eq!(&src[e.start_byte..e.end_byte], ".cloned()");
        assert_eq!(e.line, 7);
    }
}

#[test]
fn test_mir_facts_dominator_loops_and_monomorphized_calls() {
    use super::mir_facts::{analyze_mir_source, MirFactKind};

    let mir = r#"
fn sample_loop(_1: &mut Vec<u8>, _2: Option<&u32>) -> () {
    let mut _0: ();
    let mut _3: Vec<u8>;
    let mut _4: Option<u32>;
    let mut _5: bool;

    bb0: {
        _3 = Vec::<u8>::new() -> [return: bb1, unwind continue];
    }

    bb1: {
        _4 = Option::<&u32>::cloned(move _2) -> [return: bb2, unwind: bb4];
    }

    bb2: {
        _1 = <Vec<u8> as Clone>::clone(copy _3) -> [return: bb3, unwind: bb4];
    }

    bb3: {
        drop(_3) -> [return: bb5, unwind continue];
    }

    bb4: {
        drop(_3) -> [return: bb6, unwind terminate(cleanup)];
    }

    bb5: {
        switchInt(move _5) -> [0: bb1, otherwise: bb6];
    }

    bb6: {
        return;
    }
}
"#;
    let rep = analyze_mir_source(mir, "sample.mir");
    assert_eq!(rep.func_count, 1);
    assert_eq!(rep.functions_with_loops, 1);
    assert_eq!(rep.total_alloc_calls, 1);
    assert_eq!(rep.total_alloc_in_loop, 0, "bb0 entry alloc is outside loop bb1..=bb5");
    assert_eq!(rep.total_cloned_calls, 1);
    assert_eq!(rep.total_cloned_in_loop, 1, "bb1 Option::cloned is inside natural loop");
    assert_eq!(rep.total_clone_calls, 1);
    assert_eq!(rep.total_clone_in_loop, 1, "bb2 Clone::clone is inside natural loop");
    assert_eq!(rep.total_drop_sites, 1, "terminate(cleanup) drop must be excluded");
    assert_eq!(rep.total_drop_in_loop, 1, "normal-path drop in bb3 is inside natural loop");

    let cloned_fact = rep.facts.iter().find(|f| f.kind == MirFactKind::ClonedCall).unwrap();
    assert_eq!(cloned_fact.detail, "Option::<&u32>::cloned");
    assert!(cloned_fact.in_loop);
    assert_eq!(cloned_fact.bb, 1);
}

#[test]
fn test_wave149_blink_cpp_override_classification() {
    use super::spec_ingest::{ingest_spec, SpecKind};

    let json5 = r#"{
        data: [
            { name: "timeline-trigger" },
            { name: "timeline-trigger-source" },
            { name: "scroll-snap-align" },
            { name: "scroll-margin-top" },
            { name: "scroll-padding-left" },
            { name: "pointer-events" },
            { name: "touch-action" },
            { name: "transform-style" },
            { name: "view-transition-name" },
            { name: "view-transition-scope" },
            { name: "-webkit-appearance", alias_for: "appearance" },
            { name: "appearance" },
            { name: "-webkit-transform-style", alias_for: "transform-style" },
            { name: "-webkit-border-image" },
            { name: "-webkit-transform-origin-z" },
        ],
    }"#;
    let facts = ingest_spec(SpecKind::CssJson5, json5).expect("wave149 css json5 parse");
    let by_id = |k: &str| facts.iter().find(|f| f.id == k).map(|f| f.cost_class.as_str());
    assert_eq!(by_id("blink.css.timeline_trigger"), Some("forced_reflow"));
    assert_eq!(by_id("blink.css.timeline_trigger_source"), Some("forced_reflow"));
    assert_eq!(by_id("blink.css.scroll_snap_align"), Some("forced_reflow"));
    assert_eq!(by_id("blink.css.scroll_margin_top"), Some("no_visual_diff"));
    assert_eq!(by_id("blink.css.scroll_padding_left"), Some("no_visual_diff"));
    assert_eq!(by_id("blink.css.pointer_events"), Some("paint_invalidation"));
    assert_eq!(by_id("blink.css.touch_action"), Some("paint_invalidation"));
    assert_eq!(by_id("blink.css.transform_style"), Some("compositor_thread"));
    assert_eq!(by_id("blink.css.view_transition_name"), Some("compositor_thread"));
    assert_eq!(by_id("blink.css.view_transition_scope"), Some("forced_reflow"));
    assert_eq!(by_id("blink.css.webkit_appearance"), Some("forced_reflow"));
    assert_eq!(by_id("blink.css.webkit_transform_style"), Some("compositor_thread"));
    assert_eq!(by_id("blink.css.webkit_border_image"), Some("paint_invalidation"));
    assert_eq!(by_id("blink.css.webkit_transform_origin_z"), Some("compositor_thread"));
}

#[test]
fn test_wave151_at_rule_names_and_webref_css_ingest() {
    use super::spec_ingest::{ingest_spec, SpecKind};

    let at_json5 = r#"{
        data: [
            { name: "font-display" },
            { name: "font-width", alias: "font-stretch" },
            { name: "override-colors" },
            { name: "navigation" },
            { name: "speak-as" },
            { name: "result" },
        ],
    }"#;
    let at_facts = ingest_spec(SpecKind::AtRuleNamesJson5, at_json5).expect("at-rule-names parse");
    let at_by_id = |k: &str| at_facts.iter().find(|f| f.id == k).map(|f| (f.status.as_str(), f.cost_class.as_str()));
    assert_eq!(at_by_id("blink.css.descriptor.font_display"), Some(("standard", "forced_reflow")));
    assert_eq!(at_by_id("blink.css.descriptor.font_width"), Some(("alias", "descriptor_only")));
    assert_eq!(at_by_id("blink.css.descriptor.override_colors"), Some(("standard", "paint_invalidation")));
    assert_eq!(at_by_id("blink.css.descriptor.navigation"), Some(("standard", "compositor_thread")));
    assert_eq!(at_by_id("blink.css.descriptor.speak_as"), Some(("standard", "no_visual_diff")));
    assert_eq!(at_by_id("blink.css.descriptor.result"), Some(("standard", "descriptor_only")));

    let webref = r#"{
        "properties": [
            { "name": "scroll-margin-top" },
            { "name": "-webkit-text-size-adjust", "legacyAliasOf": "text-size-adjust" }
        ],
        "atrules": [
            { "name": "@font-face", "descriptors": [ { "name": "font-display" } ] }
        ],
        "functions": [ { "name": "color-mix()" } ],
        "selectors": [ { "name": ":has()" } ]
    }"#;
    let wf = ingest_spec(SpecKind::WebrefCss, webref).expect("webref-css parse");
    let w_by_id = |k: &str| wf.iter().find(|f| f.id == k).map(|f| (f.status.as_str(), f.cost_class.as_str()));
    assert_eq!(w_by_id("css.prop.scroll_margin_top"), Some(("standard", "no_visual_diff")));
    assert_eq!(w_by_id("css.prop.webkit_text_size_adjust"), Some(("alias", "spec_property")));
    assert_eq!(w_by_id("css.at_rule.font_face"), Some(("standard", "descriptor_only")));
    assert_eq!(w_by_id("css.desc.font_face.font_display"), Some(("standard", "forced_reflow")));
    assert_eq!(w_by_id("css.fn.color_mix"), Some(("standard", "css_function")));
    assert_eq!(w_by_id("css.sel.has"), Some(("standard", "css_selector")));
}

#[test]
fn test_wave152_webkit_css_and_gecko_stylo_toml_ingest() {
    use super::spec_ingest::{ingest_spec, SpecKind};

    let wk_json = r#"{
        "properties": {
            "accent-color": { "status": "supported" },
            "-webkit-mask-position-x": { "status": { "status": "non-standard", "comment": "internal" } },
            "block-step": { "status": "in development" }
        },
        "descriptors": {
            "@font-face": {
                "font-display": { "status": "supported" }
            }
        }
    }"#;
    let wk = ingest_spec(SpecKind::WebkitCssJson, wk_json).expect("webkit parse");
    let wk_by = |k: &str| wk.iter().find(|f| f.id == k).map(|f| (f.status.as_str(), f.cost_class.as_str()));
    assert_eq!(wk_by("webkit.css.accent_color"), Some(("standard", "webkit_property")));
    assert_eq!(wk_by("webkit.css.webkit_mask_position_x"), Some(("non_standard", "webkit_property")));
    assert_eq!(wk_by("webkit.css.block_step"), Some(("experimental", "webkit_property")));
    assert_eq!(wk_by("webkit.css.descriptor.font_face.font_display"), Some(("standard", "forced_reflow")));

    let gecko = r#"
[display]
engine = "gecko"
affects = "layout"
[display.keyword]
values = "none block"

[opacity]
affects = "paint"

[speak-as]
affects = ""

[scroll-margin]
engine = "gecko"
"#;
    let gk = ingest_spec(SpecKind::GeckoStyloToml, gecko).expect("gecko toml parse");
    let gk_by = |k: &str| gk.iter().find(|f| f.id == k).map(|f| (f.since.as_str(), f.cost_class.as_str()));
    assert_eq!(gk_by("gecko.css.display"), Some(("Gecko-Stylo", "forced_reflow")));
    assert_eq!(gk_by("gecko.css.opacity"), Some(("Gecko+Servo-Stylo", "paint_invalidation")));
    assert_eq!(gk_by("gecko.css.speak_as"), Some(("Gecko+Servo-Stylo", "no_visual_diff")));
    assert_eq!(gk_by("gecko.css.scroll_margin"), Some(("Gecko-Stylo", "no_visual_diff")));
}

#[test]
fn test_wave154_mdn_units_json_ingest() {
    use super::spec_ingest::{ingest_spec, SpecKind};

    let json = r#"{ "px": { "groups": ["CSS Lengths"] }, "rem": {}, "fr": {}, "deg": {}, "dvh": {} }"#;
    let facts = ingest_spec(SpecKind::MdnUnitsJson, json).expect("mdn-units parse");
    let by_id = |k: &str| facts.iter().find(|f| f.id == k).map(|f| (f.since.as_str(), f.cost_class.as_str()));
    assert_eq!(by_id("css.unit.px"), Some(("MDN-data", "absolute_length")));
    assert_eq!(by_id("css.unit.rem"), Some(("MDN-data", "font_relative")));
    assert_eq!(by_id("css.unit.fr"), Some(("MDN-data", "grid_flex")));
    assert_eq!(by_id("css.unit.deg"), Some(("MDN-data", "angle")));
    assert_eq!(by_id("css.unit.dvh"), Some(("MDN-data", "viewport_relative")));
    assert_eq!(by_id("css.unit.cqi"), Some(("CSS-Values-4", "container_relative")));
    assert_eq!(by_id("css.unit.rlh"), Some(("CSS-Values-4", "font_relative")));
}

#[test]
fn test_wave155_cross_engine_css_audit() {
    let b = r#"{"facts":[
        {"id":"blink.css.display","cost_class":"forced_reflow"},
        {"id":"blink.css.filter","cost_class":"compositor_thread"},
        {"id":"blink.css.unknown","cost_class":"no_visual_diff"}
    ]}"#;
    let gl = r#"{"facts":[
        {"id":"gecko.css.display","cost_class":"forced_reflow"},
        {"id":"gecko.css.filter","cost_class":"forced_reflow"}
    ]}"#;
    let gs = r#"{"facts":[
        {"id":"gecko.css.unknown","cost_class":"unspecified"}
    ]}"#;
    let (shared, agree, disagree, json) =
        super::spec_ingest::cross_engine_css_audit(b, gl, gs).expect("audit ok");
    assert_eq!((shared, agree, disagree), (3, 1, 1));
    assert!(json.contains(r#""agreement_pct": 50.00"#), "got: {json}");
    assert!(json.contains(r#""property": "filter""#), "got: {json}");
}

#[test]
fn test_mir_facts_format_panic_arc_and_remediation() {
    use super::mir_facts::{analyze_mir_source, MirFactKind};

    let mir = r#"
fn extra_facts(_1: usize) -> () {
    let mut _0: ();
    let mut _2: String;
    let mut _3: Arc<u32>;
    let mut _4: bool;

    bb0: {
        _2 = std::fmt::format(move _1) -> [return: bb1, unwind continue];
    }

    bb1: {
        _3 = Arc::<u32>::new(const 7_u32) -> [return: bb2, unwind continue];
    }

    bb2: {
        core::panicking::panic(const "boom") -> [return: bb3, unwind continue];
    }

    bb3: {
        switchInt(move _4) -> [0: bb0, otherwise: bb4];
    }

    bb4: {
        return;
    }
}
"#;
    let rep = analyze_mir_source(mir, "extra.mir");
    assert_eq!(rep.total_format_allocs, 1);
    assert_eq!(rep.total_format_in_loop, 1);
    assert_eq!(rep.total_alloc_calls, 1);
    assert_eq!(rep.total_alloc_in_loop, 1);
    assert_eq!(rep.total_panic_calls, 1);
    assert_eq!(rep.total_panic_in_loop, 1);
    assert!(!MirFactKind::FormatAlloc.remediation().is_empty());
    assert!(!MirFactKind::PanicCall.remediation().is_empty());
    assert!(rep.to_json().contains("\"remediation\":"));
}

#[test]
fn test_apply_fix_plan_auto_rewrite_and_safety_guards() {
    use super::fix_plan::{
        apply_edits_to_source, parse_fix_plan_json, scan_rust_fix_plan_source, ApplyOptions,
        FixConfidence, FixEdit, FixPlanReport,
    };

    let src = "#[derive(Debug, Clone)]\npub enum Axis {\n    X,\n    Y,\n}\nfn f(a: Option<&u32>, b: Option<&u32>) {\n    let _ = (a.cloned(), b.cloned());\n}\n";
    let mut loop_lines = Vec::new();
    let mut edits = Vec::new();
    scan_rust_fix_plan_source(src, "demo.rs", &mut loop_lines, &mut edits);

    // 1. Default options: safe_auto ONLY (derive_copy_enum), skips rustc_gated (.cloned())
    let (out_safe, rep_safe) = apply_edits_to_source(
        src,
        edits.clone(),
        &ApplyOptions { allow_rustc_gated: false, write: false, verify_cargo_dir: None, verify_cmd: None },
    );
    assert_eq!(rep_safe.applied, 1);
    assert_eq!(rep_safe.skipped_confidence, 2);
    assert!(out_safe.contains("#[derive(Copy, Debug, Clone)]"));
    assert!(out_safe.contains("a.cloned()"));

    // 2. With allow_rustc_gated=true: applies ALL 3 non-overlapping edits cleanly in descending byte order
    let (out_all, rep_all) = apply_edits_to_source(
        src,
        edits.clone(),
        &ApplyOptions { allow_rustc_gated: true, write: true, verify_cargo_dir: None, verify_cmd: None },
    );
    assert_eq!(rep_all.applied, 3);
    assert_eq!(rep_all.skipped_stale, 0);
    assert!(out_all.contains("#[derive(Copy, Debug, Clone)]"));
    assert!(out_all.contains("(a.copied(), b.copied())"));

    // 3. Stale `original` must be rejected cleanly without corrupting source
    let stale = vec![FixEdit {
        file: "demo.rs".into(),
        line: 1,
        start_byte: 0,
        end_byte: 5,
        rule: "derive_copy_enum",
        confidence: FixConfidence::SafeAuto,
        in_loop: false,
        original: "WRONG".into(),
        replacement: "BAD".into(),
        reason: "".into(),
        risk: "",
    }];
    let (out_stale, rep_stale) = apply_edits_to_source(
        src,
        stale,
        &ApplyOptions { allow_rustc_gated: true, write: true, verify_cargo_dir: None, verify_cmd: None },
    );
    assert_eq!(rep_stale.applied, 0);
    assert_eq!(rep_stale.skipped_stale, 1);
    assert_eq!(out_stale, src);

    // 4. JSON roundtrip through parse_fix_plan_json
    let plan = FixPlanReport {
        target: "src".into(),
        files_scanned: 1,
        edits,
        skipped_overlaps: 0,
    };
    let parsed = parse_fix_plan_json(&plan.to_json()).expect("parse fix plan json");
    assert_eq!(parsed.edits.len(), 3);
    assert_eq!(parsed.files_scanned, 1);
}

#[test]
fn test_mir_facts_audit_remediations_tuple_generics_format_to_owned_and_iter_cloned() {
    use super::mir_facts::analyze_mir_source;

    let mir = r#"
fn real_rustc_1100_patterns(_1: &[u8]) -> () {
    let mut _0: ();
    let mut _2: Vec<(u32, u8)>;
    let mut _3: String;
    let mut _4: String;
    let mut _5: String;
    let mut _6: Cow<'_, str>;
    let mut _7: bool;

    bb0: {
        _2 = Vec::<(u32, u8)>::with_capacity(const 8_usize) -> [return: bb1, unwind continue];
    }

    bb1: {
        _3 = format(move _1) -> [return: bb2, unwind: bb5];
    }

    bb2: {
        _4 = <str as ToString>::to_string(copy _1) -> [return: bb3, unwind: bb5];
    }

    bb3: {
        _5 = <str as ToOwned>::to_owned(copy _1) -> [return: bb4, unwind: bb5];
    }

    bb4: {
        _6 = String::from_utf8_lossy(copy _1) -> [return: bb6, unwind: bb5];
    }

    bb5: {
        drop(_2) -> [return: bb7, unwind terminate(cleanup)];
    }

    bb6: {
        _7 = <std::slice::Iter<'_, u32> as Iterator>::cloned::<'_, u32>(move _1) -> [return: bb7, unwind continue];
    }

    bb7: {
        return;
    }
}
"#;
    let rep = analyze_mir_source(mir, "real_1100.mir");
    assert_eq!(rep.total_alloc_calls, 3, "Vec<(u32,u8)>::with_capacity + to_string + to_owned (NOT from_utf8_lossy)");
    assert_eq!(rep.total_format_allocs, 1, "bare format(...) must be detected");
    assert_eq!(rep.total_cloned_calls, 1, "Iterator::cloned::<'_, T> must be detected");
}

#[test]
fn test_fix_plan_multi_language_html_js_css_shader_and_safe_auto_defer() {
    use super::fix_plan::{
        apply_edits_to_source, scan_css_fix_plan_source, scan_html_fix_plan_source,
        scan_js_fix_plan_source, scan_shader_fix_plan_source, ApplyOptions, FixConfidence,
    };

    // 1. HTML blocking <script> in <head> -> safe_auto adds ` defer>`
    let html = "<head>\n  <script src=\"app.js\"></script>\n</head>\n<button onclick=\"go()\">Go</button>\n";
    let mut html_edits = Vec::new();
    scan_html_fix_plan_source(html, "index.html", &mut html_edits);
    assert_eq!(html_edits.len(), 2);
    assert_eq!(html_edits[0].rule, "html_blocking_script");
    assert_eq!(html_edits[0].confidence, FixConfidence::SafeAuto);
    let (html_out, rep) = apply_edits_to_source(
        html,
        html_edits,
        &ApplyOptions { allow_rustc_gated: false, write: true, verify_cargo_dir: None, verify_cmd: None },
    );
    assert_eq!(rep.applied, 1);
    assert!(html_out.contains("<script src=\"app.js\" defer></script>"));

    // 2. JS/WebAudio/WebGPU/Canvas/DOM in loops
    let js = "for (let i = 0; i < 8; i++) {\n  const r = el.getBoundingClientRect();\n  el.style.width = r.width + 'px';\n  const n = document.createElement('div');\n  const o = ctx.createOscillator();\n  const b = device.createBuffer({});\n}\nrequestAnimationFrame(tick);\n";
    let mut loop_lines = Vec::new();
    let mut js_edits = Vec::new();
    scan_js_fix_plan_source(js, "app.js", &mut loop_lines, &mut js_edits);
    let rules: Vec<&str> = js_edits.iter().map(|e| e.rule).collect();
    assert!(rules.contains(&"js_forced_reflow_in_loop"));
    assert!(rules.contains(&"js_dom_alloc_in_loop"));
    assert!(rules.contains(&"js_audio_node_in_loop"));
    assert!(rules.contains(&"js_canvas_gpu_alloc_in_loop"));
    assert!(rules.contains(&"js_raf_loop"));

    // 2b. DocumentFragment-batched nested loops suppress createElement but still flag innerHTML
    let mut pad = String::new();
    for k in 0..30 {
        pad.push_str(&format!("  const _x{k} = {k};\n"));
    }
    let frag_js = format!(
        "function build(items) {{\n  const frag = document.createDocumentFragment();\n  for (const it of items) {{\n{pad}    if (it.ok) {{\n      const d = document.createElement('div');\n      frag.appendChild(d);\n    }}\n    el.innerHTML = it.html;\n  }}\n  root.appendChild(frag);\n}}\n"
    );
    let mut frag_loops = Vec::new();
    let mut frag_edits = Vec::new();
    scan_js_fix_plan_source(&frag_js, "frag.js", &mut frag_loops, &mut frag_edits);
    let frag_rules: Vec<&str> = frag_edits.iter().map(|e| e.rule).collect();
    assert_eq!(frag_rules.iter().filter(|&&r| r == "js_dom_alloc_in_loop").count(), 1, "innerHTML must still flag while DocumentFragment createElement is suppressed: {frag_edits:?}");

    // 3. CSS waterfall + layout animation
    let css = "@import url('a.css');\n.box {\n  transition: width 200ms ease;\n}\n";
    let mut css_edits = Vec::new();
    scan_css_fix_plan_source(css, "style.css", &mut css_edits);
    assert_eq!(css_edits.len(), 2);

    // 4. WGSL/GLSL shader unbounded loop + barrier
    let wgsl = "while (true) {\n  workgroupBarrier();\n}\n";
    let mut sh_edits = Vec::new();
    scan_shader_fix_plan_source(wgsl, "sim.wgsl", &mut sh_edits);
    assert_eq!(sh_edits.len(), 2);
}

#[test]
fn test_mask_non_code_lexer_raw_strings_nested_comments_chars_and_js_regex() {
    use super::build_op_ext::mask_non_code_keep_newlines;

    // 1. Rust raw strings (r, r#, br#, cr#) + nested block comments + hex/unicode/UTF-8 char literals
    let rs = "fn f<'a>() {\n    let s = r#\"// not comment \" { .clone() \"#;\n    let b = br##\"x \"# y\"##;\n    let c = cr#\"z\"#;\n    /* outer /* inner */ still comment { .clone() */\n    let ch1 = '\\x41';\n    let ch2 = '\\u{1F600}';\n    let ch3 = 'é';\n    let keep = 1;\n}\n";
    let m_rs = mask_non_code_keep_newlines(rs, false);
    assert_eq!(m_rs.len(), rs.len(), "Rust masked byte length must match source");
    assert_eq!(m_rs.matches('\n').count(), rs.matches('\n').count(), "Rust newline count must match");
    assert!(!m_rs.contains(".clone()"), "raw string & nested comment bodies must be masked");
    assert!(m_rs.contains("fn f<'a>()"), "Rust lifetime must survive");
    assert!(m_rs.contains("let keep = 1;"), "code after nested comment & char literals must survive");

    // 2. JS regex after keyword (`return /re/`) vs division after member (`obj.return / 2`)
    let js = "function g(obj) {\n  return /a{b}/g;\n}\nfunction h(obj) {\n  return obj.return / 2;\n}\n";
    let m_js = mask_non_code_keep_newlines(js, true);
    assert_eq!(m_js.len(), js.len(), "JS masked byte length must match source");
    assert_eq!(m_js.matches('\n').count(), js.matches('\n').count(), "JS newline count must match");
    assert!(!m_js.contains("{b}"), "regex literal after return must be masked");
    assert!(m_js.contains("obj.return / 2;"), "division after member `.return` must NOT be masked as regex");
}

#[test]
fn test_node_sync_io_remediation_and_cloned_non_copy_guard() {
    use super::build_op::BuildOpReport;
    use super::build_op_ext::scan_js_extra_facts;
    use super::fix_plan::scan_rust_fix_plan_source;

    // 1. spawnSync / execSync suggest child_process rather than fs/promises
    let mut rep = BuildOpReport::default();
    scan_js_extra_facts("const r = spawnSync('ls'); const d = readFileSync('x');", "t.mjs", &mut rep);
    let spawn_diag = rep.diagnostics.iter().find(|d| d.measured == "api=spawnSync").expect("spawnSync diag");
    let read_diag = rep.diagnostics.iter().find(|d| d.measured == "api=readFileSync").expect("readFileSync diag");
    assert!(spawn_diag.remediation.contains("child_process"), "got: {}", spawn_diag.remediation);
    assert!(read_diag.remediation.contains("fs/promises"), "got: {}", read_diag.remediation);

    // 2. cloned_to_copied skips obvious std non-Copy annotations while keeping Copy candidates
    let rs = concat!(
        "fn f(m: &std::collections::HashMap<String, u32>, nums: &[u32]) {\n",
        "    let a: Vec<String> = m.keys().cloned().collect();\n",
        "    let b: Vec<u32> = nums.iter().cloned().collect();\n",
        "    let _ = (a, b);\n",
        "}\n",
    );
    let mut loop_lines = Vec::new();
    let mut edits = Vec::new();
    scan_rust_fix_plan_source(rs, "sample.rs", &mut loop_lines, &mut edits);
    assert_eq!(edits.len(), 1, "expected only u32 cloned_to_copied, got: {:?}", edits.iter().map(|e| e.line).collect::<Vec<_>>());
    assert_eq!(edits[0].line, 3);
}

#[test]
fn test_shader_barrier_uniformity_ignores_top_level_uniform_barrier() {
    use super::fix_plan::scan_shader_fix_plan_source;

    let wgsl = concat!(
        "@compute @workgroup_size(8, 8)\n",
        "fn cs() {\n",
        "    if (cond) {\n",
        "        workgroupBarrier();\n",
        "    }\n",
        "    workgroupBarrier();\n",
        "}\n",
    );
    let mut edits = Vec::new();
    scan_shader_fix_plan_source(wgsl, "cs.wgsl", &mut edits);
    assert_eq!(edits.len(), 1, "expected only divergent barrier inside if, got: {:?}", edits.iter().map(|e| e.line).collect::<Vec<_>>());
    assert_eq!(edits[0].line, 4);
}

#[test]
fn test_fix_plan_skips_vendor_and_expanded_non_copy_markers() {
    use super::fix_plan::scan_rust_fix_plan_source;

    let rs = concat!(
        "fn f(args: &[String], paths: &[std::path::PathBuf], nums: &[i32]) {\n",
        "    let a = args.iter().find(|x| x.ends_with(\".stl\")).cloned();\n",
        "    let b: Vec<std::path::PathBuf> = paths.iter().cloned().collect();\n",
        "    let c: Vec<i32> = nums.iter().cloned().collect();\n",
        "    let _ = (a, b, c);\n",
        "}\n",
    );
    let mut loop_lines = Vec::new();
    let mut edits = Vec::new();
    scan_rust_fix_plan_source(rs, "sample.rs", &mut loop_lines, &mut edits);
    assert_eq!(edits.len(), 1, "expected only i32 cloned_to_copied, got: {:?}", edits.iter().map(|e| e.line).collect::<Vec<_>>());
    assert_eq!(edits[0].line, 4);
}

#[test]
fn test_js_raf_loop_skips_mock_method_definition() {
    use super::fix_plan::scan_js_fix_plan_source;

    let js = concat!(
        "const win = {\n",
        "  requestAnimationFrame(cb) { q.push(cb); },\n",
        "};\n",
        "requestAnimationFrame(function () { step(); });\n",
        "requestAnimationFrame(step);\n",
    );
    let mut loop_lines = Vec::new();
    let mut edits = Vec::new();
    scan_js_fix_plan_source(js, "mock.js", &mut loop_lines, &mut edits);
    let lines: Vec<u64> = edits.iter().map(|e| e.line).collect();
    assert_eq!(lines, vec![4, 5], "expected only real rAF calls, got: {lines:?}");
}

#[test]
fn test_js_dom_alloc_ignores_inner_html_reads() {
    use super::fix_plan::scan_js_fix_plan_source;

    let js = concat!(
        "for (let i = 0; i < n; i++) {\n",
        "  parts.push(el.innerHTML);\n",
        "  if (el.innerHTML == '') continue;\n",
        "  el.innerHTML += '<span>x</span>';\n",
        "}\n",
    );
    let mut loop_lines = Vec::new();
    let mut edits = Vec::new();
    scan_js_fix_plan_source(js, "dom.js", &mut loop_lines, &mut edits);
    let lines: Vec<u64> = edits.iter().map(|e| e.line).collect();
    assert_eq!(lines, vec![4], "expected only .innerHTML write, got: {lines:?}");
}

#[test]
fn test_fix_plan_skips_inline_cfg_test_module() {
    use super::fix_plan::scan_rust_fix_plan_source;

    let rs = concat!(
        "fn prod(v: &[u32]) -> Vec<u32> {\n",
        "    v.iter().cloned().collect()\n",
        "}\n",
        "#[cfg(test)]\n",
        "mod tests {\n",
        "    fn t(data: &Vec<u8>) {\n",
        "        let mut bad = data.clone();\n",
        "        bad.push(1);\n",
        "    }\n",
        "}\n",
        "fn prod_after(v: &[u32]) -> Vec<u32> {\n",
        "    v.iter().cloned().collect()\n",
        "}\n",
    );
    let mut loop_lines = Vec::new();
    let mut edits = Vec::new();
    scan_rust_fix_plan_source(rs, "mod.rs", &mut loop_lines, &mut edits);
    let lines: Vec<u64> = edits.iter().map(|e| e.line).collect();
    assert_eq!(lines, vec![2, 12], "expected only prod lines outside #[cfg(test)], got: {lines:?}");
}

#[test]
fn test_fix_plan_skips_arc_rc_clone_mutate_push() {
    use super::fix_plan::scan_rust_fix_plan_source;

    let rs = concat!(
        "fn f(state: &State, buf: &Vec<u8>) {\n",
        "    let mut app = router(Arc::new(state.clone()));\n",
        "    let mut copy = buf.clone();\n",
        "    copy.push(1);\n",
        "}\n",
    );
    let mut loop_lines = Vec::new();
    let mut edits = Vec::new();
    scan_rust_fix_plan_source(rs, "srv.rs", &mut loop_lines, &mut edits);
    let lines: Vec<u64> = edits.iter().map(|e| e.line).collect();
    assert_eq!(lines, vec![3], "expected only buf.clone() hit, got: {lines:?}");
}

#[test]
fn test_js_forced_reflow_ignores_pure_read_loop() {
    use super::fix_plan::scan_js_fix_plan_source;

    let js = concat!(
        "for (let i = 0; i < els.length; i++) {\n",
        "  const cs = window.getComputedStyle(els[i]);\n",
        "  snap.push({ h: els[i].clientHeight, d: cs.display });\n",
        "}\n",
        "for (let j = 0; j < els.length; j++) {\n",
        "  const h = els[j].clientHeight;\n",
        "  els[j].style.height = h + 'px';\n",
        "}\n",
    );
    let mut loop_lines = Vec::new();
    let mut edits = Vec::new();
    scan_js_fix_plan_source(js, "reflow.js", &mut loop_lines, &mut edits);
    let rf_lines: Vec<u64> = edits.iter().filter(|e| e.rule == "js_forced_reflow_in_loop").map(|e| e.line).collect();
    assert_eq!(rf_lines, vec![6], "expected only interleaved read/write loop hit, got: {rf_lines:?}");
}

#[test]
fn test_build_op_js_reflow_and_inner_html_write_parity() {
    use super::build_op::{analyze_js_build_op, BuildOpReport};

    let mut rep = BuildOpReport::default();
    let js_read_only = concat!(
        "function snap(els) {\n",
        "  const out = [];\n",
        "  for (let i = 0; i < els.length; i++) {\n",
        "    const cs = window.getComputedStyle(els[i]);\n",
        "    out.push(els[i].clientHeight + els[i].innerHTML.length + cs.display.length);\n",
        "  }\n",
        "  return out;\n",
        "}\n",
    );
    analyze_js_build_op(js_read_only, "read_only.js", &mut rep);
    assert_eq!(rep.summary.js_reflow_in_loops, 0);
    assert_eq!(rep.summary.js_dom_alloc_in_loops, 0);

    let mut rep2 = BuildOpReport::default();
    let js_thrash = concat!(
        "function thrash(els) {\n",
        "  for (let i = 0; i < els.length; i++) {\n",
        "    const h = els[i].clientHeight;\n",
        "    els[i].style.height = h + 'px';\n",
        "    els[i].innerHTML += '<span>!</span>';\n",
        "  }\n",
        "}\n",
    );
    analyze_js_build_op(js_thrash, "thrash.js", &mut rep2);
    assert_eq!(rep2.summary.js_reflow_in_loops, 1);
    assert_eq!(rep2.summary.js_dom_alloc_in_loops, 1);

    let mut rep_frag = BuildOpReport::default();
    let js_frag = concat!(
        "function build(items) {
",
        "  const frag = document.createDocumentFragment();
",
        "  for (let i = 0; i < items.length; i++) {
",
        "    if (items[i]) {
",
        "      const d = document.createElement('div');
",
        "      frag.appendChild(d);
",
        "    }
",
        "  }
",
        "  root.appendChild(frag);
",
        "}
",
    );
    analyze_js_build_op(js_frag, "frag.js", &mut rep_frag);
    assert_eq!(rep_frag.summary.js_dom_alloc_in_loops, 0);
}

#[test]
fn test_wave158_buildop_specs_summary() {
    let a = r#"{"facts":[
        {"id":"blink.css.display","cost_class":"forced_reflow"},
        {"id":"blink.css.opacity","cost_class":"compositor_thread"}
    ]}"#;
    let b = r#"{"facts":[
        {"id":"gecko.css.syntax","cost_class":"unspecified"}
    ]}"#;
    let (specs, facts, json) = super::spec_ingest::buildop_specs_summary(&[
        ("a.spec.json", a),
        ("b.spec.json", b),
    ]);
    assert_eq!((specs, facts), (2, 3));
    assert!(json.contains(r#""classified": 2"#), "got: {json}");
    assert!(json.contains(r#""unspecified": 1"#), "got: {json}");
    assert!(json.contains(r#""forced_reflow": 1"#), "got: {json}");
    assert!(json.contains(r#""compositor_thread": 1"#), "got: {json}");
}

#[test]
fn test_wave159_gecko_descriptors_and_shorthand_propagation() {
    let desc = "[font-family]\ntype = \"FamilyName\"\n[src]\ntype = \"SourceList\"\n";
    let dfacts = super::spec_ingest::ingest_spec(super::spec_ingest::SpecKind::GeckoDescriptorToml, desc)
        .expect("desc ok");
    assert_eq!(dfacts.len(), 2);
    assert!(dfacts.iter().all(|f| f.cost_class == "descriptor_only"));

    let sh_toml = r#"
[margin]
sub_properties = ["margin-top", "margin-right"]
[border-color]
sub_properties = [
    "border-top-color",
    "border-right-color"
]
"#;
    let gl_json = r#"{"facts":[
        {"id":"gecko.css.margin_top","cost_class":"forced_reflow"},
        {"id":"gecko.css.margin_right","cost_class":"paint_invalidation"},
        {"id":"gecko.css.border_top_color","cost_class":"paint_invalidation"},
        {"id":"gecko.css.border_right_color","cost_class":"no_visual_diff"}
    ]}"#;
    let (total, propagated, json) =
        super::spec_ingest::propagate_gecko_shorthand_costs(sh_toml, gl_json).expect("prop ok");
    assert_eq!((total, propagated), (2, 2));
    assert!(json.contains("\"id\": \"gecko.css.margin\""), "got: {json}");
    assert!(json.contains("\"cost_class\": \"forced_reflow\""), "got: {json}");
    assert!(json.contains("\"cost_class\": \"paint_invalidation\""), "got: {json}");
}

#[test]
fn test_wave160_cross_engine_envelope() {
    let blink = r#"{"facts":[
        {"id":"blink.css.display","cost_class":"forced_reflow"},
        {"id":"blink.css.backdrop_filter","cost_class":"compositor_thread"},
        {"id":"blink.css.anchor_name","cost_class":"forced_reflow"},
        {"id":"blink.css.blink_only_prop","cost_class":"paint_invalidation"}
    ]}"#;
    let gl = r#"{"facts":[
        {"id":"gecko.css.display","cost_class":"forced_reflow"},
        {"id":"gecko.css.backdrop_filter","cost_class":"forced_reflow"},
        {"id":"gecko.css.anchor_name","cost_class":"no_visual_diff"}
    ]}"#;
    let gs = r#"{"facts":[
        {"id":"gecko.css.gecko_only_short","cost_class":"paint_invalidation"}
    ]}"#;
    let (total, b_str, g_str, json) =
        super::spec_ingest::cross_engine_envelope(blink, gl, gs).expect("envelope ok");
    assert_eq!((total, b_str, g_str), (5, 1, 1));
    assert!(json.contains(r#""both_agree": 1"#), "got: {json}");
    assert!(json.contains(r#""blink_only": 1"#), "got: {json}");
    assert!(json.contains(r#""gecko_only": 1"#), "got: {json}");
    assert!(json.contains(r#""property": "backdrop_filter", "envelope": "forced_reflow", "source": "gecko_stricter""#), "got: {json}");
    assert!(json.contains(r#""property": "anchor_name", "envelope": "forced_reflow", "source": "blink_stricter""#), "got: {json}");
}

#[test]
fn test_wave161_css_envelope_source_audit() {
    let env = r#"{
  "properties": [
    {"property": "backdrop_filter", "envelope": "forced_reflow", "source": "gecko_stricter", "blink": "compositor_thread", "gecko": "forced_reflow"},
    {"property": "display", "envelope": "forced_reflow", "source": "both_agree", "blink": "forced_reflow", "gecko": "forced_reflow"}
  ]
}"#;
    let css = ".glass { backdrop-filter: blur(8px); }\n.ok { display: flex; }\n";
    let js = "el.style.backdropFilter = 'none';\n";
    let (scanned, hits, json) =
        super::spec_ingest::audit_css_envelope_sources(&[("app.css", css), ("app.js", js)], env);
    assert_eq!((scanned, hits), (2, 2));
    assert!(json.contains(r#""property": "backdrop_filter""#), "got: {json}");
    assert!(json.contains(r#""line": 1"#), "got: {json}");
    assert!(json.contains(r#""file": "app.js""#), "got: {json}");
}

#[test]
fn test_wave162_css_envelope_context_filtering() {
    let env = r#"{
  "properties": [
    {"property": "offset", "envelope": "forced_reflow", "source": "gecko_stricter", "blink": "compositor_thread", "gecko": "forced_reflow"},
    {"property": "backdrop_filter", "envelope": "forced_reflow", "source": "gecko_stricter", "blink": "compositor_thread", "gecko": "forced_reflow"},
    {"property": "transform", "envelope": "forced_reflow", "source": "gecko_stricter", "blink": "compositor_thread", "gecko": "forced_reflow"}
  ]
}"#;
    let html = "<style>\n.a { offset: path('M0,0'); }\n</style>\n<div style=\"backdrop-filter: blur(4px)\"></div>\n<script>\nconst buf = { offset: 0 };\nel.style.transform = 'scale(1)';\n</script>\n";
    let (scanned, hits, json) =
        super::spec_ingest::audit_css_envelope_sources(&[("page.html", html)], env);
    assert_eq!((scanned, hits), (1, 3), "got: {json}");
    assert!(json.contains(r#""line": 2"#), "missing style block hit: {json}");
    assert!(json.contains(r#""line": 4"#), "missing inline style hit: {json}");
    assert!(!json.contains(r#""line": 6"#), "false positive JS object key: {json}");
    assert!(json.contains(r#""line": 7"#), "missing JS style.transform hit: {json}");
}

#[test]
fn test_wave163_css_envelope_severity_classification() {
    let env = r#"{
  "properties": [
    {"property": "transform", "envelope": "forced_reflow", "source": "gecko_stricter", "blink": "compositor_thread", "gecko": "forced_reflow"},
    {"property": "cursor", "envelope": "paint_invalidation", "source": "gecko_stricter", "blink": "no_visual_diff", "gecko": "paint_invalidation"},
    {"property": "box_shadow", "envelope": "forced_reflow", "source": "gecko_stricter", "blink": "paint_invalidation", "gecko": "forced_reflow"}
  ]
}"#;
    let css = ".btn { cursor: pointer; }\n.card { box-shadow: 0 2px 4px #000; }\n@keyframes spin {\n  from { transform: rotate(0deg); }\n}\n";
    let js = "el.style.transform = 'scale(1.1)';\n";
    let (_, hits_all, json_all) = super::spec_ingest::audit_css_envelope_sources_min_sev(
        &[("a.css", css), ("a.js", js)],
        env,
        "low",
    );
    assert_eq!(hits_all, 4, "got: {json_all}");
    assert!(json_all.contains(r#""high": 2"#), "got: {json_all}");
    assert!(json_all.contains(r#""medium": 1"#), "got: {json_all}");
    assert!(json_all.contains(r#""low": 1"#), "got: {json_all}");

    let (_, hits_hi, json_hi) = super::spec_ingest::audit_css_envelope_sources_min_sev(
        &[("a.css", css), ("a.js", js)],
        env,
        "high",
    );
    assert_eq!(hits_hi, 2, "got: {json_hi}");
    assert!(!json_hi.contains("cursor"), "cursor should be filtered out: {json_hi}");
}

#[test]
fn test_wave164_style_csstext_boundary_precision() {
    let env = r#"{
  "properties": [
    {"property": "size", "envelope": "forced_reflow", "source": "gecko_stricter", "blink": "descriptor_only", "gecko": "forced_reflow"},
    {"property": "backdrop_filter", "envelope": "forced_reflow", "source": "gecko_stricter", "blink": "compositor_thread", "gecko": "forced_reflow"},
    {"property": "clip_path", "envelope": "paint_invalidation", "source": "gecko_stricter", "blink": "compositor_thread", "gecko": "paint_invalidation"},
    {"property": "transform", "envelope": "forced_reflow", "source": "gecko_stricter", "blink": "compositor_thread", "gecko": "forced_reflow"}
  ]
}"#;
    let js = concat!(
        "runLine.style.cssText = 'color:red;font-size:10px;';\n",
        "glass.style.cssText = 'backdrop-filter:blur(4px);';\n",
        "mirrorClip.style.clipPath = 'path(\"M0,0\")';\n",
        "mirrorPage.style.transform = 'matrix(1,0,0,1,0,0)';\n",
    );
    let (_, hits, json) =
        super::spec_ingest::audit_css_envelope_sources_min_sev(&[("app.js", js)], env, "low");
    assert_eq!(hits, 3, "got: {json}");
    assert!(!json.contains("\"property\": \"size\""), "false positive font-size: {json}");
    assert!(json.contains("\"property\": \"backdrop_filter\""), "missing cssText backdrop-filter: {json}");
    assert!(json.contains("\"property\": \"clip_path\""), "missing clipPath: {json}");
    assert!(json.contains("\"property\": \"transform\""), "missing transform: {json}");
    assert!(json.contains("\"high\": 2"), "expected 2 high: {json}");
    assert!(json.contains("\"medium\": 1"), "expected 1 medium: {json}");
}

#[test]
fn test_wave166_sarif_export() {
    let env = r#"{
  "properties": [
    {"property": "transform", "envelope": "forced_reflow", "source": "gecko_stricter", "blink": "compositor_thread", "gecko": "forced_reflow"},
    {"property": "cursor", "envelope": "paint_invalidation", "source": "gecko_stricter", "blink": "no_visual_diff", "gecko": "paint_invalidation"}
  ]
}"#;
    let js = "el.style.transform = 'scale(1.1)';\n";
    let css = ".btn { cursor: pointer; }\n";
    let (scanned, hits, sarif) =
        super::spec_ingest::audit_css_envelope_sources_sarif(&[("a.js", js), ("a.css", css)], env, "low");
    assert_eq!((scanned, hits), (2, 2));
    assert!(sarif.contains(r#""version": "2.1.0""#), "got: {sarif}");
    assert!(sarif.contains(r#""ruleId": "buildop/css-gecko-stricter/transform""#), "got: {sarif}");
    assert!(sarif.contains(r#""level": "error""#), "got: {sarif}");
    assert!(sarif.contains(r#""level": "note""#), "got: {sarif}");
    assert!(sarif.contains(r#""startLine": 1"#), "got: {sarif}");
    assert!(sarif.contains(r#""rules": ["#), "missing rules[]: {sarif}");
    assert!(sarif.contains(r#""id": "buildop/css-gecko-stricter/transform""#), "missing rule decl: {sarif}");
}

#[test]
fn test_wave168_css_coverage_matrix() {
    let b = r#"{"facts":[{"id":"blink.css.display","cost_class":"forced_reflow"},{"id":"blink.css.anchor_name","cost_class":"forced_reflow"}]}"#;
    let gl = r#"{"facts":[{"id":"gecko.css.display","cost_class":"forced_reflow"}]}"#;
    let gs = r#"{"facts":[]}"#;
    let wk = r#"{"facts":[{"id":"webkit.css.display","cost_class":"forced_reflow"}]}"#;
    let wr = r#"{"facts":[{"id":"css.prop.display","cost_class":"other"},{"id":"css.prop.anchor_name","cost_class":"other"}]}"#;
    let (union, three, json) =
        super::spec_ingest::css_coverage_matrix(b, gl, gs, wk, wr);
    assert_eq!((union, three), (2, 1), "got: {json}");
    assert!(json.contains(r#""all_four": 1"#), "got: {json}");
    assert!(json.contains(r#""property": "anchor_name", "blink": true, "gecko": false, "webkit": false"#), "got: {json}");
}

#[test]
fn test_wave171_conformance_check() {
    let s = r#"{"totals":{"facts":10,"classified":10,"unspecified":0}}"#;
    let a = r#"{"counts":{"shared_properties":4,"compared_both_classified":4,"agree":3,"disagree":1}}"#;
    let e = r#"{"counts":{"union_properties":6,"both_agree":3,"blink_stricter":0,"gecko_stricter":1,"blink_only":1,"gecko_only":1}}"#;
    let m = r#"{"counts":{"union_properties":8,"all_four":2,"all_three_engines":3}}"#;
    let ok = super::spec_ingest::conformance_check_generated(s, a, e, m).expect("pass");
    assert!(ok.contains("conformance-check: PASS"));

    let bad = r#"{"totals":{"facts":10,"classified":9,"unspecified":1}}"#;
    assert!(super::spec_ingest::conformance_check_generated(bad, a, e, m).is_err());
}

#[test]
fn fix_plan_python_rules_and_guards() {
    use super::fix_plan::scan_python_fix_plan_source;
    let py = concat!(
        "def helper(x):\n",
        "    \"\"\"while True: eval('x') open('a')\"\"\"\n",
        "    if x == None:\n",
        "        return None\n",
        "    try:\n",
        "        f = open('data.txt')\n",
        "        with open('safe.txt') as sf:\n",
        "            _ = sf.read()\n",
        "        _ = f.read()\n",
        "        _ = eval('1+1')\n",
        "    except:\n",
        "        pass\n",
        "    while True:\n",
        "        time.sleep(0.1)\n",
        "\n",
        "def bounded_nested():\n",
        "    while True:\n",
        "        for i in range(3):\n",
        "            if i == 2:\n",
        "                break\n",
        "\n",
        "def watch_loop():\n",
        "    while True:\n",
        "        time.sleep(1.0)\n",
        "\n",
        "def allowed_loop():\n",
        "    while True:  # rattle:allow-unbounded\n",
        "        pass\n",
    );
    let mut edits = Vec::new();
    scan_python_fix_plan_source(py, "sample.py", &mut edits);
    let count = |r: &str| edits.iter().filter(|e| e.rule == r).count();
    assert_eq!(count("py_eq_none"), 1);
    assert_eq!(count("py_open_without_with"), 1);
    assert_eq!(count("py_dynamic_eval"), 1);
    assert_eq!(count("py_bare_except"), 1);
    assert_eq!(count("py_blocking_in_loop"), 2);
    // helper's while True + bounded_nested's outer while True (inner break must NOT suppress outer!)
    assert_eq!(count("py_unbounded_loop"), 2);
}

#[test]
fn test_build_op_skips_vendor_tests_and_test_suffixes_for_raf() {
    use super::build_op::analyze_project_build_op;

    let dir = std::env::temp_dir().join(format!("rattle_build_op_skip_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(dir.join("vendor"));
    let _ = std::fs::create_dir_all(dir.join("tests"));
    let _ = std::fs::create_dir_all(dir.join("app"));

    std::fs::write(dir.join("vendor/three.min.js"), "requestAnimationFrame(tick);").expect("write vendor");
    std::fs::write(dir.join("tests/shim.js"), "requestAnimationFrame(tick);").expect("write tests dir");
    std::fs::write(dir.join("app/loop.test.mjs"), "requestAnimationFrame(tick);").expect("write .test.mjs");
    std::fs::write(dir.join("app/loop.spec.ts"), "requestAnimationFrame(tick);").expect("write .spec.ts");
    std::fs::write(dir.join("app/main.js"), "requestAnimationFrame(tick);").expect("write app");

    let rep = analyze_project_build_op(&dir).expect("analyze_project_build_op");
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(rep.summary.js_ts_files, 1);
    assert_eq!(rep.summary.js_raf_violations, 1);
    let raf: Vec<_> = rep.diagnostics.iter().filter(|d| d.code == "JS_RAF_VIOLATION").collect();
    assert_eq!(raf.len(), 1);
    assert!(raf[0].target.ends_with("app/main.js"), "unexpected target: {}", raf[0].target);
}

#[test]
fn test_compute_natural_loops_nested_outer_block_marked_in_loop() {
    use super::mir_facts::compute_natural_loops;

    // 0 -> 1 (outer header)
    // 1 -> 2 (outer body pre-inner)
    // 2 -> 3 (inner header)
    // 3 -> 4 (inner body) -> 3 (inner back-edge, processed first? no, u=4 > u=2)
    // 3 -> 5 (outer latch) -> 1 (outer back-edge)
    // Even when inner loop (3<->4) runs before outer back-edge (5->1), block 2 must be in_loop.
    // Arrange inner back-edge node index < outer back-edge node index:
    // 0 -> 1 (outer header) -> 2 (pre-inner) -> 3 (inner header) -> 3 (self-loop, u=3)
    // 3 -> 4 (outer latch) -> 1 (outer back-edge, u=4)
    let succs = vec![
        vec![1],       // 0: entry
        vec![2],       // 1: outer header
        vec![3],       // 2: outer pre-inner (must be in_loop!)
        vec![3, 4],    // 3: inner header (self-loop u=3 runs before u=4)
        vec![1, 5],    // 4: outer latch (back-edge to 1)
        vec![],        // 5: exit
    ];
    let (header_count, in_loop) = compute_natural_loops(succs.len(), &succs);
    assert_eq!(header_count, 2);
    assert!(!in_loop[0], "entry should not be in_loop");
    assert!(in_loop[1], "outer header should be in_loop");
    assert!(in_loop[2], "outer pre-inner block must be in_loop");
    assert!(in_loop[3], "inner header should be in_loop");
    assert!(in_loop[4], "outer latch should be in_loop");
    assert!(!in_loop[5], "exit should not be in_loop");
}

#[test]
fn test_filter_non_overlapping_edits_prefers_higher_confidence() {
    use super::fix_plan::{filter_non_overlapping_edits, FixConfidence, FixEdit};

    let review = FixEdit {
        file: "src/lib.rs".to_string(),
        line: 10,
        start_byte: 0,
        end_byte: 40,
        rule: "loop_vec_new_hoist",
        confidence: FixConfidence::ReviewPatch,
        in_loop: true,
        original: "let v = Vec::new();".to_string(),
        replacement: "v.clear();".to_string(),
        reason: "review patch".to_string(),
        risk: "check moves",
    };
    let gated = FixEdit {
        file: "src/lib.rs".to_string(),
        line: 10,
        start_byte: 12,
        end_byte: 25,
        rule: "rustc_gated_rule",
        confidence: FixConfidence::RustcGated,
        in_loop: true,
        original: "Vec::new()".to_string(),
        replacement: "Vec::with_capacity(8)".to_string(),
        reason: "gated patch".to_string(),
        risk: "rustc checked",
    };
    let safe_after = FixEdit {
        file: "src/lib.rs".to_string(),
        line: 12,
        start_byte: 50,
        end_byte: 60,
        rule: "safe_rule",
        confidence: FixConfidence::SafeAuto,
        in_loop: false,
        original: "a".to_string(),
        replacement: "b".to_string(),
        reason: "safe patch".to_string(),
        risk: "none",
    };

    let (kept, skipped) = filter_non_overlapping_edits(vec![review, gated, safe_after]);
    assert_eq!(skipped, 1);
    assert_eq!(kept.len(), 2);
    // Final output must be sorted by (file, start_byte, end_byte) for descending appliers.
    assert_eq!(kept[0].rule, "rustc_gated_rule");
    assert_eq!(kept[0].start_byte, 12);
    assert_eq!(kept[1].rule, "safe_rule");
    assert_eq!(kept[1].start_byte, 50);
}

#[test]
fn test_build_op_honors_py_allow_unbounded_pragma() {
    use super::build_op::analyze_project_build_op;

    let dir = std::env::temp_dir().join(format!("rattle_py_allow_unbounded_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);

    std::fs::write(
        dir.join("daemon.py"),
        "def run():\n    while True:  # rattle:allow-unbounded\n        step()\n\ndef bad():\n    while True:\n        step()\n",
    )
    .expect("write daemon.py");

    let rep = analyze_project_build_op(&dir).expect("analyze_project_build_op");
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(rep.summary.python_unbounded_loops, 1);
}

#[test]
fn test_build_op_exempts_bare_metal_wfi_halt_loops() {
    use super::build_op::analyze_project_build_op;

    let dir = std::env::temp_dir().join(format!("rattle_wfi_halt_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);

    std::fs::write(
        dir.join("boot.rs"),
        "pub extern \"C\" fn trap() -> ! { loop { unsafe { core::arch::asm!(\"wfi\"); } } }\npub fn bad() { loop { tick(); } }\n",
    )
    .expect("write boot.rs");

    let rep = analyze_project_build_op(&dir).expect("analyze_project_build_op");
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(rep.summary.rust_unbounded_loops, 1);
}

#[test]
fn test_build_op_skips_only_top_level_inner_cfg_test_files() {
    use super::build_op::analyze_project_build_op;

    let dir = std::env::temp_dir().join(format!("rattle_inner_cfg_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);

    // 1. Real top-level #![cfg(test)] (preceded by doc comment & #![allow(...)]) -> skipped.
    std::fs::write(
        dir.join("pure_tests.rs"),
        "//! test module\n#![allow(dead_code)]\n#! [ cfg ( test ) ]\nfn t() { Some(1).unwrap(); }\n",
    )
    .expect("write pure_tests.rs");

    // 2. Outer #[cfg(test)] mod tests -> prod code still checked.
    std::fs::write(
        dir.join("mixed.rs"),
        "pub fn prod() { Some(1).unwrap(); }\n#[cfg(test)] mod tests { fn t() { Some(2).unwrap(); } }\n",
    )
    .expect("write mixed.rs");

    // 3. #![cfg(test)] only inside comment/string -> NOT skipped.
    std::fs::write(
        dir.join("fake_comment.rs"),
        "// #![cfg(test)]\n/* #![cfg(test)] */\nconst S: &str = \"#![cfg(test)]\";\npub fn prod() { Some(1).unwrap(); }\n",
    )
    .expect("write fake_comment.rs");

    // 4. #![cfg(test)] inside nested mod -> NOT skipped.
    std::fs::write(
        dir.join("nested_mod.rs"),
        "mod inner { #![cfg(test)] fn t() {} }\npub fn prod() { Some(1).unwrap(); }\n",
    )
    .expect("write nested_mod.rs");

    let rep = analyze_project_build_op(&dir).expect("analyze_project_build_op");
    let _ = std::fs::remove_dir_all(&dir);

    // mixed.rs + fake_comment.rs + nested_mod.rs = 3 panic sites; pure_tests.rs = 0.
    assert_eq!(rep.summary.rust_panic_calls, 3);
    assert!(!rep.diagnostics.iter().any(|d| d.target.ends_with("pure_tests.rs")));
}

#[test]
fn test_build_op_rust_recursion_excludes_nested_fn_and_free_fn_delegation() {
    let dir = std::env::temp_dir().join(format!("rattle_rec_fp_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");

    // 1. impl method delegating to same-named free function -> NOT recursive.
    std::fs::write(
        dir.join("delegate.rs"),
        "struct S { v: u32 }
impl S { pub fn status_prefix(&self) -> u32 { status_prefix(self.v) } }
pub fn status_prefix(x: u32) -> u32 { x + 1 }
",
    )
    .expect("write delegate.rs");

    // 2. Constructor defining nested callback fn -> NOT recursive.
    std::fs::write(
        dir.join("waker.rs"),
        "pub fn dummy_raw_waker() -> u32 { fn clone() -> u32 { dummy_raw_waker() } 0 }
",
    )
    .expect("write waker.rs");

    // 3. Genuine direct recursion -> STILL flagged.
    std::fs::write(
        dir.join("real_rec.rs"),
        "pub fn fact(n: u32) -> u32 { if n == 0 { 1 } else { n * fact(n - 1) } }
",
    )
    .expect("write real_rec.rs");

    // 4. Genuine impl self.recur() -> STILL flagged.
    std::fs::write(
        dir.join("impl_rec.rs"),
        "struct R;
impl R { pub fn recur(&self, n: u32) -> u32 { if n == 0 { 0 } else { self.recur(n - 1) } } }
",
    )
    .expect("write impl_rec.rs");

    let rep = analyze_project_build_op(&dir).expect("analyze_project_build_op");
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(rep.summary.rust_direct_recursion, 2);
    assert!(rep.diagnostics.iter().any(|d| d.target.ends_with("real_rec.rs::fact")));
    assert!(rep.diagnostics.iter().any(|d| d.target.ends_with("impl_rec.rs::recur")));
    assert!(!rep.diagnostics.iter().any(|d| d.target.ends_with("delegate.rs::status_prefix")));
    assert!(!rep.diagnostics.iter().any(|d| d.target.ends_with("waker.rs::dummy_raw_waker")));
}

#[test]
fn test_build_op_exempts_impl_index_panic_and_daemon_sleep() {
    let dir = std::env::temp_dir().join(format!("rattle_index_daemon_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");

    // 1. std::ops::Index contract -> exempt; normal method -> still flagged.
    std::fs::write(
        dir.join("idx.rs"),
        r#"struct M; impl core::ops::Index<usize> for M { type Output = u32; fn index(&self, _: usize) -> &u32 { None.expect("missing") } } fn bad() { Some(1).unwrap(); }"#,
    )
    .expect("write idx.rs");

    // 2. Python daemon loop with rattle:allow-unbounded -> sleep exempt; normal loop -> still flagged.
    std::fs::write(
        dir.join("daemon.py"),
        "import time
while True:  # rattle:allow-unbounded
    time.sleep(1.0)
",
    )
    .expect("write daemon.py");
    std::fs::write(
        dir.join("bad_sleep.py"),
        "import time
for i in range(5):
    time.sleep(1.0)
",
    )
    .expect("write bad_sleep.py");

    let rep = analyze_project_build_op(&dir).expect("analyze_project_build_op");
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(rep.summary.rust_panic_calls, 1);
    assert!(!rep.diagnostics.iter().any(|d| d.code == "PY_BLOCKING_IN_LOOP" && d.target.ends_with("daemon.py")));
    assert!(rep.diagnostics.iter().any(|d| d.code == "PY_BLOCKING_IN_LOOP" && d.target.ends_with("bad_sleep.py")));
}

#[test]
fn test_build_op_ignores_impl_for_hrtb_and_nested_double_count() {
    let dir = std::env::temp_dir().join(format!("rattle_impl_for_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");

    std::fs::write(
        dir.join("defaults.rs"),
        r#"struct S { a: Vec<u8>, b: String }
impl Default for S {
    fn default() -> Self {
        Self { a: Vec::new(), b: String::from("ok") }
    }
}
fn hrtb<F: for<'a> Fn(&'a str)>(_f: F) {
    let _x = String::from("not a loop");
}
"#,
    )
    .expect("write defaults.rs");

    std::fs::write(
        dir.join("nested.rs"),
        r#"fn run(rows: &[&[u8]]) {
    for row in rows {
        for _b in *row {
            let _v: Vec<u8> = Vec::new();
        }
    }
}
"#,
    )
    .expect("write nested.rs");

    let rep = analyze_project_build_op(&dir).expect("analyze_project_build_op");
    let _ = std::fs::remove_dir_all(&dir);

    assert!(!rep.diagnostics.iter().any(|d| d.code == "RUST_ALLOC_IN_LOOP" && d.target.ends_with("defaults.rs")));
    assert_eq!(rep.summary.rust_alloc_in_loops, 1);
}

#[test]
fn test_build_op_exempts_select_daemon_loop_from_await_in_loop() {
    let daemon_src = r#"
async fn run_daemon(mut rx: tokio::sync::watch::Receiver<bool>) {
    loop {
        if *rx.borrow() { break; }
        tick().await;
        tokio::select! {
            _ = tokio::time::sleep(std::time::Duration::from_secs(1)) => {}
            _ = rx.changed() => { break; }
        }
    }
}
"#;
    let mut rep = BuildOpReport::default();
    analyze_rust_build_op(daemon_src, "daemon.rs", &mut rep);
    assert_eq!(rep.summary.rust_await_in_loops, 0, "select! daemon loop must not warn");

    let serial_src = r#"
async fn process_items(items: Vec<u32>) {
    for x in items {
        work(x).await;
    }
}
"#;
    let mut rep2 = BuildOpReport::default();
    analyze_rust_build_op(serial_src, "serial.rs", &mut rep2);
    assert_eq!(rep2.summary.rust_await_in_loops, 1, "for-loop .await must still warn");
}

#[test]
fn test_build_op_rust_unsafe_safety_invariant_gate() {
    let documented_src = r#"
/// # Safety
/// Caller guarantees non-overlapping aligned slice pointers within linear memory bounds.
pub unsafe extern "C" fn export_fn(ptr: *const u8) -> u8 {
    // SAFETY: caller verified `ptr` points to at least 1 readable byte.
    unsafe { *ptr }
}
"#;
    let mut rep_doc = BuildOpReport::default();
    analyze_rust_build_op(documented_src, "doc_ffi.rs", &mut rep_doc);
    assert_eq!(rep_doc.summary.rust_unsafe_blocks, 2, "must still count all unsafe sites");
    assert_eq!(
        rep_doc.diagnostics.iter().filter(|d| d.code == "RUST_UNSAFE").count(),
        0,
        "documented unsafe sites with // SAFETY: / /// # Safety must not emit RUST_UNSAFE info"
    );

    let undocumented_src = r#"
pub fn bad_fn(ptr: *const u8) -> u8 {
    unsafe { *ptr }
}
"#;
    let mut rep_undoc = BuildOpReport::default();
    analyze_rust_build_op(undocumented_src, "undoc_ffi.rs", &mut rep_undoc);
    assert_eq!(rep_undoc.summary.rust_unsafe_blocks, 1);
    let diag = rep_undoc
        .diagnostics
        .iter()
        .find(|d| d.code == "RUST_UNSAFE")
        .expect("undocumented unsafe must emit RUST_UNSAFE info");
    assert!(
        diag.measured.contains("undocumented_unsafe=1/1"),
        "expected undocumented_unsafe=1/1, got {}",
        diag.measured
    );
}

#[test]
fn test_build_op_rust_unsafe_safety_invariant_adversarial() {
    // 1. String literal spoofing must NOT exempt unsafe.
    let spoof = "let msg = \"// SAFETY: fake rationale\";\nunsafe { *ptr }\n";
    let mut rep = BuildOpReport::default();
    analyze_rust_build_op(spoof, "spoof.rs", &mut rep);
    assert_eq!(rep.diagnostics.iter().filter(|d| d.code == "RUST_UNSAFE").count(), 1);

    // 2. Empty / placeholder rationale must NOT exempt unsafe.
    let todo_src = "// SAFETY: todo\nunsafe { *ptr }\n";
    let mut rep2 = BuildOpReport::default();
    analyze_rust_build_op(todo_src, "todo.rs", &mut rep2);
    assert_eq!(rep2.diagnostics.iter().filter(|d| d.code == "RUST_UNSAFE").count(), 1);

    // 3. Bare `/// # Safety` without doc body must NOT exempt unsafe.
    let bare_doc = "/// # Safety\npub unsafe extern \"C\" fn f(p: *const u8) -> u8 { *p }\n";
    let mut rep3 = BuildOpReport::default();
    analyze_rust_build_op(bare_doc, "bare_doc.rs", &mut rep3);
    assert_eq!(rep3.diagnostics.iter().filter(|d| d.code == "RUST_UNSAFE").count(), 1);

    // 4. Cross-statement / cross-function bleed must NOT exempt the second unsafe.
    let bleed = "fn ok() {\n  // SAFETY: first pointer is aligned and valid.\n  unsafe { *p1 }\n}\nfn evil() {\n  unsafe { *p2 }\n}\n";
    let mut rep4 = BuildOpReport::default();
    analyze_rust_build_op(bleed, "bleed.rs", &mut rep4);
    let d4 = rep4.diagnostics.iter().find(|d| d.code == "RUST_UNSAFE").expect("second unsafe must be flagged");
    assert!(d4.measured.contains("undocumented_unsafe=1/2"), "got {}", d4.measured);

    // 5. Shared SAFETY comment above consecutive `unsafe impl` items MUST pass.
    let shared_impl = "// SAFETY: inner handle is strictly single-threaded in WASM.\nunsafe impl Send for A {}\nunsafe impl Sync for A {}\n";
    let mut rep5 = BuildOpReport::default();
    analyze_rust_build_op(shared_impl, "shared.rs", &mut rep5);
    assert_eq!(rep5.diagnostics.iter().filter(|d| d.code == "RUST_UNSAFE").count(), 0);
}
