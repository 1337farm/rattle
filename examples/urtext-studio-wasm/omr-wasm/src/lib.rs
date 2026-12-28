//! Isolated zero-dependency `#![no_std]` `omr-wasm` foundation crate.
//!
//! Strictly separate from `web/urtext_engine.wasm` (`5,549` B, max=8 pages).

#![cfg_attr(not(test), no_std)]

pub mod arena;
pub mod kernels;
pub mod safetensors;
pub mod slice_cast;
pub mod stage0;
mod stage0_full;
mod text_vocab;
pub mod tier2a;
pub mod wfst;

#[cfg(all(not(test), target_arch = "wasm32"))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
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
    if bytes > (isize::MAX as usize) {
        return None;
    }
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
/// # Safety
/// Caller must supply valid, non-overlapping linear-memory pointers with required alignment and byte lengths verified by the ABI guards below.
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
    let Some(r_slots) = validate_slice_range(slot_offsets_ptr, slot_offsets_len) else {
        return -1;
    };
    let Some(r_cands) = validate_slice_range(cands_ptr, num_cands as usize) else {
        return -1;
    };
    let Some(r_ks) = validate_slice_range(key_sig_ptr, 7) else {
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
        || ranges_overlap(r_slots, r_res)
        || ranges_overlap(r_slots, r_idx)
        || ranges_overlap(r_slots, r_acc)
        || ranges_overlap(r_slots, r_crt)
        || ranges_overlap(r_cands, r_res)
        || ranges_overlap(r_cands, r_idx)
        || ranges_overlap(r_cands, r_acc)
        || ranges_overlap(r_cands, r_crt)
        || ranges_overlap(r_ks, r_res)
        || ranges_overlap(r_ks, r_idx)
        || ranges_overlap(r_ks, r_acc)
        || ranges_overlap(r_ks, r_crt)
    {
        return -2;
    }
    let cfg = if cfg_ptr.is_null() {
        wfst::WfstConfig::default_omr64m()
    } else {
        let Some(r_cfg) = validate_slice_range(cfg_ptr, 1) else {
            return -1;
        };
        if ranges_overlap(r_cfg, r_res)
            || ranges_overlap(r_cfg, r_idx)
            || ranges_overlap(r_cfg, r_acc)
            || ranges_overlap(r_cfg, r_crt)
        {
            return -2;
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
/// # Safety
/// Caller must supply valid, non-overlapping linear-memory pointers with required alignment and byte lengths verified by the ABI guards below.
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
/// # Safety
/// Caller must supply valid, non-overlapping linear-memory pointers with required alignment and byte lengths verified by the ABI guards below.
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
/// # Safety
/// Caller must supply valid, non-overlapping linear-memory pointers with required alignment and byte lengths verified by the ABI guards below.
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
/// # Safety
/// Caller must supply valid, non-overlapping linear-memory pointers with required alignment and byte lengths verified by the ABI guards below.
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
    let (Some(ra), Some(rb), Some(ro)) = (
        validate_slice_range(a_ptr, n),
        validate_slice_range(b_ptr, n),
        validate_slice_range(out_ptr as *const i8, n),
    ) else {
        return -1;
    };
    if ranges_overlap(ra, ro) || ranges_overlap(rb, ro) {
        return -2;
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
/// # Safety
/// Caller must supply valid, non-overlapping linear-memory pointers with required alignment and byte lengths verified by the ABI guards below.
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
    let (Some(ri), Some(ro)) = (
        validate_slice_range(in_ptr, n),
        validate_slice_range(out_ptr as *const i8, n),
    ) else {
        return -1;
    };
    if ranges_overlap(ri, ro) {
        return -2;
    }
    let inp = core::slice::from_raw_parts(in_ptr, n);
    let out = core::slice::from_raw_parts_mut(out_ptr, n);
    for _ in 0..iters {
        kernels::layernorm_gelu_i8_simd128(tokens as usize, c as usize, inp, out, shift);
    }
    kernels::checksum_i8(out)
}

#[no_mangle]
/// # Safety
/// Caller must supply valid, non-overlapping linear-memory pointers with required alignment and byte lengths verified by the ABI guards below.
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
/// # Safety
/// Caller must supply valid, non-overlapping linear-memory pointers with required alignment and byte lengths verified by the ABI guards below.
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


#[no_mangle]
pub extern "C" fn omr_tier2a_infer_arena_bytes() -> u32 {
    tier2a::tier2a_infer_arena_bytes() as u32
}

#[no_mangle]
/// # Safety
/// Caller must supply valid, non-overlapping linear-memory pointers with required alignment and byte lengths verified by the ABI guards below.
pub unsafe extern "C" fn omr_tier2a_infer_crop(
    crop_ptr: *const i8,
    st_ptr: *const u8,
    st_len: u32,
    arena_ptr: *mut u8,
    arena_cap: u32,
    out_logits_ptr: *mut f32,
) -> i32 {
    if crop_ptr.is_null() || st_ptr.is_null() || arena_ptr.is_null() || out_logits_ptr.is_null() {
        return -1;
    }
    if (out_logits_ptr as usize) % core::mem::align_of::<f32>() != 0 {
        return -1;
    }
    let (Some(rc), Some(rs), Some(ra), Some(ro)) = (
        validate_slice_range(crop_ptr, tier2a::TIER2A_IN_BYTES),
        validate_slice_range(st_ptr, st_len as usize),
        validate_slice_range(arena_ptr as *const u8, arena_cap as usize),
        validate_slice_range(out_logits_ptr as *const f32, tier2a::TIER2A_NUM_CLASSES),
    ) else {
        return -1;
    };
    if ranges_overlap(ra, ro)
        || ranges_overlap(ra, rc)
        || ranges_overlap(ra, rs)
        || ranges_overlap(ro, rc)
        || ranges_overlap(ro, rs)
    {
        return -2;
    }
    let crop = core::slice::from_raw_parts(crop_ptr, tier2a::TIER2A_IN_BYTES);
    let st_buf = core::slice::from_raw_parts(st_ptr, st_len as usize);
    let arena = core::slice::from_raw_parts_mut(arena_ptr, arena_cap as usize);
    let out_logits = core::slice::from_raw_parts_mut(out_logits_ptr, tier2a::TIER2A_NUM_CLASSES);
    tier2a::tier2a_infer_crop_simd128(crop, st_buf, arena, out_logits)
}


#[no_mangle]
/// # Safety
/// Caller must supply valid, non-overlapping linear-memory pointers with required alignment and byte lengths verified by the ABI guards below.
pub unsafe extern "C" fn omr_tier2a_extract_and_infer_batch(
    img_ptr: *const u8,
    img_w: u32,
    img_h: u32,
    staff_y0: f32,
    staff_space_px: f32,
    centers_xy_ptr: *const f32,
    num_cands: u32,
    st_ptr: *const u8,
    st_len: u32,
    crop_scratch_ptr: *mut i8,
    arena_ptr: *mut u8,
    arena_cap: u32,
    out_classes_ptr: *mut u8,
    out_max_logits_ptr: *mut f32,
) -> i32 {
    if img_ptr.is_null()
        || centers_xy_ptr.is_null()
        || st_ptr.is_null()
        || crop_scratch_ptr.is_null()
        || arena_ptr.is_null()
        || out_classes_ptr.is_null()
        || out_max_logits_ptr.is_null()
    {
        return -1;
    }
    if !staff_y0.is_finite() || !staff_space_px.is_finite() || staff_space_px <= 0.0 {
        return -1;
    }
    if (centers_xy_ptr as usize) % core::mem::align_of::<f32>() != 0
        || (out_max_logits_ptr as usize) % core::mem::align_of::<f32>() != 0
    {
        return -1;
    }
    let (w, h, n) = (img_w as usize, img_h as usize, num_cands as usize);
    let Some(img_len) = w.checked_mul(h) else { return -1; };
    let Some(xy_len) = n.checked_mul(2) else { return -1; };
    let (Some(ri), Some(rcxy), Some(rs), Some(rcs), Some(ra), Some(roc), Some(rom)) = (
        validate_slice_range(img_ptr, img_len),
        validate_slice_range(centers_xy_ptr, xy_len),
        validate_slice_range(st_ptr, st_len as usize),
        validate_slice_range(crop_scratch_ptr as *const i8, tier2a::TIER2A_IN_BYTES),
        validate_slice_range(arena_ptr as *const u8, arena_cap as usize),
        validate_slice_range(out_classes_ptr as *const u8, n),
        validate_slice_range(out_max_logits_ptr as *const f32, n),
    ) else {
        return -1;
    };
    let muts = [rcs, ra, roc, rom];
    let ins = [ri, rcxy, rs];
    for i in 0..muts.len() {
        for j in (i + 1)..muts.len() {
            if ranges_overlap(muts[i], muts[j]) {
                return -2;
            }
        }
        for &inp in &ins {
            if ranges_overlap(muts[i], inp) {
                return -2;
            }
        }
    }
    let img_u8 = core::slice::from_raw_parts(img_ptr, img_len);
    let centers_xy = core::slice::from_raw_parts(centers_xy_ptr, xy_len);
    let st_buf = core::slice::from_raw_parts(st_ptr, st_len as usize);
    let crop_scratch = core::slice::from_raw_parts_mut(crop_scratch_ptr, tier2a::TIER2A_IN_BYTES);
    let arena = core::slice::from_raw_parts_mut(arena_ptr, arena_cap as usize);
    let out_classes = core::slice::from_raw_parts_mut(out_classes_ptr, n);
    let out_max_logits = core::slice::from_raw_parts_mut(out_max_logits_ptr, n);
    tier2a::tier2a_extract_and_infer_batch_simd128(
        img_u8, w, h, staff_y0, staff_space_px, centers_xy, n,
        st_buf, crop_scratch, arena, out_classes, out_max_logits,
    )
}


#[no_mangle]
/// # Safety
/// Caller must supply valid, non-overlapping linear-memory pointers with required alignment and byte lengths verified by the ABI guards below.
pub unsafe extern "C" fn omr_stage0_resample_lanczos3_u8(
    src_ptr: *const u8,
    src_w: u32,
    src_h: u32,
    map_x_ptr: *const f32,
    map_y_ptr: *const f32,
    dst_ptr: *mut u8,
    dst_w: u32,
    dst_h: u32,
) -> i32 {
    if src_ptr.is_null() || map_x_ptr.is_null() || map_y_ptr.is_null() || dst_ptr.is_null() {
        return -1;
    }
    if (map_x_ptr as usize) % core::mem::align_of::<f32>() != 0
        || (map_y_ptr as usize) % core::mem::align_of::<f32>() != 0
    {
        return -1;
    }
    let (sw, sh, dw, dh) = (src_w as usize, src_h as usize, dst_w as usize, dst_h as usize);
    let Some(s_len) = sw.checked_mul(sh) else { return -1; };
    let Some(d_len) = dw.checked_mul(dh) else { return -1; };
    let (Some(rs), Some(rx), Some(ry), Some(rd)) = (
        validate_slice_range(src_ptr, s_len),
        validate_slice_range(map_x_ptr, d_len),
        validate_slice_range(map_y_ptr, d_len),
        validate_slice_range(dst_ptr as *const u8, d_len),
    ) else {
        return -1;
    };
    if ranges_overlap(rd, rs) || ranges_overlap(rd, rx) || ranges_overlap(rd, ry) {
        return -2;
    }
    let src = core::slice::from_raw_parts(src_ptr, s_len);
    let map_x = core::slice::from_raw_parts(map_x_ptr, d_len);
    let map_y = core::slice::from_raw_parts(map_y_ptr, d_len);
    let dst = core::slice::from_raw_parts_mut(dst_ptr, d_len);
    stage0::resample_lanczos3_clamped_u8(src, sw, sh, map_x, map_y, dst, dw, dh)
}

#[no_mangle]
/// # Safety
/// Caller must supply valid, non-overlapping linear-memory pointers with required alignment and byte lengths verified by the ABI guards below.
pub unsafe extern "C" fn omr_stage0_permute_dihedral_u8(
    src_ptr: *const u8,
    dst_ptr: *mut u8,
    w: u32,
    h: u32,
    mode: u32,
) -> i32 {
    if src_ptr.is_null() || dst_ptr.is_null() {
        return -1;
    }
    let Some(n) = (w as usize).checked_mul(h as usize) else { return -1; };
    let (Some(rs), Some(rd)) = (
        validate_slice_range(src_ptr, n),
        validate_slice_range(dst_ptr as *const u8, n),
    ) else {
        return -1;
    };
    if ranges_overlap(rs, rd) {
        return -2;
    }
    let src = core::slice::from_raw_parts(src_ptr, n);
    let dst = core::slice::from_raw_parts_mut(dst_ptr, n);
    stage0::permute_dihedral_u8(src, dst, w as usize, h as usize, mode)
}

#[no_mangle]
/// # Safety
/// Caller must supply valid, non-overlapping linear-memory pointers with required alignment and byte lengths verified by the ABI guards below.
pub unsafe extern "C" fn omr_stage0_bleed_lift_u8(
    ink_ptr: *mut u8,
    len: u32,
    tau_lo: f32,
    tau_hi: f32,
) -> i32 {
    if ink_ptr.is_null() || !tau_lo.is_finite() || !tau_hi.is_finite() {
        return -1;
    }
    if validate_slice_range(ink_ptr as *const u8, len as usize).is_none() {
        return -1;
    }
    let ink = core::slice::from_raw_parts_mut(ink_ptr, len as usize);
    stage0::bleed_lift_hermite_u8(ink, tau_lo, tau_hi);
    0
}

#[no_mangle]
/// # Safety
/// Caller must supply valid, non-overlapping linear-memory pointers with required alignment and byte lengths verified by the ABI guards below.
pub unsafe extern "C" fn omr_stage0_score_5line_comb(
    proj_ptr: *const f32,
    len: u32,
    sp: u32,
) -> f32 {
    if proj_ptr.is_null() || (proj_ptr as usize) % core::mem::align_of::<f32>() != 0 {
        return 0.0;
    }
    if validate_slice_range(proj_ptr, len as usize).is_none() {
        return 0.0;
    }
    let proj = core::slice::from_raw_parts(proj_ptr, len as usize);
    stage0::score_5line_comb_f32(proj, sp as usize)
}

#[no_mangle]
/// # Safety
/// Caller must supply valid, non-overlapping linear-memory pointers with required alignment and byte lengths verified by the ABI guards below.
pub unsafe extern "C" fn omr_stage0_trace_polyline_rdp(
    xs_ptr: *const f32,
    ys_ptr: *const f32,
    len: u32,
    eps_sp: f32,
    keep_out_ptr: *mut u8,
) -> u32 {
    if xs_ptr.is_null() || ys_ptr.is_null() || keep_out_ptr.is_null() || len == 0 || !eps_sp.is_finite() || eps_sp < 0.0 {
        return 0;
    }
    if (xs_ptr as usize) % core::mem::align_of::<f32>() != 0
        || (ys_ptr as usize) % core::mem::align_of::<f32>() != 0
    {
        return 0;
    }
    let n = len as usize;
    let (Some(rx), Some(ry), Some(rk)) = (
        validate_slice_range(xs_ptr, n),
        validate_slice_range(ys_ptr, n),
        validate_slice_range(keep_out_ptr as *const u8, n),
    ) else {
        return 0;
    };
    if ranges_overlap(rk, rx) || ranges_overlap(rk, ry) {
        return 0;
    }
    let xs = core::slice::from_raw_parts(xs_ptr, n);
    let ys = core::slice::from_raw_parts(ys_ptr, n);
    let keep = core::slice::from_raw_parts_mut(keep_out_ptr, n);
    stage0::rdp_mark_iterative_f32(xs, ys, eps_sp, keep) as u32
}

#[no_mangle]
pub extern "C" fn omr_stage0_classify_stroke(
    width_sp: f32,
    height_sp: f32,
    area_sp2: f32,
    sagitta_ratio: f32,
    fill_ratio: f32,
) -> u32 {
    stage0::classify_stroke_sp_u32(width_sp, height_sp, area_sp2, sagitta_ratio, fill_ratio)
}

#[no_mangle]
/// # Safety
/// Caller must supply valid, non-overlapping linear-memory pointers with required alignment and byte lengths verified by the ABI guards below.
pub unsafe extern "C" fn omr_stage0_warp_affine_curl_u8(
    src_ptr: *const u8,
    src_w: u32,
    src_h: u32,
    dst_ptr: *mut u8,
    dst_w: u32,
    dst_h: u32,
    scale: f32,
    rot_deg: f32,
    curl_dy_ptr: *const f32,
    curl_len: u32,
    border_val: u8,
) -> i32 {
    if src_ptr.is_null() || dst_ptr.is_null() || !scale.is_finite() || scale <= 0.0 || !rot_deg.is_finite() {
        return -1;
    }
    let sw = src_w as usize;
    let sh = src_h as usize;
    let dw = dst_w as usize;
    let dh = dst_h as usize;
    let Some(src_bytes) = sw.checked_mul(sh) else { return -1; };
    let Some(dst_bytes) = dw.checked_mul(dh) else { return -1; };
    let (Some(rs), Some(rd)) = (
        validate_slice_range(src_ptr, src_bytes),
        validate_slice_range(dst_ptr as *const u8, dst_bytes),
    ) else {
        return -1;
    };
    if ranges_overlap(rs, rd) {
        return -3; // alias overlap guard
    }
    let curl = if curl_dy_ptr.is_null() || curl_len == 0 {
        &[][..]
    } else {
        if (curl_dy_ptr as usize) % core::mem::align_of::<f32>() != 0 {
            return -1;
        }
        let Some(rc) = validate_slice_range(curl_dy_ptr, curl_len as usize) else {
            return -1;
        };
        if ranges_overlap(rc, rd) {
            return -3;
        }
        core::slice::from_raw_parts(curl_dy_ptr, curl_len as usize)
    };
    let src = core::slice::from_raw_parts(src_ptr, src_bytes);
    let dst = core::slice::from_raw_parts_mut(dst_ptr, dst_bytes);
    stage0::warp_affine_curl_lanczos3_u8(src, sw, sh, dst, dw, dh, scale, rot_deg, curl, border_val)
}

#[no_mangle]
/// # Safety
/// `staff_lines_ptr` must point to 5 aligned `f32` values in linear memory.
/// Returns `0` on invalid/NaN input, otherwise `line_idx (1..5) | ((ambig as u32) << 8) | ((residual_x10000 as u32) << 16)`.
pub unsafe extern "C" fn omr_resolve_c_clef_line_f32(
    y_notch: f32,
    staff_lines_ptr: *const f32,
    ambiguity_threshold_sp: f32,
) -> u32 {
    if staff_lines_ptr.is_null() || (staff_lines_ptr as usize) % core::mem::align_of::<f32>() != 0 {
        return 0;
    }
    if validate_slice_range(staff_lines_ptr, 5).is_none() {
        return 0;
    }
    let slice = core::slice::from_raw_parts(staff_lines_ptr, 5);
    let arr = [slice[0], slice[1], slice[2], slice[3], slice[4]];
    let Some((line_idx, residual_sp, is_ambig)) =
        kernels::resolve_c_clef_line_f32(y_notch, &arr, ambiguity_threshold_sp)
    else {
        return 0;
    };
    let res_q = ((residual_sp * 10000.0) + 0.5).clamp(0.0, 65535.0) as u32;
    (line_idx as u32) | ((is_ambig as u32) << 8) | (res_q << 16)
}

#[no_mangle]
/// # Safety
/// Caller must supply valid, 4-byte-aligned linear-memory pointers with non-overlapping output.
pub unsafe extern "C" fn omr_film_modulate_f32(
    batch: u32,
    dim: u32,
    feat_ptr: *const f32,
    gamma_ptr: *const f32,
    beta_ptr: *const f32,
    out_ptr: *mut f32,
) -> i32 {
    let b = batch as usize;
    let d = dim as usize;
    if b == 0 || d == 0 {
        return 0;
    }
    let align = core::mem::align_of::<f32>();
    if feat_ptr.is_null()
        || gamma_ptr.is_null()
        || beta_ptr.is_null()
        || out_ptr.is_null()
        || (feat_ptr as usize) % align != 0
        || (gamma_ptr as usize) % align != 0
        || (beta_ptr as usize) % align != 0
        || (out_ptr as usize) % align != 0
    {
        return -1;
    }
    let Some(total) = b.checked_mul(d) else { return -1; };
    let (Some(rf), Some(rg), Some(rb), Some(ro)) = (
        validate_slice_range(feat_ptr, total),
        validate_slice_range(gamma_ptr, d),
        validate_slice_range(beta_ptr, d),
        validate_slice_range(out_ptr as *const f32, total),
    ) else {
        return -1;
    };
    if ranges_overlap(rg, ro) || ranges_overlap(rb, ro) || (ranges_overlap(rf, ro) && feat_ptr != out_ptr as *const f32) {
        return -3;
    }
    let feat = core::slice::from_raw_parts(feat_ptr, total);
    let gamma = core::slice::from_raw_parts(gamma_ptr, d);
    let beta = core::slice::from_raw_parts(beta_ptr, d);
    let out = core::slice::from_raw_parts_mut(out_ptr, total);
    kernels::film_modulate_f32_simd128(b, d, feat, gamma, beta, out)
}

#[no_mangle]
/// # Safety
/// Caller must supply valid, 4-byte-aligned linear-memory pointers (`logits_ptr`, `out_indices_ptr`).
pub unsafe extern "C" fn omr_select_requery_leaves_f32(
    n_leaves: u32,
    num_classes: u32,
    logits_ptr: *const f32,
    tau_margin: f32,
    max_k: u32,
    out_indices_ptr: *mut u32,
) -> i32 {
    let n = n_leaves as usize;
    let c = num_classes as usize;
    let k = max_k as usize;
    if n == 0 || k == 0 {
        return 0;
    }
    let align = core::mem::align_of::<f32>();
    if logits_ptr.is_null()
        || out_indices_ptr.is_null()
        || (logits_ptr as usize) % align != 0
        || (out_indices_ptr as usize) % core::mem::align_of::<u32>() != 0
    {
        return -1;
    }
    let Some(total) = n.checked_mul(c) else { return -1; };
    let (Some(rl), Some(ro)) = (
        validate_slice_range(logits_ptr, total),
        validate_slice_range(out_indices_ptr as *const u32, k),
    ) else {
        return -1;
    };
    if ranges_overlap(rl, ro) {
        return -3;
    }
    let logits = core::slice::from_raw_parts(logits_ptr, total);
    let out_idx = core::slice::from_raw_parts_mut(out_indices_ptr, k);
    kernels::select_requery_leaves_f32(n, c, logits, tau_margin, k, out_idx)
}

#[no_mangle]
/// # Safety
/// Caller must supply valid, aligned, non-overlapping linear-memory pointers
/// (`logits_ptr` for `timesteps * vocab_size` `f32`s, `out_tokens_ptr` for `out_cap` `u16`s).
pub unsafe extern "C" fn omr_l1_ctc_greedy_decode_f32(
    timesteps: u32,
    vocab_size: u32,
    logits_ptr: *const f32,
    out_tokens_ptr: *mut u16,
    out_cap: u32,
) -> i32 {
    let t = timesteps as usize;
    let v = vocab_size as usize;
    let cap = out_cap as usize;
    if t == 0 || cap == 0 {
        return 0;
    }
    if logits_ptr.is_null()
        || out_tokens_ptr.is_null()
        || (logits_ptr as usize) % core::mem::align_of::<f32>() != 0
        || (out_tokens_ptr as usize) % core::mem::align_of::<u16>() != 0
    {
        return -1;
    }
    let Some(total) = t.checked_mul(v) else { return -1; };
    let (Some(rl), Some(ro)) = (
        validate_slice_range(logits_ptr, total),
        validate_slice_range(out_tokens_ptr as *const u16, cap),
    ) else {
        return -1;
    };
    if ranges_overlap(rl, ro) {
        return -3;
    }
    let logits = core::slice::from_raw_parts(logits_ptr, total);
    let out_toks = core::slice::from_raw_parts_mut(out_tokens_ptr, cap);
    kernels::ctc_greedy_decode_f32(t, v, logits, out_toks)
}

#[no_mangle]
/// # Safety
/// Caller must supply valid, non-overlapping linear-memory pointers:
/// `page_ptr` (`h * w` bytes) and `out_mask_ptr` (`(h/8) * (w/8)` bytes).
pub unsafe extern "C" fn omr_l0_blank_prune_u8(
    h: u32,
    w: u32,
    page_ptr: *const u8,
    ink_thresh_u8: u32,
    min_ink_pixels: u32,
    out_mask_ptr: *mut u8,
) -> i32 {
    let hu = h as usize;
    let wu = w as usize;
    if hu < 8 || wu < 8 || page_ptr.is_null() || out_mask_ptr.is_null() {
        return -1;
    }
    let Some(page_len) = hu.checked_mul(wu) else { return -1; };
    let Some(grid_len) = (hu / 8).checked_mul(wu / 8) else { return -1; };
    let (Some(rp), Some(rm)) = (
        validate_slice_range(page_ptr, page_len),
        validate_slice_range(out_mask_ptr as *const u8, grid_len),
    ) else {
        return -1;
    };
    if ranges_overlap(rp, rm) {
        return -3;
    }
    let page = core::slice::from_raw_parts(page_ptr, page_len);
    let out_mask = core::slice::from_raw_parts_mut(out_mask_ptr, grid_len);
    let thresh = if ink_thresh_u8 > 255 { 255u8 } else { ink_thresh_u8 as u8 };
    kernels::l0_blank_prune_u8(hu, wu, page, thresh, min_ink_pixels, out_mask)
}

#[no_mangle]
/// # Safety
/// Caller must supply valid, aligned, non-overlapping linear-memory pointers:
/// `page_ptr` (`h * w` u8), `origins_xy_ptr` (`num_tiles * 2` i32), `out_tiles_ptr` (`num_tiles * tile_size * tile_size` u8).
pub unsafe extern "C" fn omr_l1_tile_extract_u8(
    h: u32,
    w: u32,
    page_ptr: *const u8,
    num_tiles: u32,
    origins_xy_ptr: *const i32,
    tile_size: u32,
    pad_val: u32,
    out_tiles_ptr: *mut u8,
) -> i32 {
    let hu = h as usize;
    let wu = w as usize;
    let nt = num_tiles as usize;
    let ts = tile_size as usize;
    if nt == 0 {
        return 0;
    }
    if hu == 0
        || wu == 0
        || ts == 0
        || ts > 256
        || page_ptr.is_null()
        || origins_xy_ptr.is_null()
        || out_tiles_ptr.is_null()
        || (origins_xy_ptr as usize) % core::mem::align_of::<i32>() != 0
    {
        return -1;
    }
    let Some(page_len) = hu.checked_mul(wu) else { return -1; };
    let Some(origins_len) = nt.checked_mul(2) else { return -1; };
    let Some(tile_area) = ts.checked_mul(ts) else { return -1; };
    let Some(out_len) = nt.checked_mul(tile_area) else { return -1; };
    let (Some(rp), Some(ro), Some(rt)) = (
        validate_slice_range(page_ptr, page_len),
        validate_slice_range(origins_xy_ptr, origins_len),
        validate_slice_range(out_tiles_ptr as *const u8, out_len),
    ) else {
        return -1;
    };
    if ranges_overlap(rp, rt) || ranges_overlap(ro, rt) {
        return -3;
    }
    let page = core::slice::from_raw_parts(page_ptr, page_len);
    let origins = core::slice::from_raw_parts(origins_xy_ptr, origins_len);
    let out_tiles = core::slice::from_raw_parts_mut(out_tiles_ptr, out_len);
    let pad = if pad_val > 255 { 255u8 } else { pad_val as u8 };
    kernels::l1_tile_extract_u8(hu, wu, page, nt, origins, ts, pad, out_tiles)
}


/// MPBD v5.0 in-place 64-element Fast Walsh-Hadamard Transform (`n` must be a positive multiple of 64).
/// Returns number of 64-element blocks transformed (> 0), `-1` on invalid/unaligned/OOB pointer or size,
/// or `-2` if any input element is NaN/Inf (leaving the buffer untouched).
#[no_mangle]
pub unsafe extern "C" fn omr_fwht64_f32(buf_ptr: *mut f32, n: u32) -> i32 {
    if n == 0 || (n & 63) != 0 {
        return -1;
    }
    if validate_slice_range(buf_ptr as *const f32, n as usize).is_none() {
        return -1;
    }
    let slice = core::slice::from_raw_parts_mut(buf_ptr, n as usize);
    kernels::fwht64_f32_inplace(slice)
}

/// MPBD v5.0 pure bitwise AND + popcnt dot product over `num_words` packed u64 bit-planes.
/// Writes the exact `u64` popcount sum to `out_ptr`.
/// Returns `0` on success, `-1` on null/unaligned/OOB pointer or `num_words == 0`,
/// or `-2` if `out_ptr` overlaps `w_ptr` or `a_ptr`.
#[no_mangle]
pub unsafe extern "C" fn omr_mpbd_dot_u64_popcnt(
    w_ptr: *const u64,
    a_ptr: *const u64,
    num_words: u32,
    out_ptr: *mut u64,
) -> i32 {
    if num_words == 0 {
        return -1;
    }
    let Some(wr) = validate_slice_range(w_ptr, num_words as usize) else {
        return -1;
    };
    let Some(ar) = validate_slice_range(a_ptr, num_words as usize) else {
        return -1;
    };
    let Some(or) = validate_slice_range(out_ptr as *const u64, 1) else {
        return -1;
    };
    if ranges_overlap(wr, or) || ranges_overlap(ar, or) {
        return -2;
    }
    let ws = core::slice::from_raw_parts(w_ptr, num_words as usize);
    let as_ = core::slice::from_raw_parts(a_ptr, num_words as usize);
    *out_ptr = kernels::mpbd_dot_u64_popcnt(ws, as_);
    0
}


/// Perform a full MPBD v5.0 matrix-vector multiply (`out = W @ x (+ bias)`) using
/// packed `u64` weight bit-planes with pure `AND` + `popcnt` inner loop.
///
/// Caller provides a single contiguous scratch buffer sized by:
/// `num_blocks = (in_features + 63) / 64`, `padded_in = num_blocks * 64`,
/// `need_ap = num_blocks * num_act_planes`.
/// Returns `0` on success or negative error code on invalid pointers/sizes.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn omr_mpbd_matvec_popcnt_f32(
    out_features: u32,
    in_features: u32,
    num_w_planes: u32,
    num_act_planes: u32,
    use_fwht: u32,
    w_planes_ptr: *const u64,
    w_scales_ptr: *const f32,
    w_offsets_ptr: *const f32,
    bias_ptr: *const f32,
    x_ptr: *const f32,
    out_ptr: *mut f32,
    scratch_ptr: *mut u8,
    scratch_bytes: u32,
) -> i32 {
    let of = out_features as usize;
    let inf = in_features as usize;
    let nwp = num_w_planes as usize;
    let nap = num_act_planes as usize;
    if of == 0 || inf == 0 || nwp == 0 || nap == 0 || nap > kernels::MPBD_MAX_ACT_PLANES {
        return -1;
    }
    let nb = (inf + 63) / 64;
    let padded_in = nb * 64;
    let need_w = match of.checked_mul(nb).and_then(|v| v.checked_mul(nwp)) {
        Some(v) => v,
        None => return -2,
    };
    let need_wo = match of.checked_mul(nb) {
        Some(v) => v,
        None => return -2,
    };
    let need_ap = match nb.checked_mul(nap) {
        Some(v) => v,
        None => return -2,
    };
    // Layout inside scratch_ptr (8-byte aligned regions):
    //   act_block_sum: [nb] f64
    //   act_u64:       [need_ap] u64
    //   x_rot:         [padded_in] f32
    //   act_scales:    [need_ap] f32
    //   act_offsets:   [nb] f32
    let off_u64 = nb * 8;
    let off_xrot = off_u64 + need_ap * 8;
    let off_asc = off_xrot + padded_in * 4;
    let off_aoff = off_asc + need_ap * 4;
    let need_scratch = off_aoff + nb * 4;
    if (scratch_bytes as usize) < need_scratch || scratch_ptr.is_null() {
        return -2;
    }
    if (scratch_ptr as usize) % 8 != 0 {
        return -3;
    }
    if validate_slice_range(w_planes_ptr, need_w).is_none()
        || validate_slice_range(w_scales_ptr, need_w).is_none()
        || validate_slice_range(w_offsets_ptr, need_wo).is_none()
        || validate_slice_range(x_ptr, inf).is_none()
        || validate_slice_range(out_ptr as *const f32, of).is_none()
        || validate_slice_range(scratch_ptr as *const u8, need_scratch).is_none()
    {
        return -4;
    }
    let bias = if bias_ptr.is_null() {
        None
    } else if validate_slice_range(bias_ptr, of).is_some() {
        Some(core::slice::from_raw_parts(bias_ptr, of))
    } else {
        return -4;
    };
    let w_planes = core::slice::from_raw_parts(w_planes_ptr, need_w);
    let w_scales = core::slice::from_raw_parts(w_scales_ptr, need_w);
    let w_offsets = core::slice::from_raw_parts(w_offsets_ptr, need_wo);
    let x = core::slice::from_raw_parts(x_ptr, inf);
    let out = core::slice::from_raw_parts_mut(out_ptr, of);

    let act_block_sum_buf = core::slice::from_raw_parts_mut(scratch_ptr as *mut f64, nb);
    let act_u64_buf = core::slice::from_raw_parts_mut(scratch_ptr.add(off_u64) as *mut u64, need_ap);
    let x_rot_buf = core::slice::from_raw_parts_mut(scratch_ptr.add(off_xrot) as *mut f32, padded_in);
    let act_scales_buf = core::slice::from_raw_parts_mut(scratch_ptr.add(off_asc) as *mut f32, need_ap);
    let act_offsets_buf = core::slice::from_raw_parts_mut(scratch_ptr.add(off_aoff) as *mut f32, nb);

    kernels::mpbd_matvec_popcnt_f32(
        of,
        inf,
        nwp,
        nap,
        use_fwht != 0,
        w_planes,
        w_scales,
        w_offsets,
        bias,
        x,
        out,
        x_rot_buf,
        act_u64_buf,
        act_scales_buf,
        act_offsets_buf,
        act_block_sum_buf,
    )
}

/// Transient scratch size in bytes required by `omr_l2_conv_stem_f32` (144 KiB exact).
#[no_mangle]
pub extern "C" fn omr_l2_conv_stem_scratch_bytes() -> u32 {
    (kernels::L2_STEM_SCRATCH_F32 * core::mem::size_of::<f32>()) as u32
}

/// Zero-alloc `#![no_std]` C-ABI wrapper for the folded 3-layer FP32 Conv2D stem
/// (`l2.stem.{0,1,2}.{w,b}` -> `(768,)` FP32 from raw `(64, 48, 2)` uint8 crop).
/// Returns `0` on success, `-1` on null/unaligned/OOB pointer, or `-2` on overlapping buffers.
#[no_mangle]
pub unsafe extern "C" fn omr_l2_conv_stem_f32(
    crop_hwc_ptr: *const u8,
    w0_ptr: *const f32,
    b0_ptr: *const f32,
    w1_ptr: *const f32,
    b1_ptr: *const f32,
    w2_ptr: *const f32,
    b2_ptr: *const f32,
    scratch_ptr: *mut f32,
    out_768_ptr: *mut f32,
) -> i32 {
    let crop_len = kernels::L2_STEM_IN_H * kernels::L2_STEM_IN_W * kernels::L2_STEM_IN_C;
    let w0_len = kernels::L2_STEM_C1 * kernels::L2_STEM_IN_C * 9;
    let w1_len = kernels::L2_STEM_C2 * kernels::L2_STEM_C1 * 9;
    let w2_len = kernels::L2_STEM_C3 * kernels::L2_STEM_C2 * 9;
    let Some(cr) = validate_slice_range(crop_hwc_ptr, crop_len) else { return -1; };
    let Some(w0r) = validate_slice_range(w0_ptr, w0_len) else { return -1; };
    let Some(b0r) = validate_slice_range(b0_ptr, kernels::L2_STEM_C1) else { return -1; };
    let Some(w1r) = validate_slice_range(w1_ptr, w1_len) else { return -1; };
    let Some(b1r) = validate_slice_range(b1_ptr, kernels::L2_STEM_C2) else { return -1; };
    let Some(w2r) = validate_slice_range(w2_ptr, w2_len) else { return -1; };
    let Some(b2r) = validate_slice_range(b2_ptr, kernels::L2_STEM_C3) else { return -1; };
    let Some(sr) = validate_slice_range(scratch_ptr as *const f32, kernels::L2_STEM_SCRATCH_F32) else { return -1; };
    let Some(or) = validate_slice_range(out_768_ptr as *const f32, kernels::L2_STEM_OUT_DIM) else { return -1; };
    let ro_ranges = [cr, w0r, b0r, w1r, b1r, w2r, b2r];
    if ranges_overlap(sr, or) || ro_ranges.iter().any(|&r| ranges_overlap(sr, r) || ranges_overlap(or, r)) {
        return -2;
    }
    let crop = core::slice::from_raw_parts(crop_hwc_ptr, crop_len);
    let w0 = core::slice::from_raw_parts(w0_ptr, w0_len);
    let b0 = core::slice::from_raw_parts(b0_ptr, kernels::L2_STEM_C1);
    let w1 = core::slice::from_raw_parts(w1_ptr, w1_len);
    let b1 = core::slice::from_raw_parts(b1_ptr, kernels::L2_STEM_C2);
    let w2 = core::slice::from_raw_parts(w2_ptr, w2_len);
    let b2 = core::slice::from_raw_parts(b2_ptr, kernels::L2_STEM_C3);
    let scratch = core::slice::from_raw_parts_mut(scratch_ptr, kernels::L2_STEM_SCRATCH_F32);
    let out_768 = core::slice::from_raw_parts_mut(out_768_ptr, kernels::L2_STEM_OUT_DIM);
    kernels::l2_conv_stem_f32(crop, w0, b0, w1, b1, w2, b2, scratch, out_768)
}

/// Zero-alloc `#![no_std]` C-ABI export for canonical 64x48x2 HWC crop extraction
/// shared between training data generation and browser/Node inference.
/// Pass `span <= 0.0` to disable levels normalization (raw `255 - gray`).
/// Returns `0` on success, `-1` on invalid pointer/dims, or `-2` on overlapping buffers.
#[no_mangle]
pub unsafe extern "C" fn omr_extract_crop_64x48x2_u8(
    h: u32,
    w: u32,
    gray_ptr: *const u8,
    cx: f32,
    cy: f32,
    staff_y_ptr: *const f32,
    staff_y_len: u32,
    sp: f32,
    paper_white: f32,
    span: f32,
    out_crop_ptr: *mut u8,
) -> i32 {
    let hu = h as usize;
    let wu = w as usize;
    let Some(page_len) = hu.checked_mul(wu) else { return -1; };
    if page_len == 0 {
        return -1;
    }
    let syl = staff_y_len as usize;
    let out_len = 64usize * 48usize * 2usize;
    let Some(gr) = validate_slice_range(gray_ptr, page_len) else { return -1; };
    let Some(or) = validate_slice_range(out_crop_ptr as *const u8, out_len) else { return -1; };
    if ranges_overlap(gr, or) {
        return -2;
    }
    let staff_slice: &[f32] = if syl == 0 {
        &[]
    } else {
        let Some(sr) = validate_slice_range(staff_y_ptr, syl) else { return -1; };
        if ranges_overlap(sr, or) {
            return -2;
        }
        core::slice::from_raw_parts(staff_y_ptr, syl)
    };
    let gray = core::slice::from_raw_parts(gray_ptr, page_len);
    let out_crop = core::slice::from_raw_parts_mut(out_crop_ptr, out_len);
    kernels::extract_crop_64x48x2_u8(hu, wu, gray, cx, cy, staff_slice, sp, paper_white, span, out_crop)
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_detect_polarity_inverted_u8(
    h: u32,
    w: u32,
    gray_ptr: *const u8,
) -> i32 {
    let Some(n) = (h as usize).checked_mul(w as usize) else { return -1; };
    let Some(_) = validate_slice_range(gray_ptr, n) else { return -1; };
    stage0::detect_polarity_inverted_u8(h as usize, w as usize, core::slice::from_raw_parts(gray_ptr, n))
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_detect_active_page_bounds_u8(
    h: u32,
    w: u32,
    gray_ptr: *const u8,
    thr: u32,
    out_xywh_ptr: *mut i32,
) -> i32 {
    let Some(n) = (h as usize).checked_mul(w as usize) else { return -1; };
    let Some(gr) = validate_slice_range(gray_ptr, n) else { return -1; };
    let Some(or) = validate_slice_range(out_xywh_ptr as *const i32, 4) else { return -1; };
    if ranges_overlap(gr, or) { return -2; }
    stage0::detect_active_page_bounds_u8(
        h as usize,
        w as usize,
        core::slice::from_raw_parts(gray_ptr, n),
        thr.min(255) as u8,
        core::slice::from_raw_parts_mut(out_xywh_ptr, 4),
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_suppress_fold_creases_u8(
    h: u32,
    w: u32,
    gray_ptr: *const u8,
    out_gray_ptr: *mut u8,
) -> i32 {
    let Some(n) = (h as usize).checked_mul(w as usize) else { return -1; };
    let Some(gr) = validate_slice_range(gray_ptr, n) else { return -1; };
    let Some(or) = validate_slice_range(out_gray_ptr as *const u8, n) else { return -1; };
    if ranges_overlap(gr, or) { return -2; }
    stage0::suppress_fold_creases_u8(
        h as usize,
        w as usize,
        core::slice::from_raw_parts(gray_ptr, n),
        core::slice::from_raw_parts_mut(out_gray_ptr, n),
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_flatten_illumination_u8(
    h: u32, w: u32, gray_ptr: *const u8, radius: u32, out_ptr: *mut u8,
) -> i32 {
    let Some(n) = (h as usize).checked_mul(w as usize) else { return -1; };
    let Some(gr) = validate_slice_range(gray_ptr, n) else { return -1; };
    let Some(or) = validate_slice_range(out_ptr as *const u8, n) else { return -1; };
    if ranges_overlap(gr, or) { return -2; }
    stage0_full::flatten_illumination_gray_u8(
        h as usize, w as usize, core::slice::from_raw_parts(gray_ptr, n),
        radius as usize, core::slice::from_raw_parts_mut(out_ptr, n),
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_flatten_opponent_color_rgba_u8(
    h: u32, w: u32, rgba_ptr: *const u8, out_gray_ptr: *mut u8,
) -> i32 {
    let Some(px) = (h as usize).checked_mul(w as usize) else { return -1; };
    let Some(rlen) = px.checked_mul(4) else { return -1; };
    let Some(rr) = validate_slice_range(rgba_ptr, rlen) else { return -1; };
    let Some(or) = validate_slice_range(out_gray_ptr as *const u8, px) else { return -1; };
    if ranges_overlap(rr, or) { return -2; }
    stage0_full::flatten_opponent_color_rgba_u8(
        h as usize, w as usize, core::slice::from_raw_parts(rgba_ptr, rlen),
        core::slice::from_raw_parts_mut(out_gray_ptr, px),
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_compensate_yellow_tape_rgba_u8(
    h: u32, w: u32, rgba_ptr: *const u8, out_rgba_ptr: *mut u8,
) -> i32 {
    let Some(len) = (h as usize).checked_mul(w as usize).and_then(|p| p.checked_mul(4)) else { return -1; };
    let Some(rr) = validate_slice_range(rgba_ptr, len) else { return -1; };
    let Some(or) = validate_slice_range(out_rgba_ptr as *const u8, len) else { return -1; };
    if ranges_overlap(rr, or) { return -2; }
    stage0_full::compensate_yellow_tape_rgba_u8(
        h as usize, w as usize, core::slice::from_raw_parts(rgba_ptr, len),
        core::slice::from_raw_parts_mut(out_rgba_ptr, len),
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_suppress_colored_annotations_rgba_u8(
    h: u32, w: u32, rgba_ptr: *const u8, chroma_thr: i32, min_luma: i32, out_rgba_ptr: *mut u8,
) -> i32 {
    let Some(len) = (h as usize).checked_mul(w as usize).and_then(|p| p.checked_mul(4)) else { return -1; };
    let Some(rr) = validate_slice_range(rgba_ptr, len) else { return -1; };
    let Some(or) = validate_slice_range(out_rgba_ptr as *const u8, len) else { return -1; };
    if ranges_overlap(rr, or) { return -2; }
    stage0_full::suppress_colored_annotations_rgba_u8(
        h as usize, w as usize, core::slice::from_raw_parts(rgba_ptr, len),
        chroma_thr, min_luma, core::slice::from_raw_parts_mut(out_rgba_ptr, len),
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_rotate_gray_bilinear_u8(
    h: u32, w: u32, gray_ptr: *const u8, cos_a: f32, sin_a: f32, out_ptr: *mut u8,
) -> i32 {
    let Some(n) = (h as usize).checked_mul(w as usize) else { return -1; };
    let Some(gr) = validate_slice_range(gray_ptr, n) else { return -1; };
    let Some(or) = validate_slice_range(out_ptr as *const u8, n) else { return -1; };
    if ranges_overlap(gr, or) { return -2; }
    stage0_full::rotate_gray_bilinear_u8(
        h as usize, w as usize, core::slice::from_raw_parts(gray_ptr, n),
        cos_a, sin_a, core::slice::from_raw_parts_mut(out_ptr, n),
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_detect_page_quad_corners_u8(
    h: u32, w: u32, gray_ptr: *const u8, thr: u32, out_quad_8_ptr: *mut f32,
) -> i32 {
    let Some(n) = (h as usize).checked_mul(w as usize) else { return -1; };
    let Some(gr) = validate_slice_range(gray_ptr, n) else { return -1; };
    let Some(or) = validate_slice_range(out_quad_8_ptr as *const f32, 8) else { return -1; };
    if ranges_overlap(gr, or) { return -2; }
    stage0_full::detect_page_quad_corners_u8(
        h as usize, w as usize, core::slice::from_raw_parts(gray_ptr, n),
        thr.min(255) as u8, core::slice::from_raw_parts_mut(out_quad_8_ptr, 8),
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_rectify_perspective_quad_u8(
    h: u32, w: u32, gray_ptr: *const u8, quad_8_ptr: *const f32, out_ptr: *mut u8,
) -> i32 {
    let Some(n) = (h as usize).checked_mul(w as usize) else { return -1; };
    let Some(gr) = validate_slice_range(gray_ptr, n) else { return -1; };
    let Some(qr) = validate_slice_range(quad_8_ptr, 8) else { return -1; };
    let Some(or) = validate_slice_range(out_ptr as *const u8, n) else { return -1; };
    if ranges_overlap(gr, or) || ranges_overlap(qr, or) { return -2; }
    stage0_full::rectify_perspective_quad_u8(
        h as usize, w as usize, core::slice::from_raw_parts(gray_ptr, n),
        core::slice::from_raw_parts(quad_8_ptr, 8),
        core::slice::from_raw_parts_mut(out_ptr, n),
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_detect_page_gutter_u8(
    h: u32, w: u32, gray_ptr: *const u8,
) -> i32 {
    let Some(n) = (h as usize).checked_mul(w as usize) else { return -2; };
    let Some(_) = validate_slice_range(gray_ptr, n) else { return -2; };
    stage0_full::detect_page_gutter_u8(h as usize, w as usize, core::slice::from_raw_parts(gray_ptr, n))
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_detect_tear_offset_u8(
    h: u32, w: u32, gray_ptr: *const u8, max_shift: u32,
) -> i32 {
    let Some(n) = (h as usize).checked_mul(w as usize) else { return 0; };
    let Some(_) = validate_slice_range(gray_ptr, n) else { return 0; };
    stage0_full::detect_tear_offset_u8(h as usize, w as usize, core::slice::from_raw_parts(gray_ptr, n), max_shift as usize)
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_detect_page_damage_strips_u8(
    h: u32, w: u32, gray_ptr: *const u8, y0: u32, y1: u32,
) -> i32 {
    let Some(n) = (h as usize).checked_mul(w as usize) else { return -1; };
    let Some(_) = validate_slice_range(gray_ptr, n) else { return -1; };
    stage0_full::detect_page_damage_strips_u8(h as usize, w as usize, core::slice::from_raw_parts(gray_ptr, n), y0 as usize, y1 as usize)
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_estimate_anisotropic_stretch_f32(
    h: u32, w: u32, gray_ptr: *const u8, y0: f32, y4: f32, sp: f32, out_2_ptr: *mut f32,
) -> i32 {
    let Some(n) = (h as usize).checked_mul(w as usize) else { return -1; };
    let Some(gr) = validate_slice_range(gray_ptr, n) else { return -1; };
    let Some(or) = validate_slice_range(out_2_ptr as *const f32, 2) else { return -1; };
    if ranges_overlap(gr, or) { return -2; }
    stage0_full::estimate_anisotropic_stretch_f32(
        h as usize, w as usize, core::slice::from_raw_parts(gray_ptr, n),
        y0, y4, sp, core::slice::from_raw_parts_mut(out_2_ptr, 2),
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_detect_staves_from_gray_u8(
    h: u32, w: u32, gray_ptr: *const u8, max_staves: u32, out_staves_ptr: *mut f32,
) -> i32 {
    let Some(n) = (h as usize).checked_mul(w as usize) else { return -1; };
    let Some(ms) = (max_staves as usize).checked_mul(6) else { return -1; };
    let Some(gr) = validate_slice_range(gray_ptr, n) else { return -1; };
    let Some(or) = validate_slice_range(out_staves_ptr as *const f32, ms) else { return -1; };
    if ranges_overlap(gr, or) { return -2; }
    stage0_full::detect_staves_from_gray_u8(
        h as usize, w as usize, core::slice::from_raw_parts(gray_ptr, n),
        max_staves as usize, core::slice::from_raw_parts_mut(out_staves_ptr, ms),
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_infer_header_sig(
    len: u32, class_ids_ptr: *const u8, confs_ptr: *const f32, out_sig_3_ptr: *mut i32,
) -> i32 {
    let n = len as usize;
    let Some(cr) = validate_slice_range(class_ids_ptr, n) else { return -1; };
    let Some(fr) = validate_slice_range(confs_ptr, n) else { return -1; };
    let Some(or) = validate_slice_range(out_sig_3_ptr as *const i32, 3) else { return -1; };
    if ranges_overlap(cr, or) || ranges_overlap(fr, or) { return -2; }
    stage0_full::infer_header_sig_from_detections(
        core::slice::from_raw_parts(class_ids_ptr, n),
        core::slice::from_raw_parts(confs_ptr, n),
        core::slice::from_raw_parts_mut(out_sig_3_ptr, 3),
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_compute_page_levels_u8(
    len: u32, gray_ptr: *const u8, out_3_ptr: *mut f32,
) -> i32 {
    let n = len as usize;
    let Some(gr) = validate_slice_range(gray_ptr, n) else { return -1; };
    let Some(or) = validate_slice_range(out_3_ptr as *const f32, 3) else { return -1; };
    if ranges_overlap(gr, or) { return -2; }
    stage0_full::compute_page_levels_u8(
        core::slice::from_raw_parts(gray_ptr, n),
        core::slice::from_raw_parts_mut(out_3_ptr, 3),
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_build_l0_grid_mask_u8(
    grid_h: u32,
    grid_w: u32,
    vb_w: f32,
    vb_h: f32,
    n_boxes: u32,
    boxes_xywh_ptr: *const f32,
    labels_ptr: *const u8,
    out_mask_ptr: *mut u8,
) -> i32 {
    let Some(total) = (grid_h as usize).checked_mul(grid_w as usize) else { return -1; };
    let nb = n_boxes as usize;
    let Some(bf_len) = nb.checked_mul(4) else { return -1; };
    let Some(br) = validate_slice_range(boxes_xywh_ptr, bf_len) else { return -1; };
    let Some(lr) = validate_slice_range(labels_ptr, nb) else { return -1; };
    let Some(or) = validate_slice_range(out_mask_ptr as *const u8, total) else { return -1; };
    if ranges_overlap(br, or) || ranges_overlap(lr, or) { return -2; }
    stage0_full::build_l0_grid_mask_u8(
        grid_h as usize,
        grid_w as usize,
        vb_w,
        vb_h,
        core::slice::from_raw_parts(boxes_xywh_ptr, bf_len),
        core::slice::from_raw_parts(labels_ptr, nb),
        core::slice::from_raw_parts_mut(out_mask_ptr, total),
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_letterbox_resize_u8(
    src_h: u32,
    src_w: u32,
    src_ptr: *const u8,
    dst_size: u32,
    pad_val: u32,
    margin: u32,
    out_ptr: *mut u8,
) -> i32 {
    let Some(sn) = (src_h as usize).checked_mul(src_w as usize) else { return -1; };
    let Some(dn) = (dst_size as usize).checked_mul(dst_size as usize) else { return -1; };
    let Some(sr) = validate_slice_range(src_ptr, sn) else { return -1; };
    let Some(or) = validate_slice_range(out_ptr as *const u8, dn) else { return -1; };
    if ranges_overlap(sr, or) { return -2; }
    stage0_full::letterbox_resize_u8(
        src_h as usize,
        src_w as usize,
        core::slice::from_raw_parts(src_ptr, sn),
        dst_size as usize,
        pad_val.min(255) as u8,
        margin as usize,
        core::slice::from_raw_parts_mut(out_ptr, dn),
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_rectify_staff_curvature_u8(
    h: u32,
    w: u32,
    gray_ptr: *const u8,
    y_center: f32,
    band_half_h: f32,
    out_ptr: *mut u8,
) -> i32 {
    let Some(n) = (h as usize).checked_mul(w as usize) else { return -1; };
    let Some(gr) = validate_slice_range(gray_ptr, n) else { return -1; };
    let Some(or) = validate_slice_range(out_ptr as *const u8, n) else { return -1; };
    if ranges_overlap(gr, or) { return -2; }
    stage0_full::rectify_staff_curvature_gray_u8(
        h as usize,
        w as usize,
        core::slice::from_raw_parts(gray_ptr, n),
        y_center,
        band_half_h,
        core::slice::from_raw_parts_mut(out_ptr, n),
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_encode_score_text_tokens(
    text_len: u32,
    text_ptr: *const u8,
    max_tokens: u32,
    out_ids_ptr: *mut u16,
) -> i32 {
    let tl = text_len as usize;
    let mt = max_tokens as usize;
    let Some(tr) = validate_slice_range(text_ptr, tl) else { return -1; };
    let Some(or) = validate_slice_range(out_ids_ptr as *const u16, mt) else { return -1; };
    if ranges_overlap(tr, or) { return -2; }
    text_vocab::encode_score_text_tokens(
        core::slice::from_raw_parts(text_ptr, tl),
        core::slice::from_raw_parts_mut(out_ids_ptr, mt),
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_stage0_estimate_skew_deg(
    h: u32,
    w: u32,
    gray_ptr: *const u8,
    max_abs_deg: f32,
    step_deg: f32,
) -> f32 {
    let Some(n) = (h as usize).checked_mul(w as usize) else { return 0.0; };
    if validate_slice_range(gray_ptr, n).is_none() { return 0.0; }
    stage0_full::estimate_skew_angle_deg_f32(
        h as usize,
        w as usize,
        core::slice::from_raw_parts(gray_ptr, n),
        max_abs_deg,
        step_deg,
    )
}

#[no_mangle]
pub unsafe extern "C" fn omr_extract_l1_tile_from_box_u8(
    h: u32,
    w: u32,
    gray_ptr: *const u8,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    dst_size: u32,
    pad_val: u32,
    margin: u32,
    out_ptr: *mut u8,
) -> i32 {
    let Some(n) = (h as usize).checked_mul(w as usize) else { return -1; };
    let Some(dn) = (dst_size as usize).checked_mul(dst_size as usize) else { return -1; };
    let Some(gr) = validate_slice_range(gray_ptr, n) else { return -1; };
    let Some(or) = validate_slice_range(out_ptr as *const u8, dn) else { return -1; };
    if ranges_overlap(gr, or) { return -2; }
    stage0_full::extract_l1_tile_from_box_u8(
        h as usize,
        w as usize,
        core::slice::from_raw_parts(gray_ptr, n),
        x0,
        y0,
        x1,
        y1,
        dst_size as usize,
        pad_val.min(255) as u8,
        margin as usize,
        core::slice::from_raw_parts_mut(out_ptr, dn),
    )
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

        // Canary tamper detection must fail closed AND latch poisoned state
        assert!(a.begin_frame(&mut mem));
        mem[a.canary_base()] ^= 0x01; // word 0 tamper
        assert!(!a.end_frame(&mem), "word 0 tamper must fail end_frame");
        assert!(a.is_poisoned(), "failed end_frame must latch poisoned");
        assert!(a.alloc_persistent(16, 16).is_none());
        assert!(!a.begin_frame(&mut mem));
        assert!(a.alloc_transient(16, 16).is_none());

        assert!(a.reset_persistent());
        assert!(!a.is_poisoned(), "reset_persistent must clear poisoned");
        assert_eq!(a.persistent_cursor(), 64);

        // Word 15 (last byte of 64-byte redzone) tamper
        assert!(a.begin_frame(&mut mem));
        mem[a.canary_base() + arena::CANARY_BYTES - 1] ^= 0x80;
        assert!(!a.end_frame(&mem), "word 15 tamper must fail end_frame");
        assert!(a.is_poisoned());
        assert!(a.reset_persistent());

        // Zero-byte alloc & non-power-of-two >16 align rejection & mem_limit boundary
        assert!(a.alloc_persistent(0, 16).is_some());
        assert!(a.alloc_persistent(32, 24).is_none());
        assert!(arena::TwoZoneArena::new(64, 64 + arena::CANARY_BYTES - 1).is_none());
        assert!(arena::TwoZoneArena::new(usize::MAX, usize::MAX).is_none());
        assert!(a.alloc_transient(mem.len(), 16).is_none());
        assert!(a.alloc_transient(32, 24).is_none());
        let mut short_mem = [0u8; 32];
        assert!(!a.begin_frame(&mut short_mem));
        assert!(a.begin_frame(&mut mem));
        assert!(!a.reset_persistent());
        assert!(!a.end_frame(&short_mem));
        assert!(a.is_poisoned());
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

    #[test]
    fn tier2a_end_to_end_scalar_vs_simd128_and_arena_size() {
        assert_eq!(tier2a::tier2a_infer_arena_bytes(), 104_448);
        // If /tmp/tier2a_convnext_i8.safetensors exists, run real end-to-end parity test
        if let Ok(st_buf) = std::fs::read("/tmp/tier2a_convnext_i8.safetensors") {
            let crop: Vec<i8> = (0..tier2a::TIER2A_IN_BYTES)
                .map(|i| (((i * 13 + 7) % 200) as i16 - 100) as i8)
                .collect();
            let req = tier2a::tier2a_infer_arena_bytes();
            let mut raw_a = vec![0u8; req + 16];
            let off_a = (16 - (raw_a.as_ptr() as usize % 16)) % 16;
            let mut raw_b = vec![0u8; req + 16];
            let off_b = (16 - (raw_b.as_ptr() as usize % 16)) % 16;
            let mut logits_ref = [0.0f32; tier2a::TIER2A_NUM_CLASSES];
            let mut logits_sim = [0.0f32; tier2a::TIER2A_NUM_CLASSES];
            let cls_ref = tier2a::tier2a_infer_crop_scalar(
                &crop, &st_buf, &mut raw_a[off_a..off_a + req], &mut logits_ref,
            );
            let cls_sim = tier2a::tier2a_infer_crop_simd128(
                &crop, &st_buf, &mut raw_b[off_b..off_b + req], &mut logits_sim,
            );
            assert!((0..32).contains(&cls_ref), "expected valid class, got {cls_ref}");
            assert_eq!(cls_ref, cls_sim);
            assert_eq!(logits_ref, logits_sim);
            assert!(logits_sim.iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn tier2a_crop_extractor_geometry_and_batch_inference() {
        let (w, h) = (128usize, 96usize);
        let mut img = vec![0u8; w * h];
        // Draw bright dot at (64, 48)
        for dy in 45..51 {
            for dx in 61..67 {
                img[dy * w + dx] = 240;
            }
        }
        let mut crop = [0i8; tier2a::TIER2A_IN_BYTES];
        // staff_space_px = 12.0, staff_y0 = 24.0 => 3rd staff line at y = 24 + 2*12 = 48.0 == cy!
        assert_eq!(
            tier2a::extract_crop_64x48x2_u8_to_i8(&img, w, h, 24.0, 12.0, 64.0, 48.0, &mut crop),
            0
        );
        // Center pixel (oy=32, ox=24) must have bright ink ch0 >= 100 and peak staff-line ch1 == 127
        let mid = (32 * tier2a::TIER2A_IN_W + 24) * 2;
        assert!(crop[mid] >= 100, "expected bright center ink, got {}", crop[mid]);
        assert_eq!(crop[mid + 1], 127, "expected peak staff-line response at middle line");

        if let Ok(st_buf) = std::fs::read("/tmp/tier2a_convnext_i8.safetensors") {
            let req = tier2a::tier2a_infer_arena_bytes();
            let mut raw = vec![0u8; req + 16];
            let off = (16 - (raw.as_ptr() as usize % 16)) % 16;
            let centers = [64.0f32, 48.0f32, 40.0f32, 48.0f32];
            let mut out_cls = [0u8; 2];
            let mut out_conf = [0.0f32; 2];
            let rc = tier2a::tier2a_extract_and_infer_batch_simd128(
                &img, w, h, 24.0, 12.0, &centers, 2,
                &st_buf, &mut crop, &mut raw[off..off + req], &mut out_cls, &mut out_conf,
            );
            assert_eq!(rc, 2);
            assert!(out_cls[0] < 32 && out_cls[1] < 32);
            assert!(out_conf[0].is_finite() && out_conf[1].is_finite());
        }
    }

    #[test]
    fn stage0_clamped_lanczos3_dihedral_bleed_and_comb() {
        // 1. Step edge Lanczos-3 overshoot clamp (zero Gibbs ringing outside [0, 200])
        let (w, h) = (16usize, 8usize);
        let mut src = vec![0u8; w * h];
        for y in 0..h {
            for x in 8..w {
                src[y * w + x] = 200;
            }
        }
        let mut mx = Vec::with_capacity(w * h);
        let mut my = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                mx.push((x as f32) * 0.5 + 4.25);
                my.push(y as f32);
            }
        }
        let mut dst = vec![0u8; w * h];
        assert_eq!(stage0::resample_lanczos3_clamped_u8(&src, w, h, &mx, &my, &mut dst, w, h), 0);
        assert!(dst.iter().all(|&v| v <= 200), "Lanczos-3 overshoot clamp violated");

        // 2. Lossless dihedral permutation round-trip (rot180 twice == identity)
        let mut tmp = vec![0u8; w * h];
        let mut back = vec![0u8; w * h];
        assert_eq!(stage0::permute_dihedral_u8(&src, &mut tmp, w, h, 1), 0);
        assert_eq!(stage0::permute_dihedral_u8(&tmp, &mut back, w, h, 1), 0);
        assert_eq!(back, src);

        // 3. Soft-knee Hermite verso bleed lift suppresses faint ghost (18) while keeping ink (220)
        let mut ink = [0u8, 10, 18, 80, 220];
        stage0::bleed_lift_hermite_u8(&mut ink, 2.0, 45.0);
        assert!(ink[1] <= 2 && ink[2] <= 7 && ink[3] == 80, "faint verso ghost should be lifted: {:?}", ink);
        assert_eq!(ink[4], 220, "real ink must remain untouched");

        // 4. 5-line periodic comb peaks strongly at true sp=10
        let mut proj = [0.0f32; 80];
        for k in 0..5 {
            proj[15 + k * 10] = 100.0;
        }
        let sc_true = stage0::score_5line_comb_f32(&proj, 10);
        let sc_wrong = stage0::score_5line_comb_f32(&proj, 7);
        assert!(sc_true > 90.0 && sc_true > sc_wrong * 3.0);
    }

    #[test]
    fn stage0_rdp_and_stroke_classification_parity() {
        // Collinear line simplifies to 2 endpoints; L-corner keeps 3 vertices
        let xs = [0.0f32, 1.0, 2.0, 2.0, 2.0];
        let ys = [0.0f32, 0.0, 0.0, 1.0, 2.0];
        let mut keep = [0u8; 5];
        let kept = stage0::rdp_mark_iterative_f32(&xs, &ys, 0.08, &mut keep);
        assert_eq!(kept, 3);
        assert_eq!(keep, [1, 0, 1, 0, 1]);

        assert_eq!(stage0::classify_stroke_sp_u32(12.0, 0.15, 1.8, 0.0, 0.9), 1); // staff_line
        assert_eq!(stage0::classify_stroke_sp_u32(0.18, 3.0, 0.54, 0.0, 0.9), 2); // stem_or_barline
        assert_eq!(stage0::classify_stroke_sp_u32(4.5, 0.6, 2.0, 0.01, 0.74), 3); // beam
        assert_eq!(stage0::classify_stroke_sp_u32(5.0, 1.4, 1.1, 0.20, 0.16), 4); // slur_or_tie
        assert_eq!(stage0::classify_stroke_sp_u32(1.1, 0.85, 0.72, 0.0, 0.77), 5); // notehead
        assert_eq!(stage0::classify_stroke_sp_u32(0.32, 0.32, 0.08, 0.0, 0.78), 6); // dot
    }

    #[test]
    fn stage0_fused_warp_affine_curl_and_alias_guard() {
        // 1. Quadrant-folded trig exact at 0, 90, -90, 180 deg
        let (s90, c90) = stage0::sin_cos_deg_f32(90.0);
        assert!((s90 - 1.0).abs() < 1e-6 && c90.abs() < 1e-6);
        let (s0, c0) = stage0::sin_cos_deg_f32(0.0);
        assert!(s0.abs() < 1e-6 && (c0 - 1.0).abs() < 1e-6);

        // 2. Safe curl interpolation handles NaN and bounds cleanly
        assert_eq!(stage0::sample_delta_y_f32(&[1.0, 3.0], f32::NAN), 0.0);
        assert!((stage0::sample_delta_y_f32(&[1.0, 3.0], 0.5) - 2.0).abs() < 1e-6);
        assert!((stage0::sample_delta_y_f32(&[1.0, 3.0], 99.0) - 3.0).abs() < 1e-6);

        // 3. Fused warp preserves step-edge overshoot clamp [0, 200] & rejects overlapping src/dst
        let (w, h) = (24usize, 16usize);
        let mut src = vec![0u8; w * h];
        for y in 0..h {
            for x in 12..w {
                src[y * w + x] = 200;
            }
        }
        let mut dst = vec![0u8; w * h];
        let curl = vec![0.5f32; w];
        assert_eq!(
            stage0::warp_affine_curl_lanczos3_u8(&src, w, h, &mut dst, w, h, 1.0, 4.0, &curl, 0),
            0
        );
        assert!(dst.iter().all(|&v| v <= 200));
        unsafe {
            assert_eq!(
                omr_stage0_warp_affine_curl_u8(
                    dst.as_ptr(), w as u32, h as u32, dst.as_mut_ptr(), w as u32, h as u32,
                    1.0, 0.0, core::ptr::null(), 0, 0
                ),
                -3
            );
        }
    }

    #[test]
    fn anticheat_stage0_dihedral_bleed_and_lanczos_invariants() {
        // 1. Dihedral modes 0=id, 1=rot180, 2=flip_h, 3=flip_v are all involutions; mode >= 4 returns -2
        let w = 8usize;
        let h = 8usize;
        let orig: Vec<u8> = (0..(w * h)).map(|i| ((i * 19 + 7) & 0xFF) as u8).collect();
        let mut a = orig.clone();
        let mut b = vec![0u8; w * h];
        for &mode in &[0u32, 1u32, 2u32, 3u32] {
            assert_eq!(stage0::permute_dihedral_u8(&orig, &mut a, w, h, mode), 0);
            assert_eq!(stage0::permute_dihedral_u8(&a, &mut b, w, h, mode), 0);
            assert_eq!(b, orig, "dihedral mode {} must be an involution", mode);
        }
        assert_eq!(stage0::permute_dihedral_u8(&orig, &mut a, w, h, 4), -2);

        // 3. Hermite bleed-lift is monotonic non-decreasing across all 256 byte values
        let mut ramp: Vec<u8> = (0..=255u8).collect();
        stage0::bleed_lift_hermite_u8(&mut ramp, 0.25, 0.75);
        for i in 1..256 {
            assert!(ramp[i] >= ramp[i - 1], "bleed_lift must be monotonic at {}", i);
        }

        // 4. Lanczos-3 resampling preserves constant fields without Gibbs overshoot
        let src = vec![123u8; 16 * 16];
        let mut dst = vec![0u8; 16 * 16];
        assert_eq!(
            stage0::warp_affine_curl_lanczos3_u8(&src, 16, 16, &mut dst, 16, 16, 1.0, 12.5, &[], 123),
            0
        );
        for &px in &dst {
            assert!((px as i32 - 123).abs() <= 1, "constant image must stay ~123, got {}", px);
        }

        // 5. Extreme finite rotation terminates in O(1) without panic or hang
        assert_eq!(
            stage0::warp_affine_curl_lanczos3_u8(&src, 16, 16, &mut dst, 16, 16, 1.0, 1e30, &[], 255),
            0
        );
    }

    #[test]
    fn anticheat_tier2a_arena_and_crop_constants() {
        let arena_bytes = tier2a::tier2a_infer_arena_bytes();
        assert_eq!(arena_bytes, 104_448);
        assert_eq!(arena_bytes % 16, 0);
        assert_eq!(tier2a::TIER2A_IN_BYTES, 6_144);
        assert_eq!(tier2a::TIER2A_IN_BYTES % 16, 0);
        assert_eq!(tier2a::TIER2A_NUM_CLASSES, 32);
    }

    #[test]
    fn anticheat_slice_cast_and_tier2a_nan_guards() {
        // slice_cast bounds, alignment, and checked_mul overflow
        let mut buf = [0u8; 16];
        assert!(slice_cast::bytes_as_i8_mut(&mut buf, 16).is_some());
        assert!(slice_cast::bytes_as_i8_mut(&mut buf, 17).is_none());
        assert!(slice_cast::bytes_as_i32_mut(&mut buf, 4).is_some());
        assert!(slice_cast::bytes_as_i32_mut(&mut buf, 5).is_none());
        assert!(slice_cast::bytes_as_i32_mut(&mut buf, usize::MAX).is_none());
        assert!(slice_cast::bytes_as_i32_mut(&mut buf[1..], 1).is_none(), "misaligned i32 cast must fail closed");

        // tier2a extract_crop rejects NaN / Inf coordinates & staff params
        let img = [128u8; 16 * 16];
        let mut crop = [0i8; tier2a::TIER2A_IN_BYTES];
        assert_eq!(tier2a::extract_crop_64x48x2_u8_to_i8(&img, 16, 16, f32::NAN, 8.0, 8.0, 8.0, &mut crop), -1);
        assert_eq!(tier2a::extract_crop_64x48x2_u8_to_i8(&img, 16, 16, 2.0, f32::INFINITY, 8.0, 8.0, &mut crop), -1);
        assert_eq!(tier2a::extract_crop_64x48x2_u8_to_i8(&img, 16, 16, 2.0, 8.0, f32::NAN, 8.0, &mut crop), -1);
        assert_eq!(tier2a::extract_crop_64x48x2_u8_to_i8(&img, 16, 16, 2.0, 8.0, 8.0, f32::NEG_INFINITY, &mut crop), -1);
        assert_eq!(tier2a::extract_crop_64x48x2_u8_to_i8(&img, usize::MAX, 2, 2.0, 8.0, 8.0, 8.0, &mut crop), -1);
        assert_eq!(tier2a::extract_crop_64x48x2_u8_to_i8(&img, 16, 16, 2.0, 8.0, 8.0, 8.0, &mut crop), 0);
    }

    #[test]
    fn anticheat_safetensors_fuzz_and_duplicate_keys() {
        let mk_st = |hdr: &[u8], payload: &[u8]| -> Vec<u8> {
            let mut b = Vec::with_capacity(8 + hdr.len() + payload.len());
            b.extend_from_slice(&(hdr.len() as u64).to_le_bytes());
            b.extend_from_slice(hdr);
            b.extend_from_slice(payload);
            b
        };

        // header_len = 0 and header_len = MAX_HEADER_BYTES + 1
        assert_eq!(safetensors::lookup_tensor(&0u64.to_le_bytes(), "w"), Err(safetensors::SafetensorsError::InvalidHeaderLen));
        let too_big = (safetensors::MAX_HEADER_BYTES as u64) + 1;
        assert_eq!(safetensors::lookup_tensor(&too_big.to_le_bytes(), "w"), Err(safetensors::SafetensorsError::InvalidHeaderLen));

        // header_len exceeds buffer length
        let mut trunc = Vec::new();
        trunc.extend_from_slice(&100u64.to_le_bytes());
        trunc.extend_from_slice(b"{}");
        assert_eq!(safetensors::lookup_tensor(&trunc, "w"), Err(safetensors::SafetensorsError::InvalidHeaderLen));

        // Deeply nested JSON inside __metadata__ (> MAX_JSON_DEPTH = 8)
        let nested = br#"{"__metadata__":[[[[[[[[[1]]]]]]]]]}"#;
        let st_nested = mk_st(nested, &[]);
        assert_eq!(safetensors::lookup_tensor(&st_nested, "w"), Err(safetensors::SafetensorsError::MalformedJson));

        // Duplicate dtype key inside tensor entry rejected
        let dup = br#"{"w":{"dtype":"I8","dtype":"I8","shape":[1],"data_offsets":[0,1]}}"#;
        let st_dup = mk_st(dup, &[0u8; 16]);
        assert_eq!(safetensors::lookup_tensor(&st_dup, "w"), Err(safetensors::SafetensorsError::MalformedJson));

        // Reversed data_offsets (end < start) rejected
        let rev = br#"{"w":{"dtype":"I8","shape":[1],"data_offsets":[2,1]}}"#;
        let st_rev = mk_st(rev, &[0u8; 16]);
        assert_eq!(safetensors::lookup_tensor(&st_rev, "w"), Err(safetensors::SafetensorsError::InvalidOffset));

        // Unaligned I8 tensor (8 + hdr.len() % 16 != 0) rejected
        let mut hdr_unaligned = br#"{"w":{"dtype":"I8","shape":[16],"data_offsets":[0,16]}}"#.to_vec();
        if (8 + hdr_unaligned.len()) % 16 == 0 {
            hdr_unaligned.push(b' ');
        }
        let st_unaligned = mk_st(&hdr_unaligned, &[0u8; 16]);
        assert_eq!(safetensors::lookup_tensor(&st_unaligned, "w"), Err(safetensors::SafetensorsError::UnalignedTensor));

        // read_f32 rejects idx overflow (usize::MAX / 4)
        let mut f32_hdr = br#"{"s":{"dtype":"F32","shape":[1],"data_offsets":[0,4]}}"#.to_vec();
        while (8 + f32_hdr.len()) % 4 != 0 {
            f32_hdr.push(b' ');
        }
        let st_f32 = mk_st(&f32_hdr, &1.0f32.to_le_bytes());
        let vs = safetensors::lookup_tensor(&st_f32, "s").expect("valid f32");
        assert_eq!(vs.read_f32(usize::MAX / 4), Err(safetensors::SafetensorsError::InvalidOffset));
        assert_eq!(vs.read_f32(1), Err(safetensors::SafetensorsError::InvalidOffset));
    }

    #[test]
    fn anticheat_stage0_nan_and_overflow_guards() {
        let img = [200u8; 4 * 4];
        // NaN coordinates must return 0 instead of saturating to pixel (0, 0) = 200
        assert_eq!(stage0::sample_lanczos3_clamped_u8(&img, 4, 4, f32::NAN, 1.0), 0);
        assert_eq!(stage0::sample_lanczos3_clamped_u8(&img, 4, 4, 1.0, f32::INFINITY), 0);
        assert_eq!(stage0::sample_lanczos3_clamped_u8(&img, 0, 0, 0.0, 0.0), 0);

        // checked_mul overflow in resample & permute & warp returns error cleanly
        let mut dst = [0u8; 16];
        assert_eq!(stage0::resample_lanczos3_clamped_u8(&img, usize::MAX, 2, &[], &[], &mut dst, 1, 1), -1);
        assert_eq!(stage0::permute_dihedral_u8(&img, &mut dst, usize::MAX, 2, 0), -1);
        assert_eq!(stage0::warp_affine_curl_lanczos3_u8(&img, 4, 4, &mut dst, usize::MAX, 2, 1.0, 0.0, &[], 0), -2);
        assert_eq!(stage0::warp_affine_curl_lanczos3_u8(&img, 4, 4, &mut dst, 4, 4, 1.0, f32::NAN, &[], 0), -2);

        // NaN thresholds in bleed_lift_hermite_u8 leave buffer unchanged
        let mut ink = [10u8, 20, 30, 200];
        stage0::bleed_lift_hermite_u8(&mut ink, f32::NAN, 45.0);
        assert_eq!(ink, [10u8, 20, 30, 200]);

        // NaN / negative eps in RDP fails closed returning 0
        let xs = [0.0f32, 1.0, 2.0];
        let ys = [0.0f32, 1.0, 0.0];
        let mut keep = [0u8; 3];
        assert_eq!(stage0::rdp_mark_iterative_f32(&xs, &ys, f32::NAN, &mut keep), 0);
        assert_eq!(stage0::rdp_mark_iterative_f32(&xs, &ys, -0.5, &mut keep), 0);
    }

    #[test]
    fn anticheat_wfst_score_overflow_and_zoom_saturate() {
        // Huge finite log_prob summing to +inf must fail closed (-1) instead of corrupting beam sort
        let cfg = WfstConfig::default_omr64m();
        let ks = [0u8; 7];
        let mut res = DecodeMeasureResult {
            staff_index: 0, measure_index: 0, voice_index: 0,
            total_ticks: 0, expected_ticks: 0, event_count: 0, flags: 0, _pad: 0, margin_nats: 0.0,
        };
        let mut idx = [0u32; 8];
        let mut eff = [0u8; 8];
        let mut crt = [0u8; 8];
        let c = [
            mk_cand(0, BaseDur::W2, 0, 0, 4, 0, false, 0, 0, f64::MAX),
            mk_cand(10, BaseDur::W2, 0, 0, 4, 0, false, 0, 0, f64::MAX),
        ];
        assert_eq!(wfst::decode_measure_nostd(&[0, 1, 2], &c, 0, 1, 0, 4, 4, &ks, &cfg, &mut res, &mut idx, &mut eff, &mut crt), -1);

        // find_zoom_windows with huge inner_core saturates cleanly without u32 overflow
        let ents = [2.0f64; 10];
        let mut centers = [0u32; 4];
        assert_eq!(wfst::find_zoom_windows(&ents, 1.0, u32::MAX, &mut centers), 1);
        assert_eq!(wfst::find_zoom_windows(&ents, 1.0, 12, &mut []), 0);
    }

    #[test]
    fn anticheat_wave13_validate_range_and_cfg_overlap() {
        // bytes > isize::MAX must fail validate_slice_range
        let buf = [0u8; 8];
        assert!(validate_slice_range(buf.as_ptr(), usize::MAX).is_none());
        assert!(validate_slice_range(buf.as_ptr(), (isize::MAX as usize) + 1).is_none());

        // cfg_ptr overlapping out_res_ptr must return -2
        let slots = [0u32, 1];
        let cands = [mk_cand(0, BaseDur::W4, 0, 0, 4, 0, false, 0, 0, -0.1)];
        let ks = [0u8; 7];
        #[repr(align(8))]
        struct AlignedCfg([u8; core::mem::size_of::<WfstConfig>()]);
        let mut cfg_aligned = AlignedCfg([0u8; core::mem::size_of::<WfstConfig>()]);
        let cfg_bytes = &mut cfg_aligned.0;
        let mut idx = [0u32; 4];
        let mut eff = [0u8; 4];
        let mut crt = [0u8; 4];
        unsafe {
            let rc = omr_wfst_decode_measure(
                slots.as_ptr(), 1,
                cands.as_ptr(), 1,
                0, 1, 0, 4, 4,
                ks.as_ptr(),
                cfg_bytes.as_ptr() as *const WfstConfig,
                cfg_bytes.as_mut_ptr() as *mut DecodeMeasureResult,
                idx.as_mut_ptr(), eff.as_mut_ptr(), crt.as_mut_ptr(), 4,
            );
            assert_eq!(rc, -2, "cfg_ptr overlapping out_res_ptr must return -2");

            // Negative eps_sp rejected cleanly (returns 0)
            let xs = [0.0f32, 1.0, 2.0];
            let ys = [0.0f32, 1.0, 0.0];
            let mut keep = [0u8; 3];
            assert_eq!(omr_stage0_trace_polyline_rdp(xs.as_ptr(), ys.as_ptr(), 3, -0.1, keep.as_mut_ptr()), 0);
        }
    }

    #[test]
    fn anticheat_wave14_kernels_arena_shift_and_bounds() {
        // Checked arena size rejects usize overflow instead of wrapping
        assert!(kernels::convnext_block_arena_bytes_checked(1, 1, 16, 64, usize::MAX / 2).is_none());
        assert!(kernels::convnext_block_arena_bytes_checked(usize::MAX, 2, 16, 64, 4).is_none());
        assert!(kernels::convnext_block_arena_bytes_checked(2, 4, 16, 64, 2).is_some());

        // gelu_scalar_i32_to_i8 / layernorm_gelu must not panic or wrap on shift >= 32
        let inp = [12i8; 16];
        let mut out = [7i8; 16];
        kernels::layernorm_gelu_i8_scalar(1, 16, &inp, &mut out, 32);
        assert!(out.iter().all(|&v| v == 0 || v == -1));
        kernels::layernorm_gelu_i8_simd128(1, 16, &inp, &mut out, 40);
        assert!(out.iter().all(|&v| v == 0 || v == -1));

        // Undersized slices return cleanly without panicking
        let mut tiny_i8 = [0i8; 4];
        kernels::layernorm_i8_scalar(2, 16, &inp, &mut tiny_i8, 0);
        kernels::layernorm_gelu_i8_scalar(2, 16, &inp, &mut tiny_i8, 0);
        let mut tiny_i32 = [0i32; 2];
        kernels::dwconv7x7_i8_scalar(1, 1, 15, 3, &inp, &inp, &mut tiny_i32);
        kernels::dwconv7x7_i8_scalar(1, 1, 16, usize::MAX / 2, &inp, &inp, &mut tiny_i32);
    }

    #[test]
    fn v2_triple_dot_ticks_and_5line_c_clef_resolver() {
        // Triple-dotted half note (2...) = 13,440 * 15/8 = 25,200 ticks
        let c_triple = mk_cand(0, BaseDur::W2, 3, 0, 4, 0, false, 0, 0, -0.05);
        assert_eq!(c_triple.integer_ticks(wfst::TICKS_PER_WHOLE), Some(25_200));
        // Triple-dotted quarter note (4...) = 6,720 * 15/8 = 12,600 ticks
        let c_q3 = mk_cand(0, BaseDur::W4, 3, 0, 4, 0, false, 0, 0, -0.05);
        assert_eq!(c_q3.integer_ticks(wfst::TICKS_PER_WHOLE), Some(12_600));

        let lines = [100.0f32, 116.0, 132.0, 148.0, 164.0];
        let cases = [(164.0f32, 1u8), (148.0, 2), (132.0, 3), (116.0, 4), (100.0, 5)];
        for (y_notch, exp_line) in cases {
            let (line_idx, res_sp, ambig) = kernels::resolve_c_clef_line_f32(y_notch, &lines, 0.35).unwrap();
            assert_eq!(line_idx, exp_line);
            assert!(res_sp < 1e-4);
            assert!(!ambig);
            // ABI packed encoding matches
            let packed = unsafe { omr_resolve_c_clef_line_f32(y_notch, lines.as_ptr(), 0.35) };
            assert_eq!(packed & 0xFF, exp_line as u32);
            assert_eq!((packed >> 8) & 0xFF, 0);
        }
        // Half-space offset flags ambiguity
        let (_, _, ambig) = kernels::resolve_c_clef_line_f32(124.0, &lines, 0.35).unwrap();
        assert!(ambig);
        assert_eq!(unsafe { omr_resolve_c_clef_line_f32(f32::NAN, lines.as_ptr(), 0.35) }, 0);
    }

    #[test]
    fn v2_film_modulate_scalar_vs_simd128_and_requery_selector() {
        let mut feat = [0.0f32; 2 * 128];
        let mut gamma = [0.0f32; 128];
        let mut beta = [0.0f32; 128];
        for i in 0..feat.len() {
            feat[i] = ((i as f32) * 0.125) - 4.0;
        }
        for d in 0..128 {
            gamma[d] = 0.5 + (d as f32) * 0.01;
            beta[d] = -0.25 + (d as f32) * 0.005;
        }
        let mut out_s = [0.0f32; 2 * 128];
        let mut out_v = [0.0f32; 2 * 128];
        assert_eq!(kernels::film_modulate_f32_scalar(2, 128, &feat, &gamma, &beta, &mut out_s), 0);
        assert_eq!(kernels::film_modulate_f32_simd128(2, 128, &feat, &gamma, &beta, &mut out_v), 0);
        assert_eq!(out_s, out_v);

        // Selective Cycle-2 re-query selector: 5 leaves x 32 classes
        let mut logits = [0.0f32; 5 * 32];
        // Leaf 0: super confident (margin ~1.0)
        logits[0] = 10.0;
        // Leaf 1: exact tie (margin 0.0) -> rank #1 most uncertain
        logits[32] = 2.0;
        logits[33] = 2.0;
        // Leaf 2: moderate gap -> rank #3
        logits[64] = 3.0;
        logits[65] = 2.0;
        // Leaf 3: very close -> rank #2
        logits[96] = 2.1;
        logits[97] = 2.0;
        // Leaf 4: super confident
        logits[128] = 9.0;

        let mut out_idx = [99u32; 2];
        let k = kernels::select_requery_leaves_f32(5, 32, &logits, 0.50, 2, &mut out_idx);
        assert_eq!(k, 2);
        assert_eq!(out_idx, [1, 3]);
    }

    #[test]
    fn v2_l1_ctc_greedy_decode_collapse_and_blank_removal() {
        // Sequence: [0, 5, 5, 0, 5, 12, 12, 0] -> collapses to [5, 5, 12]
        let seq = [0usize, 5, 5, 0, 5, 12, 12, 0];
        let v = 192usize;
        let mut logits = [0.0f32; 8 * 192];
        for (t, &tok) in seq.iter().enumerate() {
            logits[t * v + tok] = 6.0;
        }
        let mut out = [0u16; 8];
        let n = kernels::ctc_greedy_decode_f32(8, v, &logits, &mut out);
        assert_eq!(n, 3);
        assert_eq!(&out[..3], &[5u16, 5, 12]);
        // Invalid vocab rejected cleanly
        assert_eq!(kernels::ctc_greedy_decode_f32(8, 1, &logits, &mut out), -1);
    }

    #[test]
    fn v2_l0_blank_prune_and_l1_tile_extract() {
        // 32x24 page -> 4x3 = 12 8x8 cells
        let mut page = [255u8; 32 * 24];
        // Draw dark staff line across row y=10 (cell row gy=1, all 3 cols gx=0,1,2)
        for x in 0..24 {
            page[10 * 24 + x] = 10;
        }
        let mut mask = [9u8; 12];
        let active = kernels::l0_blank_prune_u8(32, 24, &page, 200, 2, &mut mask);
        assert_eq!(active, 3);
        assert_eq!(mask, [0, 0, 0, 1, 1, 1, 0, 0, 0, 0, 0, 0]);

        // Extract 2 tiles of 8x8: tile 0 at (0, 8) (in-bounds, row dy=2 is dark 10),
        // tile 1 at (-2, 8) (left 2 cols padded with 255, col dx=2 at dy=2 is 10)
        let origins = [0i32, 8, -2, 8];
        let mut tiles = [0u8; 2 * 64];
        let nt = kernels::l1_tile_extract_u8(32, 24, &page, 2, &origins, 8, 255, &mut tiles);
        assert_eq!(nt, 2);
        assert_eq!(tiles[2 * 8 + 0], 10);
        assert_eq!(tiles[0], 255);
        // Tile 1: (dx=0, dy=2) -> sx=-2 -> pad 255; (dx=2, dy=2) -> sx=0 -> 10
        assert_eq!(tiles[64 + 2 * 8 + 0], 255);
        assert_eq!(tiles[64 + 2 * 8 + 1], 255);
        assert_eq!(tiles[64 + 2 * 8 + 2], 10);
    }

    #[test]
    fn v5_mpbd_fwht64_and_popcnt_parity() {
        let mut x = [0.0f32; 128];
        for i in 0..128 {
            x[i] = ((i as f32) * 0.37 - 11.5) * if i == 7 { 25.0 } else { 1.0 };
        }
        let orig = x;
        let energy_before: f32 = orig.iter().map(|v| v * v).sum();
        assert_eq!(kernels::fwht64_f32_inplace(&mut x), 2);
        let energy_after: f32 = x.iter().map(|v| v * v).sum();
        assert!((energy_before - energy_after).abs() / energy_before < 1e-5);
        // Outlier at index 7 must be dispersed across the 64-element block
        let max_before = orig[..64].iter().map(|v| v.abs()).fold(0.0f32, f32::max);
        let max_after = x[..64].iter().map(|v| v.abs()).fold(0.0f32, f32::max);
        assert!(max_after < max_before * 0.5);
        // Exact self-inverse
        assert_eq!(kernels::fwht64_f32_inplace(&mut x), 2);
        for i in 0..128 {
            assert!((x[i] - orig[i]).abs() < 1e-4, "mismatch at {i}");
        }
        // Invalid length fails closed
        let mut bad = [0.0f32; 32];
        assert_eq!(kernels::fwht64_f32_inplace(&mut bad), -1);

        // Bit-exact popcnt parity across odd/even lengths
        let w = [0xFFFF_FFFF_FFFF_FFFFu64, 0xAAAA_AAAA_AAAA_AAAAu64, 0x0F0F_0F0F_0F0F_0F0Fu64];
        let a = [0x5555_5555_5555_5555u64, 0xAAAA_AAAA_AAAA_AAAAu64, 0xFFFF_0000_FFFF_0000u64];
        assert_eq!(kernels::mpbd_dot_u64_popcnt(&w, &a), 32 + 32 + 16);
        assert_eq!(
            kernels::mpbd_dot_u64_popcnt(&w, &a),
            kernels::mpbd_dot_u64_popcnt_scalar(&w, &a)
        );
    }

    #[test]
    fn v5_mpbd_fwht64_nan_inf_and_overflow_guards() {
        let mut x = [1.0f32; 64];
        x[17] = f32::NAN;
        assert_eq!(kernels::fwht64_f32_inplace(&mut x), -2);
        // Buffer must remain untouched on -2
        assert_eq!(x[0], 1.0f32);
        assert!(x[17].is_nan());

        let mut y = [1.0f32; 64];
        y[5] = f32::INFINITY;
        assert_eq!(kernels::fwht64_f32_inplace(&mut y), -2);
        assert_eq!(y[0], 1.0f32);

        // Large finite values must not overflow intermediate butterflies (0.5 scaling every 2 stages)
        let mut big = [0.0f32; 64];
        for i in 0..64 {
            big[i] = if i % 2 == 0 { 1.0e37f32 } else { -1.0e37f32 };
        }
        let orig = big;
        assert_eq!(kernels::fwht64_f32_inplace(&mut big), 1);
        assert!(big.iter().all(|v| v.is_finite()));
        assert_eq!(kernels::fwht64_f32_inplace(&mut big), 1);
        for i in 0..64 {
            assert!((big[i] - orig[i]).abs() / orig[i].abs() < 1e-5);
        }
    }

    #[test]
    fn v5_mpbd_ffi_bounds_overlap_and_u64_safetensors() {
        let w = [0xFFFF_FFFF_FFFF_FFFFu64, 0xAAAA_AAAA_AAAA_AAAAu64, 0x0F0F_0F0F_0F0F_0F0Fu64];
        let a = [0x5555_5555_5555_5555u64, 0xAAAA_AAAA_AAAA_AAAAu64, 0xFFFF_0000_FFFF_0000u64];
        let mut out: u64 = 0;
        let rc = unsafe { omr_mpbd_dot_u64_popcnt(w.as_ptr(), a.as_ptr(), 3, &mut out) };
        assert_eq!(rc, 0);
        assert_eq!(out, 80);
        // Null / zero-length rejected with -1
        assert_eq!(
            unsafe { omr_mpbd_dot_u64_popcnt(core::ptr::null(), a.as_ptr(), 3, &mut out) },
            -1
        );
        assert_eq!(
            unsafe { omr_mpbd_dot_u64_popcnt(w.as_ptr(), a.as_ptr(), 0, &mut out) },
            -1
        );
        // Overlap between out_ptr and w_ptr rejected with -2
        let mut w_mut = w;
        assert_eq!(
            unsafe { omr_mpbd_dot_u64_popcnt(w_mut.as_ptr(), a.as_ptr(), 3, w_mut.as_mut_ptr()) },
            -2
        );

        // Build minimal 16-byte-aligned .safetensors with U64 tensor + __metadata__
        let mut hdr = b"{\"__metadata__\":{\"model_version\":\"urtext-omr-tree-v2.1\",\"quant_format\":\"mpbd_v5_p2_p3\"},\"t.planes_u64\":{\"dtype\":\"U64\",\"shape\":[2],\"data_offsets\":[0,16]}}".to_vec();
        while (8 + hdr.len()) % 16 != 0 {
            hdr.push(b' ');
        }
        let mut st_buf = Vec::new();
        st_buf.extend_from_slice(&(hdr.len() as u64).to_le_bytes());
        st_buf.extend_from_slice(&hdr);
        st_buf.extend_from_slice(&0x0123_4567_89AB_CDEFu64.to_le_bytes());
        st_buf.extend_from_slice(&0xFEDC_BA98_7654_3210u64.to_le_bytes());

        assert_eq!(
            safetensors::metadata_str(&st_buf, b"model_version").unwrap(),
            Some("urtext-omr-tree-v2.1")
        );
        assert_eq!(
            safetensors::metadata_str(&st_buf, b"quant_format").unwrap(),
            Some("mpbd_v5_p2_p3")
        );
        assert_eq!(
            safetensors::metadata_str(&st_buf, b"missing_key").unwrap(),
            None
        );

        let tv = safetensors::lookup_tensor(&st_buf, "t.planes_u64").unwrap();
        assert_eq!(tv.dtype, safetensors::DType::U64);
        assert_eq!(tv.read_u64(0).unwrap(), 0x0123_4567_89AB_CDEFu64);
        assert_eq!(tv.read_u64(1).unwrap(), 0xFEDC_BA98_7654_3210u64);
    }

    #[test]
    fn test_l2_conv_stem_silu_parity_and_abi() {
        assert_eq!(omr_l2_conv_stem_scratch_bytes(), 147_456);
        assert!(omr_l2_conv_stem_scratch_bytes() < 6 * 1024 * 1024);

        // Verify silu_f32 matches f64 reference across [-20, 20]
        let mut max_err = 0.0f64;
        for k in -200..=200 {
            let x = (k as f64) * 0.1;
            let exact = x / (1.0 + (-x).exp());
            let approx = kernels::silu_f32(x as f32) as f64;
            let err = (exact - approx).abs();
            if err > max_err {
                max_err = err;
            }
        }
        assert!(max_err < 1e-4, "silu_f32 max_err={}", max_err);

        // Deterministic synthetic crop + weights smoke & ABI guards
        let mut crop = vec![0u8; 64 * 48 * 2];
        for (i, px) in crop.iter_mut().enumerate() {
            *px = ((i * 37 + 13) % 256) as u8;
        }
        let w0 = vec![0.01f32; 32 * 2 * 9];
        let b0 = vec![0.05f32; 32];
        let w1 = vec![0.005f32; 64 * 32 * 9];
        let b1 = vec![-0.02f32; 64];
        let w2 = vec![0.002f32; 128 * 64 * 9];
        let b2 = vec![0.01f32; 128];
        let mut scratch = vec![0.0f32; kernels::L2_STEM_SCRATCH_F32];
        let mut out = vec![0.0f32; 768];

        let rc = unsafe {
            omr_l2_conv_stem_f32(
                crop.as_ptr(),
                w0.as_ptr(),
                b0.as_ptr(),
                w1.as_ptr(),
                b1.as_ptr(),
                w2.as_ptr(),
                b2.as_ptr(),
                scratch.as_mut_ptr(),
                out.as_mut_ptr(),
            )
        };
        assert_eq!(rc, 0);
        assert!(out.iter().all(|v| v.is_finite()));
        assert!(out.iter().any(|v| v.abs() > 1e-5));

        // Null pointer rejected with -1
        let rc_null = unsafe {
            omr_l2_conv_stem_f32(
                core::ptr::null(),
                w0.as_ptr(),
                b0.as_ptr(),
                w1.as_ptr(),
                b1.as_ptr(),
                w2.as_ptr(),
                b2.as_ptr(),
                scratch.as_mut_ptr(),
                out.as_mut_ptr(),
            )
        };
        assert_eq!(rc_null, -1);

        // Overlap between out and scratch rejected with -2
        let rc_ov = unsafe {
            omr_l2_conv_stem_f32(
                crop.as_ptr(),
                w0.as_ptr(),
                b0.as_ptr(),
                w1.as_ptr(),
                b1.as_ptr(),
                w2.as_ptr(),
                b2.as_ptr(),
                scratch.as_mut_ptr(),
                scratch.as_mut_ptr(),
            )
        };
        assert_eq!(rc_ov, -2);
    }

    #[test]
    fn test_extract_crop_64x48x2_raw_and_ch1() {
        let w = 120usize;
        let h = 120usize;
        let mut gray = vec![250u8; w * h];
        let staff_y = [40.0_f32, 50.0, 60.0, 70.0, 80.0];
        for &ly in &staff_y {
            let yi = ly as usize;
            for x in 0..w {
                gray[yi * w + x] = 20;
            }
        }
        let mut out = vec![0u8; 64 * 48 * 2];
        let rc = kernels::extract_crop_64x48x2_u8(h, w, &gray, 60.0, 60.0, &staff_y, 10.0, 255.0, 0.0, &mut out);
        assert_eq!(rc, 0);
        // Middle staff line (y=60) lands at row 32 with ch1=255 and row 33 with ch1=128
        assert_eq!(out[32 * 48 * 2 + 1], 255);
        assert_eq!(out[33 * 48 * 2 + 1], 128);
        // Top blank margin (row 0) should have ch1=0 and low ink
        assert_eq!(out[1], 0);
        assert!(out[0] <= 10);
        // Ink present near middle staff line
        let max_ch0 = out.iter().step_by(2).copied().max().unwrap_or(0);
        assert_eq!(max_ch0, 91, "exact bilinear 1px line blend expected 91, got {}", max_ch0);
    }

    #[test]
    fn test_extract_crop_64x48x2_levels_and_oob() {
        let w = 40usize;
        let h = 40usize;
        let gray = vec![180u8; w * h];
        let mut out = vec![0u8; 64 * 48 * 2];
        // Center at (0,0) forces top-left quadrant out of bounds -> ch0 == 0
        let rc = kernels::extract_crop_64x48x2_u8(h, w, &gray, 0.0, 0.0, &[], 10.0, 200.0, 100.0, &mut out);
        assert_eq!(rc, 0);
        assert_eq!(out[0], 0); // OOB white (255) -> (200-255)/100 clamped to 0
        // Bottom-right corner inside image (val=180) -> (200-180)/100 * 255 = 51
        let br = out[(63 * 48 + 47) * 2];
        assert_eq!(br, 51, "expected levels-normalized 51, got {}", br);
        // Invalid sp rejected
        assert_eq!(kernels::extract_crop_64x48x2_u8(h, w, &gray, 0.0, 0.0, &[], 0.0, 200.0, 100.0, &mut out), -1);
    }

    #[test]
    fn test_mpbd_matvec_popcnt_parity_and_abi() {
        let out_f = 4usize;
        let in_f = 128usize;
        let nb = 2usize;
        let nwp = 3usize;
        let nap = 8usize;

        let mut w_planes = vec![0u64; out_f * nb * nwp];
        let mut w_scales = vec![0.0f32; out_f * nb * nwp];
        let mut w_offsets = vec![0.0f32; out_f * nb];
        let bias = [0.25f32, -0.5, 1.0, 0.0];
        let mut x = vec![0.0f32; in_f];
        for i in 0..in_f {
            x[i] = ((i as f32) * 0.13).sin() * 1.5;
        }
        for o in 0..out_f {
            for b in 0..nb {
                w_offsets[o * nb + b] = -0.1 * ((o + b + 1) as f32);
                for p in 0..nwp {
                    let idx = (o * nb + b) * nwp + p;
                    w_planes[idx] = 0xA5A5_5A5A_F0F0_0F0Fu64.rotate_left((idx as u32) * 7);
                    w_scales[idx] = 0.05 * ((p + 1) as f32);
                }
            }
        }
        let mut out_rust = vec![0.0f32; out_f];
        let mut x_rot = vec![0.0f32; in_f];
        let mut act_u64 = vec![0u64; nb * nap];
        let mut act_sc = vec![0.0f32; nb * nap];
        let mut act_off = vec![0.0f32; nb];
        let mut act_sum = vec![0.0f64; nb];

        let rc = kernels::mpbd_matvec_popcnt_f32(
            out_f, in_f, nwp, nap, true,
            &w_planes, &w_scales, &w_offsets, Some(&bias), &x, &mut out_rust,
            &mut x_rot, &mut act_u64, &mut act_sc, &mut act_off, &mut act_sum,
        );
        assert_eq!(rc, 0);
        for v in &out_rust {
            assert!(v.is_finite());
        }

        // Verify C-ABI matches direct kernel call bit-for-bit
        let mut out_abi = vec![0.0f32; out_f];
        let scratch_bytes = nb * 8 + (nb * nap) * 8 + in_f * 4 + (nb * nap) * 4 + nb * 4;
        let mut scratch = vec![0u64; (scratch_bytes + 7) / 8];
        let abi_rc = unsafe {
            omr_mpbd_matvec_popcnt_f32(
                out_f as u32, in_f as u32, nwp as u32, nap as u32, 1,
                w_planes.as_ptr(), w_scales.as_ptr(), w_offsets.as_ptr(),
                bias.as_ptr(), x.as_ptr(), out_abi.as_mut_ptr(),
                scratch.as_mut_ptr() as *mut u8, (scratch.len() * 8) as u32,
            )
        };
        assert_eq!(abi_rc, 0);
        assert_eq!(out_rust, out_abi);

        // Fail-closed checks
        assert_eq!(unsafe {
            omr_mpbd_matvec_popcnt_f32(
                0, in_f as u32, nwp as u32, nap as u32, 1,
                w_planes.as_ptr(), w_scales.as_ptr(), w_offsets.as_ptr(),
                core::ptr::null(), x.as_ptr(), out_abi.as_mut_ptr(),
                scratch.as_mut_ptr() as *mut u8, (scratch.len() * 8) as u32,
            )
        }, -1);
        assert_eq!(unsafe {
            omr_mpbd_matvec_popcnt_f32(
                out_f as u32, in_f as u32, nwp as u32, 9, 1,
                w_planes.as_ptr(), w_scales.as_ptr(), w_offsets.as_ptr(),
                core::ptr::null(), x.as_ptr(), out_abi.as_mut_ptr(),
                scratch.as_mut_ptr() as *mut u8, (scratch.len() * 8) as u32,
            )
        }, -1);
    }

    #[test]
    fn test_stage0_polarity_bounds_and_crease() {
        let w = 80usize;
        let h = 64usize;
        let mut dark_page = vec![20u8; w * h];
        for x in 10..70 { dark_page[30 * w + x] = 240; }
        assert_eq!(stage0::detect_polarity_inverted_u8(h, w, &dark_page), 1);

        let mut light_page = vec![245u8; w * h];
        for y in 0..h { light_page[y * w + 40] = 180; } // vertical crease
        for x in 0..w { light_page[32 * w + x] = 25; }  // horizontal staff line
        assert_eq!(stage0::detect_polarity_inverted_u8(h, w, &light_page), 0);

        let mut out_gray = vec![0u8; w * h];
        let cols = stage0::suppress_fold_creases_u8(h, w, &light_page, &mut out_gray);
        assert!(cols >= 1, "expected crease suppressed");
        assert!(out_gray[10 * w + 40] > 230, "crease on blank paper must lift");
        assert!(out_gray[32 * w + 40] < 60, "staff line crossing crease must stay dark");

        let mut frame = vec![10u8; w * h];
        for y in 8..56 {
            for x in 12..68 { frame[y * w + x] = 240; }
        }
        let mut xywh = [0i32; 4];
        assert_eq!(stage0::detect_active_page_bounds_u8(h, w, &frame, 140, &mut xywh), 0);
        assert_eq!(xywh, [12, 8, 56, 48]);
    }

    #[test]
    fn test_stage0_full_suite() {
        let w = 120usize;
        let h = 100usize;
        // 1. Illumination flatten
        let mut grad = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w { grad[y * w + x] = (100 + x) as u8; }
        }
        let mut flat = vec![0u8; w * h];
        assert_eq!(stage0_full::flatten_illumination_gray_u8(h, w, &grad, 12, &mut flat), 0);
        assert!((flat[50 * w + 20] as i32 - flat[50 * w + 100] as i32).abs() <= 10);

        // 2. Yellow tape & colored annotations
        let mut rgba = vec![250u8; 20 * 20 * 4];
        rgba[0] = 225; rgba[1] = 210; rgba[2] = 155; rgba[3] = 255; // yellow tape
        rgba[4] = 220; rgba[5] = 40; rgba[6] = 40; rgba[7] = 255;    // red mark
        let mut out_rgba = vec![0u8; 20 * 20 * 4];
        assert_eq!(stage0_full::compensate_yellow_tape_rgba_u8(20, 20, &rgba, &mut out_rgba), 1);
        assert_eq!(out_rgba[0], out_rgba[2]);
        assert_eq!(stage0_full::suppress_colored_annotations_rgba_u8(20, 20, &rgba, 90, 75, &mut out_rgba), 1);
        assert!(out_rgba[4] >= 245);

        // 3. Opponent color + white-on-dark polarity inversion
        let inv_rgba = vec![20u8; 40 * 40 * 4];
        let mut inv_gray = vec![0u8; 40 * 40];
        assert_eq!(stage0_full::flatten_opponent_color_rgba_u8(40, 40, &inv_rgba, &mut inv_gray), 1);

        // 4. Quad corners + perspective rectification
        let mut trap = vec![20u8; 160 * 120];
        for y in 10..110 {
            let t = (y - 10) as f32 / 100.0;
            let lx = (30.0 - 18.0 * t) as usize;
            let rx = (130.0 + 18.0 * t) as usize;
            for x in lx..=rx { trap[y * 160 + x] = 245; }
        }
        let mut q = [0.0f32; 8];
        assert_eq!(stage0_full::detect_page_quad_corners_u8(120, 160, &trap, 140, &mut q), 1);
        let mut rect = vec![0u8; 160 * 120];
        assert_eq!(stage0_full::rectify_perspective_quad_u8(120, 160, &trap, &q, &mut rect), 0);
        assert!(rect[15 * 160 + 10] > 200);

        // 5. Gutter + tear + damage
        let mut gut = vec![245u8; 100 * 64];
        for y in 0..64 { gut[y * 100 + 50] = 20; gut[y * 100 + 51] = 20; }
        let gx = stage0_full::detect_page_gutter_u8(64, 100, &gut);
        assert!(gx == 50 || gx == 51, "got gx={}", gx);

        // 6. Staff detection (5 horizontal lines, sp=10)
        let mut st_img = vec![250u8; 120 * 100];
        for li in 0..5 {
            let yy = 30 + li * 10;
            for x in 10..110 { st_img[yy * 120 + x] = 15; }
        }
        let mut staves = [0.0f32; 24];
        let ns = stage0_full::detect_staves_from_gray_u8(100, 120, &st_img, 4, &mut staves);
        assert_eq!(ns, 1);
        assert_eq!(staves[5] as i32, 10);

        // 7. Header inference (3/4 + 2 sharps)
        let cids = [4u8, 4, 20, 21];
        let confs = [0.9f32, 0.85, 0.9, 0.9];
        let mut sig = [0i32; 3];
        assert_eq!(stage0_full::infer_header_sig_from_detections(&cids, &confs, &mut sig), 0);
        assert_eq!(sig, [3, 4, 2]);
    }

    #[test]
    fn test_stage0_full_wave2_kernels() {
        // 1. compute_page_levels_u8
        let mut g = vec![240u8; 100];
        g[0] = 10;
        g[1] = 20;
        let mut lvl = [0.0f32; 3];
        assert_eq!(stage0_full::compute_page_levels_u8(&g, &mut lvl), 0);
        assert_eq!(lvl[0] as i32, 240);
        assert_eq!(lvl[1] as i32, 10);
        assert!((lvl[2] - 230.0).abs() < 0.01);

        // 2. build_l0_grid_mask_u8 (text box paints 1 over music box 0)
        let boxes = [0.0f32, 0.0, 50.0, 50.0, 10.0, 10.0, 20.0, 20.0];
        let labels = [0u8, 1u8];
        let mut mask = vec![9u8; 44 * 32];
        assert_eq!(stage0_full::build_l0_grid_mask_u8(44, 32, 100.0, 100.0, &boxes, &labels, &mut mask), 0);
        assert_eq!(mask[0], 0);
        assert_eq!(mask[5 * 32 + 5], 1);
        assert_eq!(mask[43 * 32 + 31], 2);

        // 3. letterbox_resize_u8
        let mut src = vec![250u8; 40 * 20];
        for x in 10..30 { src[10 * 40 + x] = 0; }
        let mut dst = vec![0u8; 64 * 64];
        assert_eq!(stage0_full::letterbox_resize_u8(20, 40, &src, 64, 255, 4, &mut dst), 0);
        assert_eq!(dst[0], 255);
        assert!(dst.iter().any(|&v| v < 80));

        // 4. rectify_staff_curvature_gray_u8 (curved horizontal line bows down 6px in middle)
        let mut curved = vec![250u8; 90 * 60];
        for x in 0..90 {
            let y = if x < 30 { 26 } else if x < 60 { 34 } else { 26 };
            curved[y * 90 + x] = 10;
            curved[(y + 1) * 90 + x] = 10;
        }
        let mut out = vec![0u8; 90 * 60];
        assert_eq!(stage0_full::rectify_staff_curvature_gray_u8(60, 90, &curved, 30.0, 12.0, &mut out), 1);
    }

    #[test]
    fn test_wave3_text_vocab_skew_and_l1_box_tile() {
        // 1. encode_score_text_tokens: special token + multi-word + non-zero IDs
        let mut ids = [0u16; 16];
        let n_sp = text_vocab::encode_score_text_tokens(b"Allegro", &mut ids);
        assert_eq!(n_sp, 1);
        assert!(ids[0] > 0);

        let n_mw = text_vocab::encode_score_text_tokens(b"mf dolce", &mut ids);
        assert!(n_mw >= 3);
        assert_eq!(ids[1], 2); // space
        for k in 0..(n_mw as usize) {
            assert!(ids[k] > 0, "blank=0 emitted at {}", k);
        }

        // 2. estimate_skew_angle_deg_f32: straight horizontal staff -> near 0 deg
        let mut img = vec![245u8; 160 * 120];
        for li in 0..5 {
            let y = 36 + li * 10;
            for x in 12..148 { img[y * 160 + x] = 15; }
        }
        let skew = stage0_full::estimate_skew_angle_deg_f32(120, 160, &img, 10.0, 0.5);
        assert!(skew.abs() <= 1.0, "expected near-zero skew, got {}", skew);

        // 3. extract_l1_tile_from_box_u8
        let mut tile = vec![0u8; 64 * 64];
        assert_eq!(stage0_full::extract_l1_tile_from_box_u8(120, 160, &img, 20, 32, 100, 80, 64, 255, 4, &mut tile), 0);
        assert_eq!(tile[0], 255);
        assert!(tile.iter().any(|&v| v < 80));
    }
}
