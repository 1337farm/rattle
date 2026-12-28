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

/// Canary redzone between PersistentZone and TransientFrameZone (16 x `0xDEAD_BEEF` = 64 B).
pub const CANARY_MAGIC: u32 = 0xDEAD_BEEF;
pub const CANARY_WORDS: usize = 16;
pub const CANARY_BYTES: usize = CANARY_WORDS * 4;

#[inline]
pub const fn align_up_checked(val: usize, align: usize) -> Option<usize> {
    if align == 0 || (align & (align - 1)) != 0 {
        return None;
    }
    let mask = align - 1;
    match val.checked_add(mask) {
        Some(v) => Some(v & !mask),
        None => None,
    }
}

/// Two-Zone Dynamic Collision-Free Bump Arena (PersistentZone + 64B Canary + TransientFrameZone).
/// Proved disjoint in `examples/specs/src/OmrMemory.antt::two_zone_layout_disjoint`.
#[derive(Copy, Clone, Debug)]
pub struct TwoZoneArena {
    arena_base: usize,
    mem_limit: usize,
    persistent_cursor: usize,
    canary_base: usize,
    transient_base: usize,
    transient_cursor: usize,
    frame_active: bool,
    poisoned: bool,
}

impl TwoZoneArena {
    #[inline]
    pub const fn new(arena_base: usize, mem_limit: usize) -> Option<Self> {
        let Some(base) = align_up_checked(arena_base, SIMD_ALIGN) else { return None };
        let Some(canary_end) = base.checked_add(CANARY_BYTES) else { return None };
        let Some(t_base) = align_up_checked(canary_end, SIMD_ALIGN) else { return None };
        if t_base > mem_limit {
            return None;
        }
        Some(Self {
            arena_base: base,
            mem_limit,
            persistent_cursor: base,
            canary_base: base,
            transient_base: t_base,
            transient_cursor: t_base,
            frame_active: false,
            poisoned: false,
        })
    }

    #[inline]
    pub const fn persistent_cursor(&self) -> usize { self.persistent_cursor }
    #[inline]
    pub const fn canary_base(&self) -> usize { self.canary_base }
    #[inline]
    pub const fn transient_base(&self) -> usize { self.transient_base }
    #[inline]
    pub const fn transient_cursor(&self) -> usize { self.transient_cursor }
    #[inline]
    pub const fn is_frame_active(&self) -> bool { self.frame_active }
    #[inline]
    pub const fn is_poisoned(&self) -> bool { self.poisoned }

    /// Allocate in PersistentZone (forbidden while a transient frame is active or arena is poisoned).
    pub fn alloc_persistent(&mut self, bytes: usize, align: usize) -> Option<usize> {
        if self.frame_active || self.poisoned {
            return None;
        }
        let eff_align = if align < SIMD_ALIGN { SIMD_ALIGN } else { align };
        let start = align_up_checked(self.persistent_cursor, eff_align)?;
        let next_p = start.checked_add(bytes)?;
        let next_canary = align_up_checked(next_p, SIMD_ALIGN)?;
        let next_canary_end = next_canary.checked_add(CANARY_BYTES)?;
        let next_t = align_up_checked(next_canary_end, SIMD_ALIGN)?;
        if next_t > self.mem_limit {
            return None;
        }
        self.persistent_cursor = next_p;
        self.canary_base = next_canary;
        self.transient_base = next_t;
        self.transient_cursor = next_t;
        Some(start)
    }

    /// Write the 16 x `0xDEADBEEF` canary redzone into backing memory slice.
    pub fn write_canary(&self, mem: &mut [u8]) -> bool {
        let Some(end) = self.canary_base.checked_add(CANARY_BYTES) else { return false };
        if end > mem.len() {
            return false;
        }
        let magic_bytes = CANARY_MAGIC.to_le_bytes();
        let mut i = 0;
        while i < CANARY_WORDS {
            let off = self.canary_base + i * 4;
            mem[off..off + 4].copy_from_slice(&magic_bytes);
            i += 1;
        }
        true
    }

    /// Verify all 16 x `0xDEADBEEF` canary words are intact (fail-closed).
    pub fn verify_canary(&self, mem: &[u8]) -> bool {
        let Some(end) = self.canary_base.checked_add(CANARY_BYTES) else { return false };
        if end > mem.len() {
            return false;
        }
        let magic_bytes = CANARY_MAGIC.to_le_bytes();
        let mut i = 0;
        while i < CANARY_WORDS {
            let off = self.canary_base + i * 4;
            if mem[off..off + 4] != magic_bytes {
                return false;
            }
            i += 1;
        }
        true
    }

    /// Begin a transient frame, arming the 64-byte canary redzone.
    pub fn begin_frame(&mut self, mem: &mut [u8]) -> bool {
        if self.frame_active || self.poisoned {
            return false;
        }
        if !self.write_canary(mem) {
            return false;
        }
        self.transient_cursor = self.transient_base;
        self.frame_active = true;
        true
    }

    /// Allocate in TransientFrameZone (16-byte SIMD128 aligned).
    pub fn alloc_transient(&mut self, bytes: usize, align: usize) -> Option<usize> {
        if !self.frame_active || self.poisoned {
            return None;
        }
        let eff_align = if align < SIMD_ALIGN { SIMD_ALIGN } else { align };
        let start = align_up_checked(self.transient_cursor, eff_align)?;
        let end = start.checked_add(bytes)?;
        if end > self.mem_limit {
            return None;
        }
        self.transient_cursor = end;
        Some(start)
    }

    /// End the transient frame, asserting canary integrity and resetting `transient_cursor`.
    pub fn end_frame(&mut self, mem: &[u8]) -> bool {
        if !self.frame_active {
            return false;
        }
        let ok = self.verify_canary(mem);
        if !ok {
            self.poisoned = true;
        }
        self.transient_cursor = self.transient_base;
        self.frame_active = false;
        ok
    }

    /// Reclaim all persistent allocations (only when no transient frame is active).
    pub fn reset_persistent(&mut self) -> bool {
        if self.frame_active {
            return false;
        }
        let Some(canary_end) = self.arena_base.checked_add(CANARY_BYTES) else { return false };
        let Some(t_base) = align_up_checked(canary_end, SIMD_ALIGN) else { return false };
        self.persistent_cursor = self.arena_base;
        self.canary_base = self.arena_base;
        self.transient_base = t_base;
        self.transient_cursor = t_base;
        self.poisoned = false;
        true
    }
}
