// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//
// Application-specific Rattle WebAssembly (`wasm32` + SIMD128 + SharedArrayBuffer)
// compiler & V8 integration tests for the Interactive Flock / DOM Showcase
// (`rattle_dom_showcase.wasm`).
// Memory map & bounds proofs live in `examples/specs/src/{SabMemory,PhysicsBounds,SpatialGrid,AppSimdBounds}.antt`.

use rattle_wasm_verifier::{enc_str, section, uleb32, uleb64, Code, ValType};

trait ShowcaseCodeExt {
    fn xorshift32(&mut self, rng_loc: u32);
    fn rand_signed_f32(&mut self, rng_loc: u32);
    fn fast_sin_f32(&mut self, tmp: u32);
    fn spawn_spark(&mut self, sx_loc: u32, sy_loc: u32, spark_cnt_loc: u32, rng_loc: u32, ptr_tmp: u32);
}

impl ShowcaseCodeExt for Code {
    /// Advances xorshift32 PRNG in `rng_loc` and leaves unsigned i32 on stack.
    fn xorshift32(&mut self, rng_loc: u32) {
        self.local_get(rng_loc); self.local_get(rng_loc); self.i32_const(13); self.op(0x74); self.op(0x73); self.local_tee(rng_loc);
        self.local_get(rng_loc); self.i32_const(17); self.op(0x76); self.op(0x73); self.local_tee(rng_loc);
        self.local_get(rng_loc); self.i32_const(5); self.op(0x74); self.op(0x73); self.local_tee(rng_loc);
    }
    /// Advances xorshift32 in `rng_loc` and leaves f32 in [-1.0, 1.0] on stack.
    fn rand_signed_f32(&mut self, rng_loc: u32) {
        self.xorshift32(rng_loc);
        self.i32_const(0xFFFF); self.op(0x71);
        self.op(0xB3); // f32.convert_i32_u -> 0..65535
        self.f32_const(32767.5); self.op(0x95); // 0..2
        self.f32_const(1.0); self.op(0x93);     // -1..1
    }
    /// Fast smooth parabolic sin(x) using `tmp` f32 local; expects x on stack, leaves sin(x) on stack.
    fn fast_sin_f32(&mut self, tmp: u32) {
        // u = x * (1 / 2pi); t = (u - floor(u + 0.5)) * 2pi -> [-pi, pi]
        self.f32_const(0.15915494); self.op(0x94); self.local_tee(tmp);
        self.local_get(tmp); self.f32_const(0.5); self.op(0x92); self.op(0x8E); // f32.floor
        self.op(0x93); self.f32_const(6.2831855); self.op(0x94); self.local_tee(tmp);
        // t * (1.2732395 - 0.40528473 * abs(t))
        self.f32_const(1.2732395);
        self.f32_const(0.40528473); self.local_get(tmp); self.op(0x8B); self.op(0x94);
        self.op(0x93);
        self.op(0x94);
    }
    /// Spawns 1 spark at (sx_loc, sy_loc) into PTR_SPARK_GPU (0x30000) and PTR_SPARK_VEL (0x30800).
    /// Uses `spark_cnt_loc` (i32), `rng_loc` (i32), `ptr_tmp` (i32).
    fn spawn_spark(&mut self, sx_loc: u32, sy_loc: u32, spark_cnt_loc: u32, rng_loc: u32, ptr_tmp: u32) {
        self.local_get(spark_cnt_loc); self.i32_const(96); self.op(0x48); // active < 96
        self.if_void();
          // GPU slot = 0x30000 + (cnt << 4): [x, y, life=1.0, size=0.024]
          self.i32_const(0x30000); self.local_get(spark_cnt_loc); self.i32_const(4); self.op(0x74); self.op(0x6A); self.local_tee(ptr_tmp);
          self.local_get(sx_loc); self.f32_store(0);
          self.local_get(ptr_tmp); self.local_get(sy_loc); self.f32_store(4);
          self.local_get(ptr_tmp); self.f32_const(1.0); self.f32_store(8);
          self.local_get(ptr_tmp); self.f32_const(0.024); self.f32_store(12);
          // VEL slot = 0x30800 + (cnt << 3): [vx, vy]
          self.i32_const(0x30800); self.local_get(spark_cnt_loc); self.i32_const(3); self.op(0x74); self.op(0x6A); self.local_tee(ptr_tmp);
          self.rand_signed_f32(rng_loc); self.f32_const(1.35); self.op(0x94); self.f32_store(0);
          self.local_get(ptr_tmp); self.rand_signed_f32(rng_loc); self.f32_const(1.35); self.op(0x94); self.f32_store(4);
          // spark_cnt += 1
          self.local_get(spark_cnt_loc); self.i32_const(1); self.op(0x6A); self.local_set(spark_cnt_loc);
        self.end();
    }
}

/// Emits the complete, self-contained `rattle_dom_showcase.wasm` exercising ALL 10
/// Rattle-to-WASM subsystems:
/// - Section 2 Imports: 5 `dom.*` host functions + `env.memory` (`flags=0x03`, SharedArrayBuffer)
/// - Section 4 Table + Section 9 Element + `call_indirect`
/// - Section 12 DataCount + Section 11 Passive Data Segments + `__rattle_init_memory()`
/// - Disjoint `$__stack_pointer` + `early_return_storage` zero-leak unwind
/// - 2-level dirty bitmap + Edge-Triggered Atomic SAB Signal (`signal_commit`)
/// - Dense O(1) `br_table` (`decode_dom_opcode`)
/// - `f64.lt`/`f64.min`/`f64.max` + trailing `unreachable` (`clamp_layout_f64`)
/// - Branchless SIMD128 `v128.bitselect` (`simd_bitselect_mem`)
/// - Bulk Memory `memory.fill` + `memory.copy` (`bulk_fill_and_copy`)
/// - Hardware `i64.popcnt` (`bitplane_popcnt`)
pub fn emit_dom_showcase_module() -> Vec<u8> {
    let mut out = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];

    // Section 1: Types
    // 0: (i32, i32) -> i32             (create_element, flush_ring, flush_dom_ring, dispatch_indirect)
    // 1: (i32, i32, i32) -> ()         (set_text_utf8, bulk_fill_and_copy)
    // 2: (i32, i32, i32, i32, i32)->() (set_attr_utf8)
    // 3: (i32, i32) -> ()              (append_child)
    // 4: (i32) -> ()                   (__rattle_set_stack_pointer)
    // 5: () -> i32                     (__rattle_get_stack_pointer)
    // 6: () -> ()                      (__rattle_init_memory)
    // 7: (i32) -> i32                  (mount_dom_card, on_event_*, decode_dom_opcode, early_return_storage)
    // 8: (f64, f64, f64) -> f64        (clamp_layout_f64)
    // 9: (i32, i32, i32, i32) -> ()    (simd_bitselect_mem)
    // 10: (i64) -> i64                 (bitplane_popcnt)
    // 11: (i32, i32, i32) -> i32       (signal_commit)
    let types: Vec<(Vec<ValType>, Vec<ValType>)> = vec![
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32, ValType::I32], vec![]),
        (vec![ValType::I32, ValType::I32, ValType::I32, ValType::I32, ValType::I32], vec![]),
        (vec![ValType::I32, ValType::I32], vec![]),
        (vec![ValType::I32], vec![]),
        (vec![], vec![ValType::I32]),
        (vec![], vec![]),
        (vec![ValType::I32], vec![ValType::I32]),
        (vec![ValType::F64, ValType::F64, ValType::F64], vec![ValType::F64]),
        (vec![ValType::I32, ValType::I32, ValType::I32, ValType::I32], vec![]),
        (vec![ValType::I64], vec![ValType::I64]),
        (vec![ValType::I32, ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32, ValType::I32, ValType::I32, ValType::F32], vec![]),
        (vec![ValType::I32, ValType::I32, ValType::I32, ValType::I32, ValType::F32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::F32, ValType::F32, ValType::F32, ValType::F32], vec![]),
        (vec![ValType::F32], vec![ValType::I32]),
    ];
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

    // Section 2: Imports (5 `dom.*` funcs [0..=4] + `env.memory` shared 0x03)
    let mut s2 = Vec::new();
    uleb32(6, &mut s2);
    let dom_imps = [
        ("create_element", 0u32),
        ("set_text_utf8", 1u32),
        ("set_attr_utf8", 2u32),
        ("append_child", 3u32),
        ("flush_ring", 0u32),
    ];
    for (name, tidx) in dom_imps {
        enc_str("dom", &mut s2);
        enc_str(name, &mut s2);
        s2.push(0x00); // func import
        uleb32(tidx, &mut s2);
    }
    enc_str("env", &mut s2);
    enc_str("memory", &mut s2);
    s2.push(0x02); // memory import
    s2.push(0x03); // shared + max
    uleb64(4, &mut s2);
    uleb64(64, &mut s2);
    section(2, &s2, &mut out);

    // Section 3: Defined Functions (indices 5..=19 -> 15 functions)
    let def_types: [u32; 21] = [
        4,  // 5: __rattle_set_stack_pointer
        5,  // 6: __rattle_get_stack_pointer
        6,  // 7: __rattle_init_memory
        7,  // 8: mount_dom_card
        0,  // 9: flush_dom_ring
        7,  // 10: on_event_increment (table slot 1)
        7,  // 11: on_event_scale (table slot 2)
        0,  // 12: dispatch_indirect
        7,  // 13: decode_dom_opcode
        8,  // 14: clamp_layout_f64
        9,  // 15: simd_bitselect_mem
        1,  // 16: bulk_fill_and_copy
        10, // 17: bitplane_popcnt
        11, // 18: signal_commit
        7,  // 19: early_return_storage
        13, // 20: step_boids_flock
        9,  // 21: seed_boids
        14, // 22: step_page_curl
        7,  // 23: seed_bumper_course
        15, // 24: internal cell_coord(v: f32) -> i32
        1,  // 25: internal build_spatial_grid(base: i32, count: i32, copy_full: i32) -> ()
    ];
    let mut s3 = Vec::new();
    uleb32(def_types.len() as u32, &mut s3);
    for t in def_types { uleb32(t, &mut s3); }
    section(3, &s3, &mut out);

    // Section 4: Table (1 funcref table, min=3, slot 0 null, slots 1..=2 populated)
    let mut s4 = Vec::new();
    uleb32(1, &mut s4);
    s4.push(0x70);
    s4.push(0x00);
    uleb32(3, &mut s4);
    section(4, &s4, &mut out);

    // Section 6: Global 0 (`$__stack_pointer` = 0x20000)
    let mut s6 = Vec::new();
    uleb32(1, &mut s6);
    s6.push(0x7F);
    s6.push(0x01);
    let mut ginit = Code::default();
    ginit.i32_const(0x20000);
    s6.extend_from_slice(&ginit.b);
    s6.push(0x0B);
    section(6, &s6, &mut out);

    // Section 7: Exports
    let exports: [(&str, u32); 17] = [
        ("__rattle_set_stack_pointer", 5),
        ("__rattle_get_stack_pointer", 6),
        ("__rattle_init_memory", 7),
        ("mount_dom_card", 8),
        ("flush_dom_ring", 9),
        ("dispatch_indirect", 12),
        ("decode_dom_opcode", 13),
        ("clamp_layout_f64", 14),
        ("simd_bitselect_mem", 15),
        ("bulk_fill_and_copy", 16),
        ("bitplane_popcnt", 17),
        ("signal_commit", 18),
        ("early_return_storage", 19),
        ("step_boids_flock", 20),
        ("seed_boids", 21),
        ("step_page_curl", 22),
        ("seed_bumper_course", 23),
    ];
    let mut s7 = Vec::new();
    uleb32(exports.len() as u32, &mut s7);
    for (name, idx) in exports {
        enc_str(name, &mut s7);
        s7.push(0x00);
        uleb32(idx, &mut s7);
    }
    section(7, &s7, &mut out);

    // Section 9: Element (slot 1 -> func 10, slot 2 -> func 11)
    let mut s9 = Vec::new();
    uleb32(1, &mut s9);
    s9.push(0x00);
    let mut eoff = Code::default();
    eoff.i32_const(1);
    s9.extend_from_slice(&eoff.b);
    s9.push(0x0B);
    uleb32(2, &mut s9);
    uleb32(10, &mut s9);
    uleb32(11, &mut s9);
    section(9, &s9, &mut out);

    // Passive data segments
    let segs: [(i32, &[u8]); 5] = [
        (0x2F00, b"article"),
        (0x2F10, b"data-rattle"),
        (0x2F20, b"wasm-sab-ok"),
        (0x2F30, b"Rattle WASM -> Zero-Copy DOM Mounted"),
        (0x2FC0, &[0xEF, 0xBE, 0xAD, 0xDE]),
    ];

    // Section 12: DataCount = 5 (MUST precede Section 10 Code!)
    let mut s12 = Vec::new();
    uleb32(segs.len() as u32, &mut s12);
    section(12, &s12, &mut out);

    // --- Function Bodies (indices 5..=19) ---
    let mut f5 = Code::default(); f5.local_get(0); f5.global_set(0);
    let mut f6 = Code::default(); f6.global_get(0);

    let mut f7 = Code::default();
    for (i, (off, bytes)) in segs.iter().enumerate() {
        f7.i32_const(*off); f7.i32_const(0); f7.i32_const(bytes.len() as i32);
        f7.op(0xFC); uleb32(8, &mut f7.b); uleb32(i as u32, &mut f7.b); f7.op(0x00);
        f7.op(0xFC); uleb32(9, &mut f7.b); uleb32(i as u32, &mut f7.b);
    }

    // Func 8: mount_dom_card(root: i32) -> i32 (extra local 1: card_handle)
    let mut f8 = Code::default();
    f8.i32_const(0x2F00); f8.i32_const(7); f8.call(0); // dom.create_element("article")
    f8.local_set(1);
    f8.local_get(1); f8.i32_const(0x2F10); f8.i32_const(11); f8.i32_const(0x2F20); f8.i32_const(11); f8.call(2);
    f8.local_get(1); f8.i32_const(0x2F30); f8.i32_const(36); f8.call(1);
    f8.local_get(0); f8.local_get(1); f8.call(3); // dom.append_child(root, card)
    f8.local_get(1);

    // Func 9: flush_dom_ring(ptr, count) -> i32
    let mut f9 = Code::default();
    f9.local_get(0); f9.local_get(1); f9.call(4); // dom.flush_ring

    // Func 10 & 11: indirect table handlers
    let mut f10 = Code::default(); f10.local_get(0); f10.i32_const(10); f10.op(0x6A);
    let mut f11 = Code::default(); f11.local_get(0); f11.i32_const(3); f11.op(0x6C);

    // Func 12: dispatch_indirect(val, slot) -> i32 (type 7 = (i32)->i32)
    let mut f12 = Code::default(); f12.local_get(0); f12.local_get(1); f12.call_indirect(7);

    // Func 13: decode_dom_opcode(op) -> i32 (dense br_table + trailing unreachable)
    let mut f13 = Code::default();
    for _ in 0..5 { f13.block_void(); }
    f13.local_get(0);
    f13.br_table(&[0, 1, 2, 3], 4);
    f13.end(); f13.i32_const(100); f13.return_();
    f13.end(); f13.i32_const(200); f13.return_();
    f13.end(); f13.i32_const(300); f13.return_();
    f13.end(); f13.i32_const(400); f13.return_();
    f13.end(); f13.i32_const(-1); f13.return_();
    f13.unreachable();

    // Func 14: clamp_layout_f64(x, lo, hi) -> f64
    let mut f14 = Code::default();
    f14.local_get(1); f14.local_get(2); f14.op(0x63); // f64.lt
    f14.if_void();
    f14.local_get(0); f14.local_get(1); f14.op(0xA5); // f64.max
    f14.local_get(2); f14.op(0xA4); // f64.min
    f14.return_();
    f14.else_();
    f14.local_get(0);
    f14.return_();
    f14.end();
    f14.unreachable();

    // Func 15: simd_bitselect_mem(dst, a, b, mask)
    let mut f15 = Code::default();
    f15.local_get(0);
    f15.local_get(1); f15.v128_load(0);
    f15.local_get(2); f15.v128_load(0);
    f15.local_get(3); f15.v128_load(0);
    f15.v128_bitselect();
    f15.v128_store(0);

    // Func 16: bulk_fill_and_copy(dst, src, len)
    let mut f16 = Code::default();
    f16.local_get(1); f16.i32_const(0x5A); f16.local_get(2); f16.memory_fill();
    f16.local_get(0); f16.local_get(1); f16.local_get(2); f16.memory_copy();

    // Func 17: bitplane_popcnt(mask: i64) -> i64
    let mut f17 = Code::default(); f17.local_get(0); f17.i64_popcnt();

    // Func 18: signal_commit(ctrl, l1, part) -> i32 (3 extra i32 locals)
    let mut f18 = Code::default();
    f18.local_get(2); f18.i32_const(5); f18.op(0x76); f18.i32_const(31); f18.op(0x71); f18.local_set(3);
    f18.local_get(2); f18.i32_const(31); f18.op(0x71); f18.local_set(4);
    f18.local_get(1); f18.local_get(3); f18.i32_const(2); f18.op(0x74); f18.op(0x6A);
    f18.i32_const(1); f18.local_get(4); f18.op(0x74); f18.i32_atomic_rmw_or(0); f18.drop_();
    f18.local_get(0); f18.i32_const(1); f18.local_get(3); f18.op(0x74); f18.i32_atomic_rmw_or(0x0C); f18.drop_();
    f18.atomic_fence();
    f18.local_get(0); f18.i32_const(1); f18.i32_atomic_rmw_add(0x04); f18.i32_const(1); f18.op(0x6A); f18.local_set(5);
    f18.local_get(0); f18.i32_const(0); f18.i32_const(1); f18.i32_atomic_rmw_cmpxchg(0x20);
    f18.op(0x45);
    f18.if_void();
    f18.local_get(0); f18.i32_const(1); f18.atomic_notify(0x20); f18.drop_();
    f18.end();
    f18.local_get(5);

    // Func 19: early_return_storage(flag) -> i32
    let mut f19 = Code::default();
    f19.global_get(0); f19.i32_const(32); f19.op(0x6B); f19.global_set(0);
    f19.local_get(0);
    f19.if_void();
    f19.i32_const(77);
    f19.global_get(0); f19.i32_const(32); f19.op(0x6A); f19.global_set(0);
    f19.return_();
    f19.end();
    f19.global_get(0); f19.i32_const(32); f19.op(0x6A); f19.global_set(0);
    f19.i32_const(99);

    // Func 22: step_boids_flock(src: i32, dst: i32, count: i32, params: i32, dt: f32) -> total_neighbors: i32
    // Unified 100% Rattle WASM Multi-Agent Physics Engine operating directly in SharedArrayBuffer:
    // - Register-hoisted Reynolds Boids (Separation, Alignment, Cohesion, Vortex, Cursor Attractor/Predator)
    // - 6 pure-WASM scene force fields (wave breeze, drag, orbital swirl, hive pull, pack sweep, firefly drift)
    // - In-WASM xorshift32 turbulence jitter (zero JS Math.random)
    // - Hard reflective arena walls (+-0.92 with impact sparks) OR soft turnback + toroidal wrap
    // - In-WASM O(N^2) elastic agent-to-agent collisions with impulse exchange & radial GPU spark bursts
    // - In-WASM GPU spark particle integrator (PTR_SPARK_GPU=0x30000, PTR_SPARK_VEL=0x30800)
    // - Live SAB telemetry output at PTR_TELEMETRY=0x0680 (neighbors, collisions, avg_speed, KE, active_sparks, rng)
    //
    // Params at `params` (0x0600, 16 x f32):
    //   0: sep_w, 4: ali_w, 8: coh_w, 12: vis_r2, 16: sep_r2, 20: max_spd,
    //   24: vortex_w, 28: cur_x, 32: cur_y, 36: cur_force,
    //   40: bounce, 44: wall_mode, 48: jitter, 52: col_rad, 56: sim_time, 60: field_mode
    //
    // Extra i32 locals (5..=14 -> 10 i32):
    //   5=i, 6=j, 7=pi, 8=pj, 9=nbr_cnt, 10=total_nbrs, 11=rng, 12=collisions, 13=spark_cnt, 14=field_mode
    // Extra f32 locals (15..=48 -> 34 f32):
    //   15=xi, 16=yi, 17=vxi, 18=vyi, 19=sep_x, 20=sep_y, 21=ali_x, 22=ali_y,
    //   23=coh_x, 24=coh_y, 25=dx, 26=dy, 27=d2, 28=inv_n, 29=spd, 30=tmp,
    //   31=sep_w, 32=ali_w, 33=coh_w, 34=vis_r2, 35=sep_r2, 36=max_spd, 37=vortex_w,
    //   38=cur_x, 39=cur_y, 40=cur_force, 41=bounce, 42=wall_mode, 43=jitter,
    //   44=col_rad, 45=sim_time, 46=sum_spd, 47=sum_ke, 48=mid_x (and 29/30 reused in collision/spark)
    let mut f22 = Code::default();

    // Clamp count (local 2) to [0, 600] inside WASM to guarantee SAB memory bounds
    f22.local_get(2); f22.i32_const(0); f22.op(0x48);
    f22.if_void(); f22.i32_const(0); f22.local_set(2); f22.end();
    f22.local_get(2); f22.i32_const(600); f22.op(0x4A);
    f22.if_void(); f22.i32_const(600); f22.local_set(2); f22.end();
    // NaN-safe & negative-safe dt clamp to [0.0, 0.05] (PhysicsBounds.antt::max_boids_dt_us)
    f22.local_get(4); f22.f32_const(0.0); f22.op(0x60); f22.op(0x45); // !(dt >= 0.0) catches NaN & < 0
    f22.if_void(); f22.f32_const(0.0); f22.local_set(4); f22.end();
    f22.local_get(4); f22.f32_const(0.05); f22.op(0x5E); // dt > 0.05
    f22.if_void(); f22.f32_const(0.05); f22.local_set(4); f22.end();

    // Hoist all 16 params into WASM registers once
    f22.local_get(3); f22.f32_load(0);  f22.local_set(31); // sep_w
    f22.local_get(3); f22.f32_load(4);  f22.local_set(32); // ali_w
    f22.local_get(3); f22.f32_load(8);  f22.local_set(33); // coh_w
    f22.local_get(3); f22.f32_load(12); f22.local_set(34); // vis_r2
    f22.local_get(3); f22.f32_load(16); f22.local_set(35); // sep_r2
    f22.local_get(3); f22.f32_load(20); f22.local_set(36); // max_spd
    f22.local_get(3); f22.f32_load(24); f22.local_set(37); // vortex_w
    f22.local_get(3); f22.f32_load(28); f22.local_set(38); // cur_x
    f22.local_get(3); f22.f32_load(32); f22.local_set(39); // cur_y
    f22.local_get(3); f22.f32_load(36); f22.local_set(40); // cur_force
    f22.local_get(3); f22.f32_load(40); f22.local_set(41); // bounce
    f22.local_get(3); f22.f32_load(44); f22.local_set(42); // wall_mode
    f22.local_get(3); f22.f32_load(48); f22.local_set(43); // jitter
    f22.local_get(3); f22.f32_load(52); f22.local_set(44); // col_rad
    f22.local_get(3); f22.f32_load(56); f22.local_set(45); // sim_time
    f22.local_get(3); f22.f32_load(60); f22.op(0xFC); f22.op(0x00); f22.local_set(14); // field_mode = trunc_sat(f32)
    // Hoist aspect ratio (params[20], +80), inv_aspect (50), wall_x (51), wall_y (52)
    f22.local_get(3); f22.f32_load(80); f22.local_tee(49);
    f22.f32_const(0.01); f22.op(0x5D); // if aspect < 0.01 -> default 1.0
    f22.if_void();
      f22.f32_const(1.0); f22.local_set(49);
    f22.else_();
      f22.local_get(49); f22.f32_const(0.4); f22.op(0x97); f22.f32_const(3.0); f22.op(0x96); f22.local_set(49);
    f22.end();
    f22.f32_const(1.0); f22.local_get(49); f22.op(0x95); f22.local_set(50); // inv_aspect
    f22.f32_const(0.985); f22.local_get(44); f22.local_get(50); f22.op(0x94); f22.op(0x93);
    f22.f32_const(0.84); f22.op(0x97); f22.f32_const(0.975); f22.op(0x96); f22.local_set(51); // wall_x
    f22.f32_const(0.985); f22.local_get(44); f22.op(0x93);
    f22.f32_const(0.84); f22.op(0x97); f22.f32_const(0.975); f22.op(0x96); f22.local_set(52); // wall_y
    f22.local_get(34); f22.op(0x91); f22.local_tee(53); // vis_r = sqrt(vis_r2) for fast AABB reject
    f22.f32x4_splat(); f22.local_set(57); // v_vis_r = [vis_r, vis_r, vis_r, vis_r]
    f22.local_get(34); f22.f32x4_splat(); f22.local_set(70); // v_vis_r2 = [vis_r2; 4]
    f22.local_get(3); f22.f32_load(68); f22.local_set(54); // mag_power hoisted once outside agent loop

    // Load persistent telemetry state from PTR_TELEMETRY (0x0680)
    f22.i32_const(0x0680); f22.i32_load(4);  f22.local_set(12); // collisions
    f22.i32_const(0x0680); f22.i32_load(16); f22.local_set(13); // spark_cnt
    f22.local_get(13); f22.i32_const(0); f22.op(0x48);
    f22.if_void(); f22.i32_const(0); f22.local_set(13); f22.end();
    f22.local_get(13); f22.i32_const(96); f22.op(0x4A);
    f22.if_void(); f22.i32_const(96); f22.local_set(13); f22.end();
    f22.i32_const(0x0680); f22.i32_load(20); f22.local_tee(11); // rng_state
    f22.op(0x45); // if rng == 0 -> seed default
    f22.if_void();
      f22.i32_const(0x1337BEEF_u32 as i32); f22.local_set(11);
    f22.end();

    f22.i32_const(0); f22.local_set(10);   // total_nbrs = 0
    f22.f32_const(0.0); f22.local_set(46); // sum_spd = 0
    f22.f32_const(0.0); f22.local_set(47); // sum_ke = 0

    // --- PASS 0: O(N) 8x8 Uniform Spatial Hash Grid Build (SpatialGrid.antt, 0x32000..0x32A60) ---
    // Only built when flocking is active and vis_r <= 0.25 (3x3 stencil is mathematically complete).
    f22.local_get(31); f22.local_get(32); f22.op(0x92); f22.local_get(33); f22.op(0x92);
    f22.f32_const(0.0001); f22.op(0x5E);
    f22.if_void();
      f22.local_get(53); f22.f32_const(0.25); f22.op(0x5F); // vis_r <= 0.25
      f22.if_void();
        f22.local_get(0); f22.local_get(2); f22.i32_const(1); f22.call(25); // build_spatial_grid(src, count, full=1)
      f22.end();
    f22.end();

    // --- Pre-frame SoA Magnet Transpose (0x4000 AoS -> 0x36400..0x36C00 SoA, SimdVector.antt::magnet_soa_simd4_load_safe) ---
    f22.local_get(3); f22.f32_load(64); f22.op(0xFC); f22.op(0x00); f22.local_tee(73); // mag_count
    f22.i32_const(0); f22.op(0x48);
    f22.if_void(); f22.i32_const(0); f22.local_set(73); f22.end();
    f22.local_get(73); f22.i32_const(128); f22.op(0x4A);
    f22.if_void(); f22.i32_const(128); f22.local_set(73); f22.end();
    f22.local_get(73); f22.i32_const(0); f22.op(0x4A);
    f22.if_void();
      f22.i32_const(0); f22.local_set(6); // m = 0
      f22.block_void();
      f22.loop_void();
        f22.local_get(6); f22.local_get(73); f22.op(0x4E); f22.br_if(1);
        f22.local_get(6); f22.i32_const(4); f22.op(0x74); f22.local_set(8);  // m << 4
        f22.local_get(6); f22.i32_const(2); f22.op(0x74); f22.local_set(69); // m << 2
        f22.local_get(69); f22.local_get(8); f22.f32_load(0x4000); f22.f32_store(0x36400); // mag_x
        f22.local_get(69); f22.local_get(8); f22.f32_load(0x4004); f22.f32_store(0x36600); // mag_y
        // Pre-scale mag_eff = mstr * mag_power * 2.8 * dt once per frame
        f22.local_get(69); f22.local_get(8); f22.f32_load(0x4008);
        f22.local_get(54); f22.op(0x94); f22.f32_const(2.8); f22.op(0x94); f22.local_get(4); f22.op(0x94);
        f22.f32_store(0x36800); // mag_eff
        f22.local_get(69); f22.local_get(8); f22.f32_load(0x400C); f22.f32_store(0x36A00); // mag_rad
        f22.local_get(6); f22.i32_const(1); f22.op(0x6A); f22.local_set(6);
        f22.br(0);
      f22.end();
      f22.end();
      f22.f32_const(1.0); f22.f32x4_splat(); f22.local_set(74);    // v_one
      f22.f32_const(0.0004); f22.f32x4_splat(); f22.local_set(75); // v_eps_mag
    f22.end();

    // --- PASS 1: Flocking + Force Fields + Jitter + Integration + Walls ---
    f22.i32_const(0); f22.local_set(5); // i = 0
    f22.block_void();
    f22.loop_void();
    f22.local_get(5); f22.local_get(2); f22.op(0x4F); f22.br_if(1); // i >= count

    // pi = src + (i << 4)
    f22.local_get(0); f22.local_get(5); f22.i32_const(4); f22.op(0x74); f22.op(0x6A); f22.local_tee(7);
    f22.f32_load(0);  f22.local_set(15); // xi
    f22.local_get(7); f22.f32_load(4);  f22.local_set(16); // yi
    f22.local_get(7); f22.f32_load(8);  f22.local_set(17); // vxi
    f22.local_get(7); f22.f32_load(12); f22.local_set(18); // vyi

    // Skip O(N^2) flocking neighbor loop if sep_w + ali_w + coh_w <= 0.0001
    f22.local_get(31); f22.local_get(32); f22.op(0x92); f22.local_get(33); f22.op(0x92);
    f22.f32_const(0.0001); f22.op(0x5E);
    f22.if_void();
      f22.f32_const(0.0); f22.local_set(19);
      f22.f32_const(0.0); f22.local_set(20);
      f22.f32_const(0.0); f22.local_set(21);
      f22.f32_const(0.0); f22.local_set(22);
      f22.f32_const(0.0); f22.local_set(23);
      f22.f32_const(0.0); f22.local_set(24);
      f22.i32_const(0); f22.local_set(9); // nbr_cnt = 0
      f22.i32_const(0); f22.local_set(6); // j = 0

      f22.local_get(53); f22.f32_const(0.25); f22.op(0x5F); // vis_r <= 0.25 -> Row-Contiguous SoA SIMD128 Spatial Grid
      f22.if_void();
        // sr (66) = (vis_r <= 0.125) ? 1 : 2 (SpatialGrid.antt::stencil_r1/r2_completeness)
        f22.i32_const(2); f22.local_set(66);
        f22.local_get(53); f22.f32_const(0.125); f22.op(0x5F);
        f22.if_void(); f22.i32_const(1); f22.local_set(66); f22.end();
        // Cached cell c = boid_cell[i] (0x32800): cxi = c & 15, cyi = c >>> 4
        f22.local_get(5); f22.i32_const(2); f22.op(0x74); f22.i32_load(0x32800); f22.local_tee(60);
        f22.i32_const(4); f22.op(0x76); f22.local_set(61); // cyi
        f22.local_get(60); f22.i32_const(15); f22.op(0x71); f22.local_set(60); // cxi
        // ny (63) = max(0, cyi - sr), ny_end (65) = min(15, cyi + sr)
        f22.local_get(61); f22.local_get(66); f22.op(0x6B); f22.local_tee(63);
        f22.i32_const(0); f22.op(0x48); f22.if_void(); f22.i32_const(0); f22.local_set(63); f22.end();
        f22.local_get(61); f22.local_get(66); f22.op(0x6A); f22.local_tee(65);
        f22.i32_const(15); f22.op(0x4A); f22.if_void(); f22.i32_const(15); f22.local_set(65); f22.end();
        // nx_lo (62) = max(0, cxi - sr), nx_hi (64) = min(15, cxi + sr)
        f22.local_get(60); f22.local_get(66); f22.op(0x6B); f22.local_tee(62);
        f22.i32_const(0); f22.op(0x48); f22.if_void(); f22.i32_const(0); f22.local_set(62); f22.end();
        f22.local_get(60); f22.local_get(66); f22.op(0x6A); f22.local_tee(64);
        f22.i32_const(15); f22.op(0x4A); f22.if_void(); f22.i32_const(15); f22.local_set(64); f22.end();
        // Splat v_xi (58), v_yi (59), v_i (71) once per agent i
        f22.local_get(15); f22.f32x4_splat(); f22.local_set(58);
        f22.local_get(16); f22.f32x4_splat(); f22.local_set(59);
        f22.local_get(5);  f22.i32x4_splat(); f22.local_set(71);

        // Row-strip loop: ny = ny_start..=ny_end (3 strips for sr=1, 5 strips for sr=2; zero inner nx loop!)
        f22.block_void();
        f22.loop_void();
        f22.local_get(63); f22.local_get(65); f22.op(0x4A); f22.br_if(1); // ny > ny_end
          // p (6) = cell_start[(ny << 4) | nx_lo], p_end (68) = cell_end[(ny << 4) | nx_hi]
          f22.local_get(63); f22.i32_const(4); f22.op(0x74); f22.local_get(62); f22.op(0x72);
          f22.i32_const(2); f22.op(0x74); f22.i32_load(0x32000); f22.local_set(6);
          f22.local_get(63); f22.i32_const(4); f22.op(0x74); f22.local_get(64); f22.op(0x72);
          f22.i32_const(2); f22.op(0x74); f22.i32_load(0x32400); f22.local_set(68);

          // SIMD128 f32x4 contiguous SoA row-strip loop (SimdVector.antt::soa_grid_simd4_load_safe)
          f22.block_void();
          f22.loop_void();
          f22.local_get(6); f22.i32_const(4); f22.op(0x6A); f22.local_get(68); f22.op(0x4A); f22.br_if(1); // p + 4 > p_end
            f22.local_get(6); f22.i32_const(2); f22.op(0x74); f22.local_tee(69); // p_byte = p << 2
            f22.v128_load_a4(0x33200); f22.local_get(58); f22.f32x4_sub(); f22.local_tee(72); // v_dx = sorted_x - v_xi
            f22.f32x4_abs(); f22.local_get(57); f22.f32x4_lt(); f22.i32x4_bitmask();
            f22.if_void();
              // At least 1 lane passed X-AABB; evaluate d2 < vis_r2 & sorted_idx != i across all 4 lanes
              f22.local_get(69); f22.v128_load_a4(0x33C00); f22.local_get(59); f22.f32x4_sub(); f22.local_tee(67); // v_dy
              f22.local_get(67); f22.f32x4_mul();
              f22.local_get(72); f22.local_get(72); f22.f32x4_mul();
              f22.f32x4_add(); f22.local_get(70); f22.f32x4_lt(); // d2 < v_vis_r2
              f22.local_get(69); f22.v128_load_a4(0x35A00); f22.local_get(71); f22.i32x4_ne(); // sorted_idx != v_i
              f22.v128_and(); f22.i32x4_bitmask(); f22.local_tee(55);
              f22.if_void();
                f22.i32_const(0); f22.local_set(56); // lane = 0
                f22.block_void();
                f22.loop_void();
                f22.local_get(55); f22.op(0x45); f22.br_if(1);
                f22.local_get(55); f22.i32_const(1); f22.op(0x71);
                f22.if_void();
                  f22.local_get(69); f22.local_get(56); f22.i32_const(2); f22.op(0x74); f22.op(0x6A); f22.local_tee(8); // pos_byte
                  f22.f32_load(0x33200); f22.local_get(15); f22.op(0x93); f22.local_set(25); // dx
                  f22.local_get(8); f22.f32_load(0x33C00); f22.local_get(16); f22.op(0x93); f22.local_set(26); // dy
                  f22.local_get(25); f22.local_get(25); f22.op(0x94);
                  f22.local_get(26); f22.local_get(26); f22.op(0x94);
                  f22.op(0x92); f22.local_set(27); // d2
                  f22.local_get(9); f22.i32_const(1); f22.op(0x6A); f22.local_set(9);
                  f22.local_get(23); f22.local_get(25); f22.op(0x92); f22.local_set(23);
                  f22.local_get(24); f22.local_get(26); f22.op(0x92); f22.local_set(24);
                  f22.local_get(21); f22.local_get(8); f22.f32_load(0x34600); f22.op(0x92); f22.local_set(21);
                  f22.local_get(22); f22.local_get(8); f22.f32_load(0x35000); f22.op(0x92); f22.local_set(22);
                  f22.local_get(27); f22.local_get(35); f22.op(0x5D); // d2 < sep_r2
                  f22.if_void();
                    f22.f32_const(1.0); f22.local_get(27); f22.f32_const(0.0002); f22.op(0x92); f22.op(0x95); f22.local_tee(30);
                    f22.local_get(25); f22.op(0x94); f22.local_get(19); f22.op(0x93); f22.op(0x8C); f22.local_set(19);
                    f22.local_get(20); f22.local_get(26); f22.local_get(30); f22.op(0x94); f22.op(0x93); f22.local_set(20);
                  f22.end();
                f22.end();
                f22.local_get(55); f22.i32_const(1); f22.op(0x76); f22.local_set(55);
                f22.local_get(56); f22.i32_const(1); f22.op(0x6A); f22.local_set(56);
                f22.br(0);
                f22.end();
                f22.end();
              f22.end();
            f22.end();
            f22.local_get(6); f22.i32_const(4); f22.op(0x6A); f22.local_set(6); // p += 4
            f22.br(0);
          f22.end();
          f22.end();

          // Linear SoA scalar tail for remaining < 4 elements in row strip
          f22.block_void();
          f22.loop_void();
          f22.local_get(6); f22.local_get(68); f22.op(0x4F); f22.br_if(1); // p >= p_end
            f22.local_get(6); f22.i32_const(2); f22.op(0x74); f22.local_tee(69);
            f22.i32_load(0x35A00); f22.local_get(5); f22.op(0x47); // sorted_idx[p] != i
            f22.if_void();
              f22.local_get(69); f22.f32_load(0x33200); f22.local_get(15); f22.op(0x93); f22.local_tee(25);
              f22.op(0x8B); f22.local_get(53); f22.op(0x5D);
              f22.if_void();
                f22.local_get(69); f22.f32_load(0x33C00); f22.local_get(16); f22.op(0x93); f22.local_tee(26);
                f22.op(0x8B); f22.local_get(53); f22.op(0x5D);
                f22.if_void();
                  f22.local_get(25); f22.local_get(25); f22.op(0x94);
                  f22.local_get(26); f22.local_get(26); f22.op(0x94);
                  f22.op(0x92); f22.local_tee(27);
                  f22.local_get(34); f22.op(0x5D); // d2 < vis_r2
                  f22.if_void();
                    f22.local_get(9); f22.i32_const(1); f22.op(0x6A); f22.local_set(9);
                    f22.local_get(23); f22.local_get(25); f22.op(0x92); f22.local_set(23);
                    f22.local_get(24); f22.local_get(26); f22.op(0x92); f22.local_set(24);
                    f22.local_get(21); f22.local_get(69); f22.f32_load(0x34600); f22.op(0x92); f22.local_set(21);
                    f22.local_get(22); f22.local_get(69); f22.f32_load(0x35000); f22.op(0x92); f22.local_set(22);
                    f22.local_get(27); f22.local_get(35); f22.op(0x5D); // d2 < sep_r2
                    f22.if_void();
                      f22.f32_const(1.0); f22.local_get(27); f22.f32_const(0.0002); f22.op(0x92); f22.op(0x95); f22.local_tee(30);
                      f22.local_get(25); f22.op(0x94); f22.local_get(19); f22.op(0x93); f22.op(0x8C); f22.local_set(19);
                      f22.local_get(20); f22.local_get(26); f22.local_get(30); f22.op(0x94); f22.op(0x93); f22.local_set(20);
                    f22.end();
                  f22.end();
                f22.end();
              f22.end();
            f22.end();
            f22.local_get(6); f22.i32_const(1); f22.op(0x6A); f22.local_set(6);
            f22.br(0);
          f22.end();
          f22.end();

          f22.local_get(63); f22.i32_const(1); f22.op(0x6A); f22.local_set(63);
          f22.br(0);
        f22.end();
        f22.end();
      f22.else_();
      // SIMD128 4-neighbor AABB culling (SimdVector.antt::boids_simd4_window_safe)
      // Splat xi (58) and yi (59) once per agent i
      f22.local_get(15); f22.f32x4_splat(); f22.local_set(58);
      f22.local_get(16); f22.f32x4_splat(); f22.local_set(59);

      f22.block_void();
      f22.loop_void();
      f22.local_get(6); f22.i32_const(4); f22.op(0x6A); f22.local_get(2); f22.op(0x4A); f22.br_if(1); // j+4 > count
      f22.local_get(0); f22.local_get(6); f22.i32_const(4); f22.op(0x74); f22.op(0x6A); f22.local_set(8);
      // Gather 4 neighbor X coords: [x_j0, x_j1, x_j2, x_j3] (load32_lane takes [addr, vec])
      f22.local_get(8); f22.local_get(8); f22.local_get(8);
      f22.local_get(8); f22.v128_load32_zero(0);
      f22.v128_load32_lane(16, 1);
      f22.v128_load32_lane(32, 2);
      f22.v128_load32_lane(48, 3);
      // mask_x = i32x4.bitmask(|vx4 - v_xi| < v_vis_r)
      f22.local_get(58); f22.f32x4_sub(); f22.f32x4_abs(); f22.local_get(57); f22.f32x4_lt();
      f22.i32x4_bitmask(); f22.local_tee(55);
      f22.if_void();
        // At least 1 lane passed X-AABB; test Y-AABB on all 4 lanes in parallel
        f22.local_get(8); f22.local_get(8); f22.local_get(8);
        f22.local_get(8); f22.v128_load32_zero(4);
        f22.v128_load32_lane(20, 1);
        f22.v128_load32_lane(36, 2);
        f22.v128_load32_lane(52, 3);
        f22.local_get(59); f22.f32x4_sub(); f22.f32x4_abs(); f22.local_get(57); f22.f32x4_lt();
        f22.i32x4_bitmask(); f22.local_get(55); f22.op(0x71); f22.local_tee(55); // mask = mask_x & mask_y
        f22.if_void();
          // Process only active lanes in mask (sparse bit loop, preserves exact physics)
          f22.i32_const(0); f22.local_set(56); // lane = 0
          f22.block_void();
          f22.loop_void();
          f22.local_get(55); f22.op(0x45); f22.br_if(1); // mask == 0 -> done
          f22.local_get(55); f22.i32_const(1); f22.op(0x71);
          f22.if_void();
            f22.local_get(6); f22.local_get(56); f22.op(0x6A); f22.local_get(5); f22.op(0x47); // j+lane != i
            f22.if_void();
              f22.local_get(0); f22.local_get(6); f22.local_get(56); f22.op(0x6A); f22.i32_const(4); f22.op(0x74); f22.op(0x6A); f22.local_set(8);
              f22.local_get(8); f22.f32_load(0); f22.local_get(15); f22.op(0x93); f22.local_set(25);
              f22.local_get(8); f22.f32_load(4); f22.local_get(16); f22.op(0x93); f22.local_set(26);
              f22.local_get(25); f22.local_get(25); f22.op(0x94);
              f22.local_get(26); f22.local_get(26); f22.op(0x94);
              f22.op(0x92); f22.local_tee(27);
              f22.local_get(34); f22.op(0x5D); // d2 < vis_r2
              f22.if_void();
                f22.local_get(9); f22.i32_const(1); f22.op(0x6A); f22.local_set(9);
                f22.local_get(23); f22.local_get(25); f22.op(0x92); f22.local_set(23);
                f22.local_get(24); f22.local_get(26); f22.op(0x92); f22.local_set(24);
                f22.local_get(21); f22.local_get(8); f22.f32_load(8);  f22.op(0x92); f22.local_set(21);
                f22.local_get(22); f22.local_get(8); f22.f32_load(12); f22.op(0x92); f22.local_set(22);
                f22.local_get(27); f22.local_get(35); f22.op(0x5D); // d2 < sep_r2
                f22.if_void();
                  f22.f32_const(1.0); f22.local_get(27); f22.f32_const(0.0002); f22.op(0x92); f22.op(0x95); f22.local_tee(30);
                  f22.local_get(25); f22.op(0x94); f22.local_get(19); f22.op(0x93); f22.op(0x8C); f22.local_set(19);
                  f22.local_get(20); f22.local_get(26); f22.local_get(30); f22.op(0x94); f22.op(0x93); f22.local_set(20);
                f22.end();
              f22.end();
            f22.end();
          f22.end();
          f22.local_get(55); f22.i32_const(1); f22.op(0x76); f22.local_set(55); // mask >>>= 1
          f22.local_get(56); f22.i32_const(1); f22.op(0x6A); f22.local_set(56); // lane += 1
          f22.br(0);
          f22.end();
          f22.end();
        f22.end();
      f22.end();
      f22.local_get(6); f22.i32_const(4); f22.op(0x6A); f22.local_set(6); // j += 4
      f22.br(0);
      f22.end();
      f22.end();

      // Scalar tail for remaining count % 4 neighbors
      f22.block_void();
      f22.loop_void();
      f22.local_get(6); f22.local_get(2); f22.op(0x4F); f22.br_if(1);
      f22.local_get(6); f22.local_get(5); f22.op(0x47);
      f22.if_void();
        f22.local_get(0); f22.local_get(6); f22.i32_const(4); f22.op(0x74); f22.op(0x6A); f22.local_set(8);
        f22.local_get(8); f22.f32_load(0); f22.local_get(15); f22.op(0x93); f22.local_tee(25);
        f22.op(0x8B); f22.local_get(53); f22.op(0x5D);
        f22.if_void();
        f22.local_get(8); f22.f32_load(4); f22.local_get(16); f22.op(0x93); f22.local_tee(26);
        f22.op(0x8B); f22.local_get(53); f22.op(0x5D);
        f22.if_void();
        f22.local_get(25); f22.local_get(25); f22.op(0x94);
        f22.local_get(26); f22.local_get(26); f22.op(0x94);
        f22.op(0x92); f22.local_tee(27);
        f22.local_get(34); f22.op(0x5D);
        f22.if_void();
          f22.local_get(9); f22.i32_const(1); f22.op(0x6A); f22.local_set(9);
          f22.local_get(23); f22.local_get(25); f22.op(0x92); f22.local_set(23);
          f22.local_get(24); f22.local_get(26); f22.op(0x92); f22.local_set(24);
          f22.local_get(21); f22.local_get(8); f22.f32_load(8);  f22.op(0x92); f22.local_set(21);
          f22.local_get(22); f22.local_get(8); f22.f32_load(12); f22.op(0x92); f22.local_set(22);
          f22.local_get(27); f22.local_get(35); f22.op(0x5D);
          f22.if_void();
            f22.f32_const(1.0); f22.local_get(27); f22.f32_const(0.0002); f22.op(0x92); f22.op(0x95); f22.local_tee(30);
            f22.local_get(25); f22.op(0x94); f22.local_get(19); f22.op(0x93); f22.op(0x8C); f22.local_set(19);
            f22.local_get(20); f22.local_get(26); f22.local_get(30); f22.op(0x94); f22.op(0x93); f22.local_set(20);
          f22.end();
        f22.end();
        f22.end();
        f22.end();
      f22.end();
      f22.local_get(6); f22.i32_const(1); f22.op(0x6A); f22.local_set(6);
      f22.br(0);
      f22.end();
      f22.end();

      f22.end();

      f22.local_get(9);
      f22.if_void();
        f22.local_get(10); f22.local_get(9); f22.op(0x6A); f22.local_set(10);
        f22.f32_const(1.0); f22.local_get(9); f22.op(0xB3); f22.op(0x95); f22.local_set(28); // inv_n
        // vxi += (coh_x*inv_n*coh_w + (ali_x*inv_n - vxi)*ali_w + sep_x*sep_w) * dt
        f22.local_get(17);
        f22.local_get(23); f22.local_get(28); f22.op(0x94); f22.local_get(33); f22.op(0x94);
        f22.local_get(21); f22.local_get(28); f22.op(0x94); f22.local_get(17); f22.op(0x93); f22.local_get(32); f22.op(0x94); f22.op(0x92);
        f22.local_get(19); f22.local_get(31); f22.op(0x94); f22.op(0x92);
        f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(17);

        f22.local_get(18);
        f22.local_get(24); f22.local_get(28); f22.op(0x94); f22.local_get(33); f22.op(0x94);
        f22.local_get(22); f22.local_get(28); f22.op(0x94); f22.local_get(18); f22.op(0x93); f22.local_get(32); f22.op(0x94); f22.op(0x92);
        f22.local_get(20); f22.local_get(31); f22.op(0x94); f22.op(0x92);
        f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(18);
      f22.end();
    f22.end();

    // Vortex swirl (when |vortex_w| > 0.001)
    f22.local_get(37); f22.op(0x8B); f22.f32_const(0.001); f22.op(0x5E);
    f22.if_void();
      f22.local_get(17);
      f22.local_get(16); f22.op(0x8C); f22.local_get(37); f22.op(0x94);
      f22.local_get(15); f22.f32_const(0.12); f22.op(0x94); f22.op(0x93);
      f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(17);

      f22.local_get(18);
      f22.local_get(15); f22.local_get(37); f22.op(0x94);
      f22.local_get(16); f22.f32_const(0.12); f22.op(0x94); f22.op(0x93);
      f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(18);
    f22.end();

    // Scene Force Fields (100% inside Rattle WASM, zero JS)
    // field_mode: 1=starling wave, 2=bumper drag, 3=sardine orbital, 4=hive pull, 5=wolf sweep, 6=firefly breeze
    f22.local_get(14); f22.i32_const(1); f22.op(0x46);
    f22.if_void();
      // ax += sin(y*3 + t*1.4)*0.25; ay += cos(x*3 - t*1.1)*0.20
      f22.local_get(17);
      f22.local_get(16); f22.f32_const(3.0); f22.op(0x94); f22.local_get(45); f22.f32_const(1.4); f22.op(0x94); f22.op(0x92);
      f22.fast_sin_f32(30); f22.f32_const(0.25); f22.op(0x94); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(17);

      f22.local_get(18);
      f22.local_get(15); f22.f32_const(3.0); f22.op(0x94); f22.local_get(45); f22.f32_const(1.1); f22.op(0x94); f22.op(0x93);
      f22.f32_const(1.5707963); f22.op(0x92);
      f22.fast_sin_f32(30); f22.f32_const(0.20); f22.op(0x94); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(18);
    f22.end();

    f22.local_get(14); f22.i32_const(2); f22.op(0x46);
    f22.if_void();
      // Bumper car drag: v *= (1 - 0.08*dt)
      f22.f32_const(1.0); f22.f32_const(0.08); f22.local_get(4); f22.op(0x94); f22.op(0x93); f22.local_tee(30);
      f22.local_get(17); f22.op(0x94); f22.local_set(17);
      f22.local_get(18); f22.local_get(30); f22.op(0x94); f22.local_set(18);
    f22.end();

    f22.local_get(14); f22.i32_const(3); f22.op(0x46);
    f22.if_void();
      // Sardine orbital torque: ax += -y*0.45, ay += x*0.45
      f22.local_get(17); f22.local_get(16); f22.f32_const(-0.45); f22.op(0x94); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(17);
      f22.local_get(18); f22.local_get(15); f22.f32_const(0.45);  f22.op(0x94); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(18);
    f22.end();

    f22.local_get(14); f22.i32_const(4); f22.op(0x46);
    f22.if_void();
      // Honeybee hive radial pull: ax += -x*0.55, ay += -y*0.55
      f22.local_get(17); f22.local_get(15); f22.f32_const(-0.55); f22.op(0x94); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(17);
      f22.local_get(18); f22.local_get(16); f22.f32_const(-0.55); f22.op(0x94); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(18);
    f22.end();

    f22.local_get(14); f22.i32_const(5); f22.op(0x46);
    f22.if_void();
      // Wolf pack sweep: ax += cos(t*0.9)*0.30, ay += sin(t*0.7)*0.25
      f22.local_get(17);
      f22.local_get(45); f22.f32_const(0.9); f22.op(0x94); f22.f32_const(1.5707963); f22.op(0x92);
      f22.fast_sin_f32(30); f22.f32_const(0.30); f22.op(0x94); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(17);

      f22.local_get(18);
      f22.local_get(45); f22.f32_const(0.7); f22.op(0x94);
      f22.fast_sin_f32(30); f22.f32_const(0.25); f22.op(0x94); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(18);
    f22.end();

    f22.local_get(14); f22.i32_const(6); f22.op(0x46);
    f22.if_void();
      // Firefly summer breeze: ax += sin(y*4 + t*1.5)*0.35, ay += cos(x*4 + t*1.2)*0.30
      f22.local_get(17);
      f22.local_get(16); f22.f32_const(4.0); f22.op(0x94); f22.local_get(45); f22.f32_const(1.5); f22.op(0x94); f22.op(0x92);
      f22.fast_sin_f32(30); f22.f32_const(0.35); f22.op(0x94); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(17);

      f22.local_get(18);
      f22.local_get(15); f22.f32_const(4.0); f22.op(0x94); f22.local_get(45); f22.f32_const(1.2); f22.op(0x94); f22.op(0x92);
      f22.f32_const(1.5707963); f22.op(0x92);
      f22.fast_sin_f32(30); f22.f32_const(0.30); f22.op(0x94); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(18);
    f22.end();

    // In-WASM xorshift32 turbulence jitter
    f22.local_get(43); f22.f32_const(0.001); f22.op(0x5E);
    f22.if_void();
      f22.local_get(17); f22.rand_signed_f32(11); f22.local_get(43); f22.op(0x94); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(17);
      f22.local_get(18); f22.rand_signed_f32(11); f22.local_get(43); f22.op(0x94); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(18);
    f22.end();

    // Interactive cursor attractor (>0) or predator (<0)
    f22.local_get(40); f22.op(0x8B); f22.f32_const(0.001); f22.op(0x5E);
    f22.if_void();
      f22.local_get(38); f22.local_get(15); f22.op(0x93); f22.local_tee(25);
      f22.local_get(25); f22.op(0x94);
      f22.local_get(39); f22.local_get(16); f22.op(0x93); f22.local_tee(26);
      f22.local_get(26); f22.op(0x94);
      f22.op(0x92); f22.f32_const(0.04); f22.op(0x92); f22.local_set(27);
      f22.local_get(17); f22.local_get(25); f22.local_get(27); f22.op(0x95); f22.local_get(40); f22.op(0x94); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(17);
      f22.local_get(18); f22.local_get(26); f22.local_get(27); f22.op(0x95); f22.local_get(40); f22.op(0x94); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(18);
    f22.end();

    // In-WASM Placeable Attract (+str) & Repel (-str) Magnets from Pre-Frame SoA (0x36400..0x36C00)
    // Full SIMD128 f32x4 4-magnet force accumulation (SimdVector.antt::magnet_soa_simd4_load_safe)
    f22.local_get(73); f22.i32_const(0); f22.op(0x4A); // mag_count > 0
    f22.if_void();
      f22.i32_const(0); f22.local_set(6); // m = 0

      // Full SIMD128 4-magnet vector accumulation loop (m + 4 <= mag_count)
      f22.local_get(73); f22.i32_const(4); f22.op(0x4E); // mag_count >= 4
      f22.if_void();
        f22.local_get(15); f22.f32x4_splat(); f22.local_set(58); // v_xi
        f22.local_get(16); f22.f32x4_splat(); f22.local_set(59); // v_yi
        f22.f32_const(0.0); f22.f32x4_splat(); f22.local_tee(76); f22.local_set(77); // v_acc_vx, v_acc_vy = 0
        f22.block_void();
        f22.loop_void();
        f22.local_get(6); f22.i32_const(4); f22.op(0x6A); f22.local_get(73); f22.op(0x4A); f22.br_if(1); // m+4 > mag_count
        f22.local_get(6); f22.i32_const(2); f22.op(0x74); f22.local_tee(69); // m_byte = m << 2 (16-byte aligned!)
        f22.v128_load(0x36A00); f22.local_set(67); // v_mrad
        f22.local_get(69); f22.v128_load(0x36400); f22.local_get(58); f22.f32x4_sub(); f22.local_tee(72); // v_dx
        f22.f32x4_abs(); f22.local_get(67); f22.f32x4_lt(); f22.i32x4_bitmask();
        f22.if_void();
          f22.local_get(69); f22.v128_load(0x36600); f22.local_get(59); f22.f32x4_sub(); f22.local_tee(71); // v_dy
          f22.local_get(71); f22.f32x4_mul();
          f22.local_get(72); f22.local_get(72); f22.f32x4_mul();
          f22.f32x4_add(); f22.local_tee(78); // v_d2
          f22.local_get(67); f22.local_get(67); f22.f32x4_mul(); f22.f32x4_lt(); // d2 < mrad^2
          f22.local_get(78); f22.local_get(75); f22.f32x4_gt(); // d2 > 0.0004
          f22.v128_and(); f22.local_tee(79); // v_mask
          f22.i32x4_bitmask();
          f22.if_void();
            // v_d = sqrt(bitselect(v_d2, v_one, v_mask)) -> guaranteed finite & > 0
            f22.local_get(78); f22.local_get(74); f22.local_get(79); f22.v128_bitselect();
            f22.f32x4_sqrt(); f22.local_set(78); // v_d
            // v_scale = v_mask & (mag_eff * (1.0 - v_d / v_mrad) / v_d)
            f22.local_get(69); f22.v128_load(0x36800); // mag_eff
            f22.local_get(74); f22.local_get(78); f22.local_get(67); f22.f32x4_div(); f22.f32x4_sub();
            f22.f32x4_mul();
            f22.local_get(78); f22.f32x4_div();
            f22.local_get(79); f22.v128_and(); f22.local_set(78); // v_scale (0 in inactive lanes)
            // Accumulate into v_acc_vx (76), v_acc_vy (77)
            f22.local_get(76); f22.local_get(72); f22.local_get(78); f22.f32x4_mul(); f22.f32x4_add(); f22.local_set(76);
            f22.local_get(77); f22.local_get(71); f22.local_get(78); f22.f32x4_mul(); f22.f32x4_add(); f22.local_set(77);
          f22.end();
        f22.end();
        f22.local_get(6); f22.i32_const(4); f22.op(0x6A); f22.local_set(6);
        f22.br(0);
        f22.end();
        f22.end();
        // Horizontal 4-lane sum into vxi (17), vyi (18)
        f22.local_get(17);
        f22.local_get(76); f22.f32x4_extract_lane(0);
        f22.local_get(76); f22.f32x4_extract_lane(1); f22.op(0x92);
        f22.local_get(76); f22.f32x4_extract_lane(2);
        f22.local_get(76); f22.f32x4_extract_lane(3); f22.op(0x92);
        f22.op(0x92); f22.op(0x92); f22.local_set(17);
        f22.local_get(18);
        f22.local_get(77); f22.f32x4_extract_lane(0);
        f22.local_get(77); f22.f32x4_extract_lane(1); f22.op(0x92);
        f22.local_get(77); f22.f32x4_extract_lane(2);
        f22.local_get(77); f22.f32x4_extract_lane(3); f22.op(0x92);
        f22.op(0x92); f22.op(0x92); f22.local_set(18);
      f22.end();

      // Scalar tail for remaining mag_count % 4 magnets (L1-hot SoA with pre-scaled mag_eff)
      f22.block_void();
      f22.loop_void();
      f22.local_get(6); f22.local_get(73); f22.op(0x4E); f22.br_if(1); // m >= mag_count
      f22.local_get(6); f22.i32_const(2); f22.op(0x74); f22.local_tee(8);
      f22.f32_load(0x36A00); f22.local_set(28);
      f22.local_get(8); f22.f32_load(0x36400); f22.local_get(15); f22.op(0x93); f22.local_tee(25);
      f22.op(0x8B); f22.local_get(28); f22.op(0x5D);
      f22.if_void();
      f22.local_get(8); f22.f32_load(0x36600); f22.local_get(16); f22.op(0x93); f22.local_tee(26);
      f22.op(0x8B); f22.local_get(28); f22.op(0x5D);
      f22.if_void();
      f22.local_get(25); f22.local_get(25); f22.op(0x94);
      f22.local_get(26); f22.local_get(26); f22.op(0x94);
      f22.op(0x92); f22.local_tee(27);
      f22.f32_const(0.0004); f22.op(0x5E);
      f22.if_void();
        f22.local_get(27); f22.local_get(28); f22.local_get(28); f22.op(0x94); f22.op(0x5D);
        f22.if_void();
          f22.local_get(27); f22.op(0x91); f22.local_set(29);
          f22.local_get(8); f22.f32_load(0x36800); // mag_eff
          f22.f32_const(1.0); f22.local_get(29); f22.local_get(28); f22.op(0x95); f22.op(0x93); f22.op(0x94);
          f22.local_get(29); f22.op(0x95);
          f22.local_set(30);
          f22.local_get(17); f22.local_get(25); f22.local_get(30); f22.op(0x94); f22.op(0x92); f22.local_set(17);
          f22.local_get(18); f22.local_get(26); f22.local_get(30); f22.op(0x94); f22.op(0x92); f22.local_set(18);
        f22.end();
      f22.end();
      f22.end();
      f22.end();
      f22.local_get(6); f22.i32_const(1); f22.op(0x6A); f22.local_set(6);
      f22.br(0);
      f22.end();
      f22.end();
    f22.end();

    // User-tunable Gravity (params[18], +72 -> pulls downward on -Y) & Fluid Drag (params[19], +76)
    f22.local_get(18); f22.local_get(3); f22.f32_load(72); f22.local_get(4); f22.op(0x94); f22.op(0x93); f22.local_set(18);
    f22.local_get(3); f22.f32_load(76); f22.local_tee(28); f22.f32_const(0.001); f22.op(0x5E);
    f22.if_void();
      f22.f32_const(1.0); f22.local_get(28); f22.local_get(4); f22.op(0x94); f22.op(0x93); f22.f32_const(0.5); f22.op(0x97); f22.local_set(29);
      f22.local_get(17); f22.local_get(29); f22.op(0x94); f22.local_set(17);
      f22.local_get(18); f22.local_get(29); f22.op(0x94); f22.local_set(18);
    f22.end();

    // Soft turnback ONLY in wrap mode (wall_mode < 0.5)
    f22.local_get(42); f22.f32_const(0.5); f22.op(0x5D);
    f22.if_void();
      f22.local_get(15); f22.f32_const(0.88); f22.op(0x5E); f22.if_void();
        f22.local_get(17); f22.f32_const(2.8); f22.local_get(4); f22.op(0x94); f22.op(0x93); f22.local_set(17);
      f22.end();
      f22.local_get(15); f22.f32_const(-0.88); f22.op(0x5D); f22.if_void();
        f22.local_get(17); f22.f32_const(2.8); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(17);
      f22.end();
      f22.local_get(16); f22.f32_const(0.88); f22.op(0x5E); f22.if_void();
        f22.local_get(18); f22.f32_const(2.8); f22.local_get(4); f22.op(0x94); f22.op(0x93); f22.local_set(18);
      f22.end();
      f22.local_get(16); f22.f32_const(-0.88); f22.op(0x5D); f22.if_void();
        f22.local_get(18); f22.f32_const(2.8); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(18);
      f22.end();
    f22.end();

    // Clamp speed to [0.32 * max_spd, max_spd] via hardware f32.sqrt
    f22.local_get(17); f22.local_get(17); f22.op(0x94);
    f22.local_get(18); f22.local_get(18); f22.op(0x94);
    f22.op(0x92); f22.f32_const(0.00001); f22.op(0x92); f22.op(0x91); f22.local_tee(29);
    f22.local_get(36); f22.op(0x5E);
    f22.if_void();
      f22.local_get(36); f22.local_get(29); f22.op(0x95); f22.local_set(28);
      f22.local_get(17); f22.local_get(28); f22.op(0x94); f22.local_set(17);
      f22.local_get(18); f22.local_get(28); f22.op(0x94); f22.local_set(18);
      f22.local_get(36); f22.local_set(29);
    f22.else_();
      f22.local_get(29); f22.local_get(36); f22.f32_const(0.32); f22.op(0x94); f22.op(0x5D);
      f22.if_void();
        f22.local_get(29); f22.f32_const(0.01); f22.op(0x5D);
        f22.if_void();
          f22.rand_signed_f32(11); f22.f32_const(0.5); f22.op(0x94); f22.local_set(17);
          f22.rand_signed_f32(11); f22.f32_const(0.5); f22.op(0x94); f22.local_set(18);
          f22.local_get(17); f22.local_get(17); f22.op(0x94); f22.local_get(18); f22.local_get(18); f22.op(0x94);
          f22.op(0x92); f22.f32_const(0.0001); f22.op(0x92); f22.op(0x91); f22.local_set(29);
        f22.end();
        f22.local_get(36); f22.f32_const(0.32); f22.op(0x94); f22.local_tee(30);
        f22.local_get(29); f22.op(0x95); f22.local_set(28);
        f22.local_get(17); f22.local_get(28); f22.op(0x94); f22.local_set(17);
        f22.local_get(18); f22.local_get(28); f22.op(0x94); f22.local_set(18);
        f22.local_get(30); f22.local_set(29);
      f22.end();
    f22.end();

    // Integrate position
    f22.local_get(15); f22.local_get(17); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(15);
    f22.local_get(16); f22.local_get(18); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.local_set(16);

    // Wall mode: hard reflective arena walls (+-wall_x, +-wall_y with sparks) vs toroidal wrap (+-1.0)
    f22.local_get(42); f22.f32_const(0.5); f22.op(0x5E);
    f22.if_void();
      // rest = max(0.78, bounce) in local 30
      f22.f32_const(0.78); f22.local_get(41); f22.op(0x97); f22.local_set(30);
      f22.local_get(15); f22.local_get(51); f22.op(0x5E);
      f22.if_void();
        f22.local_get(51); f22.local_set(15);
        f22.local_get(17); f22.op(0x8B); f22.op(0x8C); f22.local_get(30); f22.op(0x94); f22.local_set(17);
        f22.local_get(12); f22.i32_const(1); f22.op(0x6A); f22.local_set(12);
        f22.spawn_spark(15, 16, 13, 11, 8);
      f22.else_();
        f22.local_get(15); f22.local_get(51); f22.op(0x8C); f22.op(0x5D);
        f22.if_void();
          f22.local_get(51); f22.op(0x8C); f22.local_set(15);
          f22.local_get(17); f22.op(0x8B); f22.local_get(30); f22.op(0x94); f22.local_set(17);
          f22.local_get(12); f22.i32_const(1); f22.op(0x6A); f22.local_set(12);
          f22.spawn_spark(15, 16, 13, 11, 8);
        f22.end();
      f22.end();

      f22.local_get(16); f22.local_get(52); f22.op(0x5E);
      f22.if_void();
        f22.local_get(52); f22.local_set(16);
        f22.local_get(18); f22.op(0x8B); f22.op(0x8C); f22.local_get(30); f22.op(0x94); f22.local_set(18);
        f22.local_get(12); f22.i32_const(1); f22.op(0x6A); f22.local_set(12);
        f22.spawn_spark(15, 16, 13, 11, 8);
      f22.else_();
        f22.local_get(16); f22.local_get(52); f22.op(0x8C); f22.op(0x5D);
        f22.if_void();
          f22.local_get(52); f22.op(0x8C); f22.local_set(16);
          f22.local_get(18); f22.op(0x8B); f22.local_get(30); f22.op(0x94); f22.local_set(18);
          f22.local_get(12); f22.i32_const(1); f22.op(0x6A); f22.local_set(12);
          f22.spawn_spark(15, 16, 13, 11, 8);
        f22.end();
      f22.end();
    f22.else_();
      // Toroidal wrap at +-1.0
      f22.local_get(15); f22.f32_const(1.0); f22.op(0x5E); f22.if_void();
        f22.local_get(15); f22.f32_const(2.0); f22.op(0x93); f22.local_set(15);
      f22.else_();
        f22.local_get(15); f22.f32_const(-1.0); f22.op(0x5D); f22.if_void();
          f22.local_get(15); f22.f32_const(2.0); f22.op(0x92); f22.local_set(15);
        f22.end();
      f22.end();
      f22.local_get(16); f22.f32_const(1.0); f22.op(0x5E); f22.if_void();
        f22.local_get(16); f22.f32_const(2.0); f22.op(0x93); f22.local_set(16);
      f22.else_();
        f22.local_get(16); f22.f32_const(-1.0); f22.op(0x5D); f22.if_void();
          f22.local_get(16); f22.f32_const(2.0); f22.op(0x92); f22.local_set(16);
        f22.end();
      f22.end();
    f22.end();

    // Store [x', y', vx', vy'] into dst + (i << 4)
    f22.local_get(1); f22.local_get(5); f22.i32_const(4); f22.op(0x74); f22.op(0x6A); f22.local_tee(8);
    f22.local_get(15); f22.f32_store(0);
    f22.local_get(8); f22.local_get(16); f22.f32_store(4);
    f22.local_get(8); f22.local_get(17); f22.f32_store(8);
    f22.local_get(8); f22.local_get(18); f22.f32_store(12);

    // Accumulate live telemetry (sum_spd, sum_ke)
    f22.local_get(46); f22.local_get(29); f22.op(0x92); f22.local_set(46);
    f22.local_get(47); f22.local_get(29); f22.local_get(29); f22.op(0x94); f22.f32_const(0.5); f22.op(0x94); f22.op(0x92); f22.local_set(47);

    f22.local_get(5); f22.i32_const(1); f22.op(0x6A); f22.local_set(5);
    f22.br(0);
    f22.end();
    f22.end();

    // --- PASS 2: In-WASM Elastic Agent-to-Agent Collisions + Spark Bursts (up to 600 agents, 2-iter relaxation, aspect-accurate) ---
    f22.local_get(41); f22.f32_const(0.05); f22.op(0x5E);
    f22.if_void();
      // min_dist = max(0.012, col_rad * 2.0) in local 28; min_dist2 in local 30; v_cap = max_spd * 1.25 in local 45
      f22.local_get(44); f22.f32_const(2.0); f22.op(0x94); f22.f32_const(0.012); f22.op(0x97); f22.local_tee(28);
      f22.local_get(28); f22.op(0x94); f22.local_set(30);
      f22.local_get(36); f22.f32_const(1.25); f22.op(0x94); f22.local_set(45);

      // 2 relaxation passes (iter in i32 local 14: 0..2) so dense 600-car clusters resolve cleanly without overlap
      f22.i32_const(0); f22.local_set(14);
      f22.block_void();
      f22.loop_void();
      f22.local_get(14); f22.i32_const(2); f22.op(0x4E); f22.br_if(1); // iter >= 2

      let emit_collision_pair = |f22: &mut Code| {


      // Fast AABB early-exit in isotropic space using hoisted bi.x (15) & bi.y (16)!
      f22.local_get(8); f22.f32_load(0); f22.local_get(15); f22.op(0x93);
      f22.local_get(49); f22.op(0x94); f22.local_tee(25);
      f22.op(0x8B); f22.local_get(28); f22.op(0x5D);
      f22.if_void();
      f22.local_get(8); f22.f32_load(4); f22.local_get(16); f22.op(0x93); f22.local_tee(26);
      f22.op(0x8B); f22.local_get(28); f22.op(0x5D);
      f22.if_void();
      f22.local_get(25); f22.local_get(25); f22.op(0x94);
      f22.local_get(26); f22.local_get(26); f22.op(0x94);
      f22.op(0x92); f22.local_tee(27);

      // if d2 < min_dist2
      f22.local_get(30); f22.op(0x5D);
      f22.if_void();
        // Guard coincident agents (d2 <= 1e-6) so they never stay glued together
        f22.local_get(27); f22.f32_const(0.000001); f22.op(0x5E);
        f22.if_void();
          f22.local_get(27); f22.op(0x91); f22.local_set(29);
          f22.local_get(25); f22.local_get(29); f22.op(0x95); f22.local_set(19);
          f22.local_get(26); f22.local_get(29); f22.op(0x95); f22.local_set(20);
        f22.else_();
          f22.f32_const(0.001); f22.local_set(29);
          f22.f32_const(1.0); f22.local_set(19);
          f22.f32_const(0.0); f22.local_set(20);
        f22.end();
        // overlap = (min_dist - d) * 0.52 in 21 (POSITIVE!)
        f22.local_get(28); f22.local_get(29); f22.op(0x93); f22.f32_const(0.52); f22.op(0x94); f22.local_set(21);

        // Separate positions cleanly apart in NDC space (clamped inside [-wall_x, wall_x] x [-wall_y, wall_y])
        f22.local_get(7);
          f22.local_get(15); f22.local_get(19); f22.local_get(21); f22.op(0x94); f22.local_get(50); f22.op(0x94); f22.op(0x93);
          f22.local_get(51); f22.op(0x8C); f22.op(0x97); f22.local_get(51); f22.op(0x96); f22.local_tee(15);
        f22.f32_store(0);
        f22.local_get(7);
          f22.local_get(16); f22.local_get(20); f22.local_get(21); f22.op(0x94); f22.op(0x93);
          f22.local_get(52); f22.op(0x8C); f22.op(0x97); f22.local_get(52); f22.op(0x96); f22.local_tee(16);
        f22.f32_store(4);
        f22.local_get(8);
          f22.local_get(8); f22.f32_load(0); f22.local_get(19); f22.local_get(21); f22.op(0x94); f22.local_get(50); f22.op(0x94); f22.op(0x92);
          f22.local_get(51); f22.op(0x8C); f22.op(0x97); f22.local_get(51); f22.op(0x96);
        f22.f32_store(0);
        f22.local_get(8);
          f22.local_get(8); f22.f32_load(4); f22.local_get(20); f22.local_get(21); f22.op(0x94); f22.op(0x92);
          f22.local_get(52); f22.op(0x8C); f22.op(0x97); f22.local_get(52); f22.op(0x96);
        f22.f32_store(4);

        // Isotropic velAlongNormal = (vxj - vxi)*aspect*nx + (vyj - vyi)*ny in 22
        f22.local_get(8); f22.f32_load(8);  f22.local_get(7); f22.f32_load(8);  f22.op(0x93); f22.local_get(49); f22.op(0x94); f22.local_get(19); f22.op(0x94);
        f22.local_get(8); f22.f32_load(12); f22.local_get(7); f22.f32_load(12); f22.op(0x93); f22.local_get(20); f22.op(0x94);
        f22.op(0x92); f22.local_tee(22);
        f22.f32_const(0.0); f22.op(0x5D); // approaching
        f22.if_void();
          // jImp = -(1 + bounce) * velAlongNormal * 0.5 in 23
          f22.f32_const(-0.5); f22.f32_const(1.0); f22.local_get(41); f22.op(0x92); f22.op(0x94);
          f22.local_get(22); f22.op(0x94); f22.local_set(23);

          // Apply elastic impulse & clamp post-impulse velocity to [-v_cap, v_cap] to prevent tunneling
          f22.local_get(7);
            f22.local_get(7); f22.f32_load(8); f22.local_get(23); f22.local_get(19); f22.op(0x94); f22.local_get(50); f22.op(0x94); f22.op(0x93);
            f22.local_get(45); f22.op(0x8C); f22.op(0x97); f22.local_get(45); f22.op(0x96);
          f22.f32_store(8);
          f22.local_get(7);
            f22.local_get(7); f22.f32_load(12); f22.local_get(23); f22.local_get(20); f22.op(0x94); f22.op(0x93);
            f22.local_get(45); f22.op(0x8C); f22.op(0x97); f22.local_get(45); f22.op(0x96);
          f22.f32_store(12);
          f22.local_get(8);
            f22.local_get(8); f22.f32_load(8); f22.local_get(23); f22.local_get(19); f22.op(0x94); f22.local_get(50); f22.op(0x94); f22.op(0x92);
            f22.local_get(45); f22.op(0x8C); f22.op(0x97); f22.local_get(45); f22.op(0x96);
          f22.f32_store(8);
          f22.local_get(8);
            f22.local_get(8); f22.f32_load(12); f22.local_get(23); f22.local_get(20); f22.op(0x94); f22.op(0x92);
            f22.local_get(45); f22.op(0x8C); f22.op(0x97); f22.local_get(45); f22.op(0x96);
          f22.f32_store(12);

          f22.local_get(12); f22.i32_const(1); f22.op(0x6A); f22.local_set(12); // collisions++

          // Spawn 2 sparks on firm impacts (iter == 0 && velAlongNormal < -0.22) so 600 cars don't saturate slot 0..95 on grazing touches
          f22.local_get(14); f22.op(0x45); // iter == 0
          f22.if_void();
            f22.local_get(22); f22.f32_const(-0.22); f22.op(0x5D);
            f22.if_void();
              f22.local_get(7); f22.f32_load(0); f22.local_get(8); f22.f32_load(0); f22.op(0x92); f22.f32_const(0.5); f22.op(0x94); f22.local_set(48);
              f22.local_get(7); f22.f32_load(4); f22.local_get(8); f22.f32_load(4); f22.op(0x92); f22.f32_const(0.5); f22.op(0x94); f22.local_set(24);
              f22.spawn_spark(48, 24, 13, 11, 9);
              f22.spawn_spark(48, 24, 13, 11, 9);
            f22.end();
          f22.end();
        f22.end();
      f22.end();
      f22.end();
      f22.end();

      };

      // Guard 16x16 adaptive spatial hash grid on SpatialGrid.antt completeness in both NDC axes:
      // sr = 1 (3x3) if min_dist <= 0.125 && min_dist * inv_aspect <= 0.125, else sr = 2 (5x5) if <= 0.25, else exact fallback.
      f22.local_get(28); f22.f32_const(0.25); f22.op(0x5F);
      f22.local_get(28); f22.local_get(50); f22.op(0x94); f22.f32_const(0.25); f22.op(0x5F);
      f22.op(0x71);
      f22.if_void();
        f22.i32_const(2); f22.local_set(66);
        f22.local_get(28); f22.f32_const(0.125); f22.op(0x5F);
        f22.local_get(28); f22.local_get(50); f22.op(0x94); f22.f32_const(0.125); f22.op(0x5F);
        f22.op(0x71);
        f22.if_void(); f22.i32_const(1); f22.local_set(66); f22.end();

        // SpatialGrid.antt::pass2_iter1_reuse_sound: skip iter 1 rebuild when min_dist <= 0.06 in both axes
        f22.local_get(14); f22.op(0x45); // iter == 0
        f22.local_get(28); f22.f32_const(0.06); f22.op(0x5E); // || min_dist > 0.06
        f22.op(0x72);
        f22.local_get(28); f22.local_get(50); f22.op(0x94); f22.f32_const(0.06); f22.op(0x5E); // || min_dist * inv_aspect > 0.06
        f22.op(0x72);
        f22.if_void();
          f22.local_get(1); f22.local_get(2); f22.i32_const(0); f22.call(25); // build_spatial_grid(dst, count, full=0)
        f22.end();
        // Hoist conservative SIMD128 X-AABB reject margin: 3.0 * min_dist * inv_aspect (covers multi-body in-iter displacement)
        f22.local_get(28); f22.local_get(50); f22.op(0x94); f22.f32_const(3.0); f22.op(0x94);
        f22.f32x4_splat(); f22.local_set(70); // v_safe_dx

        f22.i32_const(0); f22.local_set(5);
        f22.block_void();
        f22.loop_void();
        f22.local_get(5); f22.local_get(2); f22.op(0x4F); f22.br_if(1);
        f22.local_get(1); f22.local_get(5); f22.i32_const(4); f22.op(0x74); f22.op(0x6A); f22.local_tee(7); // bi
        f22.f32_load(0); f22.local_set(15); // xi
        f22.local_get(7); f22.f32_load(4); f22.local_set(16); // yi
        // Cached cell c = boid_cell[i] (0x32800): cxi = c & 15, cyi = c >>> 4
        f22.local_get(5); f22.i32_const(2); f22.op(0x74); f22.i32_load(0x32800); f22.local_tee(60);
        f22.i32_const(4); f22.op(0x76); f22.local_set(61);
        f22.local_get(60); f22.i32_const(15); f22.op(0x71); f22.local_set(60);

        // Query adaptive (2*sr+1) contiguous row strips around bi with SIMD128 idx > i culling
        f22.local_get(61); f22.local_get(66); f22.op(0x6B); f22.local_tee(63);
        f22.i32_const(0); f22.op(0x48); f22.if_void(); f22.i32_const(0); f22.local_set(63); f22.end();
        f22.local_get(61); f22.local_get(66); f22.op(0x6A); f22.local_tee(65);
        f22.i32_const(15); f22.op(0x4A); f22.if_void(); f22.i32_const(15); f22.local_set(65); f22.end();
        f22.local_get(60); f22.local_get(66); f22.op(0x6B); f22.local_tee(62);
        f22.i32_const(0); f22.op(0x48); f22.if_void(); f22.i32_const(0); f22.local_set(62); f22.end();
        f22.local_get(60); f22.local_get(66); f22.op(0x6A); f22.local_tee(64);
        f22.i32_const(15); f22.op(0x4A); f22.if_void(); f22.i32_const(15); f22.local_set(64); f22.end();
        f22.local_get(5); f22.i32x4_splat(); f22.local_set(71); // v_i
        f22.local_get(15); f22.f32x4_splat(); f22.local_set(58); // v_xi

        f22.block_void();
        f22.loop_void();
        f22.local_get(63); f22.local_get(65); f22.op(0x4A); f22.br_if(1);
          f22.local_get(63); f22.i32_const(4); f22.op(0x74); f22.local_get(62); f22.op(0x72);
          f22.i32_const(2); f22.op(0x74); f22.i32_load(0x32000); f22.local_set(6);
          f22.local_get(63); f22.i32_const(4); f22.op(0x74); f22.local_get(64); f22.op(0x72);
          f22.i32_const(2); f22.op(0x74); f22.i32_load(0x32400); f22.local_set(68);

          // SIMD128 4-wide (sorted_idx > v_i) & (|sorted_x - v_xi| < v_safe_dx) filter
          f22.block_void();
          f22.loop_void();
          f22.local_get(6); f22.i32_const(4); f22.op(0x6A); f22.local_get(68); f22.op(0x4A); f22.br_if(1);
            f22.local_get(6); f22.i32_const(2); f22.op(0x74); f22.local_tee(69);
            f22.v128_load_a4(0x35A00); f22.local_get(71); f22.i32x4_gt_s();
            f22.local_get(69); f22.v128_load_a4(0x33200); f22.local_get(58); f22.f32x4_sub();
            f22.f32x4_abs(); f22.local_get(70); f22.f32x4_lt();
            f22.v128_and(); f22.i32x4_bitmask(); f22.local_tee(55);
            f22.if_void();
              f22.i32_const(0); f22.local_set(56);
              f22.block_void();
              f22.loop_void();
              f22.local_get(55); f22.op(0x45); f22.br_if(1);
              f22.local_get(55); f22.i32_const(1); f22.op(0x71);
              f22.if_void();
                f22.local_get(1);
                f22.local_get(69); f22.local_get(56); f22.i32_const(2); f22.op(0x74); f22.op(0x6A); f22.i32_load(0x35A00);
                f22.i32_const(4); f22.op(0x74); f22.op(0x6A); f22.local_set(8); // bj
                emit_collision_pair(&mut f22);
              f22.end();
              f22.local_get(55); f22.i32_const(1); f22.op(0x76); f22.local_set(55);
              f22.local_get(56); f22.i32_const(1); f22.op(0x6A); f22.local_set(56);
              f22.br(0);
              f22.end();
              f22.end();
            f22.end();
            f22.local_get(6); f22.i32_const(4); f22.op(0x6A); f22.local_set(6);
            f22.br(0);
          f22.end();
          f22.end();

          // Linear scalar tail for remaining < 4 elements
          f22.block_void();
          f22.loop_void();
          f22.local_get(6); f22.local_get(68); f22.op(0x4F); f22.br_if(1);
            f22.local_get(6); f22.i32_const(2); f22.op(0x74); f22.i32_load(0x35A00); f22.local_tee(69);
            f22.local_get(5); f22.op(0x4A); // j > i
            f22.if_void();
              f22.local_get(1); f22.local_get(69); f22.i32_const(4); f22.op(0x74); f22.op(0x6A); f22.local_set(8); // bj
              emit_collision_pair(&mut f22);
            f22.end();
            f22.local_get(6); f22.i32_const(1); f22.op(0x6A); f22.local_set(6);
            f22.br(0);
          f22.end();
          f22.end();

          f22.local_get(63); f22.i32_const(1); f22.op(0x6A); f22.local_set(63);
          f22.br(0);
        f22.end();
        f22.end();

        f22.local_get(5); f22.i32_const(1); f22.op(0x6A); f22.local_set(5);
        f22.br(0);
        f22.end();
        f22.end();
      f22.else_();
        // Exact fallback for oversized collision radius or extreme portrait aspect ratios
        f22.i32_const(0); f22.local_set(5);
        f22.block_void();
        f22.loop_void();
        f22.local_get(5); f22.local_get(2); f22.op(0x4F); f22.br_if(1);
        f22.local_get(1); f22.local_get(5); f22.i32_const(4); f22.op(0x74); f22.op(0x6A); f22.local_tee(7); // bi
        f22.f32_load(0); f22.local_set(15);
        f22.local_get(7); f22.f32_load(4); f22.local_set(16);
        f22.local_get(5); f22.i32_const(1); f22.op(0x6A); f22.local_set(6); // j = i + 1
        f22.block_void();
        f22.loop_void();
        f22.local_get(6); f22.local_get(2); f22.op(0x4F); f22.br_if(1);
        f22.local_get(1); f22.local_get(6); f22.i32_const(4); f22.op(0x74); f22.op(0x6A); f22.local_set(8); // bj
        emit_collision_pair(&mut f22);
        f22.local_get(6); f22.i32_const(1); f22.op(0x6A); f22.local_set(6);
        f22.br(0);
        f22.end();
        f22.end();
        f22.local_get(5); f22.i32_const(1); f22.op(0x6A); f22.local_set(5);
        f22.br(0);
        f22.end();
        f22.end();
      f22.end();

      f22.local_get(14); f22.i32_const(1); f22.op(0x6A); f22.local_set(14);
      f22.br(0);
      f22.end();
      f22.end();
    f22.end();

    // --- PASS 3: In-WASM GPU Spark Particle Integrator (swap-remove dead sparks) ---
    f22.i32_const(0); f22.local_set(5);
    f22.block_void();
    f22.loop_void();
    f22.local_get(5); f22.local_get(13); f22.op(0x4E); f22.br_if(1); // i >= spark_cnt
    // pi = 0x30000 + (i << 4); pj = 0x30800 + (i << 3)
    f22.i32_const(0x30000); f22.local_get(5); f22.i32_const(4); f22.op(0x74); f22.op(0x6A); f22.local_set(7);
    f22.i32_const(0x30800); f22.local_get(5); f22.i32_const(3); f22.op(0x74); f22.op(0x6A); f22.local_set(8);
    // life -= dt * 3.1
    f22.local_get(7); f22.f32_load(8); f22.local_get(4); f22.f32_const(3.1); f22.op(0x94); f22.op(0x93); f22.local_tee(29);
    f22.f32_const(0.0); f22.op(0x5F); // life <= 0 -> swap-remove last
    f22.if_void();
      f22.local_get(13); f22.i32_const(1); f22.op(0x6B); f22.local_tee(13);
      f22.local_get(5); f22.op(0x47); // last != i
      f22.if_void();
        // copy last GPU spark [16B] & VEL [8B] into slot i
        f22.i32_const(0x30000); f22.local_get(13); f22.i32_const(4); f22.op(0x74); f22.op(0x6A); f22.local_set(9);
        f22.local_get(7); f22.local_get(9); f22.f32_load(0);  f22.f32_store(0);
        f22.local_get(7); f22.local_get(9); f22.f32_load(4);  f22.f32_store(4);
        f22.local_get(7); f22.local_get(9); f22.f32_load(8);  f22.f32_store(8);
        f22.local_get(7); f22.local_get(9); f22.f32_load(12); f22.f32_store(12);
        f22.i32_const(0x30800); f22.local_get(13); f22.i32_const(3); f22.op(0x74); f22.op(0x6A); f22.local_set(9);
        f22.local_get(8); f22.local_get(9); f22.f32_load(0); f22.f32_store(0);
        f22.local_get(8); f22.local_get(9); f22.f32_load(4); f22.f32_store(4);
      f22.end();
    f22.else_();
      // Integrate spark position & damp velocity
      f22.local_get(7); f22.local_get(7); f22.f32_load(0); f22.local_get(8); f22.f32_load(0); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.f32_store(0);
      f22.local_get(7); f22.local_get(7); f22.f32_load(4); f22.local_get(8); f22.f32_load(4); f22.local_get(4); f22.op(0x94); f22.op(0x92); f22.f32_store(4);
      f22.local_get(7); f22.local_get(29); f22.f32_store(8);
      f22.local_get(8); f22.local_get(8); f22.f32_load(0); f22.f32_const(0.92); f22.op(0x94); f22.f32_store(0);
      f22.local_get(8); f22.local_get(8); f22.f32_load(4); f22.f32_const(0.92); f22.op(0x94); f22.f32_store(4);
      f22.local_get(5); f22.i32_const(1); f22.op(0x6A); f22.local_set(5);
    f22.end();
    f22.br(0);
    f22.end();
    f22.end();

    // --- PASS 4: Write Live Telemetry to PTR_TELEMETRY (0x0680) ---
    f22.i32_const(0x0680); f22.local_get(10); f22.i32_store(0);  // total_neighbors
    f22.i32_const(0x0680); f22.local_get(12); f22.i32_store(4);  // total_collisions
    f22.i32_const(0x0680); f22.local_get(46); f22.local_get(2); f22.op(0xB2); f22.f32_const(1.0); f22.op(0x97); f22.op(0x95); f22.f32_store(8); // avg_speed
    f22.i32_const(0x0680); f22.local_get(47); f22.f32_store(12); // kinetic_energy
    f22.i32_const(0x0680); f22.local_get(13); f22.i32_store(16); // active_sparks
    f22.i32_const(0x0680); f22.local_get(11); f22.i32_store(20); // rng_state

    f22.local_get(10);

    // Func 23: seed_boids(dst_a: i32, dst_b: i32, count: i32, seed: i32) -> ()
    // Seeds `count` agents directly in SharedArrayBuffer using WASM xorshift32 + bulk memory.copy,
    // and resets collision & spark counters in PTR_TELEMETRY (0x0680).
    // Extra i32 locals (4..=6): 4=i, 5=ptr, 6=rng
    // Extra f32 locals (7..=10): 7=px, 8=py, 9=vx, 10=vy
    let mut f23 = Code::default();
    // Clamp count (local 2) to [0, 600] inside WASM to guarantee SAB memory bounds
    f23.local_get(2); f23.i32_const(0); f23.op(0x48);
    f23.if_void(); f23.i32_const(0); f23.local_set(2); f23.end();
    f23.local_get(2); f23.i32_const(600); f23.op(0x4A);
    f23.if_void(); f23.i32_const(600); f23.local_set(2); f23.end();
    f23.local_get(3); f23.i32_const(1); f23.op(0x72); f23.local_set(6); // rng = seed | 1
    f23.i32_const(0); f23.local_set(4); // i = 0
    f23.block_void();
    f23.loop_void();
    f23.local_get(4); f23.local_get(2); f23.op(0x4F); f23.br_if(1);
    f23.local_get(0); f23.local_get(4); f23.i32_const(4); f23.op(0x74); f23.op(0x6A); f23.local_set(5);
    f23.rand_signed_f32(6); f23.f32_const(0.76); f23.op(0x94); f23.local_set(7);
    f23.rand_signed_f32(6); f23.f32_const(0.76); f23.op(0x94); f23.local_set(8);
    f23.rand_signed_f32(6); f23.f32_const(0.72); f23.op(0x94); f23.local_set(9);
    f23.rand_signed_f32(6); f23.f32_const(0.72); f23.op(0x94); f23.local_set(10);
    f23.local_get(5); f23.local_get(7);  f23.f32_store(0);
    f23.local_get(5); f23.local_get(8);  f23.f32_store(4);
    f23.local_get(5); f23.local_get(9);  f23.f32_store(8);
    f23.local_get(5); f23.local_get(10); f23.f32_store(12);
    f23.local_get(4); f23.i32_const(1); f23.op(0x6A); f23.local_set(4);
    f23.br(0);
    f23.end();
    f23.end();
    // Bulk memory.copy dst_a -> dst_b (count << 4 bytes)
    f23.local_get(1); f23.local_get(0); f23.local_get(2); f23.i32_const(4); f23.op(0x74); f23.memory_copy();
    // Reset PTR_TELEMETRY collisions & sparks, save rng_state
    f23.i32_const(0x0680); f23.i32_const(0); f23.i32_store(4);
    f23.i32_const(0x0680); f23.i32_const(0); f23.i32_store(16);
    f23.i32_const(0x0680); f23.local_get(6); f23.i32_store(20);

    // Func 24: step_page_curl(state: i32, target_dx: f32, target_dy: f32, drag_mode: f32, dt: f32) -> ()
    // True 2D arbitrary-angle spring-mass paper/cloth corner solver in SharedArrayBuffer
    // (works identically for both top-right `0x0700` and top-left `0x0740` corners!):
    //   +0  tip_dx,   +4  tip_dy   (inward 2D corner tip displacement in [0.06, 0.98])
    //   +8  tip_vx,   +12 tip_vy   (2D spring velocity)
    //   +16 curl_a,   +20 curl_av  (cloth edge-flex mode A)
    //   +24 curl_b,   +28 curl_bv  (cloth edge-flex mode B)
    //   +32 shadow_lift, +36 sheen_pos, +40 sim_t, +44 initialized
    // Extra f32 locals (13): 5=dx, 6=dy, 7=vx, 8=vy, 9=ca, 10=cav, 11=cb, 12=cbv,
    //                        13=sim_t, 14=tmp, 15=breeze, 16=k_spr, 17=c_dmp
    let mut f24 = Code::default();
    // NaN-safe & negative-safe dt clamp to [0.0, 0.033] (PhysicsBounds.antt::max_curl_dt_us)
    f24.local_get(4); f24.f32_const(0.0); f24.op(0x60); f24.op(0x45); // !(dt >= 0.0) catches NaN & < 0
    f24.if_void(); f24.f32_const(0.0); f24.local_set(4); f24.end();
    f24.local_get(4); f24.f32_const(0.033); f24.op(0x5E); // dt > 0.033
    f24.if_void(); f24.f32_const(0.033); f24.local_set(4); f24.end();

    // Auto-initialize cleanly at rest target on first call
    f24.local_get(0); f24.f32_load(44); f24.f32_const(0.5); f24.op(0x5D);
    f24.if_void();
    {
        f24.local_get(0); f24.local_get(1); f24.f32_store(0);
        f24.local_get(0); f24.local_get(2); f24.f32_store(4);
        f24.local_get(0); f24.f32_const(0.0); f24.f32_store(8);
        f24.local_get(0); f24.f32_const(0.0); f24.f32_store(12);
        f24.local_get(0); f24.f32_const(0.0); f24.f32_store(16);
        f24.local_get(0); f24.f32_const(0.0); f24.f32_store(20);
        f24.local_get(0); f24.f32_const(0.0); f24.f32_store(24);
        f24.local_get(0); f24.f32_const(0.0); f24.f32_store(28);
        f24.local_get(0); f24.f32_const(0.0); f24.f32_store(40);
        f24.local_get(0); f24.f32_const(1.0); f24.f32_store(44);
    }
    f24.end();

    // Load state into locals
    f24.local_get(0); f24.f32_load(0); f24.local_set(5);
    f24.local_get(0); f24.f32_load(4); f24.local_set(6);
    f24.local_get(0); f24.f32_load(8); f24.local_set(7);
    f24.local_get(0); f24.f32_load(12); f24.local_set(8);
    f24.local_get(0); f24.f32_load(16); f24.local_set(9);
    f24.local_get(0); f24.f32_load(20); f24.local_set(10);
    f24.local_get(0); f24.f32_load(24); f24.local_set(11);
    f24.local_get(0); f24.f32_load(28); f24.local_set(12);
    f24.local_get(0); f24.f32_load(40); f24.local_get(4); f24.op(0x92); f24.local_set(13);

    // Subtle organic paper micro-breeze (muted when actively dragging so corner stays locked under finger!)
    f24.local_get(13); f24.f32_const(1.8); f24.op(0x94); f24.fast_sin_f32(14); f24.f32_const(0.0014); f24.op(0x94);
    f24.local_get(13); f24.f32_const(4.1); f24.op(0x94); f24.fast_sin_f32(14); f24.f32_const(0.0006); f24.op(0x94);
    f24.op(0x92);
    f24.f32_const(1.0); f24.local_get(3); f24.op(0x93); // * (1.0 - drag_mode)
    f24.op(0x94);
    f24.local_set(15);

    // Spring stiffness & damping: taut finger-locked when drag_mode=1 (k=480, c=36), organic snap when idle (k=145, c=14)
    f24.f32_const(145.0); f24.local_get(3); f24.f32_const(335.0); f24.op(0x94); f24.op(0x92); f24.local_set(16);
    f24.f32_const(14.0);  f24.local_get(3); f24.f32_const(22.0);  f24.op(0x94); f24.op(0x92); f24.local_set(17);

    // Integrate 2D tip X spring-damper
    f24.local_get(1); f24.local_get(15); f24.op(0x92); f24.local_get(5); f24.op(0x93);
    f24.local_get(16); f24.op(0x94);
    f24.local_get(7); f24.local_get(17); f24.op(0x94); f24.op(0x93);
    f24.local_get(4); f24.op(0x94); f24.local_get(7); f24.op(0x92); f24.local_set(7);
    f24.local_get(5); f24.local_get(7); f24.local_get(4); f24.op(0x94); f24.op(0x92);
    f24.f32_const(0.01); f24.op(0x97); f24.f32_const(4.0); f24.op(0x96); f24.local_set(5);

    // Integrate 2D tip Y spring-damper
    f24.local_get(2); f24.local_get(15); f24.op(0x93); f24.local_get(6); f24.op(0x93);
    f24.local_get(16); f24.op(0x94);
    f24.local_get(8); f24.local_get(17); f24.op(0x94); f24.op(0x93);
    f24.local_get(4); f24.op(0x94); f24.local_get(8); f24.op(0x92); f24.local_set(8);
    f24.local_get(6); f24.local_get(8); f24.local_get(4); f24.op(0x94); f24.op(0x92);
    f24.f32_const(0.01); f24.op(0x97); f24.f32_const(4.0); f24.op(0x96); f24.local_set(6);

    // Cloth edge-flex mode A (driven by tip velocity + breeze)
    f24.local_get(7); f24.f32_const(0.055); f24.op(0x94);
    f24.local_get(15); f24.f32_const(2.5); f24.op(0x94); f24.op(0x92);
    f24.local_get(9); f24.op(0x93); f24.f32_const(115.0); f24.op(0x94);
    f24.local_get(10); f24.f32_const(10.0); f24.op(0x94); f24.op(0x93);
    f24.local_get(4); f24.op(0x94); f24.local_get(10); f24.op(0x92); f24.local_set(10);
    f24.local_get(9); f24.local_get(10); f24.local_get(4); f24.op(0x94); f24.op(0x92); f24.local_set(9);

    // Cloth edge-flex mode B (driven by tip velocity Y - breeze)
    f24.local_get(8); f24.f32_const(0.055); f24.op(0x94);
    f24.local_get(15); f24.f32_const(2.0); f24.op(0x94); f24.op(0x93);
    f24.local_get(11); f24.op(0x93); f24.f32_const(115.0); f24.op(0x94);
    f24.local_get(12); f24.f32_const(10.0); f24.op(0x94); f24.op(0x93);
    f24.local_get(4); f24.op(0x94); f24.local_get(12); f24.op(0x92); f24.local_set(12);
    f24.local_get(11); f24.local_get(12); f24.local_get(4); f24.op(0x94); f24.op(0x92); f24.local_set(11);

    // Write state back to SharedArrayBuffer
    f24.local_get(0); f24.local_get(5); f24.f32_store(0);
    f24.local_get(0); f24.local_get(6); f24.f32_store(4);
    f24.local_get(0); f24.local_get(7); f24.f32_store(8);
    f24.local_get(0); f24.local_get(8); f24.f32_store(12);
    f24.local_get(0); f24.local_get(9); f24.f32_store(16);
    f24.local_get(0); f24.local_get(10); f24.f32_store(20);
    f24.local_get(0); f24.local_get(11); f24.f32_store(24);
    f24.local_get(0); f24.local_get(12); f24.f32_store(28);
    // shadow_lift = 0.30 + (dx + dy) * 0.65
    f24.local_get(0);
    f24.f32_const(0.30); f24.local_get(5); f24.local_get(6); f24.op(0x92); f24.f32_const(0.65); f24.op(0x94); f24.op(0x92);
    f24.f32_store(32);
    // sheen_pos = 0.46 + (ca - cb) * 0.85
    f24.local_get(0);
    f24.f32_const(0.46); f24.local_get(9); f24.local_get(11); f24.op(0x93); f24.f32_const(0.85); f24.op(0x94); f24.op(0x92);
    f24.f32_store(36);
    f24.local_get(0); f24.local_get(13); f24.f32_store(40);

    // Func 25: seed_bumper_course(mag_ptr: i32) -> count: i32
    // Writes the 27-magnet tilted-oval Bumper Cars racetrack (9 diagonal Repel spine +
    // 18 stadium Attract magnets with 1 corner-transition magnet removed on each end per side
    // to create 4 symmetric instability gaps where cars drift wide & collide) into SAB 0x4000.
    let mut f25 = Code::default();
    let c = std::f32::consts::FRAC_1_SQRT_2;
    let to_xy = |s: f32, n: f32| -> (f32, f32) {
        ((s * c + n * c).clamp(-0.92, 0.92), (-s * c + n * c).clamp(-0.92, 0.92))
    };
    let mut course_mags: Vec<(f32, f32, f32, f32)> = Vec::with_capacity(27);
    // 9-node diagonal Repel (-) divider spine
    for i in 0..9 {
        let s = -0.56 + (i as f32 / 8.0) * 1.12;
        let (x, y) = to_xy(s, 0.0);
        course_mags.push((x, y, -1.75, 0.42));
    }
    // Stadium Attract (+) straights with end nodes (i=0 and i=5) omitted on both sides -> 4 instability gaps
    let half_l = 0.50_f32;
    let rad = 0.44_f32;
    for i in 1..5 {
        let s = -half_l + (i as f32 / 5.0) * (half_l * 2.0);
        let (tx, ty) = to_xy(s, rad);
        let (bx, by) = to_xy(s, -rad);
        course_mags.push((tx, ty, 1.35, 0.42));
        course_mags.push((bx, by, 1.35, 0.42));
    }
    // Full 5-node Attract (+) hairpins on both ends (10 nodes)
    for i in 0..5 {
        let ang = (-60.0_f32 + (i as f32 / 4.0) * 120.0).to_radians();
        let (rx, ry) = to_xy(half_l + rad * ang.cos(), rad * ang.sin());
        let (lx, ly) = to_xy(-half_l - rad * ang.cos(), rad * ang.sin());
        course_mags.push((rx, ry, 1.35, 0.42));
        course_mags.push((lx, ly, 1.35, 0.42));
    }
    for (idx, (mx, my, mstr, mrad)) in course_mags.iter().enumerate() {
        let off = (idx as u64) * 16;
        f25.local_get(0); f25.f32_const(*mx);   f25.f32_store(off);
        f25.local_get(0); f25.f32_const(*my);   f25.f32_store(off + 4);
        f25.local_get(0); f25.f32_const(*mstr); f25.f32_store(off + 8);
        f25.local_get(0); f25.f32_const(*mrad); f25.f32_store(off + 12);
    }
    f25.i32_const(course_mags.len() as i32);

    // Func 24 (internal): cell_coord(v: f32) -> i32 = clamp(trunc_sat_s((v + 1.0) * 8.0), 0, 15)
    let mut f26 = Code::default();
    f26.local_get(0); f26.f32_const(1.0); f26.op(0x92); f26.f32_const(8.0); f26.op(0x94);
    f26.op(0xFC); f26.op(0x00); f26.local_tee(1);
    f26.i32_const(0); f26.op(0x48); f26.if_void(); f26.i32_const(0); f26.local_set(1); f26.end();
    f26.local_get(1); f26.i32_const(15); f26.op(0x4A); f26.if_void(); f26.i32_const(15); f26.local_set(1); f26.end();
    f26.local_get(1);

    // Func 25 (internal): build_spatial_grid(base: i32, count: i32, copy_full: i32) -> () [16x16 Row-Contiguous SoA]
    // Params: 0=base, 1=count, 2=copy_full (1=full SoA for Pass 1, 0=slim sorted_x+sorted_idx for Pass 2)
    // Locals: 3=j, 4=pj, 5=c, 6=run, 7=pos, 8=c_byte, 9=p_byte
    let mut f27 = Code::default();
    // 1. Zero cell_end[0..256] (0x32400, 1024 B)
    f27.i32_const(0x32400); f27.i32_const(0); f27.i32_const(1024);
    f27.op(0xFC); uleb32(11, &mut f27.b); f27.b.push(0x00);
    // 2. Count per cell & cache boid_cell[j] at 0x32800
    f27.i32_const(0); f27.local_set(3);
    f27.block_void();
    f27.loop_void();
      f27.local_get(3); f27.local_get(1); f27.op(0x4F); f27.br_if(1);
      f27.local_get(0); f27.local_get(3); f27.i32_const(4); f27.op(0x74); f27.op(0x6A); f27.local_tee(4);
      f27.f32_load(4); f27.call(24); f27.i32_const(4); f27.op(0x74);
      f27.local_get(4); f27.f32_load(0); f27.call(24); f27.op(0x72); f27.local_set(5); // c = (cy<<4)|cx
      f27.local_get(3); f27.i32_const(2); f27.op(0x74); f27.local_get(5); f27.i32_store(0x32800);
      f27.local_get(5); f27.i32_const(2); f27.op(0x74); f27.local_tee(8);
      f27.local_get(8); f27.i32_load(0x32400); f27.i32_const(1); f27.op(0x6A); f27.i32_store(0x32400);
      f27.local_get(3); f27.i32_const(1); f27.op(0x6A); f27.local_set(3);
      f27.br(0);
    f27.end();
    f27.end();
    // 3. Prefix sum c = 0..256 -> cell_start[c] = run, cell_end[c] = run (write cursor)
    f27.i32_const(0); f27.local_set(5);
    f27.i32_const(0); f27.local_set(6); // run = 0
    f27.block_void();
    f27.loop_void();
      f27.local_get(5); f27.i32_const(256); f27.op(0x4F); f27.br_if(1);
      f27.local_get(5); f27.i32_const(2); f27.op(0x74); f27.local_tee(8);
      f27.local_get(6); f27.i32_store(0x32000); // cell_start[c] = run
      f27.local_get(8); f27.i32_load(0x32400); f27.local_set(7); // cnt = cell_end[c]
      f27.local_get(8); f27.local_get(6); f27.i32_store(0x32400); // cell_end[c] = run
      f27.local_get(6); f27.local_get(7); f27.op(0x6A); f27.local_set(6); // run += cnt
      f27.local_get(5); f27.i32_const(1); f27.op(0x6A); f27.local_set(5);
      f27.br(0);
    f27.end();
    f27.end();
    // 4. Scatter j = 0..count into contiguous SoA buffers (full vs slim Pass-2 mode)
    f27.i32_const(0); f27.local_set(3);
    f27.local_get(2);
    f27.if_void();
      // Full SoA scatter (Pass 1: sorted_x/y/vx/vy/idx)
      f27.block_void();
      f27.loop_void();
        f27.local_get(3); f27.local_get(1); f27.op(0x4F); f27.br_if(1);
        f27.local_get(3); f27.i32_const(2); f27.op(0x74); f27.i32_load(0x32800);
        f27.i32_const(2); f27.op(0x74); f27.local_tee(8);
        f27.local_get(8); f27.i32_load(0x32400); f27.local_tee(7);
        f27.i32_const(1); f27.op(0x6A); f27.i32_store(0x32400);
        f27.local_get(7); f27.i32_const(2); f27.op(0x74); f27.local_set(9);
        f27.local_get(0); f27.local_get(3); f27.i32_const(4); f27.op(0x74); f27.op(0x6A); f27.local_set(4);
        f27.local_get(9); f27.local_get(4); f27.f32_load(0);  f27.f32_store(0x33200);
        f27.local_get(9); f27.local_get(4); f27.f32_load(4);  f27.f32_store(0x33C00);
        f27.local_get(9); f27.local_get(4); f27.f32_load(8);  f27.f32_store(0x34600);
        f27.local_get(9); f27.local_get(4); f27.f32_load(12); f27.f32_store(0x35000);
        f27.local_get(9); f27.local_get(3); f27.i32_store(0x35A00);
        f27.local_get(3); f27.i32_const(1); f27.op(0x6A); f27.local_set(3);
        f27.br(0);
      f27.end();
      f27.end();
    f27.else_();
      // Slim SoA scatter (Pass 2: sorted_x + sorted_idx only -> 60% less memory traffic)
      f27.block_void();
      f27.loop_void();
        f27.local_get(3); f27.local_get(1); f27.op(0x4F); f27.br_if(1);
        f27.local_get(3); f27.i32_const(2); f27.op(0x74); f27.i32_load(0x32800);
        f27.i32_const(2); f27.op(0x74); f27.local_tee(8);
        f27.local_get(8); f27.i32_load(0x32400); f27.local_tee(7);
        f27.i32_const(1); f27.op(0x6A); f27.i32_store(0x32400);
        f27.local_get(7); f27.i32_const(2); f27.op(0x74); f27.local_set(9);
        f27.local_get(9); f27.local_get(0); f27.local_get(3); f27.i32_const(4); f27.op(0x74); f27.op(0x6A); f27.f32_load(0); f27.f32_store(0x33200);
        f27.local_get(9); f27.local_get(3); f27.i32_store(0x35A00);
        f27.local_get(3); f27.i32_const(1); f27.op(0x6A); f27.local_set(3);
        f27.br(0);
      f27.end();
      f27.end();
    f27.end();

    let bodies: Vec<(Vec<(u32, ValType)>, Code)> = vec![
        (vec![], f5),
        (vec![], f6),
        (vec![], f7),
        (vec![(1, ValType::I32)], f8),
        (vec![], f9),
        (vec![], f10),
        (vec![], f11),
        (vec![], f12),
        (vec![], f13),
        (vec![], f14),
        (vec![], f15),
        (vec![], f16),
        (vec![], f17),
        (vec![(3, ValType::I32)], f18),
        (vec![], f19),
        (vec![(10, ValType::I32), (40, ValType::F32), (2, ValType::I32), (3, ValType::V128), (7, ValType::I32), (1, ValType::V128), (2, ValType::I32), (3, ValType::V128), (1, ValType::I32), (6, ValType::V128)], f22),
        (vec![(3, ValType::I32), (4, ValType::F32)], f23),
        (vec![(13, ValType::F32)], f24),
        (vec![], f25),
        (vec![(1, ValType::I32)], f26),
        (vec![(7, ValType::I32)], f27),
    ];
    let mut s10 = Vec::new();
    uleb32(bodies.len() as u32, &mut s10);
    let mut body = Vec::with_capacity(256);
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

    // Section 11: Data (5 passive segments)
    let mut s11 = Vec::new();
    uleb32(segs.len() as u32, &mut s11);
    for (_, bytes) in &segs {
        s11.push(0x01); // passive segment
        uleb32(bytes.len() as u32, &mut s11);
        s11.extend_from_slice(bytes);
    }
    section(11, &s11, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rattle_wasm_verifier::{wasm_opt, WasmTarget};
    use std::process::Command;

    #[test]
    fn test_e2e_dom_showcase_full_pipeline() {
        let wasm = emit_dom_showcase_module();
        std::fs::write("/tmp/rattle_dom_showcase.wasm", &wasm).unwrap();

        let runtime_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugins/wasm-backend/runtime/dom_runtime.mjs");

        let js = format!(
            r#"
import fs from 'fs';
import {{ pathToFileURL }} from 'url';
const {{ HeadlessDocument, RattleDomRuntime }} = await import(pathToFileURL({runtime:?}).href);

const bytes = fs.readFileSync('/tmp/rattle_dom_showcase.wasm');
const mod = new WebAssembly.Module(bytes);
const memory = new WebAssembly.Memory({{ initial: 4, maximum: 64, shared: true }});
const doc = new HeadlessDocument();
const runtime = new RattleDomRuntime(doc, doc.root, memory);

const mainInst = new WebAssembly.Instance(mod, runtime.imports());
const workerInst = new WebAssembly.Instance(mod, runtime.imports());

// 1. Disjoint per-thread shadow stacks + zero-leak early return
mainInst.exports.__rattle_set_stack_pointer(0x20000);
workerInst.exports.__rattle_set_stack_pointer(0x30000);
if (mainInst.exports.early_return_storage(1) !== 77) throw new Error('early return val');
if (mainInst.exports.__rattle_get_stack_pointer() !== 0x20000) throw new Error('stack leak');

// 2. Passive data init (Section 12 DataCount + memory.init + data.drop)
mainInst.exports.__rattle_init_memory();
if (new DataView(memory.buffer).getUint32(0x2FC0, true) !== 0xDEADBEEF) throw new Error('canary');

// 3. Direct Section 2 DOM host imports reading UTF-8 slices from SharedArrayBuffer
const cardHandle = mainInst.exports.mount_dom_card(0);
const card = doc.root.children[0];
if (!card || card.tagName !== 'ARTICLE') throw new Error('DOM create_element/append_child failed');
if (card.attributes['data-rattle'] !== 'wasm-sab-ok') throw new Error('DOM set_attr_utf8 failed');
if (card.textContent !== 'Rattle WASM -> Zero-Copy DOM Mounted') throw new Error('DOM set_text_utf8 failed: ' + card.textContent);

// 4. Table + Element + call_indirect
if (mainInst.exports.dispatch_indirect(7, 1) !== 17) throw new Error('call_indirect 1');
if (mainInst.exports.dispatch_indirect(7, 2) !== 21) throw new Error('call_indirect 2');

// 5. Dense O(1) br_table + f64 clamp + SIMD128 bitselect + Bulk + popcnt
if (mainInst.exports.decode_dom_opcode(2) !== 300 || mainInst.exports.decode_dom_opcode(99) !== -1) throw new Error('br_table');
if (mainInst.exports.clamp_layout_f64(15.5, 0.0, 10.0) !== 10.0) throw new Error('f64 clamp');
const u32 = new Uint32Array(memory.buffer, 0x0400, 16);
for (let i = 0; i < 4; i++) {{ u32[4+i]=0xAAAA_AAAA; u32[8+i]=0x5555_5555; u32[12+i]=0xFFFF_0000; }}
mainInst.exports.simd_bitselect_mem(0x0400, 0x0410, 0x0420, 0x0430);
if (u32[0] !== 0xAAAA_5555) throw new Error('simd bitselect');
mainInst.exports.bulk_fill_and_copy(0x1200, 0x1000, 64);
if (new Uint8Array(memory.buffer, 0x1200, 1)[0] !== 0x5A) throw new Error('bulk');
if (mainInst.exports.bitplane_popcnt(0xF0F0_0F0F_AAAA_5555n) !== 32n) throw new Error('popcnt');

// 6. Edge-Triggered Atomic SAB Signal + Atomics.waitAsync + DOM Ring Flush
const wakePromise = runtime.awaitSignal(0x0000);
const ver = workerInst.exports.signal_commit(0x0000, 0x0040, 37);
const wake = await wakePromise;
if (ver !== 1 || wake.version !== 1 || wake.dirtyL0 !== 2) throw new Error('doorbell');

const nextText = new TextEncoder().encode('Updated via SAB Ring');
new Uint8Array(memory.buffer, 0x1400, nextText.length).set(nextText);
const dv = new DataView(memory.buffer, 0x0800, 16);
dv.setUint32(0, 0, true);
dv.setUint32(4, cardHandle, true);
dv.setUint32(8, 0x1400, true);
dv.setUint32(12, nextText.length, true);
const applied = mainInst.exports.flush_dom_ring(0x0800, 1);
if (applied !== 1 || card.textContent !== 'Updated via SAB Ring') throw new Error('ring flush failed');

console.log('RATTLE_E2E_DOM_SHOWCASE_OK', bytes.length);
"#,
            runtime = runtime_path.to_str().unwrap()
        );

        let res = Command::new("node")
            .arg("--input-type=module")
            .arg("-e")
            .arg(&js)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&res.stdout);
        let stderr = String::from_utf8_lossy(&res.stderr);
        assert!(res.status.success(), "E2E DOM showcase failed:\n{stdout}\n{stderr}");
        assert!(stdout.contains("RATTLE_E2E_DOM_SHOWCASE_OK"));
    }

    #[test]
    fn test_e2e_bumper_course_bounds_and_dom_ring_opcodes() {
        let wasm = emit_dom_showcase_module();
        std::fs::write("/tmp/rattle_dom_showcase_audit.wasm", &wasm).unwrap();
        let runtime_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugins/wasm-backend/runtime/dom_runtime.mjs");

        let js = format!(
            r#"
import fs from 'fs';
import {{ pathToFileURL }} from 'url';
const {{ HeadlessDocument, RattleDomRuntime }} = await import(pathToFileURL({runtime:?}).href);
const bytes = fs.readFileSync('/tmp/rattle_dom_showcase_audit.wasm');
const mod = new WebAssembly.Module(bytes);
const memory = new WebAssembly.Memory({{ initial: 8, maximum: 64, shared: true }});
const doc = new HeadlessDocument();
const runtime = new RattleDomRuntime(doc, doc.root, memory);
const inst = new WebAssembly.Instance(mod, runtime.imports());

// 1. Verify seed_bumper_course writes 27 in-bounds magnets (18 Attract + 9 Repel)
const mCount = inst.exports.seed_bumper_course(0x4000);
if (mCount !== 27) throw new Error('expected 27 magnets, got ' + mCount);
const mags = new Float32Array(memory.buffer, 0x4000, mCount * 4);
let pos = 0, neg = 0;
for (let i = 0; i < mCount; i++) {{
  const mx = mags[i * 4], my = mags[i * 4 + 1], ms = mags[i * 4 + 2], mr = mags[i * 4 + 3];
  if (Math.abs(mx) > 0.93 || Math.abs(my) > 0.93 || mr <= 0) {{
    throw new Error('magnet out of bounds at ' + i + ': ' + [mx, my, ms, mr]);
  }}
  if (ms > 0) pos++; else if (ms < 0) neg++;
}}
if (pos !== 18 || neg !== 9) throw new Error(`expected 18+/9-, got ${{pos}}+/ ${{neg}}-`);

// 2. Verify WASM-side bounds clamping on seed_boids & step_boids_flock (count=999 -> clamped to 600)
const sentinelOff = 0x10000 + 600 * 16;
const dvMem = new DataView(memory.buffer);
dvMem.setUint32(sentinelOff, 0xCAFEBABE, true);
inst.exports.seed_boids(0x10000, 0x20000, 999, 77);
if (dvMem.getUint32(sentinelOff, true) !== 0xCAFEBABE) {{
  throw new Error('seed_boids overran 600-agent SAB boundary!');
}}
const params = new Float32Array(memory.buffer, 0x0600, 24);
params[5] = 1.5; params[16] = 27; params[17] = 1.5; params[20] = 1.0;
inst.exports.step_boids_flock(0x10000, 0x20000, 999, 0x0600, 0.016);
if (dvMem.getUint32(sentinelOff, true) !== 0xCAFEBABE) {{
  throw new Error('step_boids_flock overran 600-agent SAB boundary!');
}}

// 3. Verify all 4 DOM ring opcodes (SET_TEXT, SET_ATTR, SET_STYLE_F64, APPEND_CHILD) + handle recycling
const enc = new TextEncoder();
const writeStr = (off, str) => {{
  const b = enc.encode(str);
  new Uint8Array(memory.buffer, off, b.length).set(b);
  return b.length;
}};
const parentH = runtime.imports().dom.create_element(0x1800, writeStr(0x1800, 'section'));
const childH = runtime.imports().dom.create_element(0x1810, writeStr(0x1810, 'span'));
const txtLen = writeStr(0x1820, 'Hello Rattle');
const kLen = writeStr(0x1840, 'data-mode');
const vLen = writeStr(0x1840 + kLen, 'turbo');
const propLen = writeStr(0x1860, 'opacity');
dvMem.setFloat64(0x1880, 0.75, true);

const ring = new DataView(memory.buffer, 0x0800, 4 * 16);
// op 0: SET_TEXT on childH
ring.setUint32(0, 0, true); ring.setUint32(4, childH, true); ring.setUint32(8, 0x1820, true); ring.setUint32(12, txtLen, true);
// op 1: SET_ATTR on childH
ring.setUint32(16, 1, true); ring.setUint32(20, childH, true); ring.setUint32(24, 0x1840, true); ring.setUint32(28, (kLen << 16) | vLen, true);
// op 2: SET_STYLE_F64 on childH
ring.setUint32(32, 2, true); ring.setUint32(36, childH, true); ring.setUint32(40, 0x1860, true); ring.setUint32(44, (propLen << 16) | 0x1880, true);
// op 3: APPEND_CHILD (parentH <- childH)
ring.setUint32(48, 3, true); ring.setUint32(52, parentH, true); ring.setUint32(56, childH, true); ring.setUint32(60, 0, true);

const applied = inst.exports.flush_dom_ring(0x0800, 4);
const childEl = runtime.handles[childH];
const parentEl = runtime.handles[parentH];
if (applied !== 4 || childEl.textContent !== 'Hello Rattle' || childEl.attributes['data-mode'] !== 'turbo' || childEl.style.opacity !== '0.75' || parentEl.children[0] !== childEl) {{
  throw new Error('DOM ring 4-opcode check failed: applied=' + applied);
}}
if (!runtime.releaseHandle(childH)) throw new Error('releaseHandle failed');
const recycledH = runtime.imports().dom.create_element(0x1810, 4);
if (recycledH !== childH) throw new Error(`expected recycled handle ${{childH}}, got ${{recycledH}}`);

console.log('RATTLE_AUDIT_SUITE_OK', bytes.length, 'mags=' + mCount, 'applied=' + applied, 'recycled=' + recycledH);
"#,
            runtime = runtime_path.to_str().unwrap()
        );
        let res = Command::new("node").arg("--input-type=module").arg("-e").arg(&js).output().unwrap();
        let stdout = String::from_utf8_lossy(&res.stdout);
        let stderr = String::from_utf8_lossy(&res.stderr);
        assert!(res.status.success(), "Audit suite test failed:\n{stdout}\n{stderr}");
        assert!(stdout.contains("RATTLE_AUDIT_SUITE_OK"));
    }

    #[test]
    fn test_e2e_boids_flocking_simulation() {
        let wasm = emit_dom_showcase_module();
        std::fs::write("/tmp/rattle_boids_showcase.wasm", &wasm).unwrap();
        let runtime_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugins/wasm-backend/runtime/dom_runtime.mjs");

        let js = format!(
            r#"
import fs from 'fs';
import {{ pathToFileURL }} from 'url';
const {{ HeadlessDocument, RattleDomRuntime }} = await import(pathToFileURL({runtime:?}).href);
const bytes = fs.readFileSync('/tmp/rattle_boids_showcase.wasm');
const mod = new WebAssembly.Module(bytes);
const memory = new WebAssembly.Memory({{ initial: 8, maximum: 64, shared: true }});
const doc = new HeadlessDocument();
const runtime = new RattleDomRuntime(doc, doc.root, memory);
const inst = new WebAssembly.Instance(mod, runtime.imports());

// 1. Pure-WASM seed_boids (xorshift32 + bulk memory.copy)
const N = 80;
inst.exports.seed_boids(0x10000, 0x20000, N, 1337);
const bufA = new Float32Array(memory.buffer, 0x10000, N * 4);
const bufB = new Float32Array(memory.buffer, 0x20000, N * 4);
for (let i = 0; i < N * 4; i++) {{
  if (!Number.isFinite(bufA[i])) throw new Error('seed_boids NaN at ' + i);
  if (bufA[i] !== bufB[i]) throw new Error('seed_boids mirror mismatch at ' + i);
}}

// 2. Reynolds flocking + all 6 WASM force fields + SAB telemetry
const params = new Float32Array(memory.buffer, 0x0600, 16);
const telI32 = new Int32Array(memory.buffer, 0x0680, 6);
const telF32 = new Float32Array(memory.buffer, 0x0680, 6);
let totalNbrs = 0;
for (let fm = 1; fm <= 6; fm++) {{
  params.set([0.08, 1.8, 1.4, 0.06, 0.005, 0.9, 0.4, 0.0, 0.0, 0.0, 0.0, 0.0, 0.04, 0.0, fm * 0.5, fm]);
  const from = (fm % 2 === 1) ? 0x10000 : 0x20000;
  const to   = (fm % 2 === 1) ? 0x20000 : 0x10000;
  totalNbrs = inst.exports.step_boids_flock(from, to, N, 0x0600, 0.016);
}}
const avgSpd = telF32[2];
if (totalNbrs <= 0) throw new Error('expected neighbor interactions, got ' + totalNbrs);
if (!Number.isFinite(avgSpd) || avgSpd <= 0.1 || avgSpd > 0.95) throw new Error('telemetry avg_speed invalid: ' + avgSpd);

// 3. Bumper Cars mode: hard reflective arena walls + O(N^2) elastic collisions + WASM GPU sparks
inst.exports.seed_boids(0x10000, 0x20000, N, 4242);
for (let s = 0; s < 35; s++) {{
  params.set([0.0, 0.0, 0.0, 0.01, 0.001, 1.25, 0.0, 0.0, 0.0, 0.0, 0.96, 1.0, 0.06, 0.085, s * 0.016, 2.0]);
  const from = (s % 2 === 0) ? 0x10000 : 0x20000;
  const to   = (s % 2 === 0) ? 0x20000 : 0x10000;
  inst.exports.step_boids_flock(from, to, N, 0x0600, 0.016);
}}
const cols = telI32[1];
const activeSparks = telI32[4];
const bumperOut = new Float32Array(memory.buffer, 0x20000, N * 4);
for (let i = 0; i < N; i++) {{
  if (Math.abs(bumperOut[i*4+0]) > 0.925 || Math.abs(bumperOut[i*4+1]) > 0.925) {{
    throw new Error('arena wall violation: ' + bumperOut[i*4+0] + ',' + bumperOut[i*4+1]);
  }}
}}
if (cols <= 0) throw new Error('expected WASM elastic collisions > 0, got ' + cols);
if (activeSparks <= 0) throw new Error('expected WASM GPU sparks > 0, got ' + activeSparks);
const sparkGpu = new Float32Array(memory.buffer, 0x30000, activeSparks * 4);
for (let k = 0; k < activeSparks * 4; k++) {{
  if (!Number.isFinite(sparkGpu[k])) throw new Error('spark GPU NaN at ' + k);
}}
// 4. Rattle WASM 2D arbitrary-angle dual-corner paper/cloth solver
const curlR = new Float32Array(memory.buffer, 0x0700, 16);
const curlL = new Float32Array(memory.buffer, 0x0740, 16);
inst.exports.step_page_curl(0x0700, 0.24, 0.24, 0.0, 0.016);
inst.exports.step_page_curl(0x0740, 0.16, 0.16, 0.0, 0.016);
if (Math.abs(curlR[0] - 0.24) > 0.02 || Math.abs(curlL[0] - 0.16) > 0.02) throw new Error('page_curl init failed');
for (let s = 0; s < 40; s++) {{
  inst.exports.step_page_curl(0x0700, 0.78, 0.42, 1.0, 0.016);
  inst.exports.step_page_curl(0x0740, 0.52, 0.72, 1.0, 0.016);
}}
if (curlR[0] < 0.74 || curlR[1] < 0.39 || curlL[0] < 0.48 || curlL[1] < 0.68) {{
  throw new Error('page_curl 2D drag convergence failed: R=' + curlR[0] + ',' + curlR[1] + ' L=' + curlL[0] + ',' + curlL[1]);
}}
console.log('RATTLE_BOIDS_OK', bytes.length, 'neighbors=' + totalNbrs, 'collisions=' + cols, 'sparks=' + activeSparks, 'curlR=' + curlR[0].toFixed(3) + ',curlL=' + curlL[0].toFixed(3));
"#,
            runtime = runtime_path.to_str().unwrap()
        );
        let res = Command::new("node").arg("--input-type=module").arg("-e").arg(&js).output().unwrap();
        let stdout = String::from_utf8_lossy(&res.stdout);
        let stderr = String::from_utf8_lossy(&res.stderr);
        assert!(res.status.success(), "Boids test failed:\n{stdout}\n{stderr}");
        assert!(stdout.contains("RATTLE_BOIDS_OK"));
    }

    #[test]
    fn test_binary_matches_antt_proof_invariants() {
        // Cross-verify the emitted rattle_dom_showcase.wasm binary against the
        // machine-checked AnTT theorems in plugins/wasm-backend/specs/src/:
        // 1. WasmTarget.antt: memory_limits_flags + canonical section order (1..9, 12, 10, 11)
        assert_eq!(WasmTarget::Wasm32.memory_limits_flags(false, false), 0);
        assert_eq!(WasmTarget::Wasm32.memory_limits_flags(true, true), 3);
        assert_eq!(WasmTarget::Wasm64.memory_limits_flags(true, true), 7);

        let bytes = emit_dom_showcase_module();
        assert_eq!(&bytes[0..8], &[0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00]);

        // Walk top-level WebAssembly sections and verify canonical rank ordering
        // matching WasmTarget.antt::section_rank (1..9, 12, 10, 11).
        let rank = |id: u8| -> u8 {
            match id {
                1..=9 => id,
                12 => 10,
                10 => 11,
                11 => 12,
                _ => panic!("unexpected WASM section id {id}"),
            }
        };
        let mut pos = 8usize;
        let mut seen_ids = Vec::new();
        while pos < bytes.len() {
            let id = bytes[pos];
            pos += 1;
            let mut size = 0usize;
            let mut shift = 0u32;
            loop {
                let b = bytes[pos];
                pos += 1;
                size |= ((b & 0x7F) as usize) << shift;
                if (b & 0x80) == 0 { break; }
                shift += 7;
            }
            assert!(pos + size <= bytes.len(), "truncated section {id}");
            if let Some(&prev) = seen_ids.last() {
                assert!(
                    rank(prev) < rank(id),
                    "non-canonical section order: {prev} before {id}"
                );
            }
            seen_ids.push(id);
            pos += size;
        }
        assert_eq!(pos, bytes.len());
        // Must contain Type(1), Import(2), Function(3), Table(4), Global(6),
        // Export(7), Element(9), DataCount(12), Code(10), Data(11).
        for req in [1u8, 2, 3, 4, 6, 7, 9, 12, 10, 11] {
            assert!(seen_ids.contains(&req), "missing required WASM section {req}");
        }

        // 2. SabMemory.antt + PhysicsBounds.antt + DomAbi.antt runtime witness in V8:
        //    Verify out-of-bounds boid/magnet counts clamp cleanly without corrupting
        //    adjacent SAB guard canaries, and verify injective DOM opcodes 0..=3.
        let b64 = {
            const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            let mut out = String::new();
            for c in bytes.chunks(3) {
                let n = ((c[0] as u32) << 16)
                    | ((*c.get(1).unwrap_or(&0) as u32) << 8)
                    | (*c.get(2).unwrap_or(&0) as u32);
                out.push(T[((n >> 18) & 63) as usize] as char);
                out.push(T[((n >> 12) & 63) as usize] as char);
                out.push(if c.len() > 1 { T[((n >> 6) & 63) as usize] as char } else { '=' });
                out.push(if c.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
            }
            out
        };
        let js = format!(r#"
const bytes = Buffer.from('{b64}', 'base64');
const memory = new WebAssembly.Memory({{ initial: 8, maximum: 16, shared: true }});
const noop = () => 0;
const {{ instance }} = await WebAssembly.instantiate(bytes, {{
  env: {{ memory }},
  dom: {{ create_element: noop, set_text_utf8: noop, set_attr_utf8: noop, append_child: noop, flush_ring: noop }},
}});
// Place guard canaries right past reg_boids_a.hi (0x10000+9600) and reg_boids_b.hi (0x20000+9600)
const dv = new DataView(memory.buffer);
const GUARD_A = 0x10000 + 600 * 16;
const GUARD_B = 0x20000 + 600 * 16;
dv.setUint32(GUARD_A, 0xCAFEBABE, true);
dv.setUint32(GUARD_B, 0xFEEDFACE, true);
// Call seed_boids and step_boids_flock with deliberately oversized count=9999 & magnet_count=999
instance.exports.seed_boids(0x10000, 0x20000, 9999, 1337);
const params = new Float32Array(memory.buffer, 0x0600, 24);
params.set([0.5, 1.0, 1.0, 0.06, 0.005, 1.2, 0.2, 0, 0, 0, 0.5, 1.0, 0.1, 0.05, 0.1, 2.0, 999, 2.0, 0, 0.9, 1.0]);
instance.exports.step_boids_flock(0x10000, 0x20000, 9999, 0x0600, 0.016);
if (dv.getUint32(GUARD_A, true) !== 0xCAFEBABE) throw new Error('reg_boids_a guard overwritten!');
if (dv.getUint32(GUARD_B, true) !== 0xFEEDFACE) throw new Error('reg_boids_b guard overwritten!');
// Verify DomAbi.antt::dom_opcodes_strictly_increasing (100 < 200 < 300 < 400)
const ops = [0, 1, 2, 3].map(o => instance.exports.decode_dom_opcode(o));
if (ops.join(',') !== '100,200,300,400') throw new Error('bad DOM opcodes: ' + ops);
if (instance.exports.decode_dom_opcode(4) !== -1) throw new Error('expected -1 for unknown opcode');
console.log('ANTT_BINARY_INVARIANTS_OK');
"#);
        let res = Command::new("node").arg("--input-type=module").arg("-e").arg(&js).output().unwrap();
        let stdout = String::from_utf8_lossy(&res.stdout);
        let stderr = String::from_utf8_lossy(&res.stderr);
        assert!(res.status.success(), "AnTT invariant witness failed:
{stdout}
{stderr}");
        assert!(stdout.contains("ANTT_BINARY_INVARIANTS_OK"));
    }

    #[test]
    fn test_spatial_grid_16x16_adaptive_and_simd_magnets_exactness() {
        // Verifies in V8 that:
        // 1. 16x16 adaptive spatial hash (sr=1 for r<=0.125, sr=2 for r<=0.25) and SIMD128
        //    fallback (r>0.25) all produce 0-missed-neighbor exact parity with brute force.
        // 2. Pass-2 elastic collisions execute cleanly across sr=1, sr=2, and fallback modes.
        // 3. SIMD128 4-magnet AABB culling + scalar tail (27 magnets = 6*4 + 3) produces finite velocities.
        let raw = emit_dom_showcase_module();
        let (wasm, _) = wasm_opt::optimize_wasm_bytes(&raw, &wasm_opt::OptConfig::default()).unwrap();
        let p = std::env::temp_dir().join("rattle_grid16_simd_mag_test.wasm");
        std::fs::write(&p, &wasm).unwrap();

        let js = format!(
            r#"
const fs = require('fs');
(async () => {{
  const bytes = fs.readFileSync({p:?});
  const mem = new WebAssembly.Memory({{ initial: 8, maximum: 64, shared: true }});
  const noop = () => 0;
  const {{ instance }} = await WebAssembly.instantiate(bytes, {{
    env: {{ memory: mem }},
    dom: {{ create_element: noop, set_text_utf8: noop, set_attr_utf8: noop, append_child: noop, flush_ring: noop }},
  }});
  const ex = instance.exports;
  const params = new Float32Array(mem.buffer, 0x0600, 24);

  // 1. Exact neighbor parity for sr=1 (0.06, 0.10), sr=2 (0.20), and SIMD128 fallback (0.30)
  for (const visR of [0.06, 0.10, 0.20, 0.30]) {{
    ex.seed_boids(0x10000, 0x20000, 200, 1337);
    const a = new Float32Array(mem.buffer, 0x10000, 200 * 4);
    const vr2 = Math.fround(visR * visR);
    let refNbrs = 0;
    for (let i = 0; i < 200; i++) {{
      const xi = a[i * 4], yi = a[i * 4 + 1];
      for (let j = 0; j < 200; j++) {{
        if (i === j) continue;
        const dx = Math.fround(a[j * 4] - xi), dy = Math.fround(a[j * 4 + 1] - yi);
        if (Math.abs(dx) < visR && Math.abs(dy) < visR && Math.fround(Math.fround(dx * dx) + Math.fround(dy * dy)) < vr2) {{
          refNbrs++;
        }}
      }}
    }}
    params.set([0.08, 1.8, 1.4, vr2, 0.005, 0.9, 0.4, 0,0,0, 0.0, 0.0, 0.04, 0.035, 0.5, 1.0, 0, 1.0, 0, 0, 1.0]);
    const wasmNbrs = ex.step_boids_flock(0x10000, 0x20000, 200, 0x0600, 0.016);
    if (wasmNbrs !== refNbrs) {{
      throw new Error(`visR=${{visR}} mismatch: wasm=${{wasmNbrs}} ref=${{refNbrs}}`);
    }}
  }}

  // 2. Pass-2 collisions across sr=1 (col_rad=0.04), sr=2 (col_rad=0.09), fallback (col_rad=0.18)
  for (const colRad of [0.04, 0.09, 0.18]) {{
    ex.seed_boids(0x10000, 0x20000, 60, 4242);
    params.set([0,0,0, 0.01, 0.001, 1.2, 0,0,0,0, 0.95, 1.0, 0.04, colRad, 0.2, 2.0, 0, 1.0, 0, 0, 1.0]);
    ex.step_boids_flock(0x10000, 0x20000, 60, 0x0600, 0.016);
    const cols = new Int32Array(mem.buffer, 0x0680, 6)[1];
    if (cols <= 0) throw new Error(`expected collisions > 0 for colRad=${{colRad}}, got ${{cols}}`);
  }}

  // 3. SIMD128 4-magnet culling + 3-magnet scalar tail (27 magnets)
  ex.seed_bumper_course(0x4000);
  ex.seed_boids(0x10000, 0x20000, 120, 777);
  params.set([0,0,0, 0.01, 0.001, 1.25, 0,0,0,0, 0.96, 1.0, 0.04, 0.035, 0.5, 2.0, 27, 1.5, 0, 0, 1.0]);
  ex.step_boids_flock(0x10000, 0x20000, 120, 0x0600, 0.016);
  const out = new Float32Array(mem.buffer, 0x20000, 120 * 4);
  for (let i = 0; i < out.length; i++) {{
    if (!Number.isFinite(out[i])) throw new Error('non-finite boid state after SIMD128 magnets at ' + i);
  }}
  console.log('GRID16_SIMD_MAG_EXACT_OK');
}})();
"#,
            p = p.to_string_lossy()
        );
        let out = Command::new("node").arg("-e").arg(&js).output().unwrap();
        let _ = std::fs::remove_file(&p);
        assert!(
            out.status.success(),
            "Grid16/SIMD-mag test failed:
{}
{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(String::from_utf8_lossy(&out.stdout).contains("GRID16_SIMD_MAG_EXACT_OK"));
    }

    #[test]
    fn test_adversarial_nan_negative_dt_and_corrupt_spark_count_trap_free() {
        let bytes = emit_dom_showcase_module();
        let b64 = {
            const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            let mut out = String::new();
            for c in bytes.chunks(3) {
                let n = ((c[0] as u32) << 16)
                    | ((*c.get(1).unwrap_or(&0) as u32) << 8)
                    | (*c.get(2).unwrap_or(&0) as u32);
                out.push(T[((n >> 18) & 63) as usize] as char);
                out.push(T[((n >> 12) & 63) as usize] as char);
                out.push(if c.len() > 1 { T[((n >> 6) & 63) as usize] as char } else { '=' });
                out.push(if c.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
            }
            out
        };
        let js = format!(r#"
const bytes = Buffer.from('{b64}', 'base64');
const memory = new WebAssembly.Memory({{ initial: 8, maximum: 16, shared: true }});
const noop = () => 0;
const {{ instance }} = await WebAssembly.instantiate(bytes, {{
  env: {{ memory }},
  dom: {{ create_element: noop, set_text_utf8: noop, set_attr_utf8: noop, append_child: noop, flush_ring: noop }},
}});
const dv = new DataView(memory.buffer);
// Place guard canaries immediately past reg_spark_gpu.hi (0x30600) and reg_spark_vel.hi (0x30B00)
const GUARD_SPARK_GPU = 0x30000 + 96 * 16;
const GUARD_SPARK_VEL = 0x30800 + 96 * 8;
dv.setUint32(GUARD_SPARK_GPU, 0x1337C0DE, true);
dv.setUint32(GUARD_SPARK_VEL, 0xBAD0F00D, true);

// Seed 32 boids cleanly, then inject adversarial SAB telemetry spark_cnt=9999 & NaN params
instance.exports.seed_boids(0x10000, 0x20000, 32, 777);
const telI32 = new Int32Array(memory.buffer, 0x0680, 6);
telI32[4] = 9999; // corrupt spark_cnt well beyond MAX_SPARKS=96
const params = new Float32Array(memory.buffer, 0x0600, 24);
params.set([0.5, 1.0, 1.0, 0.06, 0.005, 1.2, 0.2, 0, 0, 0, 0.5, 1.0, 0.1, 0.05, 0.1, NaN, NaN, 2.0, 0, 0.9, 1.0]);

for (const badDt of [NaN, -10.0, 999.0, 0.016]) {{
  instance.exports.step_boids_flock(0x10000, 0x20000, 32, 0x0600, badDt);
}}
if (dv.getUint32(GUARD_SPARK_GPU, true) !== 0x1337C0DE) throw new Error('spark_gpu guard overwritten!');
if (dv.getUint32(GUARD_SPARK_VEL, true) !== 0xBAD0F00D) throw new Error('spark_vel guard overwritten!');
if (telI32[4] < 0 || telI32[4] > 96) throw new Error('spark_cnt escaped [0,96]: ' + telI32[4]);
const boidsB = new Float32Array(memory.buffer, 0x20000, 32 * 4);
for (let i = 0; i < boidsB.length; i++) {{
  if (!Number.isFinite(boidsB[i])) throw new Error('boid NaN/Inf at ' + i + ': ' + boidsB[i]);
}}

// Adversarial dt on dual page-curl corners (0x0700 & 0x0740)
const curlR = new Float32Array(memory.buffer, 0x0700, 16);
const curlL = new Float32Array(memory.buffer, 0x0740, 16);
instance.exports.step_page_curl(0x0700, 0.24, 0.24, 0.0, 0.016);
instance.exports.step_page_curl(0x0740, 0.18, 0.18, 0.0, 0.016);
for (const badDt of [NaN, -5.0, 100.0]) {{
  instance.exports.step_page_curl(0x0700, 0.5, 0.5, 1.0, badDt);
  instance.exports.step_page_curl(0x0740, 0.5, 0.5, 1.0, badDt);
}}
for (let i = 0; i < 12; i++) {{
  if (!Number.isFinite(curlR[i]) || !Number.isFinite(curlL[i])) {{
    throw new Error('page_curl NaN/Inf at ' + i);
  }}
}}
console.log('ADVERSARIAL_TRAP_FREE_OK');
"#);
        let res = Command::new("node").arg("--input-type=module").arg("-e").arg(&js).output().unwrap();
        let stdout = String::from_utf8_lossy(&res.stdout);
        let stderr = String::from_utf8_lossy(&res.stderr);
        assert!(res.status.success(), "Adversarial test failed:
{stdout}
{stderr}");
        assert!(stdout.contains("ADVERSARIAL_TRAP_FREE_OK"));
    }
}
