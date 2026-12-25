//! Isolated zero-dependency `#![no_std]` `omr-wasm` foundation crate.
//!
//! Strictly separate from `web/urtext_engine.wasm` (`5,549` B, max=8 pages).

#![cfg_attr(not(test), no_std)]

pub mod arena;
pub mod kernels;
pub mod safetensors;
pub mod wfst;

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[no_mangle]
pub extern "C" fn omr_ticks_per_whole() -> u32 {
    wfst::TICKS_PER_WHOLE
}

#[no_mangle]
pub extern "C" fn omr_recommend_strip_cols(num_staves: u32) -> u32 {
    arena::recommend_strip_cols(num_staves as usize) as u32
}

#[inline]
fn linear_mem_bytes() -> usize {
    #[cfg(target_arch = "wasm32")]
    {
        core::arch::wasm32::memory_size(0).saturating_mul(65536)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        usize::MAX
    }
}

#[inline]
fn validate_slice_range<T>(ptr: *const T, count: usize) -> Option<(usize, usize)> {
    let addr = ptr as usize;
    let align = core::mem::align_of::<T>();
    if addr == 0 || (addr & (align - 1)) != 0 {
        return None;
    }
    let bytes = count.checked_mul(core::mem::size_of::<T>())?;
    let end = addr.checked_add(bytes)?;
    if end > linear_mem_bytes() {
        return None;
    }
    Some((addr, end))
}

#[inline]
fn ranges_overlap(a: (usize, usize), b: (usize, usize)) -> bool {
    a.0 < b.1 && b.0 < a.1
}

#[no_mangle]
pub extern "C" fn omr_convnext_strip_arena_bytes(
    num_staves: u32,
    strip_cols: u32,
    halo_cols: u32,
    pw1_dtype_bytes: u32,
) -> u32 {
    match arena::convnext_strip_arena_bytes_checked(
        num_staves as usize,
        strip_cols as usize,
        halo_cols as usize,
        pw1_dtype_bytes as usize,
    ) {
        Some(v) if v <= u32::MAX as usize => v as u32,
        _ => u32::MAX,
    }
}

#[no_mangle]
pub unsafe extern "C" fn omr_wfst_decode_measure(
    slot_offsets_ptr: *const u32,
    num_slots: u32,
    cands_ptr: *const wfst::CandidateEvent,
    num_cands: u32,
    staff_idx: u32,
    measure_idx: u32,
    voice_idx: u32,
    meter_num: u32,
    meter_den: u32,
    key_sig_ptr: *const u8,
    cfg_ptr: *const wfst::WfstConfig,
    out_res_ptr: *mut wfst::DecodeMeasureResult,
    out_indices_ptr: *mut u32,
    out_eff_acc_ptr: *mut u8,
    out_courtesy_ptr: *mut u8,
    out_cap: u32,
) -> i32 {
    if slot_offsets_ptr.is_null()
        || cands_ptr.is_null()
        || key_sig_ptr.is_null()
        || out_res_ptr.is_null()
        || out_indices_ptr.is_null()
        || out_eff_acc_ptr.is_null()
        || out_courtesy_ptr.is_null()
    {
        return -3;
    }
    let Some(slot_offsets_len) = (num_slots as usize).checked_add(1) else {
        return -1;
    };
    let Some(_r_slots) = validate_slice_range(slot_offsets_ptr, slot_offsets_len) else {
        return -1;
    };
    let Some(_r_cands) = validate_slice_range(cands_ptr, num_cands as usize) else {
        return -1;
    };
    let Some(_r_ks) = validate_slice_range(key_sig_ptr, 7) else {
        return -1;
    };
    let Some(r_res) = validate_slice_range(out_res_ptr as *const wfst::DecodeMeasureResult, 1) else {
        return -1;
    };
    let Some(r_idx) = validate_slice_range(out_indices_ptr as *const u32, out_cap as usize) else {
        return -1;
    };
    let Some(r_acc) = validate_slice_range(out_eff_acc_ptr as *const u8, out_cap as usize) else {
        return -1;
    };
    let Some(r_crt) = validate_slice_range(out_courtesy_ptr as *const u8, out_cap as usize) else {
        return -1;
    };
    if ranges_overlap(r_res, r_idx)
        || ranges_overlap(r_res, r_acc)
        || ranges_overlap(r_res, r_crt)
        || ranges_overlap(r_idx, r_acc)
        || ranges_overlap(r_idx, r_crt)
        || ranges_overlap(r_acc, r_crt)
    {
        return -2;
    }
    let cfg = if cfg_ptr.is_null() {
        wfst::WfstConfig::default_omr64m()
    } else {
        if validate_slice_range(cfg_ptr, 1).is_none() {
            return -1;
        }
        *cfg_ptr
    };
    let slot_offsets = core::slice::from_raw_parts(slot_offsets_ptr, slot_offsets_len);
    let cands = core::slice::from_raw_parts(cands_ptr, num_cands as usize);
    let key_sig_slice = core::slice::from_raw_parts(key_sig_ptr, 7);
    let mut key_sig = [0u8; 7];
    key_sig.copy_from_slice(key_sig_slice);
    let out_res = &mut *out_res_ptr;
    let out_indices = core::slice::from_raw_parts_mut(out_indices_ptr, out_cap as usize);
    let out_eff_acc = core::slice::from_raw_parts_mut(out_eff_acc_ptr, out_cap as usize);
    let out_courtesy = core::slice::from_raw_parts_mut(out_courtesy_ptr, out_cap as usize);

    wfst::decode_measure_nostd(
        slot_offsets,
        cands,
        staff_idx,
        measure_idx,
        voice_idx,
        meter_num,
        meter_den,
        &key_sig,
        &cfg,
        out_res,
        out_indices,
        out_eff_acc,
        out_courtesy,
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_bench_gemm_i8(
    m: u32,
    n: u32,
    k: u32,
    a_ptr: *const i8,
    b_ptr: *const i8,
    c_ptr: *mut i32,
    iters: u32,
) -> i64 {
    if a_ptr.is_null() || b_ptr.is_null() || c_ptr.is_null() {
        return -1;
    }
    let (ms, ns, ks) = (m as usize, n as usize, k as usize);
    if ks > kernels::MAX_SAFE_I8_GEMM_K {
        return -2;
    }
    let (Some(a_len), Some(b_len), Some(c_len)) =
        (ms.checked_mul(ks), ns.checked_mul(ks), ms.checked_mul(ns))
    else {
        return -1;
    };
    let (Some(ra), Some(rb), Some(rc)) = (
        validate_slice_range(a_ptr, a_len),
        validate_slice_range(b_ptr, b_len),
        validate_slice_range(c_ptr as *const i32, c_len),
    ) else {
        return -1;
    };
    if ranges_overlap(ra, rc) || ranges_overlap(rb, rc) {
        return -1;
    }
    let a = core::slice::from_raw_parts(a_ptr, a_len);
    let b = core::slice::from_raw_parts(b_ptr, b_len);
    let c = core::slice::from_raw_parts_mut(c_ptr, c_len);
    for _ in 0..iters {
        kernels::gemm_i8_simd128(ms, ns, ks, a, b, c);
    }
    kernels::checksum_i32(c)
}

#[no_mangle]
pub unsafe extern "C" fn omr_bench_dwconv7x7_i8(
    h: u32,
    strip_cols: u32,
    c: u32,
    halo: u32,
    in_ptr: *const i8,
    w_ptr: *const i8,
    out_ptr: *mut i32,
    iters: u32,
) -> i64 {
    if in_ptr.is_null() || w_ptr.is_null() || out_ptr.is_null() {
        return -1;
    }
    let (hs, ws, cs, hl) = (h as usize, strip_cols as usize, c as usize, halo as usize);
    let Some(two_hl) = hl.checked_mul(2) else { return -1 };
    let Some(eff_w) = ws.checked_add(two_hl) else { return -1 };
    let Some(in_hw) = hs.checked_mul(eff_w) else { return -1 };
    let Some(in_len) = in_hw.checked_mul(cs) else { return -1 };
    let Some(w_len) = cs.checked_mul(49) else { return -1 };
    let Some(out_hw) = hs.checked_mul(ws) else { return -1 };
    let Some(out_len) = out_hw.checked_mul(cs) else { return -1 };
    let (Some(ri), Some(rw), Some(ro)) = (
        validate_slice_range(in_ptr, in_len),
        validate_slice_range(w_ptr, w_len),
        validate_slice_range(out_ptr as *const i32, out_len),
    ) else {
        return -1;
    };
    if ranges_overlap(ri, ro) || ranges_overlap(rw, ro) {
        return -1;
    }
    let inp = core::slice::from_raw_parts(in_ptr, in_len);
    let w = core::slice::from_raw_parts(w_ptr, w_len);
    let out = core::slice::from_raw_parts_mut(out_ptr, out_len);
    for _ in 0..iters {
        kernels::dwconv7x7_i8_simd128(hs, ws, cs, hl, inp, w, out);
    }
    kernels::checksum_i32(out)
}

#[no_mangle]
pub unsafe extern "C" fn omr_find_zoom_windows(
    entropies_ptr: *const f64,
    num_cols: u32,
    threshold: f64,
    inner_core: u32,
    out_centers_ptr: *mut u32,
    out_cap: u32,
) -> i32 {
    if entropies_ptr.is_null() || out_centers_ptr.is_null() {
        return -3;
    }
    if !threshold.is_finite() {
        return -1;
    }
    let (Some(re), Some(ro)) = (
        validate_slice_range(entropies_ptr, num_cols as usize),
        validate_slice_range(out_centers_ptr as *const u32, out_cap as usize),
    ) else {
        return -1;
    };
    if ranges_overlap(re, ro) {
        return -2;
    }
    let entropies = core::slice::from_raw_parts(entropies_ptr, num_cols as usize);
    for &h in entropies {
        if !h.is_finite() {
            return -1;
        }
    }
    let out_centers = core::slice::from_raw_parts_mut(out_centers_ptr, out_cap as usize);
    wfst::find_zoom_windows(entropies, threshold, inner_core, out_centers) as i32
}

#[no_mangle]
pub unsafe extern "C" fn omr_bench_residual_add_i8(
    len: u32,
    a_ptr: *const i8,
    b_ptr: *const i8,
    out_ptr: *mut i8,
    iters: u32,
) -> i64 {
    if a_ptr.is_null() || b_ptr.is_null() || out_ptr.is_null() {
        return -1;
    }
    let n = len as usize;
    if validate_slice_range(a_ptr, n).is_none()
        || validate_slice_range(b_ptr, n).is_none()
        || validate_slice_range(out_ptr as *const i8, n).is_none()
    {
        return -1;
    }
    let a = core::slice::from_raw_parts(a_ptr, n);
    let b = core::slice::from_raw_parts(b_ptr, n);
    let out = core::slice::from_raw_parts_mut(out_ptr, n);
    for _ in 0..iters {
        kernels::residual_add_sat_i8_simd128(a, b, out);
    }
    kernels::checksum_i8(out)
}

#[no_mangle]
pub unsafe extern "C" fn omr_bench_layernorm_gelu_i8(
    tokens: u32,
    c: u32,
    in_ptr: *const i8,
    out_ptr: *mut i8,
    shift: u32,
    iters: u32,
) -> i64 {
    if in_ptr.is_null() || out_ptr.is_null() {
        return -1;
    }
    let Some(n) = (tokens as usize).checked_mul(c as usize) else {
        return -1;
    };
    if validate_slice_range(in_ptr, n).is_none()
        || validate_slice_range(out_ptr as *const i8, n).is_none()
    {
        return -1;
    }
    let inp = core::slice::from_raw_parts(in_ptr, n);
    let out = core::slice::from_raw_parts_mut(out_ptr, n);
    for _ in 0..iters {
        kernels::layernorm_gelu_i8_simd128(tokens as usize, c as usize, inp, out, shift);
    }
    kernels::checksum_i8(out)
}

#[no_mangle]
pub unsafe extern "C" fn omr_safetensors_lookup(
    buf_ptr: *const u8,
    buf_len: u32,
    name_ptr: *const u8,
    name_len: u32,
    out_meta_ptr: *mut safetensors::OmrTensorMeta,
) -> i32 {
    if buf_ptr.is_null() || name_ptr.is_null() || out_meta_ptr.is_null() {
        return -1;
    }
    if (out_meta_ptr as usize) % core::mem::align_of::<safetensors::OmrTensorMeta>() != 0 {
        return -1;
    }
    let (Some(rb), Some(rn), Some(rm)) = (
        validate_slice_range(buf_ptr, buf_len as usize),
        validate_slice_range(name_ptr, name_len as usize),
        validate_slice_range(out_meta_ptr as *const safetensors::OmrTensorMeta, 1),
    ) else {
        return -1;
    };
    if ranges_overlap(rb, rm) || ranges_overlap(rn, rm) {
        return -2;
    }
    let buf = core::slice::from_raw_parts(buf_ptr, buf_len as usize);
    let name_bytes = core::slice::from_raw_parts(name_ptr, name_len as usize);
    let name = match core::str::from_utf8(name_bytes) {
        Ok(s) => s,
        Err(_) => return safetensors::SafetensorsError::MalformedJson as i32,
    };
    match safetensors::lookup_tensor(buf, name) {
        Ok(view) => {
            let mut sh = [0u32; safetensors::MAX_RANK];
            for i in 0..(view.rank as usize) {
                sh[i] = view.shape[i] as u32;
            }
            *out_meta_ptr = safetensors::OmrTensorMeta {
                dtype: view.dtype as u8,
                rank: view.rank,
                _pad: [0; 6],
                shape: sh,
                data_offset: view.data_offset as u64,
                data_len: view.bytes.len() as u64,
            };
            0
        }
        Err(e) => e as i32,
    }
}

#[no_mangle]
pub extern "C" fn omr_convnext_block_arena_bytes(
    h: u32,
    strip_cols: u32,
    c: u32,
    m_tile: u32,
) -> u32 {
    let bytes = kernels::convnext_block_arena_bytes(h as usize, strip_cols as usize, c as usize, m_tile as usize);
    u32::try_from(bytes).unwrap_or(u32::MAX)
}

#[no_mangle]
pub unsafe extern "C" fn omr_convnext_block_i8_simd128(
    h: u32,
    strip_cols: u32,
    c: u32,
    halo: u32,
    m_tile: u32,
    input_ptr: *const i8,
    dw_w_ptr: *const i8,
    pw1_w_ptr: *const i8,
    pw2_w_ptr: *const i8,
    out_ptr: *mut i8,
    arena_ptr: *mut u8,
    arena_cap: u32,
    dw_shift: u32,
    ln_shift: u32,
    pw1_shift: u32,
    pw2_shift: u32,
) -> i64 {
    if input_ptr.is_null()
        || dw_w_ptr.is_null()
        || pw1_w_ptr.is_null()
        || pw2_w_ptr.is_null()
        || out_ptr.is_null()
        || arena_ptr.is_null()
    {
        return -1;
    }
    let (hs, ws, cs, hl, mt) = (h as usize, strip_cols as usize, c as usize, halo as usize, m_tile as usize);
    let Some(eff_w) = hl.checked_mul(2).and_then(|v| ws.checked_add(v)) else { return -1; };
    let Some(c4) = cs.checked_mul(4) else { return -1; };
    let Some(inp_len) = hs.checked_mul(eff_w).and_then(|v| v.checked_mul(cs)) else { return -1; };
    let Some(dw_len) = cs.checked_mul(49) else { return -1; };
    let Some(pw1_len) = c4.checked_mul(cs) else { return -1; };
    let Some(pw2_len) = cs.checked_mul(c4) else { return -1; };
    let Some(out_len) = hs.checked_mul(ws).and_then(|v| v.checked_mul(cs)) else { return -1; };
    let (Some(ri), Some(rd), Some(rp1), Some(rp2), Some(ro), Some(ra)) = (
        validate_slice_range(input_ptr, inp_len),
        validate_slice_range(dw_w_ptr, dw_len),
        validate_slice_range(pw1_w_ptr, pw1_len),
        validate_slice_range(pw2_w_ptr, pw2_len),
        validate_slice_range(out_ptr as *const i8, out_len),
        validate_slice_range(arena_ptr as *const u8, arena_cap as usize),
    ) else {
        return -1;
    };
    if ranges_overlap(ro, ra)
        || ranges_overlap(ro, ri)
        || ranges_overlap(ro, rd)
        || ranges_overlap(ro, rp1)
        || ranges_overlap(ro, rp2)
        || ranges_overlap(ra, ri)
        || ranges_overlap(ra, rd)
        || ranges_overlap(ra, rp1)
        || ranges_overlap(ra, rp2)
    {
        return -2;
    }
    let inp = core::slice::from_raw_parts(input_ptr, inp_len);
    let dw_w = core::slice::from_raw_parts(dw_w_ptr, dw_len);
    let pw1_w = core::slice::from_raw_parts(pw1_w_ptr, pw1_len);
    let pw2_w = core::slice::from_raw_parts(pw2_w_ptr, pw2_len);
    let out = core::slice::from_raw_parts_mut(out_ptr, out_len);
    let arena = core::slice::from_raw_parts_mut(arena_ptr, arena_cap as usize);
    let rc = kernels::convnext_block_i8_simd128(
        hs, ws, cs, hl, mt, inp, dw_w, pw1_w, pw2_w, out, arena,
        dw_shift, ln_shift, pw1_shift, pw2_shift,
    );
    if rc != 0 {
        return rc as i64;
    }
    kernels::checksum_i8(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wfst::{
        BaseDur, CandidateEvent, DecodeMeasureResult, WfstConfig, CAND_FLAG_IS_REST,
        EFF_ACC_DOUBLE_SHARP, EFF_ACC_NATURAL, EFF_ACC_NONE, EFF_ACC_SHARP, EFF_ACC_X,
        RES_FLAG_ANACRUSIS_USED, RES_FLAG_CADENZA_FALLBACK, RES_FLAG_METER_CLOSED,
    };

    fn mk_cand(
        col: u32,
        dur: BaseDur,
        dot: u8,
        letter: u8,
        oct: i8,
        acc: u8,
        is_rest: bool,
        tup_n: u16,
        tup_d: u16,
        lp: f64,
    ) -> CandidateEvent {
        CandidateEvent {
            staff_index: 0,
            voice_index: 0,
            col,
            base_dur: dur as u8,
            dot_count: dot,
            pitch_letter: letter,
            octave: oct,
            accidental: acc,
            notehead: 0,
            flags: if is_rest { CAND_FLAG_IS_REST } else { 0 },
            _pad: 0,
            tuplet_num: tup_n,
            tuplet_den: tup_d,
            _pad2: 0,
            log_prob: lp,
        }
    }

    #[test]
    fn arena_matches_python_spec() {
        assert_eq!(arena::recommend_strip_cols(2), 128);
        assert_eq!(arena::convnext_strip_arena_bytes(2, 128, 3, 1), 9_584_640);
        assert_eq!(arena::recommend_strip_cols(4), 96);
        assert_eq!(arena::convnext_strip_arena_bytes(4, 96, 3, 1), 14_450_688);
        assert!(arena::convnext_strip_arena_bytes(4, 128, 3, 1) > arena::ARENA_CONVNEXT_INT8_CAP_BYTES);
    }

    #[test]
    fn exact_26880_ticks_and_tuplets() {
        assert_eq!(mk_cand(0, BaseDur::Breve, 0, 0, 4, 0, false, 0, 0, 0.0).integer_ticks(26_880), Some(53_760));
        assert_eq!(mk_cand(0, BaseDur::W32, 2, 0, 4, 0, false, 0, 0, 0.0).integer_ticks(26_880), Some(1_470));
        assert_eq!(mk_cand(0, BaseDur::W64, 1, 0, 4, 0, false, 0, 0, 0.0).integer_ticks(26_880), Some(630));
        assert_eq!(mk_cand(0, BaseDur::W64, 2, 0, 4, 0, false, 0, 0, 0.0).integer_ticks(26_880), Some(735));
        assert_eq!(mk_cand(0, BaseDur::W128, 0, 0, 4, 0, false, 0, 0, 0.0).integer_ticks(26_880), Some(210));
        assert_eq!(mk_cand(0, BaseDur::W4, 0, 0, 4, 0, false, 3, 2, 0.0).integer_ticks(26_880), Some(4_480));
        assert_eq!(mk_cand(0, BaseDur::W4, 0, 0, 4, 0, false, 5, 4, 0.0).integer_ticks(26_880), Some(5_376));
        assert_eq!(mk_cand(0, BaseDur::W4, 0, 0, 4, 0, false, 7, 4, 0.0).integer_ticks(26_880), Some(3_840));
        // Legacy 6,720 rejects 32..
        assert_eq!(mk_cand(0, BaseDur::W32, 2, 0, 4, 0, false, 0, 0, 0.0).integer_ticks(6_720), None);
    }

    #[test]
    fn anacrusis_and_full_bar_rest_and_tau_guard() {
        let cfg = WfstConfig::default_omr64m();
        let ks = [0u8; 7];
        let mut res = DecodeMeasureResult {
            staff_index: 0, measure_index: 0, voice_index: 0,
            total_ticks: 0, expected_ticks: 0, event_count: 0, flags: 0, _pad: 0, margin_nats: 0.0,
        };
        let mut idx = [0u32; 8];
        let mut eff = [0u8; 8];
        let mut crt = [0u8; 8];

        // Opening pickup m0
        let c1 = [mk_cand(0, BaseDur::W4, 0, 4, 4, 0, false, 0, 0, -0.05)];
        assert_eq!(wfst::decode_measure_nostd(&[0, 1], &c1, 0, 0, 0, 4, 4, &ks, &cfg, &mut res, &mut idx, &mut eff, &mut crt), 0);
        assert_ne!(res.flags & RES_FLAG_ANACRUSIS_USED, 0);
        assert_ne!(res.flags & RES_FLAG_METER_CLOSED, 0);

        // Full-bar rest r:1 in 3/4 closes cleanly
        let c2 = [mk_cand(0, BaseDur::W1, 0, 0, 4, 0, true, 0, 0, -0.02)];
        assert_eq!(wfst::decode_measure_nostd(&[0, 1], &c2, 0, 1, 0, 3, 4, &ks, &cfg, &mut res, &mut idx, &mut eff, &mut crt), 0);
        assert_ne!(res.flags & RES_FLAG_METER_CLOSED, 0);
        assert_eq!(res.flags & RES_FLAG_CADENZA_FALLBACK, 0);

        // Margin > 2.4 nats -> cadenza fallback
        let c3 = [
            mk_cand(0, BaseDur::W8, 0, 0, 4, 0, false, 0, 0, -0.1),
            mk_cand(0, BaseDur::W4, 0, 0, 4, 0, false, 0, 0, -3.4),
            mk_cand(10, BaseDur::W4, 0, 1, 4, 0, false, 0, 0, -0.05),
            mk_cand(20, BaseDur::W4, 0, 2, 4, 0, false, 0, 0, -0.05),
        ];
        assert_eq!(wfst::decode_measure_nostd(&[0, 2, 3, 4], &c3, 0, 1, 0, 3, 4, &ks, &cfg, &mut res, &mut idx, &mut eff, &mut crt), 0);
        assert_ne!(res.flags & RES_FLAG_CADENZA_FALLBACK, 0);
        assert_eq!(res.flags & RES_FLAG_METER_CLOSED, 0);
        assert!((res.margin_nats - 3.3).abs() < 1e-9);
    }

    #[test]
    fn courtesy_natural_and_double_sharp_x_canonicalization() {
        let cfg = WfstConfig::default_omr64m();
        let ks = [0u8; 7];
        let c = [
            mk_cand(0, BaseDur::W4, 0, 2, 4, EFF_ACC_NONE, false, 0, 0, -0.05),
            mk_cand(10, BaseDur::W4, 0, 2, 4, EFF_ACC_SHARP, false, 0, 0, -0.05),
            mk_cand(20, BaseDur::W4, 0, 2, 4, EFF_ACC_NATURAL, false, 0, 0, -0.05),
            mk_cand(30, BaseDur::W4, 0, 3, 4, EFF_ACC_X, false, 0, 0, -0.05),
        ];
        let mut res = DecodeMeasureResult {
            staff_index: 0, measure_index: 0, voice_index: 0,
            total_ticks: 0, expected_ticks: 0, event_count: 0, flags: 0, _pad: 0, margin_nats: 0.0,
        };
        let mut idx = [0u32; 8];
        let mut eff = [0u8; 8];
        let mut crt = [0u8; 8];
        assert_eq!(wfst::decode_measure_nostd(&[0, 1, 2, 3, 4], &c, 0, 1, 0, 4, 4, &ks, &cfg, &mut res, &mut idx, &mut eff, &mut crt), 0);
        assert_eq!(&eff[..4], &[EFF_ACC_NONE, EFF_ACC_SHARP, EFF_ACC_NONE, EFF_ACC_DOUBLE_SHARP]);
        assert_eq!(&crt[..4], &[0, 0, 1, 0]);
    }

    #[test]
    fn zoom_window_and_kernels_parity() {
        let mut ents = [0.2f64; 43];
        ents[20] = 1.9;
        ents[21] = 2.0;
        ents[22] = 1.8;
        let mut centers = [0u32; 8];
        let count = wfst::find_zoom_windows(&ents, 1.65, 12, &mut centers);
        assert_eq!(&centers[..count], &[21]);

        let a: Vec<i8> = (0..64).map(|i| ((i % 7) as i8) - 3).collect();
        let b: Vec<i8> = (0..128).map(|i| ((i % 5) as i8) - 2).collect();
        let mut c_ref = [0i32; 8];
        let mut c_sim = [0i32; 8];
        kernels::gemm_i8_scalar(2, 4, 32, &a, &b, &mut c_ref);
        kernels::gemm_i8_simd128(2, 4, 32, &a, &b, &mut c_sim);
        assert_eq!(c_ref, c_sim);
    }

    #[test]
    fn v18_full_bar_rest_m0_and_genuine_pitch_crossing() {
        let cfg = WfstConfig::default_omr64m();
        let ks = [0u8; 7];
        let mut res = DecodeMeasureResult {
            staff_index: 0, measure_index: 0, voice_index: 0,
            total_ticks: 0, expected_ticks: 0, event_count: 0, flags: 0, _pad: 0, margin_nats: 0.0,
        };
        let mut idx = [0u32; 8];
        let mut eff = [0u8; 8];
        let mut crt = [0u8; 8];

        // Full-bar rest r:1 in measure 0 (3/4) closes cleanly with anacrusis_used == 0
        let c_rest = [mk_cand(0, BaseDur::W1, 0, 0, 4, 0, true, 0, 0, -0.02)];
        assert_eq!(wfst::decode_measure_nostd(&[0, 1], &c_rest, 0, 0, 0, 3, 4, &ks, &cfg, &mut res, &mut idx, &mut eff, &mut crt), 0);
        assert_ne!(res.flags & RES_FLAG_METER_CLOSED, 0);
        assert_eq!(res.flags & RES_FLAG_ANACRUSIS_USED, 0);

        // Genuine pitch crossing (v0=C4 -> v1=C5): SWAP_PENALTY_DEFAULT = 1.25
        let mut v0_c4 = mk_cand(0, BaseDur::W2, 0, 0, 4, 0, false, 0, 0, -0.1);
        v0_c4.voice_index = 0;
        let mut v1_c5 = mk_cand(10, BaseDur::W2, 0, 0, 5, 0, false, 0, 0, -0.1);
        v1_c5.voice_index = 1;
        let mut v1_g3 = mk_cand(10, BaseDur::W2, 0, 4, 3, 0, false, 0, 0, -0.2);
        v1_g3.voice_index = 1;
        // Uncrossed v1_g3 (-0.1 - 0.2 = -0.3) beats crossed v1_c5 (-0.1 - 0.1 - 1.25 = -1.45)
        let c_cross = [v0_c4, v1_c5, v1_g3];
        assert_eq!(wfst::decode_measure_nostd(&[0, 1, 3], &c_cross, 0, 1, 0, 4, 4, &ks, &cfg, &mut res, &mut idx, &mut eff, &mut crt), 0);
        assert_eq!(idx[1], 2);
    }

    #[test]
    fn anticheat_kernels_fuzz_and_edge_shapes() {
        // Odd GEMM shapes + extreme signed i8 values
        for &(m, n, k) in &[(1, 1, 16), (3, 5, 16), (7, 9, 48), (13, 11, 32)] {
            let a: Vec<i8> = (0..m * k).map(|i| (((i * 37 + 11) % 255) as i32 - 127) as i8).collect();
            let b: Vec<i8> = (0..n * k).map(|i| (((i * 23 + 7) % 255) as i32 - 127) as i8).collect();
            let mut c_ref = vec![0i32; m * n];
            let mut c_sim = vec![0i32; m * n];
            kernels::gemm_i8_scalar(m, n, k, &a, &b, &mut c_ref);
            kernels::gemm_i8_simd128(m, n, k, &a, &b, &mut c_sim);
            assert_eq!(c_ref, c_sim, "GEMM mismatch for ({m},{n},{k})");
        }

        // Edge DWConv7x7 shapes: h=1, h<7, odd strip_cols, halo=0..4
        for &(h, w, c, halo) in &[(1, 1, 16, 3), (4, 5, 32, 3), (5, 9, 32, 2), (8, 7, 16, 0), (6, 13, 48, 4)] {
            let eff_w = w + 2 * halo;
            let inp: Vec<i8> = (0..h * eff_w * c).map(|i| (((i * 19 + 5) % 255) as i32 - 127) as i8).collect();
            let wt: Vec<i8> = (0..49 * c).map(|i| (((i * 29 + 3) % 255) as i32 - 127) as i8).collect();
            let mut o_ref = vec![0i32; h * w * c];
            let mut o_sim = vec![0i32; h * w * c];
            kernels::dwconv7x7_i8_scalar(h, w, c, halo, &inp, &wt, &mut o_ref);
            kernels::dwconv7x7_i8_simd128(h, w, c, halo, &inp, &wt, &mut o_sim);
            assert_eq!(o_ref, o_sim, "DWCONV mismatch for ({h},{w},{c},{halo})");
        }
    }

    #[test]
    fn anticheat_wfst_abi_guards() {
        let cfg = WfstConfig::default_omr64m();
        let ks = [0u8; 7];
        let mut res = DecodeMeasureResult {
            staff_index: 0, measure_index: 0, voice_index: 0,
            total_ticks: 0, expected_ticks: 0, event_count: 0, flags: 0, _pad: 0, margin_nats: 0.0,
        };
        let mut idx = [0u32; 8];
        let mut eff = [0u8; 8];
        let mut crt = [0u8; 8];

        // Non-integer 9:8 tuplet rejected cleanly (-1)
        let c_bad_tup = [mk_cand(0, BaseDur::W4, 0, 0, 4, 0, false, 9, 8, -0.1)];
        assert_eq!(wfst::decode_measure_nostd(&[0, 1], &c_bad_tup, 0, 1, 0, 4, 4, &ks, &cfg, &mut res, &mut idx, &mut eff, &mut crt), -1);

        // Zero meter denominator rejected cleanly (-1)
        let c_ok = [mk_cand(0, BaseDur::W4, 0, 0, 4, 0, false, 0, 0, -0.1)];
        assert_eq!(wfst::decode_measure_nostd(&[0, 1], &c_ok, 0, 1, 0, 4, 0, &ks, &cfg, &mut res, &mut idx, &mut eff, &mut crt), -1);

        // Too-small output buffer rejected cleanly (-2)
        assert_eq!(wfst::decode_measure_nostd(&[0, 1], &c_ok, 0, 1, 0, 4, 4, &ks, &cfg, &mut res, &mut idx[..0], &mut eff[..0], &mut crt[..0]), -2);

        // Non-integer double-dotted 128th (367.5 ticks) rejected cleanly (-1)
        let c_128dd = [mk_cand(0, BaseDur::W128, 2, 0, 4, 0, false, 0, 0, -0.1)];
        assert_eq!(wfst::decode_measure_nostd(&[0, 1], &c_128dd, 0, 1, 0, 4, 4, &ks, &cfg, &mut res, &mut idx, &mut eff, &mut crt), -1);

        // Empty measure returns 0 with event_count=0
        assert_eq!(wfst::decode_measure_nostd(&[0], &[], 0, 1, 0, 4, 4, &ks, &cfg, &mut res, &mut idx, &mut eff, &mut crt), 0);
        assert_eq!(res.event_count, 0);
    }

    #[test]
    fn anticheat_i8_min_extremes_and_non16_fallbacks() {
        // Extreme -128 * -128 = +16384 per MAC (tests signed i16/i32 widening) + non-16 K=17
        for &(m, n, k) in &[(3, 5, 16), (4, 4, 17), (5, 3, 32)] {
            let a: Vec<i8> = (0..m * k).map(|i| if i % 2 == 0 { i8::MIN } else { i8::MAX }).collect();
            let b: Vec<i8> = (0..n * k).map(|i| if i % 3 == 0 { i8::MIN } else { i8::MAX }).collect();
            let mut c_ref = vec![0i32; m * n];
            let mut c_sim = vec![0i32; m * n];
            kernels::gemm_i8_scalar(m, n, k, &a, &b, &mut c_ref);
            kernels::gemm_i8_simd128(m, n, k, &a, &b, &mut c_sim);
            assert_eq!(c_ref, c_sim, "extreme GEMM mismatch ({m},{n},{k})");
        }
        // Extreme DWConv7x7 (-128 * -128 * 49 = 802,816 > i16::MAX) + non-16 C=17
        for &(h, w, c, halo) in &[(3, 5, 16, 3), (4, 3, 17, 3), (2, 4, 32, 0)] {
            let eff_w = w + 2 * halo;
            let inp = vec![i8::MIN; h * eff_w * c];
            let wt = vec![i8::MIN; 49 * c];
            let mut o_ref = vec![0i32; h * w * c];
            let mut o_sim = vec![0i32; h * w * c];
            kernels::dwconv7x7_i8_scalar(h, w, c, halo, &inp, &wt, &mut o_ref);
            kernels::dwconv7x7_i8_simd128(h, w, c, halo, &inp, &wt, &mut o_sim);
            assert_eq!(o_ref, o_sim, "extreme DWCONV mismatch ({h},{w},{c},{halo})");
            assert!(o_sim.iter().all(|&v| v == 49 * 128 * 128));
        }
    }

    #[test]
    fn anticheat_wfst_config_voice_swap_penalty_is_live() {
        let cfg_high = WfstConfig::default_omr64m();
        assert!((cfg_high.voice_swap_penalty - wfst::SWAP_PENALTY_DEFAULT).abs() < 1e-12);
        let mut cfg_low = cfg_high;
        cfg_low.voice_swap_penalty = 0.01;
        let ks = [0u8; 7];
        let mut res = DecodeMeasureResult {
            staff_index: 0, measure_index: 0, voice_index: 0,
            total_ticks: 0, expected_ticks: 0, event_count: 0, flags: 0, _pad: 0, margin_nats: 0.0,
        };
        let mut idx = [0u32; 8];
        let mut eff = [0u8; 8];
        let mut crt = [0u8; 8];

        let mut v0_c4 = mk_cand(0, BaseDur::W2, 0, 0, 4, 0, false, 0, 0, -0.1);
        v0_c4.voice_index = 0;
        let mut v1_c5 = mk_cand(10, BaseDur::W2, 0, 0, 5, 0, false, 0, 0, -0.1);
        v1_c5.voice_index = 1;
        let mut v1_g3 = mk_cand(10, BaseDur::W2, 0, 4, 3, 0, false, 0, 0, -0.2);
        v1_g3.voice_index = 1;
        let c = [v0_c4, v1_c5, v1_g3];

        // With default penalty 1.25, uncrossed v1_g3 (idx 2) wins; with tiny penalty 0.01, crossed v1_c5 (idx 1) wins!
        assert_eq!(wfst::decode_measure_nostd(&[0, 1, 3], &c, 0, 1, 0, 4, 4, &ks, &cfg_high, &mut res, &mut idx, &mut eff, &mut crt), 0);
        assert_eq!(idx[1], 2);
        assert_eq!(wfst::decode_measure_nostd(&[0, 1, 3], &c, 0, 1, 0, 4, 4, &ks, &cfg_low, &mut res, &mut idx, &mut eff, &mut crt), 0);
        assert_eq!(idx[1], 1);
    }

    #[test]
    fn anticheat_two_zone_arena_canary_and_isolation() {
        let mut mem = [0u8; 4096];
        let mut a = arena::TwoZoneArena::new(64, mem.len()).expect("valid arena");
        let p0 = a.alloc_persistent(250, 16).expect("p0");
        assert_eq!(p0, 64);
        assert!(a.canary_base() >= p0 + 250 && a.canary_base() % 16 == 0);
        assert_eq!(a.transient_base(), a.canary_base() + arena::CANARY_BYTES);

        assert!(a.begin_frame(&mut mem));
        assert!(a.verify_canary(&mem));
        // Persistent allocation MUST be rejected while transient frame is active
        assert!(a.alloc_persistent(32, 16).is_none());

        let t0 = a.alloc_transient(512, 16).expect("t0");
        assert!(t0 >= a.transient_base());
        assert_eq!(t0 % 16, 0);
        assert!(a.end_frame(&mem));
        assert_eq!(a.transient_cursor(), a.transient_base());

        // Canary tamper detection must fail closed on end_frame
        assert!(a.begin_frame(&mut mem));
        mem[a.canary_base() + 12] ^= 0xFF;
        assert!(!a.end_frame(&mem), "tampered canary must fail end_frame");

        assert!(a.reset_persistent());
        assert_eq!(a.persistent_cursor(), 64);
    }

    #[test]
    fn convnext_residual_and_layernorm_gelu_parity() {
        let a: Vec<i8> = (0..64).map(|i| ((i * 5) % 240) as i16 - 120).map(|v| v as i8).collect();
        let b: Vec<i8> = (0..64).map(|i| ((i * 7) % 200) as i16 - 100).map(|v| v as i8).collect();
        let mut r_ref = [0i8; 64];
        let mut r_sim = [0i8; 64];
        kernels::residual_add_sat_i8_scalar(&a, &b, &mut r_ref);
        kernels::residual_add_sat_i8_simd128(&a, &b, &mut r_sim);
        assert_eq!(r_ref, r_sim);

        let mut ln_ref = [0i8; 64];
        let mut ln_sim = [0i8; 64];
        kernels::layernorm_gelu_i8_scalar(2, 32, &a, &mut ln_ref, 1);
        kernels::layernorm_gelu_i8_simd128(2, 32, &a, &mut ln_sim, 1);
        assert_eq!(ln_ref, ln_sim);
    }

    #[test]
    fn safetensors_valid_and_malformed() {
        // Build a 16-byte-aligned synthetic .safetensors buffer with __metadata__, I8, and F32
        let mut hdr = b"{\"__metadata__\":{\"schema\":\"v22\"},\"w\":{\"dtype\":\"I8\",\"shape\":[2,16],\"data_offsets\":[0,32]},\"s\":{\"dtype\":\"F32\",\"shape\":[2],\"data_offsets\":[32,40]}}".to_vec();
        while (8 + hdr.len()) % 16 != 0 {
            hdr.push(b' ');
        }
        let mut buf = Vec::new();
        buf.extend_from_slice(&(hdr.len() as u64).to_le_bytes());
        buf.extend_from_slice(&hdr);
        for i in 0..32u8 {
            buf.push(i);
        }
        buf.extend_from_slice(&0.25f32.to_le_bytes());
        buf.extend_from_slice(&0.5f32.to_le_bytes());

        let vw = safetensors::lookup_tensor(&buf, "w").expect("w lookup");
        assert_eq!(vw.dtype, safetensors::DType::I8);
        assert_eq!(vw.rank, 2);
        assert_eq!(&vw.shape[..2], &[2, 16]);
        assert_eq!(vw.as_i8().unwrap()[5], 5);

        let vs = safetensors::lookup_tensor(&buf, "s").expect("s lookup");
        assert_eq!(vs.dtype, safetensors::DType::F32);
        assert!((vs.read_f32(0).unwrap() - 0.25).abs() < 1e-6);
        assert!((vs.read_f32(1).unwrap() - 0.5).abs() < 1e-6);

        assert_eq!(safetensors::lookup_tensor(&buf[..4], "w"), Err(safetensors::SafetensorsError::BufferTooShort));
        assert_eq!(safetensors::lookup_tensor(&buf, "missing"), Err(safetensors::SafetensorsError::TensorNotFound));
    }

    #[test]
    fn convnext_block_scalar_vs_simd128_and_requant_bounds() {
        assert_eq!(kernels::requant_i32_to_i8_shift(i32::MAX, 0), 127);
        assert_eq!(kernels::requant_i32_to_i8_shift(i32::MIN, 0), -128);
        assert_eq!(kernels::requant_i32_to_i8_shift(100, 40), 0);
        assert_eq!(kernels::gelu_safe_i32_to_i8(i32::MAX, 0, 0), 127);

        let (h, ws, c, halo, mt) = (8usize, 8usize, 32usize, 3usize, 4usize);
        let eff_w = ws + 2 * halo;
        let inp: Vec<i8> = (0..(h * eff_w * c)).map(|i| (((i * 7) % 120) as i16 - 60) as i8).collect();
        let dw_w: Vec<i8> = (0..(49 * c)).map(|i| (((i * 3) % 15) as i16 - 7) as i8).collect();
        let pw1_w: Vec<i8> = (0..(4 * c * c)).map(|i| (((i * 5) % 13) as i16 - 6) as i8).collect();
        let pw2_w: Vec<i8> = (0..(c * 4 * c)).map(|i| (((i * 11) % 13) as i16 - 6) as i8).collect();

        let req = kernels::convnext_block_arena_bytes(h, ws, c, mt);
        // Align arena to 16 bytes
        let mut raw_a = vec![0u8; req + 16];
        let off_a = (16 - (raw_a.as_ptr() as usize % 16)) % 16;
        let mut raw_b = vec![0u8; req + 16];
        let off_b = (16 - (raw_b.as_ptr() as usize % 16)) % 16;

        let mut out_ref = vec![0i8; h * ws * c];
        let mut out_sim = vec![0i8; h * ws * c];
        assert_eq!(
            kernels::convnext_block_i8_scalar(
                h, ws, c, halo, mt, &inp, &dw_w, &pw1_w, &pw2_w,
                &mut out_ref, &mut raw_a[off_a..off_a + req], 6, 1, 7, 7
            ),
            0
        );
        assert_eq!(
            kernels::convnext_block_i8_simd128(
                h, ws, c, halo, mt, &inp, &dw_w, &pw1_w, &pw2_w,
                &mut out_sim, &mut raw_b[off_b..off_b + req], 6, 1, 7, 7
            ),
            0
        );
        assert_eq!(out_ref, out_sim);
        // Under-sized arena rejected cleanly
        assert_eq!(
            kernels::convnext_block_i8_simd128(
                h, ws, c, halo, mt, &inp, &dw_w, &pw1_w, &pw2_w,
                &mut out_sim, &mut raw_b[off_b..off_b + req - 1], 6, 1, 7, 7
            ),
            -2
        );
    }
}
