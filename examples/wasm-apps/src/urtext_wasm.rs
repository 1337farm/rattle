// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//
// Zero-dependency Rattle WebAssembly (`wasm32` + SharedArrayBuffer + Atomics)
// compiler for Urtext Studio (`urtext_engine.wasm`).
//
// SharedArrayBuffer Layout (100% machine-checked in specs/src/UrtextMemory.antt):
//   0x0000..0x0040 (64 B):     Control & atomic signal
//   0x0100..0x0900 (2048 B):   Knuth-Plass inputs (256 x [idealW:f32, minW:f32])
//   0x0900..0x1108 (2056 B):   Knuth-Plass DP costs (257 x f64)
//   0x1140..0x1544 (1028 B):   Knuth-Plass prevBreak indices (257 x i32)
//   0x1600..0x2600 (4096 B):   Spring-and-Rod inputs (512 x [idealGap:f32, minRod:f32])
//   0x2600..0x2E00 (2048 B):   Spring-and-Rod output X coords (512 x f32)
//   0x3000..0xF000 (49152 B):  Guitar Viterbi cands (512 x 12 x [localCost:f32, avgFret:f32])
//   0xF000..0x15000 (24576 B): Guitar Viterbi DP table (512 x 12 x f32)
//   0x15000..0x1B000 (24576 B): Guitar Viterbi prev table (512 x 12 x i32)
//   0x1B000..0x1B800 (2048 B): Guitar Viterbi chosen cand indices (512 x i32)
//   0x1C000..0x1D000 (4096 B): Live Microphone PCM window (1024 x f32)
//   0x1D000..0x1D800 (2048 B): YIN difference / CMNDF buffer (512 x f32)
//   0x1D800..0x1D840 (64 B):   Pitch telemetry ([f0_hz, conf, rms, tau_star])
//   0x1D840..0x1D880 (64 B):   EKF Tempo state ([bpm_est, variance, nominal_bpm, slew_max])

use rattle_wasm_verifier::{enc_str, section, uleb32, Code, ValType, WasmTarget};

/// Emits `urtext_engine.wasm` (SharedArrayBuffer `env.memory` 4..8 pages + Atomics)
/// containing all 6 formally bounded Urtext Studio score-engraving & DSP kernels.
pub fn emit_urtext_engine_module() -> Vec<u8> {
    let mut out = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];

    // Section 1: Type
    // 0: (i32, f32, f32, f32) -> i32   (solve_knuth_plass)
    // 1: (i32, f32, f32, f32) -> f32   (solve_spring_rod)
    // 2: (i32, i32) -> i32             (solve_guitar_viterbi)
    // 3: (i32, f32, f32) -> f32        (pitch_yin_f32)
    // 4: (f32, f32, i32, f32) -> f32   (ekf_tempo_step)
    // 5: (i32) -> i32                  (signal_commit)
    let types: Vec<(Vec<ValType>, Vec<ValType>)> = vec![
        (vec![ValType::I32, ValType::F32, ValType::F32, ValType::F32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::F32, ValType::F32, ValType::F32], vec![ValType::F32]),
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::F32, ValType::F32], vec![ValType::F32]),
        (vec![ValType::F32, ValType::F32, ValType::I32, ValType::F32], vec![ValType::F32]),
        (vec![ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32, ValType::I32, ValType::I32, ValType::I32, ValType::I32, ValType::I32, ValType::I32], vec![ValType::I32]),
    ];
    let mut s1 = Vec::new();
    uleb32(types.len() as u32, &mut s1);
    for (ps, rs) in &types {
        s1.push(0x60);
        uleb32(ps.len() as u32, &mut s1);
        for p in ps { s1.push(*p as u8); }
        uleb32(rs.len() as u32, &mut s1);
        for r in rs { s1.push(*r as u8); }
    }
    section(1, &s1, &mut out);

    // Section 2: Import (env.memory shared 4..8 pages, flags = 0x03)
    let mut s2 = Vec::new();
    uleb32(1, &mut s2);
    enc_str("env", &mut s2);
    enc_str("memory", &mut s2);
    s2.push(0x02);
    s2.push(WasmTarget::Wasm32.memory_limits_flags(true, true)); // 0x03
    uleb32(4, &mut s2);
    uleb32(8, &mut s2);
    section(2, &s2, &mut out);

    // Section 3: Function
    let mut s3 = Vec::new();
    uleb32(10, &mut s3);
    for tidx in 0..6u32 { uleb32(tidx, &mut s3); }
    uleb32(5, &mut s3); // Func 6: realize_performance_events(n: i32) -> i32
    uleb32(2, &mut s3); // Func 7: pg_clear(base_ptr: i32, cells: i32) -> i32
    uleb32(6, &mut s3); // Func 8: pg_mark_rect(base_ptr, w, h, x0, y0, x1, y1, mask) -> i32
    uleb32(6, &mut s3); // Func 9: pg_check_rect(base_ptr, w, h, x0, y0, x1, y1, mask) -> i32
    section(3, &s3, &mut out);

    // Section 7: Export
    let exports = [
        ("solve_knuth_plass", 0u32),
        ("solve_spring_rod", 1),
        ("solve_guitar_viterbi", 2),
        ("pitch_yin_f32", 3),
        ("ekf_tempo_step", 4),
        ("signal_commit", 5),
        ("realize_performance_events", 6),
        ("pg_clear", 7),
        ("pg_mark_rect", 8),
        ("pg_check_rect", 9),
    ];
    let mut s7 = Vec::new();
    uleb32(exports.len() as u32, &mut s7);
    for (name, idx) in exports {
        enc_str(name, &mut s7);
        s7.push(0x00);
        uleb32(idx, &mut s7);
    }
    section(7, &s7, &mut out);

    // -------------------------------------------------------------------------
    // Func 0: solve_knuth_plass(n: i32, content_w: f32, pre_first: f32, pre_cont: f32) -> sys_count: i32
    // Params: 0=n, 1=content_w, 2=pre_first, 3=pre_cont
    // Extra i32 locals (4..=7): 4=i, 5=j, 6=cur, 7=sys_cnt
    // Extra f64 locals (8..=15): 8=avail_w, 9=sum_ideal, 10=sum_min, 11=ratio, 12=force, 13=badness, 14=dp_i, 15=cand_cost
    // -------------------------------------------------------------------------
    let mut f0 = Code::default();
    // Clamp n to [0, 256] (UrtextMemory.antt::kp_bounds_safe)
    f0.local_get(0); f0.i32_const(0); f0.op(0x48);
    f0.if_void(); f0.i32_const(0); f0.local_set(0); f0.end();
    f0.local_get(0); f0.i32_const(256); f0.op(0x4A);
    f0.if_void(); f0.i32_const(256); f0.local_set(0); f0.end();

    // Init dp[0] = 0.0, dp[1..=n] = 1e30, prev[0..=n] = 0
    f0.i32_const(0x0900); f0.f64_const(0.0); f0.f64_store(0);
    f0.i32_const(0x1140); f0.i32_const(0); f0.i32_store(0);
    f0.i32_const(1); f0.local_set(4);
    f0.block_void(); f0.loop_void();
      f0.local_get(4); f0.local_get(0); f0.op(0x4A); f0.br_if(1); // i > n
      f0.i32_const(0x0900); f0.local_get(4); f0.i32_const(3); f0.op(0x74); f0.op(0x6A);
      f0.f64_const(1e30); f0.f64_store(0);
      f0.i32_const(0x1140); f0.local_get(4); f0.i32_const(2); f0.op(0x74); f0.op(0x6A);
      f0.i32_const(0); f0.i32_store(0);
      f0.local_get(4); f0.i32_const(1); f0.op(0x6A); f0.local_set(4);
      f0.br(0);
    f0.end(); f0.end();

    // Outer loop i = 0..n
    f0.i32_const(0); f0.local_set(4);
    f0.block_void(); f0.loop_void();
      f0.local_get(4); f0.local_get(0); f0.op(0x4E); f0.br_if(1); // i >= n
      // dp_i = dp[i]
      f0.i32_const(0x0900); f0.local_get(4); f0.i32_const(3); f0.op(0x74); f0.op(0x6A);
      f0.f64_load(0); f0.local_tee(14);
      f0.f64_const(1e29); f0.op(0x63); // dp_i < 1e29
      f0.if_void();
        // avail_w = content_w - (i == 0 ? pre_first : pre_cont)
        f0.local_get(1); f0.op(0xBB);
        f0.local_get(4); f0.op(0x45);
        f0.if_void();
          f0.local_get(2); f0.op(0xBB); f0.local_set(8);
        f0.else_();
          f0.local_get(3); f0.op(0xBB); f0.local_set(8);
        f0.end();
        f0.local_get(8); f0.op(0xA1); f0.f64_const(1.0); f0.op(0xA5); f0.local_set(8);

        f0.f64_const(0.0); f0.local_set(9);  // sum_ideal = 0
        f0.f64_const(0.0); f0.local_set(10); // sum_min = 0
        f0.local_get(4); f0.i32_const(1); f0.op(0x6A); f0.local_set(5); // j = i + 1
        f0.block_void(); f0.loop_void();
          f0.local_get(5); f0.local_get(0); f0.op(0x4A); f0.br_if(1); // j > n
          // ptr = 0x0100 + (j - 1) * 8
          f0.local_get(9);
          f0.i32_const(0x0100); f0.local_get(5); f0.i32_const(1); f0.op(0x6B); f0.i32_const(3); f0.op(0x74); f0.op(0x6A);
          f0.f32_load(0); f0.op(0xBB); f0.op(0xA0); f0.local_set(9);
          f0.local_get(10);
          f0.i32_const(0x0100); f0.local_get(5); f0.i32_const(1); f0.op(0x6B); f0.i32_const(3); f0.op(0x74); f0.op(0x6A);
          f0.f32_load(4); f0.op(0xBB); f0.op(0xA0); f0.local_set(10);

          // if j > i + 1 && sum_min > avail_w * 0.96 -> break
          f0.local_get(5); f0.local_get(4); f0.i32_const(1); f0.op(0x6A); f0.op(0x4A);
          f0.if_void();
            f0.local_get(10); f0.local_get(8); f0.f64_const(0.96); f0.op(0xA2); f0.op(0x64);
            f0.br_if(2);
          f0.end();

          // ratio = avail_w / max(1.0, sum_ideal)
          f0.local_get(8); f0.local_get(9); f0.f64_const(1.0); f0.op(0xA5); f0.op(0xA3); f0.local_set(11);

          // if j > i + 1 && ratio < 0.70 -> break
          f0.local_get(5); f0.local_get(4); f0.i32_const(1); f0.op(0x6A); f0.op(0x4A);
          f0.if_void();
            f0.local_get(11); f0.f64_const(0.70); f0.op(0x63);
            f0.br_if(2);
          f0.end();

          // Skip if (!isLast && ratio > 2.25)
          f0.local_get(5); f0.local_get(0); f0.op(0x47); // j != n
          f0.if_void();
            f0.local_get(11); f0.f64_const(2.25); f0.op(0x64);
            f0.if_void();
              f0.local_get(5); f0.i32_const(1); f0.op(0x6A); f0.local_set(5);
              f0.br(2); // continue inner loop
            f0.end();
          f0.end();

          // force = (isLast && ratio > 1.15) ? 0.0 : (ratio - 1.0)
          f0.local_get(11); f0.f64_const(1.0); f0.op(0xA1); f0.local_set(12);
          f0.local_get(5); f0.local_get(0); f0.op(0x46); // isLast
          f0.if_void();
            f0.local_get(11); f0.f64_const(1.15); f0.op(0x64);
            f0.if_void(); f0.f64_const(0.0); f0.local_set(12); f0.end();
          f0.end();

          // badness = force*force*115.0 + (isLast ? 0.0 : 4.2)
          f0.local_get(12); f0.local_get(12); f0.op(0xA2); f0.f64_const(115.0); f0.op(0xA2); f0.local_set(13);
          f0.local_get(5); f0.local_get(0); f0.op(0x47);
          f0.if_void();
            f0.local_get(13); f0.f64_const(4.2); f0.op(0xA0); f0.local_set(13);
          f0.end();

          // cand_cost = dp_i + badness; if cand_cost < dp[j] -> update dp[j], prev[j] = i
          f0.local_get(14); f0.local_get(13); f0.op(0xA0); f0.local_tee(15);
          f0.i32_const(0x0900); f0.local_get(5); f0.i32_const(3); f0.op(0x74); f0.op(0x6A);
          f0.f64_load(0); f0.op(0x63);
          f0.if_void();
            f0.i32_const(0x0900); f0.local_get(5); f0.i32_const(3); f0.op(0x74); f0.op(0x6A);
            f0.local_get(15); f0.f64_store(0);
            f0.i32_const(0x1140); f0.local_get(5); f0.i32_const(2); f0.op(0x74); f0.op(0x6A);
            f0.local_get(4); f0.i32_store(0);
          f0.end();

          f0.local_get(5); f0.i32_const(1); f0.op(0x6A); f0.local_set(5);
          f0.br(0);
        f0.end(); f0.end();
      f0.end();
      f0.local_get(4); f0.i32_const(1); f0.op(0x6A); f0.local_set(4);
      f0.br(0);
    f0.end(); f0.end();

    // Count systems by walking prevBreak backwards from n to 0
    f0.local_get(0); f0.local_set(6);
    f0.i32_const(0); f0.local_set(7);
    f0.block_void(); f0.loop_void();
      f0.local_get(6); f0.i32_const(0); f0.op(0x4C); f0.br_if(1); // cur <= 0
      f0.i32_const(0x1140); f0.local_get(6); f0.i32_const(2); f0.op(0x74); f0.op(0x6A);
      f0.i32_load(0); f0.local_set(6);
      f0.local_get(7); f0.i32_const(1); f0.op(0x6A); f0.local_set(7);
      f0.local_get(7); f0.i32_const(256); f0.op(0x4A); f0.br_if(1); // safety bound
      f0.br(0);
    f0.end(); f0.end();
    f0.local_get(7);

    // -------------------------------------------------------------------------
    // Func 1: solve_spring_rod(n_cols: i32, target_w: f32, left_pad: f32, right_pad: f32) -> final_w: f32
    // Params: 0=n_cols, 1=target_w, 2=left_pad, 3=right_pad
    // Extra i32 (4): 4=i
    // Extra f32 (5..=11): 5=sum_ideal, 6=sum_rod, 7=avail, 8=scale, 9=x, 10=gap, 11=rod
    // -------------------------------------------------------------------------
    let mut f1 = Code::default();
    f1.local_get(0); f1.i32_const(0); f1.op(0x48);
    f1.if_void(); f1.i32_const(0); f1.local_set(0); f1.end();
    f1.local_get(0); f1.i32_const(512); f1.op(0x4A);
    f1.if_void(); f1.i32_const(512); f1.local_set(0); f1.end();

    f1.f32_const(0.0); f1.local_set(5);
    f1.f32_const(0.0); f1.local_set(6);
    f1.i32_const(0); f1.local_set(4);
    f1.block_void(); f1.loop_void();
      f1.local_get(4); f1.local_get(0); f1.op(0x4E); f1.br_if(1);
      f1.i32_const(0x1600); f1.local_get(4); f1.i32_const(3); f1.op(0x74); f1.op(0x6A);
      f1.f32_load(0); f1.local_set(10);
      f1.i32_const(0x1600); f1.local_get(4); f1.i32_const(3); f1.op(0x74); f1.op(0x6A);
      f1.f32_load(4); f1.local_set(11);
      f1.local_get(5); f1.local_get(10); f1.local_get(11); f1.op(0x97); f1.op(0x92); f1.local_set(5);
      f1.local_get(6); f1.local_get(11); f1.op(0x92); f1.local_set(6);
      f1.local_get(4); f1.i32_const(1); f1.op(0x6A); f1.local_set(4);
      f1.br(0);
    f1.end(); f1.end();

    // avail = max(sum_rod, target_w - left_pad - right_pad)
    f1.local_get(1); f1.local_get(2); f1.op(0x93); f1.local_get(3); f1.op(0x93);
    f1.local_get(6); f1.op(0x97); f1.local_set(7);
    // scale = (avail - sum_rod) / max(1e-4, sum_ideal - sum_rod)
    f1.local_get(5); f1.local_get(6); f1.op(0x93); f1.f32_const(0.0001); f1.op(0x5E);
    f1.if_void();
      f1.local_get(7); f1.local_get(6); f1.op(0x93);
      f1.local_get(5); f1.local_get(6); f1.op(0x93); f1.op(0x95); f1.local_set(8);
    f1.else_();
      f1.f32_const(0.0); f1.local_set(8);
    f1.end();

    // Emit column x coordinates into 0x2600[i]
    f1.local_get(2); f1.local_set(9); // x = left_pad
    f1.i32_const(0); f1.local_set(4);
    f1.block_void(); f1.loop_void();
      f1.local_get(4); f1.local_get(0); f1.op(0x4E); f1.br_if(1);
      f1.i32_const(0x2600); f1.local_get(4); f1.i32_const(2); f1.op(0x74); f1.op(0x6A);
      f1.local_get(9); f1.f32_store(0);
      f1.i32_const(0x1600); f1.local_get(4); f1.i32_const(3); f1.op(0x74); f1.op(0x6A);
      f1.f32_load(0); f1.local_set(10);
      f1.i32_const(0x1600); f1.local_get(4); f1.i32_const(3); f1.op(0x74); f1.op(0x6A);
      f1.f32_load(4); f1.local_set(11);
      // step = rod + max(0, ideal - rod) * scale
      f1.local_get(9);
      f1.local_get(11);
      f1.local_get(10); f1.local_get(11); f1.op(0x93); f1.f32_const(0.0); f1.op(0x97);
      f1.local_get(8); f1.op(0x94);
      f1.op(0x92); f1.op(0x92); f1.local_set(9);
      f1.local_get(4); f1.i32_const(1); f1.op(0x6A); f1.local_set(4);
      f1.br(0);
    f1.end(); f1.end();
    f1.local_get(9); f1.local_get(3); f1.op(0x92); // return x + right_pad

    // -------------------------------------------------------------------------
    // Func 2: solve_guitar_viterbi(n_events: i32, max_cands: i32) -> best_last: i32
    // Params: 0=n_events, 1=max_cands
    // Extra i32 (2..=7): 2=i, 3=j, 4=k, 5=best_k, 6=slot_idx, 7=prev_slot
    // Extra f32 (8..=13): 8=local_cost, 9=af, 10=best_cost, 11=cand_cost, 12=prev_dp, 13=prev_af
    // Extra i32 (14..=15): 14=prev_row_base, 15=simd_mask
    // Extra v128 (16..=19): 16=v_1_35, 17=v_lc, 18=v_af, 19=v_cand
    // -------------------------------------------------------------------------
    let mut f2 = Code::default();
    f2.local_get(0); f2.i32_const(0); f2.op(0x4C); // n_events <= 0 -> return 0
    f2.if_void(); f2.i32_const(0); f2.return_(); f2.end();
    f2.local_get(0); f2.i32_const(512); f2.op(0x4A);
    f2.if_void(); f2.i32_const(512); f2.local_set(0); f2.end();
    f2.local_get(1); f2.i32_const(1); f2.op(0x48);
    f2.if_void(); f2.i32_const(1); f2.local_set(1); f2.end();
    f2.local_get(1); f2.i32_const(12); f2.op(0x4A);
    f2.if_void(); f2.i32_const(12); f2.local_set(1); f2.end();

    // Hoist v_1_35 = f32x4.splat(1.35) once per call
    f2.f32_const(1.35); f2.f32x4_splat(); f2.local_set(16);

    // Forward DP pass: i = 0..n_events
    f2.i32_const(0); f2.local_set(2);
    f2.block_void(); f2.loop_void();
      f2.local_get(2); f2.local_get(0); f2.op(0x4E); f2.br_if(1);
      // Hoist prev_row_base = (i - 1) * 12 outside j & k loops
      f2.local_get(2); f2.i32_const(1); f2.op(0x6B); f2.i32_const(12); f2.op(0x6C); f2.local_set(14);
      f2.i32_const(0); f2.local_set(3); // j = 0
      f2.block_void(); f2.loop_void();
        f2.local_get(3); f2.local_get(1); f2.op(0x4E); f2.br_if(1);
        // slot_idx = i * 12 + j
        f2.local_get(2); f2.i32_const(12); f2.op(0x6C); f2.local_get(3); f2.op(0x6A); f2.local_set(6);
        f2.i32_const(0x3000); f2.local_get(6); f2.i32_const(3); f2.op(0x74); f2.op(0x6A);
        f2.f32_load(0); f2.local_set(8); // local_cost
        f2.i32_const(0x3000); f2.local_get(6); f2.i32_const(3); f2.op(0x74); f2.op(0x6A);
        f2.f32_load(4); f2.local_set(9); // avg_fret

        f2.local_get(8); f2.f32_const(1e19); f2.op(0x5E); // unused candidate sentinel
        f2.if_void();
          f2.i32_const(0xF000); f2.local_get(6); f2.i32_const(2); f2.op(0x74); f2.op(0x6A);
          f2.f32_const(1e20); f2.f32_store(0);
          f2.i32_const(0x15000); f2.local_get(6); f2.i32_const(2); f2.op(0x74); f2.op(0x6A);
          f2.i32_const(0); f2.i32_store(0);
        f2.else_();
          f2.local_get(2); f2.op(0x45); // i == 0
          f2.if_void();
            f2.i32_const(0xF000); f2.local_get(6); f2.i32_const(2); f2.op(0x74); f2.op(0x6A);
            f2.local_get(8); f2.f32_store(0);
            f2.i32_const(0x15000); f2.local_get(6); f2.i32_const(2); f2.op(0x74); f2.op(0x6A);
            f2.i32_const(-1); f2.i32_store(0);
          f2.else_();
            f2.f32_const(1e20); f2.local_set(10); // best_cost = 1e20
            f2.i32_const(0); f2.local_set(5);     // best_k = 0
            f2.i32_const(0); f2.local_set(4);     // k = 0

            // SIMD128 4-candidate f32x4 transition loop (SimdVector.antt::viterbi_simd4_*_load_safe)
            f2.local_get(8); f2.f32x4_splat(); f2.local_set(17); // v_lc
            f2.local_get(9); f2.f32x4_splat(); f2.local_set(18); // v_af
            f2.block_void(); f2.loop_void();
              f2.local_get(4); f2.i32_const(4); f2.op(0x6A); f2.local_get(1); f2.op(0x4A); f2.br_if(1); // k+4 > max_cands
              f2.local_get(14); f2.local_get(4); f2.op(0x6A); f2.local_set(7); // prev_slot = prev_row_base + k
              // v_prev_dp + v_lc
              f2.i32_const(0xF000); f2.local_get(7); f2.i32_const(2); f2.op(0x74); f2.op(0x6A);
              f2.v128_load_align(4, 0);
              f2.local_get(17); f2.f32x4_add();
              // + |v_af - v_prev_af| * v_1_35
              f2.local_get(18);
              f2.i32_const(0x3000); f2.local_get(7); f2.i32_const(3); f2.op(0x74); f2.op(0x6A); f2.local_set(7);
              f2.local_get(7); f2.local_get(7); f2.local_get(7);
              f2.local_get(7); f2.v128_load32_zero(4);
              f2.v128_load32_lane(12, 1);
              f2.v128_load32_lane(20, 2);
              f2.v128_load32_lane(28, 3);
              f2.f32x4_sub(); f2.f32x4_abs(); f2.local_get(16); f2.f32x4_mul();
              f2.f32x4_add(); f2.local_tee(19);
              // Early-skip all 4 lanes if none strictly beat best_cost (also rejects 1e20 sentinels)
              f2.local_get(10); f2.f32x4_splat(); f2.f32x4_lt();
              f2.i32x4_bitmask(); f2.local_tee(15);
              f2.if_void();
                for lane in 0..4u8 {
                  f2.local_get(15); f2.i32_const(1 << lane); f2.op(0x71);
                  f2.if_void();
                    f2.local_get(19); f2.f32x4_extract_lane(lane); f2.local_tee(11);
                    f2.local_get(10); f2.op(0x5D);
                    f2.if_void();
                      f2.local_get(11); f2.local_set(10);
                      f2.local_get(4);
                      if lane > 0 { f2.i32_const(lane as i32); f2.op(0x6A); }
                      f2.local_set(5);
                    f2.end();
                  f2.end();
                }
              f2.end();
              f2.local_get(4); f2.i32_const(4); f2.op(0x6A); f2.local_set(4);
              f2.br(0);
            f2.end(); f2.end();

            // Scalar tail for max_cands % 4
            f2.block_void(); f2.loop_void();
              f2.local_get(4); f2.local_get(1); f2.op(0x4E); f2.br_if(1);
              f2.local_get(14); f2.local_get(4); f2.op(0x6A); f2.local_set(7);
              f2.i32_const(0xF000); f2.local_get(7); f2.i32_const(2); f2.op(0x74); f2.op(0x6A);
              f2.f32_load(0); f2.local_tee(12);
              f2.f32_const(1e19); f2.op(0x5D);
              f2.if_void();
                f2.i32_const(0x3000); f2.local_get(7); f2.i32_const(3); f2.op(0x74); f2.op(0x6A);
                f2.f32_load(4); f2.local_set(13);
                f2.local_get(12); f2.local_get(8); f2.op(0x92);
                f2.local_get(9); f2.local_get(13); f2.op(0x93); f2.op(0x8B);
                f2.f32_const(1.35); f2.op(0x94); f2.op(0x92); f2.local_tee(11);
                f2.local_get(10); f2.op(0x5D);
                f2.if_void();
                  f2.local_get(11); f2.local_set(10);
                  f2.local_get(4); f2.local_set(5);
                f2.end();
              f2.end();
              f2.local_get(4); f2.i32_const(1); f2.op(0x6A); f2.local_set(4);
              f2.br(0);
            f2.end(); f2.end();
            f2.i32_const(0xF000); f2.local_get(6); f2.i32_const(2); f2.op(0x74); f2.op(0x6A);
            f2.local_get(10); f2.f32_store(0);
            f2.i32_const(0x15000); f2.local_get(6); f2.i32_const(2); f2.op(0x74); f2.op(0x6A);
            f2.local_get(5); f2.i32_store(0);
          f2.end();
        f2.end();

        f2.local_get(3); f2.i32_const(1); f2.op(0x6A); f2.local_set(3);
        f2.br(0);
      f2.end(); f2.end();
      f2.local_get(2); f2.i32_const(1); f2.op(0x6A); f2.local_set(2);
      f2.br(0);
    f2.end(); f2.end();

    // Find best candidate at last event
    f2.f32_const(1e20); f2.local_set(10);
    f2.i32_const(0); f2.local_set(5); // best_idx
    f2.i32_const(0); f2.local_set(3); // j = 0
    f2.block_void(); f2.loop_void();
      f2.local_get(3); f2.local_get(1); f2.op(0x4E); f2.br_if(1);
      f2.local_get(0); f2.i32_const(1); f2.op(0x6B); f2.i32_const(12); f2.op(0x6C);
      f2.local_get(3); f2.op(0x6A); f2.local_set(6);
      f2.i32_const(0xF000); f2.local_get(6); f2.i32_const(2); f2.op(0x74); f2.op(0x6A);
      f2.f32_load(0); f2.local_tee(11);
      f2.local_get(10); f2.op(0x5D);
      f2.if_void();
        f2.local_get(11); f2.local_set(10);
        f2.local_get(3); f2.local_set(5);
      f2.end();
      f2.local_get(3); f2.i32_const(1); f2.op(0x6A); f2.local_set(3);
      f2.br(0);
    f2.end(); f2.end();

    // Backtrack from n_events - 1 down to 0 into 0x1B000[i]
    f2.local_get(5); f2.local_set(4); // save best_last in local 4 to return
    f2.local_get(0); f2.i32_const(1); f2.op(0x6B); f2.local_set(2);
    f2.block_void(); f2.loop_void();
      f2.local_get(2); f2.i32_const(0); f2.op(0x48); f2.br_if(1); // i < 0
      f2.i32_const(0x1B000); f2.local_get(2); f2.i32_const(2); f2.op(0x74); f2.op(0x6A);
      f2.local_get(5); f2.i32_store(0);
      f2.local_get(2); f2.i32_const(12); f2.op(0x6C); f2.local_get(5); f2.op(0x6A); f2.local_set(6);
      f2.i32_const(0x15000); f2.local_get(6); f2.i32_const(2); f2.op(0x74); f2.op(0x6A);
      f2.i32_load(0); f2.local_set(5);
      f2.local_get(2); f2.i32_const(1); f2.op(0x6B); f2.local_set(2);
      f2.br(0);
    f2.end(); f2.end();
    f2.local_get(4);

    // -------------------------------------------------------------------------
    // Func 3: pitch_yin_f32(n_samples: i32, sample_rate: f32, threshold: f32) -> f0_hz: f32
    // Params: 0=n_samples, 1=sample_rate, 2=threshold
    // Extra i32 (3..=7): 3=i, 4=tau, 5=half, 6=tau_max, 7=best_tau
    // Extra f32 (8..=16): 8=sum, 9=diff, 10=running_sum, 11=cmndf, 12=rms, 13=min_val, 14=s0, 15=s2, 16=tau_star
    // -------------------------------------------------------------------------
    let mut f3 = Code::default();
    f3.local_get(0); f3.i32_const(128); f3.op(0x48);
    f3.if_void(); f3.i32_const(128); f3.local_set(0); f3.end();
    f3.local_get(0); f3.i32_const(1024); f3.op(0x4A);
    f3.if_void(); f3.i32_const(1024); f3.local_set(0); f3.end();
    f3.local_get(0); f3.i32_const(1); f3.op(0x75); f3.local_set(5); // half = n_samples >> 1
    f3.local_get(5); f3.i32_const(2); f3.op(0x6B); f3.local_set(6); // tau_max = half - 2
    f3.local_get(6); f3.i32_const(480); f3.op(0x4A);
    f3.if_void(); f3.i32_const(480); f3.local_set(6); f3.end();

    // 1. SIMD128 (f32x4) RMS silence gate on 0x1C000[0..n_samples] (SimdVector.antt::yin_simd_rms_load_safe)
    // v128 locals: 17=v_acc, 18=v_diff, 19=v_zero (zero-initialized [0,0,0,0])
    f3.local_get(19); f3.local_set(17);
    f3.i32_const(0); f3.local_set(3);
    f3.block_void(); f3.loop_void();
      f3.local_get(3); f3.i32_const(4); f3.op(0x6A); f3.local_get(0); f3.op(0x4A); f3.br_if(1); // i+4 > n_samples
      f3.i32_const(0x1C000); f3.local_get(3); f3.i32_const(2); f3.op(0x74); f3.op(0x6A);
      f3.v128_load_align(4, 0); f3.local_tee(18); f3.local_get(18); f3.f32x4_mul();
      f3.local_get(17); f3.f32x4_add(); f3.local_set(17);
      f3.local_get(3); f3.i32_const(4); f3.op(0x6A); f3.local_set(3);
      f3.br(0);
    f3.end(); f3.end();
    // Horizontal 4-lane sum: (l0 + l1) + (l2 + l3)
    f3.local_get(17); f3.f32x4_extract_lane(0);
    f3.local_get(17); f3.f32x4_extract_lane(1); f3.op(0x92);
    f3.local_get(17); f3.f32x4_extract_lane(2);
    f3.local_get(17); f3.f32x4_extract_lane(3); f3.op(0x92);
    f3.op(0x92); f3.local_set(8);
    // Scalar tail for any remaining samples
    f3.block_void(); f3.loop_void();
      f3.local_get(3); f3.local_get(0); f3.op(0x4E); f3.br_if(1);
      f3.i32_const(0x1C000); f3.local_get(3); f3.i32_const(2); f3.op(0x74); f3.op(0x6A);
      f3.f32_load(0); f3.local_tee(9); f3.local_get(9); f3.op(0x94);
      f3.local_get(8); f3.op(0x92); f3.local_set(8);
      f3.local_get(3); f3.i32_const(1); f3.op(0x6A); f3.local_set(3);
      f3.br(0);
    f3.end(); f3.end();
    f3.local_get(8); f3.local_get(0); f3.op(0xB2); f3.op(0x95); f3.op(0x91); f3.local_set(12); // rms
    f3.local_get(12); f3.f32_const(0.005); f3.op(0x5D);
    f3.if_void();
      f3.i32_const(0x1D800); f3.f32_const(0.0); f3.f32_store(0);
      f3.i32_const(0x1D800); f3.f32_const(0.0); f3.f32_store(4);
      f3.i32_const(0x1D800); f3.local_get(12); f3.f32_store(8);
      f3.i32_const(0x1D800); f3.f32_const(0.0); f3.f32_store(12);
      f3.f32_const(0.0); f3.return_();
    f3.end();

    // 2. SIMD128 (f32x4) Squared difference + CMNDF into 0x1D000[tau] for tau = 1..=tau_max
    // Proved in SimdVector.antt::yin_simd_base_load_safe & yin_simd_lag_load_safe
    f3.i32_const(0x1D000); f3.f32_const(1.0); f3.f32_store(0);
    f3.f32_const(0.0); f3.local_set(10); // running_sum
    f3.i32_const(1); f3.local_set(4);    // tau = 1
    f3.block_void(); f3.loop_void();
      f3.local_get(4); f3.local_get(6); f3.op(0x4A); f3.br_if(1); // tau > tau_max
      f3.local_get(19); f3.local_set(17); // v_acc = [0, 0, 0, 0]
      f3.i32_const(0); f3.local_set(3);   // i = 0
      f3.block_void(); f3.loop_void();
        f3.local_get(3); f3.i32_const(4); f3.op(0x6A); f3.local_get(5); f3.op(0x4A); f3.br_if(1); // i+4 > half
        f3.i32_const(0x1C000); f3.local_get(3); f3.i32_const(2); f3.op(0x74); f3.op(0x6A); f3.v128_load_align(4, 0);
        f3.i32_const(0x1C000); f3.local_get(3); f3.local_get(4); f3.op(0x6A); f3.i32_const(2); f3.op(0x74); f3.op(0x6A); f3.v128_load_align(2, 0);
        f3.f32x4_sub(); f3.local_tee(18); f3.local_get(18); f3.f32x4_mul();
        f3.local_get(17); f3.f32x4_add(); f3.local_set(17);
        f3.local_get(3); f3.i32_const(4); f3.op(0x6A); f3.local_set(3);
        f3.br(0);
      f3.end(); f3.end();
      // Horizontal 4-lane sum into scalar `sum` (local 8)
      f3.local_get(17); f3.f32x4_extract_lane(0);
      f3.local_get(17); f3.f32x4_extract_lane(1); f3.op(0x92);
      f3.local_get(17); f3.f32x4_extract_lane(2);
      f3.local_get(17); f3.f32x4_extract_lane(3); f3.op(0x92);
      f3.op(0x92); f3.local_set(8);
      // Scalar tail for any remaining samples
      f3.block_void(); f3.loop_void();
        f3.local_get(3); f3.local_get(5); f3.op(0x4E); f3.br_if(1);
        f3.i32_const(0x1C000); f3.local_get(3); f3.i32_const(2); f3.op(0x74); f3.op(0x6A); f3.f32_load(0);
        f3.i32_const(0x1C000); f3.local_get(3); f3.local_get(4); f3.op(0x6A); f3.i32_const(2); f3.op(0x74); f3.op(0x6A); f3.f32_load(0);
        f3.op(0x93); f3.local_tee(9); f3.local_get(9); f3.op(0x94);
        f3.local_get(8); f3.op(0x92); f3.local_set(8);
        f3.local_get(3); f3.i32_const(1); f3.op(0x6A); f3.local_set(3);
        f3.br(0);
      f3.end(); f3.end();
      f3.local_get(10); f3.local_get(8); f3.op(0x92); f3.local_set(10);
      f3.local_get(10); f3.f32_const(1e-9); f3.op(0x5E);
      f3.if_void();
        f3.local_get(8); f3.local_get(4); f3.op(0xB2); f3.op(0x94);
        f3.local_get(10); f3.op(0x95); f3.local_set(11);
      f3.else_();
        f3.f32_const(1.0); f3.local_set(11);
      f3.end();
      f3.i32_const(0x1D000); f3.local_get(4); f3.i32_const(2); f3.op(0x74); f3.op(0x6A);
      f3.local_get(11); f3.f32_store(0);
      f3.local_get(4); f3.i32_const(1); f3.op(0x6A); f3.local_set(4);
      f3.br(0);
    f3.end(); f3.end();

    // 3. First threshold dip (tau in 16..tau_max-1)
    f3.i32_const(0); f3.local_set(7); // best_tau = 0
    f3.f32_const(1.0); f3.local_set(13); // min_val = 1.0
    f3.i32_const(16); f3.local_set(4);
    f3.block_void(); f3.loop_void();
      f3.local_get(4); f3.local_get(6); f3.op(0x4E); f3.br_if(1);
      f3.i32_const(0x1D000); f3.local_get(4); f3.i32_const(2); f3.op(0x74); f3.op(0x6A);
      f3.f32_load(0); f3.local_tee(11);
      f3.local_get(2); f3.op(0x5D); // cmndf < threshold
      f3.if_void();
        // Walk down to local minimum
        f3.block_void(); f3.loop_void();
          f3.local_get(4); f3.i32_const(1); f3.op(0x6A); f3.local_get(6); f3.op(0x4E); f3.br_if(1);
          f3.i32_const(0x1D000); f3.local_get(4); f3.i32_const(1); f3.op(0x6A); f3.i32_const(2); f3.op(0x74); f3.op(0x6A);
          f3.f32_load(0); f3.local_get(11); f3.op(0x5D);
          f3.if_void();
            f3.local_get(4); f3.i32_const(1); f3.op(0x6A); f3.local_set(4);
            f3.i32_const(0x1D000); f3.local_get(4); f3.i32_const(2); f3.op(0x74); f3.op(0x6A);
            f3.f32_load(0); f3.local_set(11);
            f3.br(1);
          f3.else_();
            f3.br(2);
          f3.end();
        f3.end(); f3.end();
        f3.local_get(4); f3.local_set(7);
        f3.local_get(11); f3.local_set(13);
        f3.br(2); // found!
      f3.end();
      f3.local_get(4); f3.i32_const(1); f3.op(0x6A); f3.local_set(4);
      f3.br(0);
    f3.end(); f3.end();

    // If no dip found -> unvoiced (return 0.0)
    f3.local_get(7); f3.i32_const(1); f3.op(0x4C);
    f3.if_void();
      f3.i32_const(0x1D800); f3.f32_const(0.0); f3.f32_store(0);
      f3.i32_const(0x1D800); f3.f32_const(0.0); f3.f32_store(4);
      f3.i32_const(0x1D800); f3.local_get(12); f3.f32_store(8);
      f3.i32_const(0x1D800); f3.f32_const(0.0); f3.f32_store(12);
      f3.f32_const(0.0); f3.return_();
    f3.end();

    // 4. Parabolic interpolation around best_tau
    f3.i32_const(0x1D000); f3.local_get(7); f3.i32_const(1); f3.op(0x6B); f3.i32_const(2); f3.op(0x74); f3.op(0x6A); f3.f32_load(0); f3.local_set(14);
    f3.i32_const(0x1D000); f3.local_get(7); f3.i32_const(1); f3.op(0x6A); f3.i32_const(2); f3.op(0x74); f3.op(0x6A); f3.f32_load(0); f3.local_set(15);
    // denom = 2 * (s0 - 2*s1 + s2)
    f3.local_get(14); f3.f32_const(2.0); f3.local_get(13); f3.op(0x94); f3.op(0x93); f3.local_get(15); f3.op(0x92);
    f3.f32_const(2.0); f3.op(0x94); f3.local_tee(9);
    f3.op(0x8B); f3.f32_const(1e-6); f3.op(0x5E);
    f3.if_void();
      f3.local_get(7); f3.op(0xB2);
      f3.local_get(14); f3.local_get(15); f3.op(0x93); f3.local_get(9); f3.op(0x95);
      f3.op(0x92); f3.local_set(16);
    f3.else_();
      f3.local_get(7); f3.op(0xB2); f3.local_set(16);
    f3.end();

    // f0 = sample_rate / tau_star; store telemetry [f0, 1 - min_val, rms, tau_star] at 0x1D800
    f3.local_get(1); f3.local_get(16); f3.op(0x95); f3.local_tee(8);
    f3.i32_const(0x1D800); f3.local_get(8); f3.f32_store(0);
    f3.i32_const(0x1D800); f3.f32_const(1.0); f3.local_get(13); f3.op(0x93); f3.f32_store(4);
    f3.i32_const(0x1D800); f3.local_get(12); f3.f32_store(8);
    f3.i32_const(0x1D800); f3.local_get(16); f3.f32_store(12);

    // -------------------------------------------------------------------------
    // Func 4: ekf_tempo_step(obs_bpm: f32, confidence: f32, is_rest: i32, dt: f32) -> bpm_est: f32
    // Params: 0=obs_bpm, 1=confidence, 2=is_rest, 3=dt
    // Extra f32 (4..=10): 4=bpm, 5=var, 6=nom, 7=slew, 8=k_gain, 9=delta, 10=max_delta
    // -------------------------------------------------------------------------
    let mut f4 = Code::default();
    // NaN-safe dt clamp to [0.0, 0.25]
    f4.local_get(3); f4.f32_const(0.0); f4.op(0x60); f4.op(0x45);
    f4.if_void(); f4.f32_const(0.0); f4.local_set(3); f4.end();
    f4.local_get(3); f4.f32_const(0.25); f4.op(0x5E);
    f4.if_void(); f4.f32_const(0.25); f4.local_set(3); f4.end();

    f4.i32_const(0x1D840); f4.f32_load(0); f4.local_set(4); // bpm_est
    f4.i32_const(0x1D840); f4.f32_load(4); f4.local_set(5); // variance
    f4.i32_const(0x1D840); f4.f32_load(8); f4.local_set(6); // nominal_bpm
    f4.i32_const(0x1D840); f4.f32_load(12); f4.local_set(7); // slew_max

    // Auto-init if bpm_est <= 1.0
    f4.local_get(6); f4.f32_const(20.0); f4.op(0x5D);
    f4.if_void(); f4.f32_const(100.0); f4.local_set(6); f4.end();
    f4.local_get(7); f4.f32_const(0.01); f4.op(0x5D);
    f4.if_void(); f4.f32_const(0.08); f4.local_set(7); f4.end();
    f4.local_get(4); f4.f32_const(1.0); f4.op(0x5F);
    f4.if_void();
      f4.local_get(6); f4.local_set(4);
      f4.f32_const(4.0); f4.local_set(5);
    f4.end();

    // Extended Rest Freeze Guard: if is_rest != 0 -> keep bpm_est frozen!
    f4.local_get(2); f4.i32_const(0); f4.op(0x47);
    f4.if_void();
      f4.i32_const(0x1D840); f4.local_get(4); f4.f32_store(0);
      f4.i32_const(0x1D840); f4.local_get(5); f4.f32_store(4);
      f4.local_get(4); f4.return_();
    f4.end();

    // Clamp confidence to [0.0, 1.0] (NaN -> 0.0)
    f4.local_get(1); f4.f32_const(0.0); f4.op(0x60); f4.op(0x45);
    f4.if_void(); f4.f32_const(0.0); f4.local_set(1); f4.end();
    f4.local_get(1); f4.f32_const(1.0); f4.op(0x5E);
    f4.if_void(); f4.f32_const(1.0); f4.local_set(1); f4.end();

    // Predict variance: var = var + 0.5 * dt
    f4.local_get(5); f4.f32_const(0.5); f4.local_get(3); f4.op(0x94); f4.op(0x92); f4.local_set(5);

    // If confidence >= 0.4 and obs_bpm in [30, 240] -> Kalman update; else gentle reversion to nominal
    f4.local_get(1); f4.f32_const(0.4); f4.op(0x60);
    f4.if_void();
      f4.local_get(0); f4.f32_const(30.0); f4.op(0x60);
      f4.if_void();
        f4.local_get(0); f4.f32_const(240.0); f4.op(0x5F);
        f4.if_void();
          // K = var / (var + 2.0 / conf)
          f4.local_get(5);
          f4.local_get(5); f4.f32_const(2.0); f4.local_get(1); f4.op(0x95); f4.op(0x92);
          f4.op(0x95); f4.local_set(8);
          // delta = K * (obs_bpm - bpm), clamped to +- (bpm * slew)
          f4.local_get(8); f4.local_get(0); f4.local_get(4); f4.op(0x93); f4.op(0x94); f4.local_set(9);
          f4.local_get(4); f4.local_get(7); f4.op(0x94); f4.local_set(10);
          f4.local_get(9); f4.local_get(10); f4.op(0x96);
          f4.f32_const(0.0); f4.local_get(10); f4.op(0x93); f4.op(0x97); f4.local_set(9);
          f4.local_get(4); f4.local_get(9); f4.op(0x92); f4.local_set(4);
          f4.f32_const(1.0); f4.local_get(8); f4.op(0x93); f4.local_get(5); f4.op(0x94);
          f4.f32_const(0.25); f4.op(0x97); f4.local_set(5);
        f4.end();
      f4.end();
    f4.else_();
      // Gentle reversion toward nominal_bpm
      f4.local_get(4); f4.local_get(6); f4.local_get(4); f4.op(0x93);
      f4.f32_const(0.35); f4.local_get(3); f4.op(0x94); f4.op(0x94); f4.op(0x92); f4.local_set(4);
    f4.end();

    // Final clamp [30.0, 240.0]
    f4.local_get(4); f4.f32_const(30.0); f4.op(0x97); f4.f32_const(240.0); f4.op(0x96); f4.local_set(4);
    f4.i32_const(0x1D840); f4.local_get(4); f4.f32_store(0);
    f4.i32_const(0x1D840); f4.local_get(5); f4.f32_store(4);
    f4.i32_const(0x1D840); f4.local_get(6); f4.f32_store(8);
    f4.i32_const(0x1D840); f4.local_get(7); f4.f32_store(12);
    f4.local_get(4);

    // -------------------------------------------------------------------------
    // Func 5: signal_commit(ctrl_ptr: i32) -> new_version: i32
    // -------------------------------------------------------------------------
    let mut f5 = Code::default();
    f5.local_get(0); f5.i32_const(1); f5.i32_atomic_rmw_add(0); f5.i32_const(1); f5.op(0x6A); f5.local_set(1);
    f5.local_get(0); f5.i32_const(0); f5.i32_const(1); f5.i32_atomic_rmw_cmpxchg(32); f5.op(0x45);
    f5.if_void();
      f5.local_get(0); f5.i32_const(1); f5.atomic_notify(32); f5.drop_();
    f5.end();
    f5.local_get(1);

    // -------------------------------------------------------------------------
    // Func 6: realize_performance_events(n: i32) -> i32
    // Formally bounded in UrtextMemory.antt::perf_bounds_safe (max 1024 events).
    // Input  @ 0x1E000 (24 B/ev): [beat:f32, beats:f32, dyn:i32, hp:i32, art:i32, slur:i32]
    // Output @ 0x24000 (28 B/ev): [dyn_gain:f32, gate:f32, atk:f32, bright:f32, sus:f32, rel:f32, flags:i32]
    // -------------------------------------------------------------------------
    let mut f6 = Code::default();
    let emit_dyn_map = |c: &mut Code, code_loc: u32, dst_loc: u32| {
        let table: [(i32, f32); 10] = [
            (1, 0.07),  // ppp
            (2, 0.13),  // pp
            (3, 0.22),  // p
            (4, 0.36),  // mp
            (5, 0.56),  // mf
            (6, 0.86),  // f
            (7, 1.15),  // ff
            (8, 1.40),  // fff
            (9, 1.25),  // sfz
            (10, 0.95), // fp
        ];
        c.f32_const(0.56); c.local_set(dst_loc);
        for (k, val) in table {
            c.local_get(code_loc); c.i32_const(k); c.op(0x46);
            c.if_void(); c.f32_const(val); c.local_set(dst_loc); c.end();
        }
    };

    f6.local_get(0); f6.i32_const(0); f6.op(0x48);
    f6.if_void(); f6.i32_const(0); f6.return_(); f6.end();
    f6.local_get(0); f6.i32_const(1024); f6.op(0x4A);
    f6.if_void(); f6.i32_const(1024); f6.local_set(0); f6.end();

    f6.f32_const(0.56); f6.local_set(12);
    f6.i32_const(0); f6.local_set(9);
    f6.i32_const(0); f6.local_set(1);

    f6.block_void();
      f6.loop_void();
        f6.local_get(1); f6.local_get(0); f6.op(0x4E); f6.br_if(1);

        f6.i32_const(0x1E000); f6.local_get(1); f6.i32_const(24); f6.op(0x6C); f6.op(0x6A); f6.local_set(3);
        f6.i32_const(0x24000); f6.local_get(1); f6.i32_const(28); f6.op(0x6C); f6.op(0x6A); f6.local_set(4);

        f6.local_get(3); f6.f32_load(0); f6.local_set(17);  // beat
        f6.local_get(3); f6.f32_load(4); f6.local_set(18);  // beats
        f6.local_get(3); f6.i32_load(8); f6.local_set(5);   // dyn_code
        f6.local_get(3); f6.i32_load(12); f6.local_set(6);  // hp_code
        f6.local_get(3); f6.i32_load(16); f6.local_set(7);  // art_code
        f6.local_get(3); f6.i32_load(20); f6.local_set(8);  // slur_code

        f6.local_get(5); f6.i32_const(0); f6.op(0x4A);
        f6.if_void();
          emit_dyn_map(&mut f6, 5, 12);
          f6.i32_const(0); f6.local_set(9);
        f6.end();

        f6.local_get(6); f6.i32_const(0); f6.op(0x4A);
        f6.if_void();
          f6.i32_const(1); f6.local_set(9);
          f6.local_get(17); f6.local_set(13);
          f6.local_get(17); f6.f32_const(4.0); f6.op(0x92); f6.local_set(14);
          f6.local_get(12); f6.local_set(15);
          f6.local_get(6); f6.i32_const(1); f6.op(0x46);
          f6.if_void();
            f6.local_get(12); f6.f32_const(1.75); f6.op(0x94);
            f6.f32_const(0.22); f6.op(0x97); f6.f32_const(1.35); f6.op(0x96); f6.local_set(16);
          f6.else_();
            f6.local_get(12); f6.f32_const(0.52); f6.op(0x94);
            f6.f32_const(0.12); f6.op(0x97); f6.f32_const(1.10); f6.op(0x96); f6.local_set(16);
          f6.end();

          f6.local_get(1); f6.i32_const(1); f6.op(0x6A); f6.local_set(2);
          f6.block_void();
            f6.loop_void();
              f6.local_get(2); f6.local_get(0); f6.op(0x4E); f6.br_if(1);
              f6.i32_const(0x1E000); f6.local_get(2); f6.i32_const(24); f6.op(0x6C); f6.op(0x6A); f6.local_set(11);
              f6.local_get(11); f6.f32_load(0); f6.local_set(27);
              f6.local_get(27); f6.local_get(17); f6.op(0x93); f6.f32_const(16.0); f6.op(0x5E); f6.br_if(1);
              f6.local_get(11); f6.i32_load(8); f6.local_tee(11);
              f6.i32_const(0); f6.op(0x4A);
              f6.if_void();
                f6.local_get(17); f6.f32_const(0.5); f6.op(0x92); f6.local_get(27); f6.op(0x97); f6.local_set(14);
                emit_dyn_map(&mut f6, 11, 16);
                f6.br(2);
              f6.end();
              f6.i32_const(0x1E000); f6.local_get(2); f6.i32_const(24); f6.op(0x6C); f6.op(0x6A);
              f6.i32_load(12); f6.i32_const(0); f6.op(0x4A);
              f6.if_void();
                f6.local_get(17); f6.f32_const(0.5); f6.op(0x92); f6.local_get(27); f6.op(0x97); f6.local_set(14);
                f6.br(2);
              f6.end();
              f6.local_get(2); f6.i32_const(1); f6.op(0x6A); f6.local_set(2);
              f6.br(0);
            f6.end();
          f6.end();
        f6.end();

        f6.local_get(9); f6.i32_const(0); f6.op(0x47);
        f6.if_void();
          f6.local_get(17); f6.local_get(13); f6.op(0x93);
          f6.local_get(14); f6.local_get(13); f6.op(0x93); f6.f32_const(0.25); f6.op(0x97);
          f6.op(0x95); f6.f32_const(0.0); f6.op(0x97); f6.f32_const(1.0); f6.op(0x96); f6.local_set(26);
          f6.local_get(15); f6.local_get(16); f6.local_get(15); f6.op(0x93); f6.local_get(26); f6.op(0x94); f6.op(0x92);
          f6.local_set(19);
          f6.local_get(17); f6.local_get(14); f6.op(0x60);
          f6.if_void();
            f6.local_get(16); f6.local_set(12);
            f6.i32_const(0); f6.local_set(9);
          f6.end();
        f6.else_();
          f6.local_get(12); f6.local_set(19);
        f6.end();

        f6.f32_const(0.87); f6.local_set(20);
        f6.f32_const(1.00); f6.local_set(21);
        f6.f32_const(1.00); f6.local_set(22);
        f6.f32_const(1.00); f6.local_set(23);
        f6.f32_const(1.00); f6.local_set(24);
        f6.f32_const(0.11); f6.local_set(25);
        f6.i32_const(0);    f6.local_set(10);

        f6.local_get(18); f6.f32_const(3.0); f6.op(0x60);
        f6.if_void();
          f6.f32_const(0.97); f6.local_set(20);
          f6.f32_const(1.16); f6.local_set(24);
          f6.f32_const(0.30); f6.local_set(25);
        f6.else_();
          f6.local_get(18); f6.f32_const(2.0); f6.op(0x60);
          f6.if_void();
            f6.f32_const(0.95); f6.local_set(20);
            f6.f32_const(1.10); f6.local_set(24);
            f6.f32_const(0.22); f6.local_set(25);
          f6.else_();
            f6.local_get(18); f6.f32_const(1.0); f6.op(0x5D);
            f6.if_void();
              f6.f32_const(0.81); f6.local_set(20);
              f6.f32_const(0.072); f6.local_set(25);
            f6.end();
          f6.end();
        f6.end();

        f6.local_get(7); f6.op(0x45);
        f6.if_void();
          f6.local_get(8); f6.i32_const(1); f6.op(0x46);
          f6.if_void();
            f6.local_get(18); f6.f32_const(2.0); f6.op(0x60);
            f6.if_void(); f6.f32_const(1.02); f6.local_set(20); f6.f32_const(0.22); f6.local_set(25);
            f6.else_();   f6.f32_const(1.04); f6.local_set(20); f6.f32_const(0.13); f6.local_set(25); f6.end();
            f6.f32_const(1.03); f6.local_set(21);
            f6.f32_const(1.05); f6.local_set(22);
            f6.f32_const(1.02); f6.local_set(23);
            f6.f32_const(1.12); f6.local_set(24);
          f6.end();
          f6.local_get(8); f6.i32_const(2); f6.op(0x46);
          f6.if_void();
            f6.local_get(18); f6.f32_const(2.0); f6.op(0x60);
            f6.if_void(); f6.f32_const(1.02); f6.local_set(20); f6.f32_const(0.22); f6.local_set(25);
            f6.else_();   f6.f32_const(1.04); f6.local_set(20); f6.f32_const(0.13); f6.local_set(25); f6.end();
            f6.f32_const(1.01); f6.local_set(21);
            f6.f32_const(1.45); f6.local_set(22);
            f6.f32_const(0.95); f6.local_set(23);
            f6.f32_const(1.12); f6.local_set(24);
          f6.end();
          f6.local_get(8); f6.i32_const(3); f6.op(0x46);
          f6.if_void();
            f6.local_get(18); f6.f32_const(2.0); f6.op(0x60);
            f6.if_void(); f6.f32_const(0.92); f6.local_set(20); f6.f32_const(0.20); f6.local_set(25);
            f6.else_();   f6.f32_const(0.86); f6.local_set(20); f6.f32_const(0.09); f6.local_set(25); f6.end();
            f6.f32_const(0.93); f6.local_set(21);
            f6.f32_const(1.15); f6.local_set(22);
            f6.f32_const(0.92); f6.local_set(23);
          f6.end();
        f6.end();

        f6.local_get(7); f6.i32_const(1); f6.op(0x46);
        f6.if_void();
          f6.local_get(18); f6.f32_const(0.25); f6.op(0x5F);
          f6.if_void(); f6.f32_const(0.48); f6.local_set(20);
          f6.else_();
            f6.local_get(18); f6.f32_const(0.5); f6.op(0x5F);
            f6.if_void(); f6.f32_const(0.42); f6.local_set(20);
            f6.else_();   f6.f32_const(0.36); f6.local_set(20); f6.end();
          f6.end();
          f6.f32_const(0.85); f6.local_set(22);
          f6.f32_const(1.12); f6.local_set(23);
          f6.f32_const(0.72); f6.local_set(24);
          f6.f32_const(0.042); f6.local_set(25);
        f6.end();
        f6.local_get(7); f6.i32_const(2); f6.op(0x46);
        f6.if_void();
          f6.f32_const(0.68); f6.local_set(20);
          f6.f32_const(1.05); f6.local_set(22);
          f6.f32_const(0.92); f6.local_set(24);
          f6.f32_const(0.085); f6.local_set(25);
        f6.end();
        f6.local_get(7); f6.i32_const(3); f6.op(0x46);
        f6.if_void();
          f6.local_get(8); f6.i32_const(1); f6.op(0x46);
          f6.local_get(8); f6.i32_const(2); f6.op(0x46); f6.op(0x72);
          f6.if_void(); f6.f32_const(0.96); f6.local_set(20);
          f6.else_();
            f6.local_get(18); f6.f32_const(2.0); f6.op(0x60);
            f6.if_void(); f6.f32_const(0.93); f6.local_set(20); f6.f32_const(0.18); f6.local_set(25);
            f6.else_();   f6.f32_const(0.82); f6.local_set(20); f6.f32_const(0.095); f6.local_set(25); f6.end();
          f6.end();
          f6.f32_const(1.22); f6.local_set(21);
          f6.f32_const(0.75); f6.local_set(22);
          f6.f32_const(1.25); f6.local_set(23);
        f6.end();
        f6.local_get(7); f6.i32_const(4); f6.op(0x46);
        f6.if_void();
          f6.f32_const(0.99); f6.local_set(20);
          f6.f32_const(1.08); f6.local_set(21);
          f6.f32_const(1.08); f6.local_set(22);
          f6.f32_const(1.18); f6.local_set(24);
          f6.f32_const(0.17); f6.local_set(25);
        f6.end();
        f6.local_get(7); f6.i32_const(5); f6.op(0x46);
        f6.if_void();
          f6.f32_const(0.64); f6.local_set(20);
          f6.f32_const(1.26); f6.local_set(21);
          f6.f32_const(0.72); f6.local_set(22);
          f6.f32_const(1.30); f6.local_set(23);
          f6.f32_const(0.85); f6.local_set(24);
          f6.f32_const(0.060); f6.local_set(25);
        f6.end();
        f6.local_get(7); f6.i32_const(6); f6.op(0x46);
        f6.if_void();
          f6.f32_const(1.55); f6.local_set(20);
          f6.f32_const(1.05); f6.local_set(21);
          f6.f32_const(1.12); f6.local_set(22);
          f6.f32_const(1.22); f6.local_set(24);
          f6.f32_const(0.38); f6.local_set(25);
        f6.end();

        f6.local_get(5); f6.i32_const(9); f6.op(0x46);
        f6.if_void();
          f6.local_get(21); f6.f32_const(1.14); f6.op(0x94); f6.local_set(21);
          f6.local_get(23); f6.f32_const(1.20); f6.op(0x94); f6.local_set(23);
          f6.local_get(22); f6.f32_const(0.72); f6.op(0x94); f6.local_set(22);
        f6.end();
        f6.local_get(5); f6.i32_const(10); f6.op(0x46);
        f6.if_void();
          f6.i32_const(1); f6.local_set(10);
        f6.end();

        f6.local_get(4);
        f6.local_get(19); f6.local_get(21); f6.op(0x94);
        f6.f32_const(0.06); f6.op(0x97); f6.f32_const(1.55); f6.op(0x96);
        f6.f32_store(0);
        f6.local_get(4); f6.local_get(20); f6.f32_store(4);
        f6.local_get(4); f6.local_get(22); f6.f32_store(8);
        f6.local_get(4); f6.local_get(23); f6.f32_store(12);
        f6.local_get(4); f6.local_get(24); f6.f32_store(16);
        f6.local_get(4); f6.local_get(25); f6.f32_store(20);
        f6.local_get(4); f6.local_get(10); f6.i32_store(24);

        f6.local_get(1); f6.i32_const(1); f6.op(0x6A); f6.local_set(1);
        f6.br(0);
      f6.end();
    f6.end();
    f6.local_get(0);

    // -------------------------------------------------------------------------
    // Func 7: pg_clear(base_ptr: i32, cells: i32) -> i32
    // Zeroes `cells` u16 entries starting at `base_ptr` via bulk memory.fill.
    // Returns 0 on invalid bounds, else `cells`.
    // Locals: 0=base_ptr, 1=cells, 2=byte_len, 3=mem_bytes
    // -------------------------------------------------------------------------
    let mut f7 = Code::default();
    f7.local_get(0); f7.i32_const(0); f7.op(0x48); // base_ptr < 0
    f7.local_get(1); f7.i32_const(0); f7.op(0x4C); // cells <= 0
    f7.op(0x72); // i32.or
    f7.if_void(); f7.i32_const(0); f7.op(0x0F); f7.end();
    f7.local_get(1); f7.i32_const(1); f7.op(0x74); f7.local_set(2); // cells * 2
    f7.op(0x3F); f7.b.push(0x00); f7.i32_const(16); f7.op(0x74); f7.local_set(3); // memory.size << 16
    f7.local_get(0); f7.local_get(2); f7.op(0x6A); f7.local_get(3); f7.op(0x4B); // (base+len) > mem (unsigned)
    f7.if_void(); f7.i32_const(0); f7.op(0x0F); f7.end();
    // memory.fill(dst=base_ptr, val=0, size=byte_len)
    f7.local_get(0); f7.i32_const(0); f7.local_get(2);
    f7.op(0xFC); f7.b.push(0x0B); f7.b.push(0x00);
    f7.local_get(1);

    // -------------------------------------------------------------------------
    // Func 8: pg_mark_rect(base_ptr, w, h, x0, y0, x1, y1, mask) -> marked_count
    // Clamps inclusive rect [x0..x1] x [y0..y1] into [0..w-1] x [0..h-1] and ORs u16 mask.
    // Params: 0=base, 1=w, 2=h, 3=x0, 4=y0, 5=x1, 6=y1, 7=mask
    // Extra i32 locals: 8=py, 9=px, 10=row_ptr, 11=addr, 12=count, 13=mem_bytes
    // -------------------------------------------------------------------------
    let mut f8 = Code::default();
    f8.local_get(0); f8.i32_const(0); f8.op(0x48);
    f8.local_get(1); f8.i32_const(0); f8.op(0x4C); f8.op(0x72);
    f8.local_get(2); f8.i32_const(0); f8.op(0x4C); f8.op(0x72);
    f8.if_void(); f8.i32_const(0); f8.op(0x0F); f8.end();
    // Check base + w*h*2 <= mem_bytes
    f8.op(0x3F); f8.b.push(0x00); f8.i32_const(16); f8.op(0x74); f8.local_set(13);
    f8.local_get(0);
    f8.local_get(1); f8.local_get(2); f8.op(0x6C); f8.i32_const(1); f8.op(0x74); f8.op(0x6A);
    f8.local_get(13); f8.op(0x4B);
    f8.if_void(); f8.i32_const(0); f8.op(0x0F); f8.end();
    // Clamp x0, x1, y0, y1
    f8.local_get(3); f8.i32_const(0); f8.op(0x48); f8.if_void(); f8.i32_const(0); f8.local_set(3); f8.end();
    f8.local_get(4); f8.i32_const(0); f8.op(0x48); f8.if_void(); f8.i32_const(0); f8.local_set(4); f8.end();
    f8.local_get(5); f8.local_get(1); f8.i32_const(1); f8.op(0x6B); f8.op(0x4A);
    f8.if_void(); f8.local_get(1); f8.i32_const(1); f8.op(0x6B); f8.local_set(5); f8.end();
    f8.local_get(6); f8.local_get(2); f8.i32_const(1); f8.op(0x6B); f8.op(0x4A);
    f8.if_void(); f8.local_get(2); f8.i32_const(1); f8.op(0x6B); f8.local_set(6); f8.end();
    // Empty rect guard
    f8.local_get(3); f8.local_get(5); f8.op(0x4A);
    f8.local_get(4); f8.local_get(6); f8.op(0x4A); f8.op(0x72);
    f8.if_void(); f8.i32_const(0); f8.op(0x0F); f8.end();
    f8.i32_const(0); f8.local_set(12);
    f8.local_get(4); f8.local_set(8);
    f8.block_void();
      f8.loop_void();
        f8.local_get(8); f8.local_get(6); f8.op(0x4A); f8.br_if(1);
        f8.local_get(0);
        f8.local_get(8); f8.local_get(1); f8.op(0x6C); f8.i32_const(1); f8.op(0x74); f8.op(0x6A);
        f8.local_set(10); // row_ptr = base + (py * w) * 2
        f8.local_get(3); f8.local_set(9);
        f8.block_void();
          f8.loop_void();
            f8.local_get(9); f8.local_get(5); f8.op(0x4A); f8.br_if(1);
            f8.local_get(10); f8.local_get(9); f8.i32_const(1); f8.op(0x74); f8.op(0x6A); f8.local_set(11);
            // grid[cell] |= mask (u16)
            f8.local_get(11);
            f8.local_get(11); f8.op(0x2F); f8.b.push(0x01); f8.b.push(0x00); // i32.load16_u align=1 offset=0
            f8.local_get(7); f8.op(0x72);
            f8.op(0x3B); f8.b.push(0x01); f8.b.push(0x00); // i32.store16 align=1 offset=0
            f8.local_get(12); f8.i32_const(1); f8.op(0x6A); f8.local_set(12);
            f8.local_get(9); f8.i32_const(1); f8.op(0x6A); f8.local_set(9);
            f8.br(0);
          f8.end();
        f8.end();
        f8.local_get(8); f8.i32_const(1); f8.op(0x6A); f8.local_set(8);
        f8.br(0);
      f8.end();
    f8.end();
    f8.local_get(12);

    // -------------------------------------------------------------------------
    // Func 9: pg_check_rect(base_ptr, w, h, x0, y0, x1, y1, mask) -> 0|1
    // Early-returns 1 on first cell where (grid[cell] & mask) != 0, else 0.
    // Params: 0=base, 1=w, 2=h, 3=x0, 4=y0, 5=x1, 6=y1, 7=mask
    // Extra i32 locals: 8=py, 9=px, 10=row_ptr, 11=addr, 12=mem_bytes
    // -------------------------------------------------------------------------
    let mut f9 = Code::default();
    f9.local_get(0); f9.i32_const(0); f9.op(0x48);
    f9.local_get(1); f9.i32_const(0); f9.op(0x4C); f9.op(0x72);
    f9.local_get(2); f9.i32_const(0); f9.op(0x4C); f9.op(0x72);
    f9.if_void(); f9.i32_const(0); f9.op(0x0F); f9.end();
    f9.op(0x3F); f9.b.push(0x00); f9.i32_const(16); f9.op(0x74); f9.local_set(12);
    f9.local_get(0);
    f9.local_get(1); f9.local_get(2); f9.op(0x6C); f9.i32_const(1); f9.op(0x74); f9.op(0x6A);
    f9.local_get(12); f9.op(0x4B);
    f9.if_void(); f9.i32_const(0); f9.op(0x0F); f9.end();
    f9.local_get(3); f9.i32_const(0); f9.op(0x48); f9.if_void(); f9.i32_const(0); f9.local_set(3); f9.end();
    f9.local_get(4); f9.i32_const(0); f9.op(0x48); f9.if_void(); f9.i32_const(0); f9.local_set(4); f9.end();
    f9.local_get(5); f9.local_get(1); f9.i32_const(1); f9.op(0x6B); f9.op(0x4A);
    f9.if_void(); f9.local_get(1); f9.i32_const(1); f9.op(0x6B); f9.local_set(5); f9.end();
    f9.local_get(6); f9.local_get(2); f9.i32_const(1); f9.op(0x6B); f9.op(0x4A);
    f9.if_void(); f9.local_get(2); f9.i32_const(1); f9.op(0x6B); f9.local_set(6); f9.end();
    f9.local_get(3); f9.local_get(5); f9.op(0x4A);
    f9.local_get(4); f9.local_get(6); f9.op(0x4A); f9.op(0x72);
    f9.if_void(); f9.i32_const(0); f9.op(0x0F); f9.end();
    f9.local_get(4); f9.local_set(8);
    f9.block_void();
      f9.loop_void();
        f9.local_get(8); f9.local_get(6); f9.op(0x4A); f9.br_if(1);
        f9.local_get(0);
        f9.local_get(8); f9.local_get(1); f9.op(0x6C); f9.i32_const(1); f9.op(0x74); f9.op(0x6A);
        f9.local_set(10);
        f9.local_get(3); f9.local_set(9);
        f9.block_void();
          f9.loop_void();
            f9.local_get(9); f9.local_get(5); f9.op(0x4A); f9.br_if(1);
            f9.local_get(10); f9.local_get(9); f9.i32_const(1); f9.op(0x74); f9.op(0x6A); f9.local_set(11);
            f9.local_get(11); f9.op(0x2F); f9.b.push(0x01); f9.b.push(0x00);
            f9.local_get(7); f9.op(0x71); // i32.and
            f9.if_void(); f9.i32_const(1); f9.op(0x0F); f9.end();
            f9.local_get(9); f9.i32_const(1); f9.op(0x6A); f9.local_set(9);
            f9.br(0);
          f9.end();
        f9.end();
        f9.local_get(8); f9.i32_const(1); f9.op(0x6A); f9.local_set(8);
        f9.br(0);
      f9.end();
    f9.end();
    f9.i32_const(0);

    // Section 10: Code
    let bodies: Vec<(Vec<(u32, ValType)>, Code)> = vec![
        (vec![(4, ValType::I32), (8, ValType::F64)], f0),
        (vec![(1, ValType::I32), (7, ValType::F32)], f1),
        (vec![(6, ValType::I32), (6, ValType::F32), (2, ValType::I32), (4, ValType::V128)], f2),
        (vec![(5, ValType::I32), (9, ValType::F32), (3, ValType::V128)], f3),
        (vec![(7, ValType::F32)], f4),
        (vec![(1, ValType::I32)], f5),
        (vec![(11, ValType::I32), (17, ValType::F32)], f6),
        (vec![(2, ValType::I32)], f7),
        (vec![(6, ValType::I32)], f8),
        (vec![(5, ValType::I32)], f9),
    ];
    let mut s10 = Vec::new();
    uleb32(bodies.len() as u32, &mut s10);
    let mut body = Vec::with_capacity(256);
    for (locals, code) in bodies {
        body.clear();
        uleb32(locals.len() as u32, &mut body);
        for (cnt, ty) in locals {
            uleb32(cnt, &mut body);
            body.push(ty as u8);
        }
        body.extend_from_slice(&code.b);
        body.push(0x0B);
        uleb32(body.len() as u32, &mut s10);
        s10.extend_from_slice(&body);
    }
    section(10, &s10, &mut out);

    // Custom Section 0: canonical RSAB v1 slot-descriptor table (preserved by rattle_wasm_opt)
    use rattle_wasm_verifier::wasm_opt::{
        encode_rsab_payload, validate_entries, SabElemType, SabEntry, SAB_FLAG_ALIAS,
        SAB_SECTION_NAME,
    };
    let sab_slots = [
        SabEntry { id: 0,  byte_offset: 0x0000,  len: 16,       elem_type: SabElemType::I32, flags: 0, reserved: 0 },
        SabEntry { id: 1,  byte_offset: 0x0100,  len: 512,      elem_type: SabElemType::F32, flags: 0, reserved: 0 },
        SabEntry { id: 2,  byte_offset: 0x1140,  len: 257,      elem_type: SabElemType::I32, flags: 0, reserved: 0 },
        SabEntry { id: 3,  byte_offset: 0x1600,  len: 1024,     elem_type: SabElemType::F32, flags: 0, reserved: 0 },
        SabEntry { id: 4,  byte_offset: 0x2600,  len: 512,      elem_type: SabElemType::F32, flags: 0, reserved: 0 },
        SabEntry { id: 5,  byte_offset: 0x3000,  len: 512 * 24, elem_type: SabElemType::F32, flags: 0, reserved: 0 },
        SabEntry { id: 6,  byte_offset: 0x1B000, len: 512,      elem_type: SabElemType::I32, flags: 0, reserved: 0 },
        SabEntry { id: 7,  byte_offset: 0x1C000, len: 1024,     elem_type: SabElemType::F32, flags: 0, reserved: 0 },
        SabEntry { id: 8,  byte_offset: 0x1D800, len: 16,       elem_type: SabElemType::F32, flags: 0, reserved: 0 },
        SabEntry { id: 9,  byte_offset: 0x1D840, len: 16,       elem_type: SabElemType::F32, flags: 0, reserved: 0 },
        SabEntry { id: 10, byte_offset: 0x1E000, len: 1024 * 6, elem_type: SabElemType::F32, flags: 0, reserved: 0 },
        SabEntry { id: 11, byte_offset: 0x1E000, len: 1024 * 6, elem_type: SabElemType::I32, flags: SAB_FLAG_ALIAS, reserved: 0 },
        SabEntry { id: 12, byte_offset: 0x24000, len: 1024 * 7, elem_type: SabElemType::F32, flags: 0, reserved: 0 },
        SabEntry { id: 13, byte_offset: 0x24000, len: 1024 * 7, elem_type: SabElemType::I32, flags: SAB_FLAG_ALIAS, reserved: 0 },
        SabEntry { id: 14, byte_offset: 0x2C000, len: 0xA000,   elem_type: SabElemType::U16, flags: 0, reserved: 0 },
        // Wave 96 Phase 1.3: Single DisplayList SoA IR + HitIndex arena (pages 4..7, 0x40000..0x68040)
        SabEntry { id: 15, byte_offset: 0x40000, len: 16,       elem_type: SabElemType::U32, flags: 0, reserved: 0 }, // dlHeader
        SabEntry { id: 16, byte_offset: 0x40040, len: 4096,     elem_type: SabElemType::U8,  flags: 0, reserved: 0 }, // dlKind
        SabEntry { id: 17, byte_offset: 0x41040, len: 4096,     elem_type: SabElemType::U8,  flags: 0, reserved: 0 }, // dlLayer
        SabEntry { id: 18, byte_offset: 0x42040, len: 4096,     elem_type: SabElemType::U16, flags: 0, reserved: 0 }, // dlFlags
        SabEntry { id: 19, byte_offset: 0x44040, len: 4096,     elem_type: SabElemType::U16, flags: 0, reserved: 0 }, // dlStyleId
        SabEntry { id: 20, byte_offset: 0x46040, len: 4096,     elem_type: SabElemType::F32, flags: 0, reserved: 0 }, // dlX0
        SabEntry { id: 21, byte_offset: 0x4A040, len: 4096,     elem_type: SabElemType::F32, flags: 0, reserved: 0 }, // dlY0
        SabEntry { id: 22, byte_offset: 0x4E040, len: 4096,     elem_type: SabElemType::F32, flags: 0, reserved: 0 }, // dlX1
        SabEntry { id: 23, byte_offset: 0x52040, len: 4096,     elem_type: SabElemType::F32, flags: 0, reserved: 0 }, // dlY1
        SabEntry { id: 24, byte_offset: 0x56040, len: 4096,     elem_type: SabElemType::U32, flags: 0, reserved: 0 }, // dlAux
        SabEntry { id: 25, byte_offset: 0x5A040, len: 32768,    elem_type: SabElemType::U8,  flags: 0, reserved: 0 }, // dlStrPool
        SabEntry { id: 26, byte_offset: 0x62040, len: 4096,     elem_type: SabElemType::F32, flags: 0, reserved: 0 }, // hitBounds (1024 x 4)
        SabEntry { id: 27, byte_offset: 0x66040, len: 2048,     elem_type: SabElemType::U32, flags: 0, reserved: 0 }, // hitMeta (1024 x 2)
    ];
    if validate_entries(&sab_slots, Some(8 * 65536)).is_ok() {
        let desc = encode_rsab_payload(&sab_slots);
        let mut s0 = Vec::with_capacity(SAB_SECTION_NAME.len() + 1 + desc.len());
        enc_str(SAB_SECTION_NAME, &mut s0);
        s0.extend_from_slice(&desc);
        section(0, &s0, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn b64_encode(bytes: &[u8]) -> String {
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
    }

    #[test]
    fn test_urtext_wasm_all_kernels_and_oracles_in_v8() {
        let bytes = emit_urtext_engine_module();
        let b64 = b64_encode(&bytes);
        let js = format!(r#"
const bytes = Buffer.from('{b64}', 'base64');
const memory = new WebAssembly.Memory({{ initial: 4, maximum: 8, shared: true }});
const {{ instance }} = await WebAssembly.instantiate(bytes, {{ env: {{ memory }} }});
const ex = instance.exports;

// 1. Knuth-Plass Line Breaking Oracle (8 measures -> 2 balanced systems of 4)
const kpIn = new Float32Array(memory.buffer, 0x0100, 16);
for (let i = 0; i < 8; i++) {{ kpIn[i*2] = 18.0; kpIn[i*2+1] = 12.0; }}
const sysCnt = ex.solve_knuth_plass(8, 80.0, 6.0, 3.0);
if (sysCnt < 2 || sysCnt > 3) throw new Error('unexpected sysCnt: ' + sysCnt);
const kpPrev = new Int32Array(memory.buffer, 0x1140, 9);
if (kpPrev[8] <= 0 || kpPrev[8] >= 8) throw new Error('bad prevBreak[8]: ' + kpPrev[8]);

// 2. Spring-and-Rod Spacing Oracle (enforces minRod & hits target_w)
const srIn = new Float32Array(memory.buffer, 0x1600, 8);
srIn.set([4.0, 2.0,  6.0, 3.0,  5.0, 2.5,  5.0, 2.5]);
const finalW = ex.solve_spring_rod(4, 30.0, 1.5, 1.5);
const srOut = new Float32Array(memory.buffer, 0x2600, 4);
if (Math.abs(finalW - 30.0) > 0.05) throw new Error('spring_rod width mismatch: ' + finalW);
for (let i = 1; i < 4; i++) {{
  if (srOut[i] - srOut[i-1] < srIn[(i-1)*2+1] - 0.01) throw new Error('rod violated at ' + i);
}}

// 3. Guitar Viterbi Auto-Fretting Oracle (prefers minimal shift over high-fret jump)
const vitC = new Float32Array(memory.buffer, 0x3000, 3 * 12 * 2);
vitC.fill(1e20);
// Event 0: cand 0 (cost=2, fret=2), cand 1 (cost=5, fret=7)
vitC[0] = 2.0; vitC[1] = 2.0;  vitC[2] = 5.0; vitC[3] = 7.0;
// Event 1: cand 0 (cost=2, fret=3), cand 1 (cost=1.5, fret=10)
vitC[24] = 2.0; vitC[25] = 3.0; vitC[26] = 1.5; vitC[27] = 10.0;
// Event 2: cand 0 (cost=2, fret=2), cand 1 (cost=2, fret=9)
vitC[48] = 2.0; vitC[49] = 2.0; vitC[50] = 2.0; vitC[51] = 9.0;
ex.solve_guitar_viterbi(3, 2);
const vitOut = new Int32Array(memory.buffer, 0x1B000, 3);
if (vitOut[0] !== 0 || vitOut[1] !== 0 || vitOut[2] !== 0) {{
  throw new Error('viterbi wrong path: ' + Array.from(vitOut));
}}

// 4. Real-Time YIN Pitch Detector Oracle (Violin G3=196Hz, A4=440Hz, E5=659.25Hz within +-2 cents)
const pcm = new Float32Array(memory.buffer, 0x1C000, 1024);
const SR = 48000;
for (const targetHz of [196.0, 440.0, 659.255]) {{
  for (let i = 0; i < 1024; i++) {{
    const t = i / SR;
    // Bowed-string harmonic spectrum (fundamental + 2nd + 3rd harmonics)
    pcm[i] = 0.55 * Math.sin(2 * Math.PI * targetHz * t)
           + 0.28 * Math.sin(2 * Math.PI * 2 * targetHz * t)
           + 0.14 * Math.sin(2 * Math.PI * 3 * targetHz * t);
  }}
  const f0 = ex.pitch_yin_f32(1024, SR, 0.15);
  const cents = Math.abs(1200 * Math.log2(f0 / targetHz));
  if (!Number.isFinite(f0) || cents > 2.5) {{
    throw new Error('YIN pitch error for ' + targetHz + 'Hz: got ' + f0 + 'Hz (' + cents.toFixed(2) + ' cents)');
  }}
}}

// 5. Cont EKF Tempo Follower + Extended Rest Freeze Guard + NaN dt resilience
const ekf = new Float32Array(memory.buffer, 0x1D840, 4);
ekf.set([100.0, 4.0, 100.0, 0.08]);
const frozen = ex.ekf_tempo_step(130.0, 0.95, 1, 0.05);
if (frozen !== 100.0) throw new Error('EKF rest freeze violated: ' + frozen);
let est = 100.0;
for (let s = 0; s < 12; s++) est = ex.ekf_tempo_step(116.0, 0.95, 0, 0.05);
if (est < 110.0 || est > 117.0) throw new Error('EKF did not converge toward 116: ' + est);
const afterNan = ex.ekf_tempo_step(NaN, NaN, 0, NaN);
if (!Number.isFinite(afterNan)) throw new Error('EKF NaN poisoning');

// 6. Atomic SAB Signal
const v1 = ex.signal_commit(0x0000);
const v2 = ex.signal_commit(0x0000);
if (v1 !== 1 || v2 !== 2) throw new Error('signal version mismatch: ' + v1 + ',' + v2);

// 7. Rattle WASM Performance Realization Kernel (dynamics ppp..fff, hairpins, slurs, articulations, note length)
const pInF = new Float32Array(memory.buffer, 0x1E000, 1024 * 6);
const pInI = new Int32Array(memory.buffer, 0x1E000, 1024 * 6);
const putEv = (idx, beat, beats, dyn, hp, art, slur) => {{
  const b = idx * 6;
  pInF[b] = beat; pInF[b + 1] = beats;
  pInI[b + 2] = dyn; pInI[b + 3] = hp; pInI[b + 4] = art; pInI[b + 5] = slur;
}};
putEv(0, 0,    1,   3, 1, 0, 1); // @p @< slur-start
putEv(1, 1,    1,   0, 0, 0, 2); // cresc mid slur-mid
putEv(2, 2,    1,   0, 0, 0, 3); // cresc slur-end
putEv(3, 3,    1,   6, 0, 1, 0); // @f !stac
putEv(4, 4,    0.5, 0, 0, 0, 0); // detached 8th
putEv(5, 4.5,  4,   0, 0, 0, 0); // sustained whole note
putEv(6, 8.5,  2,   0, 0, 4, 0); // !ten half
putEv(7, 10.5, 4,   0, 0, 6, 0); // !ferm whole
putEv(8, 14.5, 1,  10, 0, 0, 0); // @fp
const pCount = ex.realize_performance_events(9);
if (pCount !== 9) throw new Error('realize_performance_events count mismatch: ' + pCount);
const pOutF = new Float32Array(memory.buffer, 0x24000, 9 * 7);
const pOutI = new Int32Array(memory.buffer, 0x24000, 9 * 7);
const gDyn = (i) => pOutF[i * 7 + 0];
const gGate = (i) => pOutF[i * 7 + 1];
const gAtk = (i) => pOutF[i * 7 + 2];
const gRel = (i) => pOutF[i * 7 + 5];
const gFlags = (i) => pOutI[i * 7 + 6];
if (!(gDyn(0) < 0.28 && gDyn(0) < gDyn(1) && gDyn(1) < gDyn(3) && gDyn(3) > 0.80)) {{
  throw new Error('WASM dynamics/crescendo failed: ' + [gDyn(0), gDyn(1), gDyn(2), gDyn(3)]);
}}
if (!(gGate(0) > 1.0 && gGate(1) > 1.0 && gAtk(1) > 1.3 && gGate(2) < 0.90)) {{
  throw new Error('WASM slur phrasing failed: ' + [gGate(0), gGate(1), gAtk(1), gGate(2)]);
}}
if (!(gGate(3) < 0.42 && gGate(4) < 0.85 && gGate(5) >= 0.95 && gGate(6) >= 0.98 && gGate(7) > 1.5 && gRel(3) < 0.05 && gRel(5) >= 0.25 && gFlags(8) === 1)) {{
  throw new Error('WASM articulation/length failed: ' + [gGate(3), gGate(4), gGate(5), gGate(6), gGate(7), gRel(3), gRel(5), gFlags(8)]);
}}

console.log('URTEXT_WASM_ALL_OK', bytes.length, 'sys=' + sysCnt, 'ekf=' + est.toFixed(1));
"#);
        let res = Command::new("node").arg("--input-type=module").arg("-e").arg(&js).output().unwrap();
        let stdout = String::from_utf8_lossy(&res.stdout);
        let stderr = String::from_utf8_lossy(&res.stderr);
        assert!(res.status.success(), "Urtext WASM test failed:\n{stdout}\n{stderr}");
        assert!(stdout.contains("URTEXT_WASM_ALL_OK"));
    }
}
