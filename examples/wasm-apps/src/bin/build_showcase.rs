// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

use rattle_wasm_verifier::wasm_opt::{analyze_wasm_work_op_extended, optimize_wasm_bytes, OptConfig};
use std::env;
use std::fs;
use std::path::Path;

fn main() {
    let out_path = env::args()
        .nth(1)
        .unwrap_or_else(|| "../wasm-dom-showcase/web/rattle_dom_showcase.wasm".to_string());
    let raw = rattle_wasm_apps::emit_dom_showcase_module();
    let (bytes, rep) = optimize_wasm_bytes(&raw, &OptConfig::default())
        .expect("rattle_wasm_opt failed on rattle_dom_showcase.wasm");
    if let Some(parent) = Path::new(&out_path).parent() {
        fs::create_dir_all(parent).expect("failed to create output directory");
    }
    fs::write(&out_path, &bytes).expect("failed to write rattle_dom_showcase.wasm");
    println!(
        "Wrote {} ({} -> {} bytes, {:.1}% saved, memarg_folds={}, set_get_tee={})",
        out_path,
        rep.input_bytes,
        rep.output_bytes,
        rep.pct_saved(),
        rep.memarg_folds,
        rep.set_get_to_tee
    );
    if let (Ok((wb, eb)), Ok((wa, ea))) = (
        analyze_wasm_work_op_extended(&raw),
        analyze_wasm_work_op_extended(&bytes),
    ) {
        println!(
            "work_op(static): br={} mem={} idiv={} fp={} fpt={} call={} grow={} | verdict={} | insns={}->{} simd={} loops={} max_depth={}",
            wa.branches,
            wa.mem_ops,
            wa.int_divs,
            wa.fp_ops,
            wa.fp_trans,
            wa.calls,
            wa.alloc_ops,
            wa.compare(&wb).as_str(),
            eb.total_insns,
            ea.total_insns,
            ea.simd_ops,
            ea.loop_blocks,
            ea.max_loop_depth,
        );
    }
}
