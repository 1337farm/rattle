//! Static arena alignment and ConvNeXt tiled strip sizing for `omr-wasm`.
//!
//! Strictly isolated from `web/urtext_engine.wasm` (`5,549` bytes, max 8 pages).

pub const SIMD_ALIGN: usize = 16;
pub const ARENA_CONVNEXT_INT8_CAP_BYTES: usize = 16_000_000;
pub const ZOOM_CROP_RADIUS: u32 = 16;
pub const ZOOM_INNER_CORE: u32 = 12;

/// Stage 1-3 tiled ConvNeXt ping-pong + pw1 scratch bytes.
/// Matches `omr/omr64m_spec.py::estimate_convnext_strip_arena_bytes`.
#[inline]
pub const fn convnext_strip_arena_bytes(
    num_staves: usize,
    strip_cols: usize,
    halo_cols: usize,
    pw1_dtype_bytes: usize,
) -> usize {
    let eff_w = strip_cols + 2 * halo_cols;
    let c_times_h = 96 * (64 * num_staves);
    let ping_pong = 2 * c_times_h * eff_w;
    let pw1 = (4 * c_times_h) * strip_cols * pw1_dtype_bytes;
    ping_pong + pw1
}

/// Largest 16-byte-aligned strip width keeping INT8 arena <= 16 MB.
#[inline]
pub const fn recommend_strip_cols(num_staves: usize) -> usize {
    const CANDIDATES: [usize; 6] = [128, 96, 64, 48, 32, 16];
    let mut i = 0;
    while i < CANDIDATES.len() {
        let w = CANDIDATES[i];
        if convnext_strip_arena_bytes(num_staves, w, 3, 1) <= ARENA_CONVNEXT_INT8_CAP_BYTES {
            return w;
        }
        i += 1;
    }
    0
}

#[inline]
pub const fn is_simd128_aligned(dim: usize) -> bool {
    dim > 0 && (dim % SIMD_ALIGN == 0)
}
