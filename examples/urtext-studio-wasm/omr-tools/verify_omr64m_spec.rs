// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency pure Rust verifier for OMR-64M & Tree-v2 hardware, SIMD128 alignment,
// and two-zone WASM bump arena invariants (ported from omr64m_spec.py & omr_tree_v2_model.py).

pub const ARTIFACT_NAME: &str = "urtext-omr-64m-int8";
pub const HARD_CAP_BYTES: u64 = 64_000_000;
pub const SIMD_ALIGNMENT: usize = 16;
pub const VALID_HIDDEN_DIMS: &[usize] = &[96, 144, 192, 384, 512, 1024, 1536, 2048];
pub const ARENA_CONVNEXT_INT8_CAP_BYTES: u64 = 16_000_000;
pub const ARENA_CANARY_BYTES: usize = 64;
pub const ARENA_CANARY_SENTINEL: u32 = 0xDEAD_BEEF;
pub const TRANSIENT_BUDGET_BYTES: usize = 6 * 1024 * 1024;
pub const L0_INPUT_H: usize = 352;
pub const L0_INPUT_W: usize = 256;
pub const L0_GRID_H: usize = 44;
pub const L0_GRID_W: usize = 32;
pub const L0_MASK_CHANNELS: usize = 3;
pub const P_CTX_DIM: usize = 128;
pub const L1_TILE_H: usize = 64;
pub const L1_TILE_W: usize = 64;
pub const L1_MAX_TILES_DEFAULT: usize = 96;
pub const L1_CTX_DIM: usize = 64;
pub const L1_TEXT_VOCAB_SIZE: usize = 192;
pub const L2_LEAF_H: usize = 64;
pub const L2_LEAF_W: usize = 48;
pub const L2_LEAF_C: usize = 2;
pub const L2_FEAT_DIM: usize = 128;
pub const L2_MAX_LEAVES_DEFAULT: usize = 384;

pub const fn align16(n: usize) -> usize {
    (n + SIMD_ALIGNMENT - 1) & !(SIMD_ALIGNMENT - 1)
}

#[derive(Debug, Clone, Copy)]
pub struct ArenaLayout {
    pub persistent_zone_bytes: usize,
    pub canary_offset: usize,
    pub transient_base: usize,
    pub transient_zone_bytes: usize,
    pub total_arena_bytes: usize,
    pub within_6mb_transient_budget: bool,
}

pub fn compute_tree_v2_arena_layout(
    weights_bytes: usize,
    max_l1_tiles: usize,
    max_l2_leaves: usize,
    num_leaf_classes: usize,
) -> Result<ArenaLayout, String> {
    if num_leaf_classes == 0 || num_leaf_classes % SIMD_ALIGNMENT != 0 {
        return Err(format!(
            "num_leaf_classes {num_leaf_classes} must be a non-zero multiple of {SIMD_ALIGNMENT}"
        ));
    }
    let persistent_zone = align16(weights_bytes + 4096);
    let canary_offset = persistent_zone;
    let transient_base = align16(canary_offset + ARENA_CANARY_BYTES);

    let l0_bytes = align16(L0_INPUT_H * L0_INPUT_W + L0_GRID_H * L0_GRID_W * L0_MASK_CHANNELS * 4 + P_CTX_DIM * 4);
    let l1_bytes = align16(max_l1_tiles * (L1_TILE_H * L1_TILE_W + L1_CTX_DIM * 4 + 16 * L1_TEXT_VOCAB_SIZE * 2));
    let l2_bytes = align16(max_l2_leaves * (L2_LEAF_H * L2_LEAF_W * L2_LEAF_C + L2_FEAT_DIM * 4 + num_leaf_classes * 4));
    let max_requery = ((max_l2_leaves as f64) * 0.10).ceil().max(1.0) as usize;
    let film_bytes = align16(max_requery * (2 * L2_FEAT_DIM * 4 + num_leaf_classes * 4));
    let transient_zone = align16(l0_bytes + l1_bytes + l2_bytes + film_bytes);
    let total = transient_base + transient_zone;

    Ok(ArenaLayout {
        persistent_zone_bytes: persistent_zone,
        canary_offset,
        transient_base,
        transient_zone_bytes: transient_zone,
        total_arena_bytes: total,
        within_6mb_transient_budget: transient_zone <= TRANSIENT_BUDGET_BYTES,
    })
}

fn verify_all() -> Result<(), String> {
    if L1_TEXT_VOCAB_SIZE % SIMD_ALIGNMENT != 0 {
        return Err("L1_TEXT_VOCAB_SIZE not SIMD128 aligned".into());
    }
    for &d in VALID_HIDDEN_DIMS {
        if d % SIMD_ALIGNMENT != 0 {
            return Err(format!("hidden dim {d} not SIMD128 aligned"));
        }
    }
    let layout = compute_tree_v2_arena_layout(3_600_000, L1_MAX_TILES_DEFAULT, L2_MAX_LEAVES_DEFAULT, 64)?;
    if !layout.within_6mb_transient_budget {
        return Err(format!(
            "transient zone {} exceeds 6 MiB budget {}",
            layout.transient_zone_bytes, TRANSIENT_BUDGET_BYTES
        ));
    }
    println!(
        "OMR64M_SPEC_RS_OK: {ARTIFACT_NAME} cap={}B | convnext_cap={}B | sentinel=0x{ARENA_CANARY_SENTINEL:08X} | transient={}B/{}B ({:.2}%)",
        HARD_CAP_BYTES,
        ARENA_CONVNEXT_INT8_CAP_BYTES,
        layout.transient_zone_bytes,
        TRANSIENT_BUDGET_BYTES,
        (layout.transient_zone_bytes as f64) * 100.0 / (TRANSIENT_BUDGET_BYTES as f64)
    );
    Ok(())
}

fn main() {
    if let Err(e) = verify_all() {
        eprintln!("FAIL: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arena_layout_respects_canary_and_6mb_budget() {
        let l = compute_tree_v2_arena_layout(1_710_000, L1_MAX_TILES_DEFAULT, L2_MAX_LEAVES_DEFAULT, 32).unwrap();
        assert_eq!(l.transient_base, align16(l.canary_offset + ARENA_CANARY_BYTES));
        assert!(l.within_6mb_transient_budget);
        assert!(compute_tree_v2_arena_layout(1_710_000, 16, 16, 33).is_err());
    }

    #[test]
    fn all_hidden_dims_are_simd128_aligned() {
        for &d in VALID_HIDDEN_DIMS {
            assert_eq!(d % SIMD_ALIGNMENT, 0);
        }
        assert_eq!(L1_TEXT_VOCAB_SIZE % SIMD_ALIGNMENT, 0);
    }
}
