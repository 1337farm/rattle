// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//
// Standalone, reusable, application-agnostic Rattle WASM bare-metal optimizer CLI.
// Usage:
//   rattle_wasm_opt [--slots <manifest>] <input.wasm> <output.wasm>
//   rattle_wasm_opt [--slots <manifest>] --in-place <file.wasm>

use rattle_wasm_verifier::wasm_opt::sab_layout::{
    append_sab_custom_section, pack_slots, parse_manifest, strip_sab_custom_sections,
};
use rattle_wasm_verifier::wasm_opt::{analyze_wasm_work_op, optimize_wasm_bytes, OptConfig};
use std::env;
use std::fs;
use std::process;

fn main() {
    let raw_args: Vec<String> = env::args().skip(1).collect();
    let mut slots_path: Option<String> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut in_place = false;

    let mut i = 0;
    while i < raw_args.len() {
        match raw_args[i].as_str() {
            "--slots" => {
                i += 1;
                if i >= raw_args.len() {
                    eprintln!("Missing path after --slots");
                    process::exit(2);
                }
                slots_path = Some(raw_args[i].clone());
            }
            "--in-place" | "-i" => {
                in_place = true;
            }
            other if other.starts_with('-') => {
                eprintln!("Unknown flag: {other}");
                process::exit(2);
            }
            other => positional.push(other.to_string()),
        }
        i += 1;
    }

    let (in_path, out_path) = match (in_place, positional.as_slice()) {
        (true, [path]) => (path.as_str(), path.as_str()),
        (false, [inp, outp]) => (inp.as_str(), outp.as_str()),
        _ => {
            eprintln!("Usage: rattle_wasm_opt [--slots <manifest>] <input.wasm> <output.wasm> | --in-place <file.wasm>");
            process::exit(2);
        }
    };

    let input = fs::read(in_path).unwrap_or_else(|e| {
        eprintln!("Failed to read {in_path}: {e}");
        process::exit(1);
    });

    let cfg = OptConfig::default();
    let (mut optimized, rep) = optimize_wasm_bytes(&input, &cfg).unwrap_or_else(|e| {
        eprintln!("Optimization failed: {e}");
        process::exit(1);
    });

    let mut slot_summary = String::new();
    if let Some(sp) = slots_path.as_deref() {
        let mtext = fs::read_to_string(sp).unwrap_or_else(|e| {
            eprintln!("Failed to read slots manifest {sp}: {e}");
            process::exit(1);
        });
        let decls = parse_manifest(&mtext).unwrap_or_else(|e| {
            eprintln!("Invalid slots manifest {sp}: {e}");
            process::exit(1);
        });
        let desc = pack_slots(&decls).unwrap_or_else(|e| {
            eprintln!("RSAB slot packing failed for {sp}: {e}");
            process::exit(1);
        });
        let stripped = strip_sab_custom_sections(&optimized).unwrap_or_else(|e| {
            eprintln!("Failed to strip prior rattle_sab_layout custom section: {e}");
            process::exit(1);
        });
        optimized = append_sab_custom_section(&stripped, &desc.entries).unwrap_or_else(|e| {
            eprintln!("Failed to append rattle_sab_layout custom section: {e}");
            process::exit(1);
        });
        slot_summary = format!(
            " | rsab_v1={} slots ({}B packed, pad={}B, +{}B section)",
            desc.entries.len(),
            desc.total_bytes,
            desc.padding_bytes,
            optimized.len() - stripped.len(),
        );
    }

    fs::write(out_path, &optimized).unwrap_or_else(|e| {
        eprintln!("Failed to write {out_path}: {e}");
        process::exit(1);
    });

    println!(
        "rattle_wasm_opt: {} -> {} bytes ({:+} B, {:.1}% saved) | memarg_folds={} (simd={}) simd_opt(cf={} id={} sign={} splat={} shuf={} logic={}) consts_pooled={} (zero_init={}) set_get_tee={} dead_locals={} dead_funcs={} types_dedup={} locals_coalesced={} dead_stores={} local_props={} assoc_folds={} self_ops={} cf_folds={} div_p2={} fdiv_p2={} unused_blk={} renum={} (-{}B) intr={}{}",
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
        slot_summary,
    );
    if let Ok(wop) = analyze_wasm_work_op(&optimized) {
        println!(
            "work_op(static): br={} mem={} idiv={} fp={} fpt={} call={} grow={}",
            wop.branches, wop.mem_ops, wop.int_divs, wop.fp_ops, wop.fp_trans, wop.calls, wop.alloc_ops
        );
    }
}
