// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//
// Standalone, reusable, application-agnostic Rattle WASM bare-metal optimizer
// & full-stack WorkOp analysis CLI.
// Usage:
//   rattle_wasm_opt <input.wasm> <output.wasm> [--work-op-json]
//   rattle_wasm_opt --in-place <file.wasm> [--work-op-json]
//   rattle_wasm_opt --analyze-web <index.html> [--json]
//   rattle_wasm_opt --check-browser-workop <baseline.json> <candidate.json>

use rattle_wasm_verifier::wasm_opt::{
    analyze_wasm_work_op_extended, analyze_web_static, optimize_wasm_bytes, BrowserWorkOp,
    OptConfig,
};
use std::env;
use std::fs;
use std::process;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();

    // Submode 1: Zero-execution static HTML/CSS/JS ops analyzer (<15 ms, zero Chrome)
    if args.first().map(|s| s.as_str()) == Some("--analyze-web") {
        let Some(html_path) = args.get(1) else {
            eprintln!("Usage: rattle_wasm_opt --analyze-web <file.html> [--json]");
            process::exit(2);
        };
        let as_json = args.iter().any(|a| a == "--json");
        let html = fs::read_to_string(html_path).unwrap_or_else(|e| {
            eprintln!("Failed to read {html_path}: {e}");
            process::exit(1);
        });
        let st = analyze_web_static(&html);
        if as_json {
            println!("{}", st.to_json());
        } else {
            println!(
                "static_web_work_op({html_path}): html(nodes={} depth={} inline_style={} inline_ev={}) css(rules={} sel={} decl={} comb={} paint={}) js(el={} el_attrs={} svg_filter={} createNS={} create={} setAttr={} append={} classList={} forced_layout={} raf={} listeners={} innerHTML={} textContent={})",
                st.html_elements,
                st.html_max_depth,
                st.html_inline_styles,
                st.html_inline_handlers,
                st.css_rules,
                st.css_selectors,
                st.css_declarations,
                st.css_combinator_cost,
                st.css_paint_props,
                st.js_el_calls,
                st.js_el_static_attrs,
                st.js_svg_filter_primitives,
                st.js_create_element_ns,
                st.js_create_element,
                st.js_set_attribute,
                st.js_append_child,
                st.js_classlist_ops,
                st.js_forced_layout_reads,
                st.js_raf_calls,
                st.js_listener_calls,
                st.js_inner_html_writes,
                st.js_text_content_writes,
            );
        }
        return;
    }

    // Submode 2: Hard Pareto ratchet over 256-byte BrowserWorkOp JSON snapshots
    if args.first().map(|s| s.as_str()) == Some("--check-browser-workop") {
        let (Some(base_path), Some(cand_path)) = (args.get(1), args.get(2)) else {
            eprintln!("Usage: rattle_wasm_opt --check-browser-workop <baseline.json> <candidate.json>");
            process::exit(2);
        };
        let base_str = fs::read_to_string(base_path).unwrap_or_else(|e| {
            eprintln!("Failed to read {base_path}: {e}");
            process::exit(1);
        });
        let cand_str = fs::read_to_string(cand_path).unwrap_or_else(|e| {
            eprintln!("Failed to read {cand_path}: {e}");
            process::exit(1);
        });
        let base = BrowserWorkOp::from_json(&base_str).unwrap_or_else(|e| {
            eprintln!("Invalid baseline BrowserWorkOp JSON ({base_path}): {e}");
            process::exit(1);
        });
        let cand = BrowserWorkOp::from_json(&cand_str).unwrap_or_else(|e| {
            eprintln!("Invalid candidate BrowserWorkOp JSON ({cand_path}): {e}");
            process::exit(1);
        });
        let verdict = cand.compare(&base);
        let proj_verdict = cand.to_work_op().compare(&base.to_work_op());
        println!(
            "browser_work_op verdict={} (96B_projected={})",
            verdict.as_str(),
            proj_verdict.as_str()
        );
        let bw = base.to_words();
        let cw = cand.to_words();
        for i in 0..32 {
            if cw[i] != bw[i] {
                let delta = cw[i] as i128 - bw[i] as i128;
                println!("  {:<24} {} -> {} ({:+})", BrowserWorkOp::FIELD_NAMES[i], bw[i], cw[i], delta);
            }
        }
        if !verdict.is_non_regressing() {
            process::exit(1);
        }
        return;
    }

    // Default mode: WASM optimizer
    let work_op_json = args.iter().any(|a| a == "--work-op-json");
    let positional: Vec<&str> = args
        .iter()
        .filter(|a| a.as_str() != "--work-op-json")
        .map(|s| s.as_str())
        .collect();

    let (in_path, out_path) = match positional.as_slice() {
        [flag, path] if *flag == "--in-place" || *flag == "-i" => (*path, *path),
        [inp, outp] => (*inp, *outp),
        _ => {
            eprintln!("Usage: rattle_wasm_opt <input.wasm> <output.wasm> [--work-op-json] | --in-place <file.wasm> | --analyze-web <file.html> [--json] | --check-browser-workop <base.json> <cand.json>");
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
    if let (Ok((w_before, e_before)), Ok((w_after, e_after))) = (
        analyze_wasm_work_op_extended(&input),
        analyze_wasm_work_op_extended(&optimized),
    ) {
        let verdict = w_after.compare(&w_before);
        println!(
            "work_op(static): br={} mem={} idiv={} fp={} fpt={} call={} grow={} | verdict={} | ext(insns={}->{} locals={} simd={} loops={} max_depth={} w_mem={})",
            w_after.branches,
            w_after.mem_ops,
            w_after.int_divs,
            w_after.fp_ops,
            w_after.fp_trans,
            w_after.calls,
            w_after.alloc_ops,
            verdict.as_str(),
            e_before.total_insns,
            e_after.total_insns,
            e_after.local_ops,
            e_after.simd_ops,
            e_after.loop_blocks,
            e_after.max_loop_depth,
            e_after.weighted_mem_ops,
        );
        if work_op_json {
            println!(
                "{{\"verdict\":\"{}\",\"before\":{},\"after\":{},\"extended_before\":{},\"extended_after\":{}}}",
                verdict.as_str(),
                w_before.to_json(),
                w_after.to_json(),
                e_before.to_json(),
                e_after.to_json(),
            );
        }
    }
}
