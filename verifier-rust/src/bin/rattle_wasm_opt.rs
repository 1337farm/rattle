// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//
// Standalone, reusable, application-agnostic Rattle WASM bare-metal optimizer CLI.
// Usage:
//   rattle_wasm_opt <input.wasm> <output.wasm>
//   rattle_wasm_opt --in-place <file.wasm>

use rattle_wasm_verifier::wasm_opt::{optimize_wasm_bytes, OptConfig};
use std::env;
use std::fs;
use std::process;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let (in_path, out_path) = match args.as_slice() {
        [flag, path] if flag == "--in-place" || flag == "-i" => (path.as_str(), path.as_str()),
        [inp, outp] => (inp.as_str(), outp.as_str()),
        _ => {
            eprintln!("Usage: rattle_wasm_opt <input.wasm> <output.wasm> | --in-place <file.wasm>");
            process::exit(2);
        }
    };

    let input = fs::read(in_path).unwrap_or_else(|e| {
        eprintln!("Failed to read {in_path}: {e}");
        process::exit(1);
    });

    let cfg = OptConfig::default();
    let (optimized, rep) = optimize_wasm_bytes(&input, &cfg).unwrap_or_else(|e| {
        eprintln!("Optimization failed: {e}");
        process::exit(1);
    });

    fs::write(out_path, &optimized).unwrap_or_else(|e| {
        eprintln!("Failed to write {out_path}: {e}");
        process::exit(1);
    });

    println!(
        "rattle_wasm_opt: {} -> {} bytes ({:+} B, {:.1}% saved) | memarg_folds={} (simd={}) simd_opt(cf={} id={} sign={} splat={} shuf={} logic={}) consts_pooled={} (zero_init={}) set_get_tee={} dead_locals={} dead_funcs={} types_dedup={} locals_coalesced={} dead_stores={} local_props={} assoc_folds={} self_ops={} cf_folds={} div_p2={} fdiv_p2={} unused_blk={} renum={} (-{}B) intr={}",
        rep.input_bytes,
        rep.output_bytes,
        -rep.bytes_saved(),
        rep.pct_saved(),
        rep.memarg_folds,
        rep.simd_memarg_folds,
        rep.simd_const_folds,
        rep.simd_ident_elims,
        rep.simd_sign_opts,
        rep.simd_splat_folds,
        rep.simd_shuffle_elims,
        rep.simd_logic_opts,
        rep.consts_pooled,
        rep.zero_init_pooled,
        rep.set_get_to_tee,
        rep.dead_locals_removed,
        rep.dead_funcs_removed,
        rep.types_deduped,
        rep.local_runs_coalesced,
        rep.dead_stores_removed,
        rep.local_props,
        rep.assoc_folds,
        rep.self_op_elims,
        rep.cf_folds,
        rep.div_pow2_opts,
        rep.fdiv_pow2_opts,
        rep.unused_blocks_removed,
        rep.locals_renumbered,
        rep.renumber_bytes_saved,
        rep.intrinsics_lowered,
    );
}
