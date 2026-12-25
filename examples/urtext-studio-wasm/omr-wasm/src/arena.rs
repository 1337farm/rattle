//! Static arena alignment and ConvNeXt tiled strip sizing for `omr-wasm`.
//!
//! Strictly isolated from `web/urtext_engine.wasm` (`5,549` bytes, max 8 pages).

pub const SIMD_ALIGN: usize = 16;
pub const ARENA_CONVNEXT_INT8_CAP_BYTES: usize = 16_000_000;
pub const ZOOM_CROP_RADIUS: u32 = 16;
pub const ZOOM_INNER_CORE: u32 = 12;

/// Checked Stage 1-3 tiled ConvNeXt ping-pong + pw1 scratch bytes.
/// Returns `None` on `usize` overflow (prevents 32-bit `wasm32` wraparound).
#[inline]
pub const fn convnext_strip_arena_bytes_checked(
    num_staves: usize,
    strip_cols: usize,
    halo_cols: usize,
    pw1_dtype_bytes: usize,
) -> Option<usize> {
    let Some(two_halo) = halo_cols.checked_mul(2) else { return None };
    let Some(eff_w) = strip_cols.checked_add(two_halo) else { return None };
    let Some(h) = num_staves.checked_mul(64) else { return None };
    let Some(c_times_h) = h.checked_mul(96) else { return None };
    let Some(two_ch) = c_times_h.checked_mul(2) else { return None };
    let Some(ping_pong) = two_ch.checked_mul(eff_w) else { return None };
    let Some(four_ch) = c_times_h.checked_mul(4) else { return None };
    let Some(pw1_elems) = four_ch.checked_mul(strip_cols) else { return None };
    let Some(pw1) = pw1_elems.checked_mul(pw1_dtype_bytes) else { return None };
    ping_pong.checked_add(pw1)
}

/// Stage 1-3 tiled ConvNeXt ping-pong + pw1 scratch bytes.
/// Saturates to `usize::MAX` on overflow.
/// Matches `omr/omr64m_spec.py::estimate_convnext_strip_arena_bytes`.
#[inline]
pub const fn convnext_strip_arena_bytes(
    num_staves: usize,
    strip_cols: usize,
    halo_cols: usize,
    pw1_dtype_bytes: usize,
) -> usize {
    match convnext_strip_arena_bytes_checked(num_staves, strip_cols, halo_cols, pw1_dtype_bytes) {
        Some(v) => v,
        None => usize::MAX,
    }
}

/// Largest 16-byte-aligned strip width keeping INT8 arena <= 16 MB.
/// Returns `0` on overflow or when no candidate fits within the 16 MB cap.
#[inline]
pub const fn recommend_strip_cols(num_staves: usize) -> usize {
    const CANDIDATES: [usize; 6] = [128, 96, 64, 48, 32, 16];
    let mut i = 0;
    while i < CANDIDATES.len() {
        let w = CANDIDATES[i];
        if let Some(bytes) = convnext_strip_arena_bytes_checked(num_staves, w, 3, 1) {
            if bytes <= ARENA_CONVNEXT_INT8_CAP_BYTES {
                return w;
            }
        }
        i += 1;
    }
    0
}

#[inline]
pub const fn is_simd128_aligned(dim: usize) -> bool {
    dim > 0 && (dim % SIMD_ALIGN == 0)
}
