// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//
// Generic, application-agnostic, LLVM-free bare-metal WebAssembly size & speed
// optimizer (`rattle_wasm_opt`). Every rewrite rule is justified by a machine-checked
// equivalence theorem in `plugins/wasm-backend/specs/src/BytecodeOpt.antt`.

mod codec;
mod ir;
mod passes;
pub mod sab_layout;
mod sections;
pub mod build_op;
pub mod build_op_ext;
pub mod iterate;
pub mod registry;
pub mod spec_ingest;
pub mod cdp_workop;
pub mod platform_workop;
pub mod antt_insights;
pub mod profile;
pub mod ops_snapshot;
pub mod fix_plan;
pub mod mir_facts;
mod work_op;

pub use sab_layout::{append_sab_custom_section, decode_rsab_payload, encode_rsab_payload, pack_slots, parse_manifest, strip_sab_custom_sections, validate_entries, SabDescriptor, SabElemType, SabEntry, SabSlotDecl, SAB_FLAG_ALIAS, SAB_FLAG_ATOMIC, SAB_SECTION_NAME};
pub use registry::{build_registry, check_registry, diff_built_specs};
pub use spec_ingest::{ingest_spec, buildop_specs_summary, cross_engine_css_audit, audit_css_envelope_sources, audit_css_envelope_sources_min_sev, audit_css_envelope_sources_sarif, cross_engine_envelope, conformance_check_generated, css_coverage_matrix, propagate_gecko_shorthand_costs, ingest_spec_file, render_facts_json, to_snake_case, IngestedFact, SpecKind};
pub use build_op_ext::{analyze_python_build_op, analyze_rattle_build_op, analyze_rust_build_op, mask_non_code_keep_newlines};
pub use build_op::{analyze_call_graph, analyze_js_build_op, analyze_project_build_op, analyze_shader_build_op, analyze_wasm_build_op, BuildOpDiagnostic, BuildOpReport, BuildOpSeverity, BuildOpSummary, CallGraphAnalysis};
pub use cdp_workop::{fit_ridge_loocv, parse_json, run_cdp_workop_profile, ws_accept_key, CdpProfileReport, RidgeFit};
pub use platform_workop::{analyze_project_static, analyze_shader_static, PlatformWorkOp, StaticPlatformSinks, StaticProjectWorkOp, StaticShaderWorkOp};
pub use work_op::{analyze_wasm_work_op, analyze_wasm_work_op_extended, analyze_web_static, BrowserWorkOp, StaticWebWorkOp, WasmExtendedStats, WorkOp, WorkOpVerdict};
#[cfg(test)]
mod tests;

use codec::*;
use std::collections::HashMap;
use sections::*;

#[derive(Debug, Clone)]
pub struct OptConfig {
    pub strip_custom: bool,
    pub dedup_types: bool,
    pub coalesce_locals: bool,
    pub bytecode_opt: bool,
    pub const_pool: bool,
    pub compact_dead_locals: bool,
    pub dce_functions: bool,
    /// Only enable when the caller guarantees `i32.add(addr, c)` cannot wrap mod 2^32.
    /// In WebAssembly, `memarg.offset` is unbounded unsigned arithmetic, so folding
    /// `addr + c` into `memarg.offset` is unsound for negative/wrapping counters.
    pub memarg_fold_nowrap: bool,
    /// Opt-in non-exact reciprocal rewrite (`x / c -> x * (1.0 / c)`) for write-once
    /// top-level constant `f32` locals when 100% of reads are `f32.div` divisors.
    /// Exact IEEE-754 normal power-of-two divisors are always rewritten even when false.
    pub allow_f32_recip: bool,
}

impl Default for OptConfig {
    fn default() -> Self {
        Self {
            strip_custom: true,
            dedup_types: true,
            coalesce_locals: true,
            bytecode_opt: true,
            const_pool: true,
            compact_dead_locals: true,
            dce_functions: true,
            memarg_fold_nowrap: false,
            allow_f32_recip: false,
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct OptReport {
    pub input_bytes: usize,
    pub output_bytes: usize,
    pub custom_sections_stripped: usize,
    pub types_deduped: usize,
    pub local_runs_coalesced: usize,
    pub memarg_folds: usize,
    pub set_get_to_tee: usize,
    pub self_copies_removed: usize,
    pub tee_drop_to_set: usize,
    pub const_folds: usize,
    pub identity_elims: usize,
    pub eqz_rewrites: usize,
    pub dead_push_drops: usize,
    pub nops_removed: usize,
    pub consts_pooled: usize,
    pub zero_init_pooled: usize,
    pub dead_locals_removed: usize,
    pub branch_cond_opts: usize,
    pub mul_pow2_to_shl: usize,
    pub dead_tail_insns_removed: usize,
    pub dead_funcs_removed: usize,
    pub dead_types_removed: usize,
    pub const_branch_folds: usize,
    pub simd_memarg_folds: usize,
    pub simd_const_folds: usize,
    pub simd_ident_elims: usize,
    pub simd_sign_opts: usize,
    pub simd_splat_folds: usize,
    pub simd_shuffle_elims: usize,
    pub simd_logic_opts: usize,
    pub cmp_neg_folds: usize,
    pub float_sign_opts: usize,
    pub select_folds: usize,
    pub if_clamps_to_select: usize,
    pub empty_cf_elims: usize,
    pub dead_stores_removed: usize,
    pub self_op_elims: usize,
    pub assoc_folds: usize,
    pub local_props: usize,
    pub cf_folds: usize,
    pub div_pow2_opts: usize,
    pub fdiv_pow2_opts: usize,
    pub fdiv_const_local_opts: usize,
    pub unused_blocks_removed: usize,
    pub locals_renumbered: usize,
    pub renumber_bytes_saved: usize,
    pub intrinsics_lowered: usize,
}

impl OptReport {
    pub fn bytes_saved(&self) -> isize {
        self.input_bytes as isize - self.output_bytes as isize
    }
    pub fn pct_saved(&self) -> f64 {
        if self.input_bytes == 0 {
            0.0
        } else {
            (self.bytes_saved() as f64) * 100.0 / (self.input_bytes as f64)
        }
    }
}

/// Optimizes any WebAssembly binary using the AnTT-proved passes in `BytecodeOpt.antt`.
pub fn optimize_wasm_bytes(input: &[u8], cfg: &OptConfig) -> Result<(Vec<u8>, OptReport), String> {
    if input.len() < 8 || &input[0..8] != b"\x00asm\x01\x00\x00\x00" {
        return Err("invalid WebAssembly magic/version header".into());
    }
    let mut report = OptReport {
        input_bytes: input.len(),
        ..Default::default()
    };

    let mut sections: Vec<(u8, Vec<u8>)> = Vec::new();
    let mut intrinsic_map: HashMap<u32, u8> = HashMap::new();
    let mut i = 8usize;
    while i < input.len() {
        let sid = input[i];
        i += 1;
        let slen = read_uleb32(input, &mut i)? as usize;
        if i + slen > input.len() {
            return Err(err_section_truncated(sid));
        }
        let payload = input[i..i + slen].to_vec();
        i += slen;
        if sid == 0 {
            collect_intrinsics_from_name_section(&payload, &mut intrinsic_map);
            let mut npos = 0usize;
            let is_sab_layout = read_uleb32(&payload, &mut npos)
                .ok()
                .and_then(|nlen| payload.get(npos..npos + nlen as usize))
                .map(|nb| nb == sab_layout::SAB_SECTION_NAME.as_bytes())
                .unwrap_or(false);
            if cfg.strip_custom && !is_sab_layout {
                report.custom_sections_stripped += 1;
                continue;
            }
        }
        if sid == 7 {
            collect_intrinsics_from_export_section(&payload, &mut intrinsic_map);
        }
        sections.push((sid, payload));
    }

    // Pass 1: Deduplicate Type section, immediately remap Sections 2/3/10, and extract param counts
    let mut dedup_remap: Option<Vec<u32>> = None;
    let mut type_param_counts: Vec<u32> = Vec::new();
    for (sid, payload) in &mut sections {
        if *sid == 1 {
            if cfg.dedup_types {
                let (new_payload, remap) = dedup_type_section(payload, &mut report)?;
                *payload = new_payload;
                if report.types_deduped > 0 {
                    dedup_remap = Some(remap);
                }
            }
            type_param_counts = parse_type_param_counts(payload)?;
            break;
        }
    }
    if let Some(remap) = dedup_remap {
        apply_type_remap(&mut sections, &remap)?;
    }

    // Pass 1.25: Lower `__rattle_f32_*` / `__rattle_f64_*` intrinsic calls before DCE
    if cfg.bytecode_opt && !intrinsic_map.is_empty() {
        lower_intrinsics_in_code_section(&mut sections, &intrinsic_map, &mut report)?;
    }

    // Pass 1.5: Whole-module unused-function tree-shaking (DCE) + dead-type compaction
    if cfg.dce_functions {
        dce_unused_functions(&mut sections, &mut report)?;
        if report.dead_funcs_removed > 0 {
            compact_unused_types(&mut sections, &mut report)?;
            for (sid, payload) in &sections {
                if *sid == 1 {
                    type_param_counts = parse_type_param_counts(payload)?;
                    break;
                }
            }
        }
    }
    let type_map: Option<Vec<u32>> = None; // Section 1/2/3/10 already consistent

    // Pass 2: Remap Import/Function sections and optimize Code section
    let mut func_param_counts: Vec<u32> = Vec::new();
    for (sid, payload) in &mut sections {
        match *sid {
            2 => {
                if let Some(ref tm) = type_map {
                    *payload = remap_import_section(payload, tm)?;
                }
            }
            3 => {
                let (new_payload, fparams) =
                    remap_function_section(payload, type_map.as_deref(), &type_param_counts)?;
                *payload = new_payload;
                func_param_counts = fparams;
            }
            10 => {
                *payload = optimize_code_section(
                    payload,
                    cfg,
                    type_map.as_deref(),
                    &func_param_counts,
                    &intrinsic_map,
                    &mut report,
                )?;
            }
            _ => {}
        }
    }

    // Pass 3 (Wave 7–8): Module-level immutable global constant pooling + copy propagation
    if cfg.const_pool {
        pool_module_globals(&mut sections, &mut report)?;
        propagate_immutable_global_copies(&mut sections, &func_param_counts, cfg, &mut report)?;
    }

    let mut out = Vec::with_capacity(input.len());
    out.extend_from_slice(b"\x00asm\x01\x00\x00\x00");
    for (sid, payload) in sections {
        out.push(sid);
        write_uleb32(payload.len() as u32, &mut out);
        out.extend_from_slice(&payload);
    }
    report.output_bytes = out.len();
    Ok((out, report))
}


#[cold]
fn err_section_truncated(sid: u8) -> String {
    format!("section {sid} truncated")
}
