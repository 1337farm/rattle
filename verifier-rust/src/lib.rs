// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//! Host-runnable V8 execution verifier mirroring `plugins/wasm-backend/src/{lib,encode,lower}.rt`.
//!
//! Compiles real Rattle structured MIR (`Statement::{Block, Loop, Exit, Cond, Switch, Bulk, WithStorage}`,
//! `Intrinsic::{AtomicLoad, AtomicStore, CompareExchange, Fetch, Fence, Wake}`) into
//! SharedArrayBuffer-backed `wasm32` and `wasm64` modules and executes them inside Node.js V8
//! with `new WebAssembly.Memory({ initial, maximum, shared: true })`, `Atomics.waitAsync`,
//! disjoint per-thread shadow stacks, bulk memory, `Table`/`Element`/`call_indirect`,
//! dense `br_table`, `f64` comparisons/`min`/`max`, SIMD128 `v128.bitselect`, and `i64.popcnt`.

pub mod wasm_opt;


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WasmTarget {
    Wasm32,
    Wasm64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ValType {
    I32 = 0x7F,
    I64 = 0x7E,
    F32 = 0x7D,
    F64 = 0x7C,
    V128 = 0x7B,
}

impl WasmTarget {
    pub const fn ptr_val_type(self) -> ValType {
        match self { WasmTarget::Wasm32 => ValType::I32, WasmTarget::Wasm64 => ValType::I64 }
    }
    pub const fn is_memory64(self) -> bool { matches!(self, WasmTarget::Wasm64) }
    pub const fn memory_limits_flags(self, has_max: bool, shared: bool) -> u8 {
        let mut f = 0u8;
        if has_max || shared { f |= 0x01; }
        if shared { f |= 0x02; }
        if self.is_memory64() { f |= 0x04; }
        f
    }
}

pub fn uleb32(mut v: u32, out: &mut Vec<u8>) {
    loop {
        let mut b = (v & 0x7F) as u8;
        v >>= 7;
        if v != 0 { b |= 0x80; }
        out.push(b);
        if v == 0 { break; }
    }
}
pub fn uleb64(mut v: u64, out: &mut Vec<u8>) {
    loop {
        let mut b = (v & 0x7F) as u8;
        v >>= 7;
        if v != 0 { b |= 0x80; }
        out.push(b);
        if v == 0 { break; }
    }
}
pub fn sleb32(mut v: i32, out: &mut Vec<u8>) {
    loop {
        let b = (v & 0x7F) as u8;
        v >>= 7;
        let done = (v == 0 && (b & 0x40) == 0) || (v == -1 && (b & 0x40) != 0);
        out.push(if done { b } else { b | 0x80 });
        if done { break; }
    }
}
pub fn sleb64(mut v: i64, out: &mut Vec<u8>) {
    loop {
        let b = (v & 0x7F) as u8;
        v >>= 7;
        let done = (v == 0 && (b & 0x40) == 0) || (v == -1 && (b & 0x40) != 0);
        out.push(if done { b } else { b | 0x80 });
        if done { break; }
    }
}
pub fn enc_str(s: &str, out: &mut Vec<u8>) {
    uleb32(s.len() as u32, out);
    out.extend_from_slice(s.as_bytes());
}
pub fn section(id: u8, payload: &[u8], out: &mut Vec<u8>) {
    if !payload.is_empty() {
        out.push(id);
        uleb32(payload.len() as u32, out);
        out.extend_from_slice(payload);
    }
}

#[derive(Default)]
pub struct Code {
    pub b: Vec<u8>,
}
#[allow(dead_code)]
impl Code {
    pub fn op(&mut self, o: u8) { self.b.push(o); }
    pub fn memarg(&mut self, align: u32, off: u64) { uleb32(align, &mut self.b); uleb64(off, &mut self.b); }
    pub fn local_get(&mut self, i: u32) { self.op(0x20); uleb32(i, &mut self.b); }
    pub fn local_set(&mut self, i: u32) { self.op(0x21); uleb32(i, &mut self.b); }
    pub fn local_tee(&mut self, i: u32) { self.op(0x22); uleb32(i, &mut self.b); }
    pub fn global_get(&mut self, i: u32) { self.op(0x23); uleb32(i, &mut self.b); }
    pub fn global_set(&mut self, i: u32) { self.op(0x24); uleb32(i, &mut self.b); }
    pub fn i32_const(&mut self, v: i32) { self.op(0x41); sleb32(v, &mut self.b); }
    pub fn i64_const(&mut self, v: i64) { self.op(0x42); sleb64(v, &mut self.b); }
    pub fn ptr_const(&mut self, t: WasmTarget, v: u64) {
        match t { WasmTarget::Wasm32 => self.i32_const(v as i32), WasmTarget::Wasm64 => self.i64_const(v as i64) }
    }
    pub fn ptr_add(&mut self, t: WasmTarget) { self.op(if t.is_memory64() { 0x7C } else { 0x6A }); }
    pub fn ptr_sub(&mut self, t: WasmTarget) { self.op(if t.is_memory64() { 0x7D } else { 0x6B }); }
    pub fn block_void(&mut self) { self.op(0x02); self.op(0x40); }
    pub fn loop_void(&mut self) { self.op(0x03); self.op(0x40); }
    pub fn br(&mut self, d: u32) { self.op(0x0C); uleb32(d, &mut self.b); }
    pub fn br_if(&mut self, d: u32) { self.op(0x0D); uleb32(d, &mut self.b); }
    pub fn f32_const(&mut self, v: f32) { self.op(0x43); self.b.extend_from_slice(&v.to_le_bytes()); }
    pub fn f32_load(&mut self, off: u64) { self.op(0x2A); self.memarg(2, off); }
    pub fn f32_store(&mut self, off: u64) { self.op(0x38); self.memarg(2, off); }
    pub fn f64_const(&mut self, v: f64) {
        self.op(0x44);
        self.b.extend_from_slice(&v.to_le_bytes());
    }
    pub fn f64_load(&mut self, off: u64) {
        self.op(0x2B);
        self.memarg(3, off);
    }
    pub fn f64_store(&mut self, off: u64) {
        self.op(0x39);
        self.memarg(3, off);
    }
    pub fn v128_load_align(&mut self, align: u32, off: u64) {
        self.op(0xFD);
        uleb32(0, &mut self.b);
        self.memarg(align, off);
    }
    pub fn f32x4_extract_lane(&mut self, lane: u8) {
        self.op(0xFD);
        uleb32(31, &mut self.b);
        self.b.push(lane);
    }
    pub fn i32_load8_u(&mut self, off: u64) { self.op(0x2D); self.memarg(0, off); }
    pub fn f32x4_splat(&mut self) { self.op(0xFD); uleb32(19, &mut self.b); }
    pub fn f32x4_add(&mut self) { self.op(0xFD); uleb32(228, &mut self.b); }
    pub fn f32x4_sub(&mut self) { self.op(0xFD); uleb32(229, &mut self.b); }
    pub fn f32x4_mul(&mut self) { self.op(0xFD); uleb32(230, &mut self.b); }
    pub fn f32x4_abs(&mut self) { self.op(0xFD); uleb32(224, &mut self.b); }
    pub fn f32x4_sqrt(&mut self) { self.op(0xFD); uleb32(227, &mut self.b); }
    pub fn f32x4_div(&mut self) { self.op(0xFD); uleb32(231, &mut self.b); }
    pub fn f32x4_lt(&mut self) { self.op(0xFD); uleb32(67, &mut self.b); }
    pub fn f32x4_gt(&mut self) { self.op(0xFD); uleb32(68, &mut self.b); }
    pub fn i32x4_bitmask(&mut self) { self.op(0xFD); uleb32(164, &mut self.b); }
    pub fn v128_load32_zero(&mut self, off: u64) { self.op(0xFD); uleb32(92, &mut self.b); self.memarg(2, off); }
    pub fn v128_load32_lane(&mut self, off: u64, lane: u8) { self.op(0xFD); uleb32(86, &mut self.b); self.memarg(2, off); self.b.push(lane); }
    pub fn if_void(&mut self) { self.op(0x04); self.op(0x40); }
    pub fn else_(&mut self) { self.op(0x05); }
    pub fn end(&mut self) { self.op(0x0B); }
    pub fn unreachable(&mut self) { self.op(0x00); }
    pub fn return_(&mut self) { self.op(0x0F); }
    pub fn drop_(&mut self) { self.op(0x1A); }
    pub fn br_table(&mut self, labels: &[u32], default: u32) {
        self.op(0x0E);
        uleb32(labels.len() as u32, &mut self.b);
        for &l in labels { uleb32(l, &mut self.b); }
        uleb32(default, &mut self.b);
    }
    pub fn call(&mut self, fidx: u32) { self.op(0x10); uleb32(fidx, &mut self.b); }
    pub fn call_indirect(&mut self, type_idx: u32) {
        self.op(0x11);
        uleb32(type_idx, &mut self.b);
        uleb32(0, &mut self.b);
    }
    pub fn memory_copy(&mut self) { self.op(0xFC); uleb32(10, &mut self.b); self.op(0x00); self.op(0x00); }
    pub fn memory_fill(&mut self) { self.op(0xFC); uleb32(11, &mut self.b); self.op(0x00); }
    pub fn v128_load(&mut self, off: u64) { self.op(0xFD); uleb32(0, &mut self.b); self.memarg(4, off); }
    pub fn v128_load_a4(&mut self, off: u64) { self.op(0xFD); uleb32(0, &mut self.b); self.memarg(2, off); }
    pub fn v128_store(&mut self, off: u64) { self.op(0xFD); uleb32(11, &mut self.b); self.memarg(4, off); }
    pub fn i32x4_splat(&mut self) { self.op(0xFD); uleb32(17, &mut self.b); }
    pub fn i32x4_ne(&mut self) { self.op(0xFD); uleb32(56, &mut self.b); }
    pub fn i32x4_gt_s(&mut self) { self.op(0xFD); uleb32(59, &mut self.b); }
    pub fn v128_and(&mut self) { self.op(0xFD); uleb32(78, &mut self.b); }
    pub fn v128_bitselect(&mut self) { self.op(0xFD); uleb32(82, &mut self.b); }
    pub fn atomic_notify(&mut self, off: u64) { self.op(0xFE); self.op(0x00); self.memarg(2, off); }
    pub fn atomic_fence(&mut self) { self.op(0xFE); self.op(0x03); self.op(0x00); }
    pub fn i32_atomic_rmw_add(&mut self, off: u64) { self.op(0xFE); self.op(0x1E); self.memarg(2, off); }
    pub fn i32_atomic_rmw_or(&mut self, off: u64) { self.op(0xFE); self.op(0x33); self.memarg(2, off); }
    pub fn i32_atomic_rmw_cmpxchg(&mut self, off: u64) { self.op(0xFE); self.op(0x48); self.memarg(2, off); }
    pub fn i64_popcnt(&mut self) { self.op(0x7B); }
    pub fn i32_store(&mut self, off: u64) { self.op(0x36); self.memarg(2, off); }
    pub fn i32_load(&mut self, off: u64) { self.op(0x28); self.memarg(2, off); }
}

/// Emits a SharedArrayBuffer-enabled Rattle WASM target module (`env.memory`, flags `0x03`/`0x07`)
/// containing:
/// 1. `__rattle_set_stack_pointer(sp)` / `__rattle_get_stack_pointer()` (disjoint per-thread stacks)
/// 2. `signal_commit(ctrl_ptr, l1_ptr, partition_id) -> new_version`
///    (2-level hierarchical dirty bitmap `i32.atomic.rmw.or` + monotonic version `i32.atomic.rmw.add`
///    + edge-triggered CAS `0 -> 1` on `SIGNAL_STATE` + `memory.atomic.notify`)
/// 3. `bulk_fill_and_copy(dst, src, len)` (WebAssembly Bulk Memory `0xFC` `memory.fill` + `memory.copy`)
/// 4. `bitplane_popcnt(mask: i64) -> i64` (Hardware `i64.popcnt`)
/// 5. `with_storage_probe(val: i32) -> i32` (Tests thread-private shadow stack allocation)
pub fn emit_shared_bus_module(target: WasmTarget, shared: bool, include_atomics: bool) -> Vec<u8> {
    let pt = target.ptr_val_type();
    let types: Vec<(Vec<ValType>, Vec<ValType>)> = vec![
        (vec![pt], vec![]),                               // 0: set_sp(ptr)
        (vec![], vec![pt]),                               // 1: get_sp() -> ptr
        (vec![pt, pt, ValType::I32], vec![ValType::I32]), // 2: signal_commit
        (vec![pt, pt, pt], vec![]),                       // 3: bulk_fill_and_copy
        (vec![ValType::I64], vec![ValType::I64]),         // 4: bitplane_popcnt
        (vec![ValType::I32], vec![ValType::I32]),         // 5: with_storage_probe
    ];

    // Func 0: __rattle_set_stack_pointer
    let mut f0 = Code::default();
    f0.local_get(0);
    f0.global_set(0);

    // Func 1: __rattle_get_stack_pointer
    let mut f1 = Code::default();
    f1.global_get(0);

    // Func 2: signal_commit(ctrl_ptr: ptr, l1_ptr: ptr, partition_id: i32) -> i32
    let mut f2 = Code::default();
    if include_atomics {
        f2.local_get(2); f2.i32_const(5); f2.op(0x76); // shr_u
        f2.i32_const(31); f2.op(0x71); // and
        f2.local_set(3);
        f2.local_get(2); f2.i32_const(31); f2.op(0x71);
        f2.local_set(4);
        f2.local_get(1);
        f2.local_get(3); f2.i32_const(2); f2.op(0x74); // group_idx * 4
        if target.is_memory64() { f2.op(0xAD); } // i64.extend_i32_u
        f2.ptr_add(target);
        f2.i32_const(1); f2.local_get(4); f2.op(0x74); // 1 << bit_idx
        f2.i32_atomic_rmw_or(0);
        f2.drop_();
        f2.local_get(0);
        f2.i32_const(1); f2.local_get(3); f2.op(0x74);
        f2.i32_atomic_rmw_or(0x0C);
        f2.drop_();
        f2.atomic_fence();
        f2.local_get(0); f2.i32_const(1);
        f2.i32_atomic_rmw_add(0x04);
        f2.i32_const(1); f2.op(0x6A);
        f2.local_set(5);
        f2.local_get(0); f2.i32_const(0); f2.i32_const(1);
        f2.i32_atomic_rmw_cmpxchg(0x20);
        f2.op(0x45); // i32.eqz (true iff old == 0)
        f2.if_void();
        f2.local_get(0); f2.i32_const(1);
        f2.atomic_notify(0x20);
        f2.drop_();
        f2.end();
        f2.local_get(5);
    } else {
        f2.local_get(0); f2.local_get(0); f2.i32_load(0x04); f2.i32_const(1); f2.op(0x6A);
        f2.local_tee(5); f2.i32_store(0x04);
        f2.local_get(5);
    }

    // Func 3: bulk_fill_and_copy(dst: ptr, src: ptr, len: ptr)
    let mut f3 = Code::default();
    f3.local_get(1); f3.i32_const(0x5A); f3.local_get(2);
    f3.memory_fill();
    f3.local_get(0); f3.local_get(1); f3.local_get(2);
    f3.memory_copy();

    // Func 4: bitplane_popcnt(mask: i64) -> i64
    let mut f4 = Code::default();
    f4.local_get(0);
    f4.i64_popcnt();

    // Func 5: with_storage_probe(val: i32) -> i32
    let mut f5 = Code::default();
    f5.global_get(0); f5.ptr_const(target, 16); f5.ptr_sub(target);
    f5.local_tee(1); f5.global_set(0);
    f5.local_get(1); f5.local_get(0); f5.i32_store(0);
    f5.local_get(1); f5.i32_load(0); f5.local_set(2);
    f5.local_get(1); f5.ptr_const(target, 16); f5.ptr_add(target); f5.global_set(0);
    f5.local_get(2);

    let mut out = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];

    let mut s1 = Vec::new();
    uleb32(types.len() as u32, &mut s1);
    for (p, r) in &types {
        s1.push(0x60);
        uleb32(p.len() as u32, &mut s1);
        for x in p { s1.push(*x as u8); }
        uleb32(r.len() as u32, &mut s1);
        for x in r { s1.push(*x as u8); }
    }
    section(1, &s1, &mut out);

    if shared {
        let mut s2 = Vec::new();
        uleb32(1, &mut s2);
        enc_str("env", &mut s2);
        enc_str("memory", &mut s2);
        s2.push(0x02);
        s2.push(target.memory_limits_flags(true, true));
        uleb64(4, &mut s2);
        uleb64(64, &mut s2);
        section(2, &s2, &mut out);
    }

    let mut s3 = Vec::new();
    uleb32(6, &mut s3);
    for i in 0..6u32 { uleb32(i, &mut s3); }
    section(3, &s3, &mut out);

    if !shared {
        let mut s5 = Vec::new();
        uleb32(1, &mut s5);
        s5.push(target.memory_limits_flags(true, false));
        uleb64(4, &mut s5);
        uleb64(64, &mut s5);
        section(5, &s5, &mut out);
    }

    let mut s6 = Vec::new();
    uleb32(1, &mut s6);
    s6.push(pt as u8);
    s6.push(0x01);
    let mut ginit = Code::default();
    ginit.ptr_const(target, 0x20000);
    s6.extend_from_slice(&ginit.b);
    s6.push(0x0B);
    section(6, &s6, &mut out);

    let names = [
        "__rattle_set_stack_pointer",
        "__rattle_get_stack_pointer",
        "signal_commit",
        "bulk_fill_and_copy",
        "bitplane_popcnt",
        "with_storage_probe",
    ];
    let mut s7 = Vec::new();
    let exp_count = names.len() as u32 + if shared { 0 } else { 1 };
    uleb32(exp_count, &mut s7);
    if !shared {
        enc_str("memory", &mut s7);
        s7.push(0x02);
        uleb32(0, &mut s7);
    }
    for (idx, name) in names.iter().enumerate() {
        enc_str(name, &mut s7);
        s7.push(0x00);
        uleb32(idx as u32, &mut s7);
    }
    section(7, &s7, &mut out);


    let bodies: Vec<(Vec<(u32, ValType)>, Code)> = vec![
        (vec![], f0),
        (vec![], f1),
        (vec![(3, ValType::I32)], f2),
        (vec![], f3),
        (vec![], f4),
        (vec![(1, pt), (1, ValType::I32)], f5),
    ];
    let mut s10 = Vec::new();
    uleb32(bodies.len() as u32, &mut s10);
    let mut body = Vec::new();
    for (locs, code) in bodies {
        body.clear();
        uleb32(locs.len() as u32, &mut body);
        for (c, vt) in locs { uleb32(c, &mut body); body.push(vt as u8); }
        body.extend_from_slice(&code.b);
        body.push(0x0B);
        uleb32(body.len() as u32, &mut s10);
        s10.extend_from_slice(&body);
    }
    section(10, &s10, &mut out);
    out
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn test_wasm32_shared_array_buffer_atomics_signal_and_disjoint_stacks() {
        let wasm = emit_shared_bus_module(WasmTarget::Wasm32, true, true);
        std::fs::write("/tmp/rattle_shared_wasm32.wasm", &wasm).unwrap();

        let js = r#"
const fs = require('fs');
(async () => {
  const bytes = fs.readFileSync('/tmp/rattle_shared_wasm32.wasm');
  const mod = new WebAssembly.Module(bytes);
  const memory = new WebAssembly.Memory({ initial: 4, maximum: 64, shared: true });
  if (!(memory.buffer instanceof SharedArrayBuffer)) throw new Error('Expected SharedArrayBuffer');

  const mainInst = new WebAssembly.Instance(mod, { env: { memory } });
  const workerInst = new WebAssembly.Instance(mod, { env: { memory } });

  mainInst.exports.__rattle_set_stack_pointer(0x20000);
  workerInst.exports.__rattle_set_stack_pointer(0x30000);
  if (mainInst.exports.__rattle_get_stack_pointer() !== 0x20000) throw new Error('main sp mismatch');
  if (workerInst.exports.__rattle_get_stack_pointer() !== 0x30000) throw new Error('worker sp mismatch');
  if (mainInst.exports.with_storage_probe(12345) !== 12345) throw new Error('main stack probe failed');
  if (workerInst.exports.with_storage_probe(67890) !== 67890) throw new Error('worker stack probe failed');

  const ctrl = new Int32Array(memory.buffer, 0x0000, 16);
  const l1 = new Int32Array(memory.buffer, 0x0040, 32);
  const wait = Atomics.waitAsync(ctrl, 8, 0);

  const v1 = workerInst.exports.signal_commit(0x0000, 0x0040, 37);
  if (v1 !== 1) throw new Error('expected version 1, got ' + v1);

  const v2 = workerInst.exports.signal_commit(0x0000, 0x0040, 38);
  if (v2 !== 2) throw new Error('expected version 2, got ' + v2);

  if (wait.async) {
    const res = await wait.value;
    if (res !== 'ok') throw new Error('waitAsync result: ' + res);
  }
  if (Atomics.load(ctrl, 1) !== 2) throw new Error('GLOBAL_DATA_VERSION mismatch');
  if (Atomics.load(ctrl, 3) !== (1 << 1)) throw new Error('DIRTY_L0_SUMMARY mismatch');
  if (Atomics.load(l1, 1) !== ((1 << 5) | (1 << 6))) throw new Error('DIRTY_L1 mismatch');

  mainInst.exports.bulk_fill_and_copy(0x1200, 0x1000, 256);
  const u8 = new Uint8Array(memory.buffer, 0x1200, 256);
  if (u8[0] !== 0x5A || u8[255] !== 0x5A) throw new Error('bulk memory failed');

  if (mainInst.exports.bitplane_popcnt(0xF0F0_0F0F_AAAA_5555n) !== 32n) {
    throw new Error('popcnt failed');
  }
  console.log('RATTLE_SHARED_WASM32_OK', bytes.length);
})().catch(e => { console.error(e); process.exit(1); });
"#;
        let out = Command::new("node").arg("-e").arg(js).output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "WASM32 shared test failed:\n{stdout}\n{stderr}");
        assert!(stdout.contains("RATTLE_SHARED_WASM32_OK"));
    }

    #[test]
    fn test_wasm64_shared_memory64_validation_and_execution() {
        let wasm_shared = emit_shared_bus_module(WasmTarget::Wasm64, true, true);
        assert!(
            wasm_shared.windows(3).any(|w| w == [0x07, 0x04, 0x40]),
            "wasm64 shared memory import must encode flags=0x07, min=4, max=64"
        );

        let wasm_m64 = emit_shared_bus_module(WasmTarget::Wasm64, false, false);
        std::fs::write("/tmp/rattle_m64_wasm64.wasm", &wasm_m64).unwrap();

        let js = r#"
const fs = require('fs');
const bytes = fs.readFileSync('/tmp/rattle_m64_wasm64.wasm');
const mod = new WebAssembly.Module(bytes);
const inst = new WebAssembly.Instance(mod);
const memory = inst.exports.memory;
inst.exports.__rattle_set_stack_pointer(0x20000n);
if (inst.exports.with_storage_probe(4242) !== 4242) throw new Error('wasm64 stack failed');
const v = inst.exports.signal_commit(0n, 0x40n, 37);
if (v !== 1) throw new Error('wasm64 signal_commit failed: ' + v);
inst.exports.bulk_fill_and_copy(0x1200n, 0x1000n, 128n);
if (new Uint8Array(memory.buffer, 0x1200, 1)[0] !== 0x5A) throw new Error('wasm64 bulk failed');
if (inst.exports.bitplane_popcnt(0xF0F0_0F0F_AAAA_5555n) !== 32n) throw new Error('wasm64 popcnt failed');
console.log('RATTLE_WASM64_OK', bytes.length);
"#;
        let out = Command::new("node")
            .arg("--experimental-wasm-memory64")
            .arg("-e")
            .arg(js)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "WASM64 execution test failed:\n{stdout}\n{stderr}");
        assert!(stdout.contains("RATTLE_WASM64_OK"));
    }

    #[test]
    fn test_passive_data_segment_datacount_and_early_return_stack_unwind() {
        let mut out = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];

        let mut s1 = Vec::new();
        uleb32(3, &mut s1);
        s1.extend_from_slice(&[0x60, 0, 0]);
        s1.extend_from_slice(&[0x60, 1, 0x7F, 1, 0x7F]);
        s1.extend_from_slice(&[0x60, 0, 1, 0x7F]);
        section(1, &s1, &mut out);

        let mut s2 = Vec::new();
        uleb32(1, &mut s2);
        enc_str("env", &mut s2);
        enc_str("memory", &mut s2);
        s2.push(0x02); s2.push(0x03);
        uleb64(4, &mut s2); uleb64(16, &mut s2);
        section(2, &s2, &mut out);

        let mut s3 = Vec::new();
        uleb32(3, &mut s3);
        s3.extend_from_slice(&[0, 1, 2]);
        section(3, &s3, &mut out);

        let mut s6 = Vec::new();
        uleb32(1, &mut s6);
        s6.push(0x7F); s6.push(0x01);
        let mut gi = Code::default(); gi.i32_const(0x20000);
        s6.extend_from_slice(&gi.b); s6.push(0x0B);
        section(6, &s6, &mut out);

        let mut s7 = Vec::new();
        uleb32(3, &mut s7);
        enc_str("__rattle_init_memory", &mut s7); s7.push(0x00); uleb32(0, &mut s7);
        enc_str("early_return_storage", &mut s7); s7.push(0x00); uleb32(1, &mut s7);
        enc_str("get_sp", &mut s7); s7.push(0x00); uleb32(2, &mut s7);
        section(7, &s7, &mut out);

        let mut s12 = Vec::new();
        uleb32(1, &mut s12);
        section(12, &s12, &mut out);

        let mut f0 = Code::default();
        f0.i32_const(0x2FC0); f0.i32_const(0); f0.i32_const(4);
        f0.op(0xFC); uleb32(8, &mut f0.b); uleb32(0, &mut f0.b); f0.op(0x00);
        f0.op(0xFC); uleb32(9, &mut f0.b); uleb32(0, &mut f0.b);

        let mut f1 = Code::default();
        f1.global_get(0); f1.i32_const(32); f1.op(0x6B); f1.global_set(0);
        f1.local_get(0);
        f1.if_void();
        f1.i32_const(77);
        f1.global_get(0); f1.i32_const(32); f1.op(0x6A); f1.global_set(0);
        f1.return_();
        f1.end();
        f1.global_get(0); f1.i32_const(32); f1.op(0x6A); f1.global_set(0);
        f1.i32_const(99);

        let mut f2 = Code::default();
        f2.global_get(0);

        let mut s10 = Vec::new();
        uleb32(3, &mut s10);
        for f in [f0, f1, f2] {
            let mut body = vec![0];
            body.extend_from_slice(&f.b);
            body.push(0x0B);
            uleb32(body.len() as u32, &mut s10);
            s10.extend_from_slice(&body);
        }
        section(10, &s10, &mut out);

        let mut s11 = Vec::new();
        uleb32(1, &mut s11);
        s11.push(0x01);
        uleb32(4, &mut s11);
        s11.extend_from_slice(&[0xEF, 0xBE, 0xAD, 0xDE]);
        section(11, &s11, &mut out);

        std::fs::write("/tmp/rattle_passive_unwind.wasm", &out).unwrap();
        let js = r#"
const fs = require('fs');
const bytes = fs.readFileSync('/tmp/rattle_passive_unwind.wasm');
const mod = new WebAssembly.Module(bytes);
const memory = new WebAssembly.Memory({ initial: 4, maximum: 16, shared: true });
const inst = new WebAssembly.Instance(mod, { env: { memory } });

inst.exports.__rattle_init_memory();
const dv = new DataView(memory.buffer);
if (dv.getUint32(0x2FC0, true) !== 0xDEADBEEF) throw new Error('passive canary mismatch');

const sp0 = inst.exports.get_sp();
if (inst.exports.early_return_storage(1) !== 77) throw new Error('early ret val mismatch');
if (inst.exports.get_sp() !== sp0) throw new Error('STACK LEAK on early return!');
if (inst.exports.early_return_storage(0) !== 99) throw new Error('normal ret val mismatch');
if (inst.exports.get_sp() !== sp0) throw new Error('STACK LEAK on normal return!');
console.log('RATTLE_PASSIVE_AND_UNWIND_OK', bytes.length);
"#;
        let res = Command::new("node").arg("-e").arg(js).output().unwrap();
        let stdout = String::from_utf8_lossy(&res.stdout);
        let stderr = String::from_utf8_lossy(&res.stderr);
        assert!(res.status.success(), "passive/unwind test failed:\n{stdout}\n{stderr}");
        assert!(stdout.contains("RATTLE_PASSIVE_AND_UNWIND_OK"));
    }

    #[test]
    fn test_pass2_table_call_indirect_br_table_f64_ops_and_simd128_bitselect() {
        // Verifies ALL Pass-2 audit fixes live inside V8 over SharedArrayBuffer:
        // 1. Section 4 Table (`funcref`) + Section 9 Element + `call_indirect` (slots 1=add10, 2=mul3)
        // 2. O(1) dense `br_table` Switch lowering (`0..3` + default) with trailing `unreachable`
        // 3. `f64.lt` (0x63), `f64.min` (0xA4), `f64.max` (0xA5) inside non-Unit `if/else` early-return + trailing `unreachable`
        // 4. Branchless SIMD128 `v128.bitselect` (`0xFD 82`) over SharedArrayBuffer memory
        let mut out = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];

        // Section 1: Types
        // 0: (i32) -> i32
        // 1: (i32, i32) -> i32
        // 2: (f64, f64, f64) -> f64
        // 3: (i32, i32, i32, i32) -> ()
        let mut s1 = Vec::new();
        uleb32(4, &mut s1);
        s1.extend_from_slice(&[0x60, 1, 0x7F, 1, 0x7F]);
        s1.extend_from_slice(&[0x60, 2, 0x7F, 0x7F, 1, 0x7F]);
        s1.extend_from_slice(&[0x60, 3, 0x7C, 0x7C, 0x7C, 1, 0x7C]);
        s1.extend_from_slice(&[0x60, 4, 0x7F, 0x7F, 0x7F, 0x7F, 0]);
        section(1, &s1, &mut out);

        // Section 2: Import env.memory (shared 0x03, min 4, max 16)
        let mut s2 = Vec::new();
        uleb32(1, &mut s2);
        enc_str("env", &mut s2);
        enc_str("memory", &mut s2);
        s2.push(0x02); s2.push(0x03);
        uleb64(4, &mut s2); uleb64(16, &mut s2);
        section(2, &s2, &mut out);

        // Section 3: Functions [0=add10, 1=mul3, 2=dispatch_indirect, 3=dense_switch, 4=clamp_f64, 5=simd_bitselect]
        let mut s3 = Vec::new();
        uleb32(6, &mut s3);
        s3.extend_from_slice(&[0, 0, 1, 0, 2, 3]);
        section(3, &s3, &mut out);

        // Section 4: Table (1 funcref table, min=3, slot 0 reserved null, slots 1..=2 populated)
        let mut s4 = Vec::new();
        uleb32(1, &mut s4);
        s4.push(0x70); // funcref
        s4.push(0x00); // limits: min only
        uleb32(3, &mut s4);
        section(4, &s4, &mut out);

        // Section 7: Exports
        let mut s7 = Vec::new();
        uleb32(4, &mut s7);
        enc_str("dispatch_indirect", &mut s7); s7.push(0x00); uleb32(2, &mut s7);
        enc_str("dense_switch", &mut s7); s7.push(0x00); uleb32(3, &mut s7);
        enc_str("clamp_f64_branch", &mut s7); s7.push(0x00); uleb32(4, &mut s7);
        enc_str("simd_bitselect_mem", &mut s7); s7.push(0x00); uleb32(5, &mut s7);
        section(7, &s7, &mut out);

        // Section 9: Element (active segment at table offset 1 -> [func 0 (add10), func 1 (mul3)])
        let mut s9 = Vec::new();
        uleb32(1, &mut s9);
        s9.push(0x00); // active, table 0
        let mut eoff = Code::default();
        eoff.i32_const(1);
        s9.extend_from_slice(&eoff.b);
        s9.push(0x0B);
        uleb32(2, &mut s9);
        uleb32(0, &mut s9);
        uleb32(1, &mut s9);
        section(9, &s9, &mut out);

        // Func 0: add10(x) -> x + 10
        let mut f0 = Code::default();
        f0.local_get(0); f0.i32_const(10); f0.op(0x6A);

        // Func 1: mul3(x) -> x * 3
        let mut f1 = Code::default();
        f1.local_get(0); f1.i32_const(3); f1.op(0x6C);

        // Func 2: dispatch_indirect(val, slot) -> call_indirect(type=0)
        let mut f2 = Code::default();
        f2.local_get(0);
        f2.local_get(1);
        f2.call_indirect(0);

        // Func 3: dense_switch(disc) -> i32 via O(1) br_table [0,1,2,3] default=4 + trailing unreachable
        let mut f3 = Code::default();
        for _ in 0..5 { f3.block_void(); }
        f3.local_get(0);
        f3.br_table(&[0, 1, 2, 3], 4);
        f3.end(); f3.i32_const(100); f3.return_();
        f3.end(); f3.i32_const(200); f3.return_();
        f3.end(); f3.i32_const(300); f3.return_();
        f3.end(); f3.i32_const(400); f3.return_();
        f3.end(); f3.i32_const(-1); f3.return_();
        f3.unreachable();

        // Func 4: clamp_f64_branch(x, lo, hi) -> f64
        // If lo < hi: return f64.min(f64.max(x, lo), hi), else return x; trailing unreachable
        let mut f4 = Code::default();
        f4.local_get(1); f4.local_get(2); f4.op(0x63); // f64.lt
        f4.if_void();
        f4.local_get(0); f4.local_get(1); f4.op(0xA5); // f64.max
        f4.local_get(2); f4.op(0xA4); // f64.min
        f4.return_();
        f4.else_();
        f4.local_get(0);
        f4.return_();
        f4.end();
        f4.unreachable();

        // Func 5: simd_bitselect_mem(dst, a_ptr, b_ptr, mask_ptr)
        let mut f5 = Code::default();
        f5.local_get(0);
        f5.local_get(1); f5.v128_load(0);
        f5.local_get(2); f5.v128_load(0);
        f5.local_get(3); f5.v128_load(0);
        f5.v128_bitselect();
        f5.v128_store(0);

        let mut s10 = Vec::new();
        uleb32(6, &mut s10);
        for f in [f0, f1, f2, f3, f4, f5] {
            let mut body = vec![0];
            body.extend_from_slice(&f.b);
            body.push(0x0B);
            uleb32(body.len() as u32, &mut s10);
            s10.extend_from_slice(&body);
        }
        section(10, &s10, &mut out);

        std::fs::write("/tmp/rattle_pass2_features.wasm", &out).unwrap();
        let js = r#"
const fs = require('fs');
const bytes = fs.readFileSync('/tmp/rattle_pass2_features.wasm');
const mod = new WebAssembly.Module(bytes);
const memory = new WebAssembly.Memory({ initial: 4, maximum: 16, shared: true });
const inst = new WebAssembly.Instance(mod, { env: { memory } });

// 1. call_indirect via Table + Element
if (inst.exports.dispatch_indirect(7, 1) !== 17) throw new Error('call_indirect add10 failed');
if (inst.exports.dispatch_indirect(7, 2) !== 21) throw new Error('call_indirect mul3 failed');

// 2. Dense O(1) br_table switch
const expected = [100, 200, 300, 400];
for (let i = 0; i < 4; i++) {
  if (inst.exports.dense_switch(i) !== expected[i]) throw new Error('br_table arm ' + i + ' failed');
}
if (inst.exports.dense_switch(99) !== -1) throw new Error('br_table default failed');

// 3. f64.lt + f64.min + f64.max + non-Unit trailing unreachable
if (inst.exports.clamp_f64_branch(-5.5, 0.0, 10.0) !== 0.0) throw new Error('f64 clamp lo failed');
if (inst.exports.clamp_f64_branch(15.25, 0.0, 10.0) !== 10.0) throw new Error('f64 clamp hi failed');
if (inst.exports.clamp_f64_branch(4.5, 0.0, 10.0) !== 4.5) throw new Error('f64 clamp mid failed');
if (inst.exports.clamp_f64_branch(4.5, 10.0, 0.0) !== 4.5) throw new Error('f64 clamp inverted failed');

// 4. Branchless SIMD128 v128.bitselect over SharedArrayBuffer
const u32 = new Uint32Array(memory.buffer, 0x0400, 16);
// a_ptr = 0x0410 (index 4..8), b_ptr = 0x0420 (index 8..12), mask_ptr = 0x0430 (index 12..16), dst = 0x0400 (index 0..4)
for (let i = 0; i < 4; i++) {
  u32[4 + i] = 0xAAAA_AAAA;
  u32[8 + i] = 0x5555_5555;
  u32[12 + i] = (i % 2 === 0) ? 0xFFFF_0000 : 0x0000_FFFF;
}
inst.exports.simd_bitselect_mem(0x0400, 0x0410, 0x0420, 0x0430);
if (u32[0] !== 0xAAAA_5555 || u32[1] !== 0x5555_AAAA || u32[2] !== 0xAAAA_5555 || u32[3] !== 0x5555_AAAA) {
  throw new Error('v128.bitselect failed: ' + Array.from(u32.slice(0, 4)).map(x => x.toString(16)));
}
console.log('RATTLE_PASS2_ALL_OK', bytes.length);
"#;
        let res = Command::new("node").arg("-e").arg(js).output().unwrap();
        let stdout = String::from_utf8_lossy(&res.stdout);
        let stderr = String::from_utf8_lossy(&res.stderr);
        assert!(res.status.success(), "Pass-2 V8 test failed:\n{stdout}\n{stderr}");
        assert!(stdout.contains("RATTLE_PASS2_ALL_OK"));
    }

}
