// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//
// Standalone, reusable, zero-dependency Rattle WASM bare-metal optimizer
// & full-stack WorkOp analysis CLI (zero Python, zero external crates).
// Usage:
//   rattle_wasm_opt <input.wasm> <output.wasm> [--work-op-json]
//   rattle_wasm_opt --in-place <file.wasm> [--work-op-json]
//   rattle_wasm_opt --analyze-web <index.html> [--json]
//   rattle_wasm_opt --analyze-project <dir_or_file> [--json]
//   rattle_wasm_opt --profile-cdp <index.html> [--port P] [--no-live-probe] [--calibrate-model] [--json <out.json>]
//   rattle_wasm_opt --check-browser-workop <baseline.json> <candidate.json>
//   rattle_wasm_opt --check-platform-workop <baseline.json> <candidate.json>

use rattle_wasm_verifier::wasm_opt::iterate::{build_iterate_plan, parse_baseline_json};
use rattle_wasm_verifier::wasm_opt::sab_layout::{
    append_sab_custom_section, pack_slots, parse_manifest,
};
use rattle_wasm_verifier::wasm_opt::{
    analyze_project_build_op, analyze_project_static, analyze_wasm_work_op_extended,
    analyze_web_static, decode_rsab_payload, optimize_wasm_bytes, run_cdp_workop_profile,
    BrowserWorkOp, OptConfig, PlatformWorkOp, SAB_SECTION_NAME,
};
use std::env;
use std::fs;
use std::path::Path;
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

    // Submode 1b: Recursive zero-execution project scanner (HTML/SVG/CSS/JS/TS/WASM/WGSL/GLSL)
    if args.first().map(|s| s.as_str()) == Some("--analyze-project") {
        let Some(root_path) = args.get(1) else {
            eprintln!("Usage: rattle_wasm_opt --analyze-project <dir_or_file> [--json]");
            process::exit(2);
        };
        let as_json = args.iter().any(|a| a == "--json");
        let proj = analyze_project_static(Path::new(root_path)).unwrap_or_else(|e| {
            eprintln!("Failed to scan {root_path}: {e}");
            process::exit(1);
        });
        if as_json {
            println!("{}", proj.to_json());
        } else {
            let ps = &proj.platform_sinks;
            let sh = &proj.shader;
            println!(
                "static_project_work_op({root_path}): files(html={} css={} js_ts={} wasm={} shader={}) web(nodes={} css_rules={} js_el={} raf={} forced_layout={}) sinks(ts={} c2d={} webgl={} webgpu={} audio={} midi={} worker_atomics={} obs_shadow={} reflow={} net={} storage={} crypto_codec={}) shader(entries={} br={} loops={} tex={} bar={} trans={}) wasm(insns={} br={} mem={} fp={} simd={} loops={})",
                proj.html_files,
                proj.css_files,
                proj.js_ts_files,
                proj.wasm_files,
                sh.shader_files,
                proj.web.html_elements,
                proj.web.css_rules,
                proj.web.js_el_calls,
                proj.web.js_raf_calls,
                proj.web.js_forced_layout_reads,
                ps.ts_type_decls,
                ps.canvas2d_sinks,
                ps.webgl_sinks,
                ps.webgpu_sinks,
                ps.audio_sinks,
                ps.midi_sinks,
                ps.worker_and_atomics_sinks,
                ps.observer_and_shadow_sinks,
                ps.reflow_getter_sinks,
                ps.net_and_stream_sinks,
                ps.storage_and_idb_sinks,
                ps.crypto_and_codec_sinks,
                sh.entry_points,
                sh.branches,
                sh.loops,
                sh.texture_ops,
                sh.barrier_ops,
                sh.transcendental_ops,
                proj.wasm_ext.total_insns,
                proj.wasm_op.branches,
                proj.wasm_op.mem_ops,
                proj.wasm_op.fp_ops,
                proj.wasm_ext.simd_ops,
                proj.wasm_ext.loop_blocks,
            );
        }
        return;
    }

    // Submode 1c: BuildOp structural defect & remediation analyzer (deep loops, Tarjan SCC recursion, unbounded loops)
    if args.first().map(|s| s.as_str()) == Some("--registry-check") {
        let dir = match args.get(1) {
            Some(d) => d,
            None => {
                eprintln!("Usage: rattle_wasm_opt --registry-check <buildop-registry-dir>");
                std::process::exit(2);
            }
        };
        match rattle_wasm_verifier::wasm_opt::check_registry(std::path::Path::new(dir)) {
            Ok((packs, facts, rules)) => {
                println!("registry-check: OK (packs={packs}, facts={facts}, rules={rules})");
                return;
            }
            Err(e) => {
                eprintln!("registry-check: FAIL: {e}");
                std::process::exit(1);
            }
        }
    }
    if args.first().map(|s| s.as_str()) == Some("--registry-build") {
        let dir = match args.get(1) {
            Some(d) => d.clone(),
            None => {
                eprintln!("Usage: rattle_wasm_opt --registry-build <dir> [--profile <name>] [--out <file>]");
                std::process::exit(2);
            }
        };
        let mut profile: Option<&str> = None;
        let mut out: Option<&str> = None;
        let mut i = 2usize;
        while i < args.len() {
            match args[i].as_str() {
                "--profile" => {
                    profile = args.get(i + 1).map(String::as_str);
                    i += 2;
                }
                "--out" => {
                    out = args.get(i + 1).map(String::as_str);
                    i += 2;
                }
                _ => i += 1,
            }
        }
        match rattle_wasm_verifier::wasm_opt::build_registry(
            std::path::Path::new(&dir),
            profile,
            out.map(std::path::Path::new),
        ) {
            Ok(written) => {
                for (name, path) in written {
                    println!("built {name}: {}", path.display());
                }
                return;
            }
            Err(e) => {
                eprintln!("registry-build: FAIL: {e}");
                std::process::exit(1);
            }
        }
    }
    if args.first().map(|s| s.as_str()) == Some("--gecko-shorthands-propagate") {
        let (Some(sh_p), Some(gl_p)) = (args.get(1), args.get(2)) else {
            eprintln!("Usage: rattle_wasm_opt --gecko-shorthands-propagate <shorthands.toml> <gecko_longhands.spec.json> [--out <file>]");
            std::process::exit(2);
        };
        let mut out_path: Option<&str> = None;
        let mut i = 3usize;
        while i < args.len() {
            match args[i].as_str() {
                "--out" => {
                    out_path = args.get(i + 1).map(String::as_str);
                    i += 2;
                }
                _ => i += 1,
            }
        }
        let sh_txt = match std::fs::read_to_string(sh_p) { Ok(v) => v, Err(e) => { eprintln!("read {sh_p}: {e}"); std::process::exit(2); } };
        let gl_txt = match std::fs::read_to_string(gl_p) { Ok(v) => v, Err(e) => { eprintln!("read {gl_p}: {e}"); std::process::exit(2); } };
        match rattle_wasm_verifier::wasm_opt::propagate_gecko_shorthand_costs(&sh_txt, &gl_txt) {
            Ok((total, propagated, json)) => {
                if let Some(op) = out_path {
                    if let Err(e) = std::fs::write(op, &json) {
                        eprintln!("write {op}: {e}");
                        std::process::exit(1);
                    }
                    println!("gecko-shorthands-propagate: total={total} propagated={propagated} -> {op}");
                } else {
                    print!("{json}");
                }
                return;
            }
            Err(e) => {
                eprintln!("gecko-shorthands-propagate: FAIL: {e}");
                std::process::exit(1);
            }
        }
    }
    if args.first().map(|s| s.as_str()) == Some("--specs-summary") {
        let Some(dir_p) = args.get(1) else {
            eprintln!("Usage: rattle_wasm_opt --specs-summary <generated_dir> [--out <file>]");
            std::process::exit(2);
        };
        let mut out_path: Option<&str> = None;
        let mut i = 2usize;
        while i < args.len() {
            match args[i].as_str() {
                "--out" => {
                    out_path = args.get(i + 1).map(String::as_str);
                    i += 2;
                }
                _ => i += 1,
            }
        }
        let rd = match std::fs::read_dir(dir_p) {
            Ok(v) => v,
            Err(e) => { eprintln!("read_dir {dir_p}: {e}"); std::process::exit(2); }
        };
        let mut loaded: Vec<(String, String)> = Vec::new();
        for ent in rd.flatten() {
            let fname = ent.file_name().to_string_lossy().into_owned();
            if !fname.ends_with(".spec.json") { continue; }
            if let Ok(txt) = std::fs::read_to_string(ent.path()) {
                loaded.push((fname, txt));
            }
        }
        loaded.sort_by(|a, b| a.0.cmp(&b.0));
        let refs: Vec<(&str, &str)> = loaded.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let (specs_n, facts_n, json) = rattle_wasm_verifier::wasm_opt::buildop_specs_summary(&refs);
        if let Some(op) = out_path {
            if let Err(e) = std::fs::write(op, &json) {
                eprintln!("write {op}: {e}");
                std::process::exit(1);
            }
            println!("specs-summary: specs={specs_n} facts={facts_n} -> {op}");
        } else {
            print!("{json}");
        }
        return;
    }
    if args.first().map(|s| s.as_str()) == Some("--conformance-check") {
        let Some(dir_p) = args.get(1) else {
            eprintln!("Usage: rattle_wasm_opt --conformance-check <generated_dir>");
            std::process::exit(2);
        };
        let base = std::path::Path::new(dir_p);
        let rd_file = |name: &str| -> String {
            let fp = base.join(name);
            match std::fs::read_to_string(&fp) {
                Ok(v) => v,
                Err(e) => { eprintln!("read {}: {e}", fp.display()); std::process::exit(2); }
            }
        };
        let s_txt = rd_file("specs-summary.json");
        let a_txt = rd_file("cross-engine-invalidation-audit.json");
        let e_txt = rd_file("cross-engine-envelope.json");
        let m_txt = rd_file("css-coverage-matrix.json");
        match rattle_wasm_verifier::wasm_opt::conformance_check_generated(&s_txt, &a_txt, &e_txt, &m_txt) {
            Ok(msg) => {
                println!("{msg}");
                return;
            }
            Err(e) => {
                eprintln!("conformance-check: FAIL: {e}");
                std::process::exit(1);
            }
        }
    }
    if args.first().map(|s| s.as_str()) == Some("--css-coverage-matrix") {
        let (Some(b_p), Some(gl_p), Some(gs_p), Some(wk_p), Some(wr_p)) =
            (args.get(1), args.get(2), args.get(3), args.get(4), args.get(5))
        else {
            eprintln!("Usage: rattle_wasm_opt --css-coverage-matrix <blink.json> <gecko_longhands.json> <gecko_shorthands.json> <webkit.json> <webref.json> [--out <file>]");
            std::process::exit(2);
        };
        let mut out_path: Option<&str> = None;
        let mut i = 6usize;
        while i < args.len() {
            match args[i].as_str() {
                "--out" => {
                    out_path = args.get(i + 1).map(String::as_str);
                    i += 2;
                }
                _ => i += 1,
            }
        }
        let b_txt = match std::fs::read_to_string(b_p) { Ok(v) => v, Err(e) => { eprintln!("read {b_p}: {e}"); std::process::exit(2); } };
        let gl_txt = match std::fs::read_to_string(gl_p) { Ok(v) => v, Err(e) => { eprintln!("read {gl_p}: {e}"); std::process::exit(2); } };
        let gs_txt = match std::fs::read_to_string(gs_p) { Ok(v) => v, Err(e) => { eprintln!("read {gs_p}: {e}"); std::process::exit(2); } };
        let wk_txt = match std::fs::read_to_string(wk_p) { Ok(v) => v, Err(e) => { eprintln!("read {wk_p}: {e}"); std::process::exit(2); } };
        let wr_txt = match std::fs::read_to_string(wr_p) { Ok(v) => v, Err(e) => { eprintln!("read {wr_p}: {e}"); std::process::exit(2); } };
        let (union, three, json) =
            rattle_wasm_verifier::wasm_opt::css_coverage_matrix(&b_txt, &gl_txt, &gs_txt, &wk_txt, &wr_txt);
        if let Some(op) = out_path {
            if let Err(e) = std::fs::write(op, &json) {
                eprintln!("write {op}: {e}");
                std::process::exit(1);
            }
            println!("css-coverage-matrix: union={union} all_three_engines={three} -> {op}");
        } else {
            print!("{json}");
        }
        return;
    }
    if args.first().map(|s| s.as_str()) == Some("--css-envelope-audit") {
        let (Some(src_p), Some(env_p)) = (args.get(1), args.get(2)) else {
            eprintln!("Usage: rattle_wasm_opt --css-envelope-audit <file_or_dir> <cross-engine-envelope.json> [--out <file>] [--min-severity low|medium|high] [--sarif] [--fail-on-hit]");
            std::process::exit(2);
        };
        let mut out_path: Option<&str> = None;
        let mut min_sev: &str = "low";
        let mut sarif = false;
        let mut fail_on_hit = false;
        let mut i = 3usize;
        while i < args.len() {
            match args[i].as_str() {
                "--out" => {
                    out_path = args.get(i + 1).map(String::as_str);
                    i += 2;
                }
                "--min-severity" => {
                    if let Some(v) = args.get(i + 1) { min_sev = v.as_str(); }
                    i += 2;
                }
                "--sarif" => {
                    sarif = true;
                    i += 1;
                }
                "--fail-on-hit" => {
                    fail_on_hit = true;
                    i += 1;
                }
                _ => i += 1,
            }
        }
        let env_txt = match std::fs::read_to_string(env_p) {
            Ok(v) => v,
            Err(e) => { eprintln!("read {env_p}: {e}"); std::process::exit(2); }
        };
        let path = std::path::Path::new(src_p);
        let mut loaded: Vec<(String, String)> = Vec::new();
        if path.is_file() {
            if let Ok(txt) = std::fs::read_to_string(path) {
                loaded.push((src_p.to_owned(), txt));
            }
        } else if path.is_dir() {
            let mut stack = vec![path.to_path_buf()];
            while let Some(dir) = stack.pop() {
                if let Ok(rd) = std::fs::read_dir(&dir) {
                    for ent in rd.flatten() {
                        let fp = ent.path();
                        let name = ent.file_name().to_string_lossy().into_owned();
                        if fp.is_dir() {
                            if !matches!(name.as_str(), ".git" | "target" | "node_modules" | "__pycache__") {
                                stack.push(fp);
                            }
                        } else if fp.is_file()
                            && (name.ends_with(".html")
                                || name.ends_with(".css")
                                || name.ends_with(".js")
                                || name.ends_with(".mjs")
                                || name.ends_with(".ts"))
                        {
                            let rel = fp
                                .strip_prefix(path)
                                .map(|r| r.to_string_lossy().replace('\\', "/"))
                                .unwrap_or(name);
                            if let Ok(txt) = std::fs::read_to_string(&fp) {
                                loaded.push((rel, txt));
                            }
                        }
                    }
                }
            }
        } else {
            eprintln!("path not found: {src_p}");
            std::process::exit(2);
        }
        loaded.sort_by(|a, b| a.0.cmp(&b.0));
        let refs: Vec<(&str, &str)> = loaded.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let (scanned, hits, json) = if sarif {
            rattle_wasm_verifier::wasm_opt::audit_css_envelope_sources_sarif(&refs, &env_txt, min_sev)
        } else {
            rattle_wasm_verifier::wasm_opt::audit_css_envelope_sources_min_sev(&refs, &env_txt, min_sev)
        };
        if let Some(op) = out_path {
            if let Err(e) = std::fs::write(op, &json) {
                eprintln!("write {op}: {e}");
                std::process::exit(1);
            }
            println!("css-envelope-audit: files={scanned} hits={hits} -> {op}");
        } else {
            print!("{json}");
        }
        if fail_on_hit && hits > 0 {
            std::process::exit(1);
        }
        return;
    }
    if args.first().map(|s| s.as_str()) == Some("--css-envelope") {
        let (Some(blink_p), Some(gl_p), Some(gs_p)) = (args.get(1), args.get(2), args.get(3)) else {
            eprintln!("Usage: rattle_wasm_opt --css-envelope <blink.json> <gecko_longhands.json> <gecko_shorthands.json> [--out <file>]");
            std::process::exit(2);
        };
        let mut out_path: Option<&str> = None;
        let mut i = 4usize;
        while i < args.len() {
            match args[i].as_str() {
                "--out" => {
                    out_path = args.get(i + 1).map(String::as_str);
                    i += 2;
                }
                _ => i += 1,
            }
        }
        let b_txt = match std::fs::read_to_string(blink_p) { Ok(v) => v, Err(e) => { eprintln!("read {blink_p}: {e}"); std::process::exit(2); } };
        let gl_txt = match std::fs::read_to_string(gl_p) { Ok(v) => v, Err(e) => { eprintln!("read {gl_p}: {e}"); std::process::exit(2); } };
        let gs_txt = match std::fs::read_to_string(gs_p) { Ok(v) => v, Err(e) => { eprintln!("read {gs_p}: {e}"); std::process::exit(2); } };
        match rattle_wasm_verifier::wasm_opt::cross_engine_envelope(&b_txt, &gl_txt, &gs_txt) {
            Ok((total, b_str, g_str, json)) => {
                if let Some(op) = out_path {
                    if let Err(e) = std::fs::write(op, &json) {
                        eprintln!("write {op}: {e}");
                        std::process::exit(1);
                    }
                    println!("css-envelope: union={total} blink_stricter={b_str} gecko_stricter={g_str} -> {op}");
                } else {
                    print!("{json}");
                }
                return;
            }
            Err(e) => {
                eprintln!("css-envelope: FAIL: {e}");
                std::process::exit(1);
            }
        }
    }
    if args.first().map(|s| s.as_str()) == Some("--css-cross-engine-audit") {
        let (Some(blink_p), Some(gl_p), Some(gs_p)) = (args.get(1), args.get(2), args.get(3)) else {
            eprintln!("Usage: rattle_wasm_opt --css-cross-engine-audit <blink.json> <gecko_longhands.json> <gecko_shorthands.json> [--out <file>]");
            std::process::exit(2);
        };
        let mut out_path: Option<&str> = None;
        let mut i = 4usize;
        while i < args.len() {
            match args[i].as_str() {
                "--out" => {
                    out_path = args.get(i + 1).map(String::as_str);
                    i += 2;
                }
                _ => i += 1,
            }
        }
        let b_txt = match std::fs::read_to_string(blink_p) { Ok(v) => v, Err(e) => { eprintln!("read {blink_p}: {e}"); std::process::exit(2); } };
        let gl_txt = match std::fs::read_to_string(gl_p) { Ok(v) => v, Err(e) => { eprintln!("read {gl_p}: {e}"); std::process::exit(2); } };
        let gs_txt = match std::fs::read_to_string(gs_p) { Ok(v) => v, Err(e) => { eprintln!("read {gs_p}: {e}"); std::process::exit(2); } };
        match rattle_wasm_verifier::wasm_opt::cross_engine_css_audit(&b_txt, &gl_txt, &gs_txt) {
            Ok((shared, agree, disagree, json)) => {
                if let Some(op) = out_path {
                    if let Err(e) = std::fs::write(op, json.as_bytes()) {
                        eprintln!("write {op}: {e}");
                        std::process::exit(2);
                    }
                    println!("cross-engine-audit: shared={shared} agree={agree} disagree={disagree} -> {op}");
                } else {
                    print!("{json}");
                }
                return;
            }
            Err(e) => {
                eprintln!("cross-engine-audit: FAIL: {e}");
                std::process::exit(2);
            }
        }
    }
    if args.first().map(|s| s.as_str()) == Some("--ingest-spec") {
        let (Some(kind_s), Some(in_path)) = (args.get(1), args.get(2)) else {
            eprintln!("Usage: rattle_wasm_opt --ingest-spec <idl|css-json5|pdl|at-rule-names|webref-css|webkit-css|gecko-stylo-toml|gecko-descriptor-toml|mdn-units> <path> [--out <file>]");
            std::process::exit(2);
        };
        let mut out_path: Option<&str> = None;
        let mut i = 3usize;
        while i < args.len() {
            match args[i].as_str() {
                "--out" => {
                    out_path = args.get(i + 1).map(String::as_str);
                    i += 2;
                }
                _ => i += 1,
            }
        }
        let kind = match rattle_wasm_verifier::wasm_opt::SpecKind::parse(kind_s) {
            Ok(k) => k,
            Err(e) => {
                eprintln!("ingest-spec: FAIL: {e}");
                std::process::exit(2);
            }
        };
        match rattle_wasm_verifier::wasm_opt::ingest_spec_file(kind, std::path::Path::new(in_path)) {
            Ok((count, json)) => {
                if let Some(op) = out_path {
                    let target = std::path::Path::new(&op);
                    if let Some(parent) = target.parent() {
                        if !parent.as_os_str().is_empty() {
                            if let Err(e) = std::fs::create_dir_all(parent) {
                                eprintln!("ingest-spec: FAIL create_dir_all: {e}");
                                std::process::exit(1);
                            }
                        }
                    }
                    if let Err(e) = std::fs::write(target, json) {
                        eprintln!("ingest-spec: FAIL write: {e}");
                        std::process::exit(1);
                    }
                    println!("ingested {}: {in_path} -> {op} ({count} facts)", kind.as_str());
                } else {
                    print!("{json}");
                }
                return;
            }
            Err(e) => {
                eprintln!("ingest-spec: FAIL: {e}");
                std::process::exit(1);
            }
        }
    }
    if args.first().map(|s| s.as_str()) == Some("--registry-diff") {
        let (old_p, new_p) = match (args.get(1), args.get(2)) {
            (Some(a), Some(b)) => (a, b),
            _ => {
                eprintln!("Usage: rattle_wasm_opt --registry-diff <old.spec.json> <new.spec.json> [--fail-on-diff|--fail-on-breaking]");
                std::process::exit(2);
            }
        };
        let fail_on_diff = args.iter().skip(3).any(|s| s == "--fail-on-diff");
        let fail_on_breaking = args.iter().skip(3).any(|s| s == "--fail-on-breaking");
        let old_s = match std::fs::read_to_string(old_p) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("read {old_p}: {e}");
                std::process::exit(1);
            }
        };
        let new_s = match std::fs::read_to_string(new_p) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("read {new_p}: {e}");
                std::process::exit(1);
            }
        };
        match rattle_wasm_verifier::wasm_opt::diff_built_specs(&old_s, &new_s) {
            Ok(d) => {
                print!("{d}");
                if fail_on_breaking && d.contains("\"recommended_bump\":\"major\"") {
                    std::process::exit(1);
                }
                if fail_on_diff && !d.contains("\"recommended_bump\":\"none\"") {
                    std::process::exit(1);
                }
                return;
            }
            Err(e) => {
                eprintln!("registry-diff: FAIL: {e}");
                std::process::exit(1);
            }
        }
    }
    if args.first().map(|s| s.as_str()) == Some("--mir-facts") {
        if args.len() < 2 {
            eprintln!("Usage: rattle_wasm_opt --mir-facts <file.mir> [--out <facts.json>] [--top <N>] [--json]");
            process::exit(2);
        }
        let target = &args[1];
        let mut out_path: Option<&str> = None;
        let mut as_json = false;
        let mut top = 15usize;
        let mut i = 2usize;
        while i < args.len() {
            match args[i].as_str() {
                "--json" => as_json = true,
                "--out" if i + 1 < args.len() => {
                    out_path = Some(args[i + 1].as_str());
                    i += 1;
                }
                "--top" if i + 1 < args.len() => {
                    top = args[i + 1].parse::<usize>().unwrap_or(15);
                    i += 1;
                }
                other => {
                    eprintln!("Unknown --mir-facts flag: {other}");
                    process::exit(2);
                }
            }
            i += 1;
        }
        match rattle_wasm_verifier::wasm_opt::mir_facts::analyze_mir_file(std::path::Path::new(target)) {
            Ok(report) => {
                if let Some(p) = out_path {
                    if let Err(e) = std::fs::write(p, report.to_json()) {
                        eprintln!("Failed to write mir-facts {p}: {e}");
                        process::exit(1);
                    }
                }
                if as_json {
                    println!("{}", report.to_json());
                } else {
                    print!("{}", report.format_text(top));
                }
                return;
            }
            Err(e) => {
                eprintln!("mir-facts failed: {e}");
                process::exit(1);
            }
        }
    }

    if args.first().map(|s| s.as_str()) == Some("--apply-fix-plan") {
        if args.len() < 2 {
            eprintln!("Usage: rattle_wasm_opt --apply-fix-plan <plan.json> [--allow-rustc-gated] [--write] [--verify-cargo <dir>] [--verify-cmd <cmd>] [--json]");
            process::exit(2);
        }
        let plan_path = &args[1];
        let mut allow_rustc_gated = false;
        let mut write = false;
        let mut as_json = false;
        let mut verify_cargo_dir: Option<&str> = None;
        let mut verify_cmd: Option<&str> = None;
        let mut i = 2usize;
        while i < args.len() {
            match args[i].as_str() {
                "--allow-rustc-gated" => allow_rustc_gated = true,
                "--write" => write = true,
                "--json" => as_json = true,
                "--verify-cargo" if i + 1 < args.len() => {
                    verify_cargo_dir = Some(args[i + 1].as_str());
                    i += 1;
                }
                "--verify-cmd" if i + 1 < args.len() => {
                    verify_cmd = Some(args[i + 1].as_str());
                    i += 1;
                }
                other => {
                    eprintln!("Unknown --apply-fix-plan flag: {other}");
                    process::exit(2);
                }
            }
            i += 1;
        }
        let raw = match std::fs::read_to_string(plan_path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("Failed to read fix plan {plan_path}: {e}");
                process::exit(1);
            }
        };
        let plan = match rattle_wasm_verifier::wasm_opt::fix_plan::parse_fix_plan_json(&raw) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("Invalid fix plan {plan_path}: {e}");
                process::exit(1);
            }
        };
        let opts = rattle_wasm_verifier::wasm_opt::fix_plan::ApplyOptions {
            allow_rustc_gated,
            write,
            verify_cargo_dir: verify_cargo_dir.map(|s| s.to_string()),
            verify_cmd: verify_cmd.map(|s| s.to_string()),
        };
        match rattle_wasm_verifier::wasm_opt::fix_plan::apply_fix_plan(&plan, &opts) {
            Ok(rep) => {
                if as_json {
                    println!("{}", rep.to_json());
                } else {
                    print!("{}", rep.format_text());
                }
                if rep.rolled_back {
                    process::exit(1);
                }
                return;
            }
            Err(e) => {
                eprintln!("apply-fix-plan failed: {e}");
                process::exit(1);
            }
        }
    }

    if args.first().map(|s| s.as_str()) == Some("--fix-plan") {
        if args.len() < 2 {
            eprintln!("Usage: rattle_wasm_opt --fix-plan <dir_or_file> [--out <plan.json>] [--json]");
            process::exit(2);
        }
        let target = &args[1];
        let mut out_path: Option<&str> = None;
        let mut as_json = false;
        let mut i = 2usize;
        while i < args.len() {
            match args[i].as_str() {
                "--json" => as_json = true,
                "--out" if i + 1 < args.len() => {
                    out_path = Some(args[i + 1].as_str());
                    i += 1;
                }
                other => {
                    eprintln!("Unknown --fix-plan flag: {other}");
                    process::exit(2);
                }
            }
            i += 1;
        }
        match rattle_wasm_verifier::wasm_opt::fix_plan::generate_fix_plan(std::path::Path::new(target)) {
            Ok(plan) => {
                if let Some(p) = out_path {
                    if let Err(e) = std::fs::write(p, plan.to_json()) {
                        eprintln!("Failed to write fix plan {p}: {e}");
                        process::exit(1);
                    }
                }
                if as_json {
                    println!("{}", plan.to_json());
                } else {
                    print!("{}", plan.format_text());
                }
                return;
            }
            Err(e) => {
                eprintln!("fix-plan failed: {e}");
                process::exit(1);
            }
        }
    }

    if args.first().map(|s| s.as_str()) == Some("--ops-snapshot") {
        if args.len() < 2 {
            eprintln!("Usage: rattle_wasm_opt --ops-snapshot <dir_or_file> [--out <snapshot.json>] [--json]");
            process::exit(2);
        }
        let target = &args[1];
        let mut out_path: Option<&str> = None;
        let mut as_json = false;
        let mut i = 2usize;
        while i < args.len() {
            match args[i].as_str() {
                "--json" => as_json = true,
                "--out" if i + 1 < args.len() => {
                    out_path = Some(args[i + 1].as_str());
                    i += 1;
                }
                other => {
                    eprintln!("Unknown --ops-snapshot flag: {other}");
                    process::exit(2);
                }
            }
            i += 1;
        }
        match rattle_wasm_verifier::wasm_opt::ops_snapshot::capture_ops_snapshot(std::path::Path::new(target)) {
            Ok(snap) => {
                if let Some(p) = out_path {
                    let json = snap.to_json();
                    if let Err(e) = std::fs::write(p, json) {
                        eprintln!("Failed to write snapshot {p}: {e}");
                        process::exit(1);
                    }
                    if as_json {
                        println!("{}", snap.to_json());
                    } else {
                        print!("{}", snap.format_text());
                    }
                } else if as_json {
                    println!("{}", snap.to_json());
                } else {
                    print!("{}", snap.format_text());
                }
                return;
            }
            Err(e) => {
                eprintln!("ops-snapshot failed: {e}");
                process::exit(1);
            }
        }
    }

    if args.first().map(|s| s.as_str()) == Some("--ops-diff") {
        if args.len() < 3 {
            eprintln!("Usage: rattle_wasm_opt --ops-diff <baseline.json> <candidate.json> [--fail-on-regression] [--json]");
            process::exit(2);
        }
        let base_path = &args[1];
        let cand_path = &args[2];
        let mut as_json = false;
        let mut fail_on_regression = false;
        for a in args.iter().skip(3) {
            match a.as_str() {
                "--json" => as_json = true,
                "--fail-on-regression" => fail_on_regression = true,
                other => {
                    eprintln!("Unknown --ops-diff flag: {other}");
                    process::exit(2);
                }
            }
        }
        let base_raw = match std::fs::read_to_string(base_path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("Failed to read baseline {base_path}: {e}");
                process::exit(1);
            }
        };
        let cand_raw = match std::fs::read_to_string(cand_path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("Failed to read candidate {cand_path}: {e}");
                process::exit(1);
            }
        };
        let base = match rattle_wasm_verifier::wasm_opt::ops_snapshot::parse_ops_snapshot_json(&base_raw) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("Invalid baseline snapshot {base_path}: {e}");
                process::exit(1);
            }
        };
        let cand = match rattle_wasm_verifier::wasm_opt::ops_snapshot::parse_ops_snapshot_json(&cand_raw) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("Invalid candidate snapshot {cand_path}: {e}");
                process::exit(1);
            }
        };
        let diff = rattle_wasm_verifier::wasm_opt::ops_snapshot::diff_ops_snapshots(&base, &cand);
        if as_json {
            println!("{}", diff.to_json());
        } else {
            print!("{}", diff.format_text());
        }
        if fail_on_regression && diff.regressed {
            process::exit(1);
        }
        return;
    }

    if args.first().map(|s| s.as_str()) == Some("--profile-wasm") {
        let Some(wasm_path) = args.get(1) else {
            eprintln!("Usage: rattle_wasm_opt --profile-wasm <file.wasm> [--json]");
            process::exit(2);
        };
        let as_json = args.iter().skip(2).any(|a| a == "--json");
        let bytes = fs::read(wasm_path).unwrap_or_else(|e| {
            eprintln!("Failed to read {wasm_path}: {e}");
            process::exit(1);
        });
        match rattle_wasm_verifier::wasm_opt::profile::profile_wasm_bytes(&bytes) {
            Ok(report) => {
                if as_json {
                    println!("{}", report.to_json());
                } else {
                    print!("{}", report.format_text(wasm_path));
                }
                return;
            }
            Err(e) => {
                eprintln!("profile-wasm error: {e}");
                process::exit(1);
            }
        }
    }
    if args.first().map(|s| s.as_str()) == Some("--antt-insights") {
        if args.len() < 2 {
            eprintln!("Usage: rattle_wasm_opt --antt-insights <dir_or_file> [--json]");
            std::process::exit(2);
        }
        let target = std::path::Path::new(&args[1]);
        let as_json = args.iter().skip(2).any(|a| a == "--json");
        match rattle_wasm_verifier::wasm_opt::antt_insights::analyze_antt_path(target) {
            Ok(report) => {
                if as_json {
                    println!("{}", report.to_json());
                } else {
                    print!("{}", report.format_text());
                }
                return;
            }
            Err(e) => {
                eprintln!("antt-insights error: {e}");
                std::process::exit(1);
            }
        }
    }
    if args.first().map(|s| s.as_str()) == Some("--iterate") {
        let Some(root_path) = args.get(1) else {
            eprintln!("Usage: rattle_wasm_opt --iterate <dir_or_file> [--baseline <prev.json>] [--save-state <out.json>] [--top <N>] [--fail-on-regression] [--json]");
            process::exit(2);
        };
        let mut baseline_path: Option<&str> = None;
        let mut save_state_path: Option<&str> = None;
        let mut top_n: usize = 8;
        let mut as_json = false;
        let mut fail_on_regression = false;
        let mut i = 2usize;
        while i < args.len() {
            match args[i].as_str() {
                "--json" => as_json = true,
                "--fail-on-regression" => fail_on_regression = true,
                "--baseline" if i + 1 < args.len() => {
                    baseline_path = Some(args[i + 1].as_str());
                    i += 1;
                }
                "--save-state" if i + 1 < args.len() => {
                    save_state_path = Some(args[i + 1].as_str());
                    i += 1;
                }
                "--top" if i + 1 < args.len() => {
                    top_n = args[i + 1].parse::<usize>().unwrap_or(8).max(1);
                    i += 1;
                }
                other => {
                    eprintln!("Unknown --iterate flag: {other}");
                    process::exit(2);
                }
            }
            i += 1;
        }
        let baseline = if let Some(bp) = baseline_path {
            let raw = fs::read_to_string(bp).unwrap_or_else(|e| {
                eprintln!("Failed to read baseline {bp}: {e}");
                process::exit(1);
            });
            Some(parse_baseline_json(&raw).unwrap_or_else(|e| {
                eprintln!("Invalid baseline JSON {bp}: {e}");
                process::exit(1);
            }))
        } else {
            None
        };
        let rep = analyze_project_build_op(Path::new(root_path)).unwrap_or_else(|e| {
            eprintln!("Iterate BuildOp analysis failed on {root_path}: {e}");
            process::exit(1);
        });
        let plan = build_iterate_plan(&rep, baseline.as_ref(), top_n);
        let json = plan.to_json();
        if let Some(sp) = save_state_path {
            fs::write(sp, &json).unwrap_or_else(|e| {
                eprintln!("Failed to save iterate state {sp}: {e}");
                process::exit(1);
            });
        }
        if as_json {
            println!("{json}");
        } else {
            print!("{}", plan.render_text(&rep, root_path));
        }
        if fail_on_regression && plan.has_baseline && plan.regressed {
            process::exit(1);
        }
        return;
    }
    if args.first().map(|s| s.as_str()) == Some("--buildop") {
        let Some(root_path) = args.get(1) else {
            eprintln!("Usage: rattle_wasm_opt --buildop <dir_or_file> [--json] | --antt-insights <dir_or_file> [--json] | --iterate <dir_or_file> [--baseline <prev.json>] [--save-state <out.json>] [--top <N>] [--fail-on-regression] [--json]");
            process::exit(2);
        };
        let as_json = args.iter().any(|a| a == "--json");
        let rep = analyze_project_build_op(Path::new(root_path)).unwrap_or_else(|e| {
            eprintln!("BuildOp analysis failed on {root_path}: {e}");
            process::exit(1);
        });
        if as_json {
            println!("{}", rep.to_json());
        } else {
            let s = &rep.summary;
            println!(
                "build_op({root_path}): files(wasm={} js_ts={} html={} shader={}) wasm(fns={} max_loop_depth={} ge16={} max_call_depth={} direct_rec={} mutual_scc={} unbounded={} mem_grow_loop={} call_ind_loop={} idiv_loop={}) js(fns={} max_loop_depth={} direct_rec={} mutual_scc={} unbounded={} raf={} reflow_loop={} dom_alloc_loop={}) shader(unbounded={} barrier_br={}) diags(err={} warn={} info={})",
                s.wasm_files,
                s.js_ts_files,
                s.html_files,
                s.shader_files,
                s.wasm_funcs,
                s.wasm_max_loop_depth,
                s.wasm_loops_depth_ge_16,
                s.wasm_max_call_depth,
                s.wasm_direct_recursion,
                s.wasm_mutual_recursion_sccs,
                s.wasm_unbounded_loops,
                s.wasm_mem_grow_in_loops,
                s.wasm_indirect_calls_in_loops,
                s.wasm_int_divs_in_loops,
                s.js_funcs,
                s.js_max_loop_depth,
                s.js_direct_recursion,
                s.js_mutual_recursion_sccs,
                s.js_unbounded_loops,
                s.js_raf_violations,
                s.js_reflow_in_loops,
                s.js_dom_alloc_in_loops,
                s.shader_unbounded_loops,
                s.shader_barrier_in_branch,
                s.errors,
                s.warnings,
                s.infos,
            );
            for d in &rep.diagnostics {
                println!(
                    "  [{}] {} @ {} ({}) -> REMEDIATE: {}",
                    d.severity.as_str(),
                    d.code,
                    d.target,
                    d.measured,
                    d.remediation
                );
            }
        }
        if rep.summary.errors > 0 {
            process::exit(1);
        }
        return;
    }

    // Submode 1d: Read-only RSAB v1 custom-section verifier (harvested from Maestro Piano Tuner CI)
    if args.first().map(|s| s.as_str()) == Some("--verify-rsab") {
        let Some(wasm_path) = args.get(1) else {
            eprintln!("Usage: rattle_wasm_opt --verify-rsab <file.wasm>");
            process::exit(2);
        };
        let bytes = fs::read(wasm_path).unwrap_or_else(|e| {
            eprintln!("Failed to read {wasm_path}: {e}");
            process::exit(1);
        });
        if bytes.len() < 8 || &bytes[0..8] != b"\x00asm\x01\x00\x00\x00" {
            eprintln!("Invalid WASM header in {wasm_path}");
            process::exit(1);
        }
        let mut i = 8usize;
        let mut found = 0usize;
        let mut decoded_slots = 0usize;
        let mut decoded_total = 0u32;
        while i < bytes.len() {
            let sid = bytes[i];
            i += 1;
            let mut slen = 0u32;
            let mut sh = 0u32;
            while i < bytes.len() && sh < 35 {
                let b = bytes[i];
                i += 1;
                slen |= ((b & 0x7F) as u32) << sh;
                if (b & 0x80) == 0 {
                    break;
                }
                sh += 7;
            }
            let slen = slen as usize;
            if slen > bytes.len().saturating_sub(i) {
                eprintln!("Truncated section in {wasm_path}");
                process::exit(1);
            }
            let sec = &bytes[i..i + slen];
            if sid == 0 {
                let mut p = 0usize;
                let mut nlen = 0u32;
                let mut nsh = 0u32;
                while p < sec.len() && nsh < 35 {
                    let b = sec[p];
                    p += 1;
                    nlen |= ((b & 0x7F) as u32) << nsh;
                    if (b & 0x80) == 0 {
                        break;
                    }
                    nsh += 7;
                }
                let nlen = nlen as usize;
                if nlen <= sec.len().saturating_sub(p)
                    && &sec[p..p + nlen] == SAB_SECTION_NAME.as_bytes()
                {
                    found += 1;
                    let payload = &sec[p + nlen..];
                    match decode_rsab_payload(payload, None) {
                        Ok(slots) => {
                            decoded_slots = slots.len();
                            decoded_total = slots
                                .iter()
                                .map(|sl| sl.byte_offset.saturating_add(sl.len.saturating_mul(sl.elem_type.byte_size())))
                                .max()
                                .unwrap_or(0);
                        }
                        Err(e) => {
                            eprintln!("RSAB v1 validation failed in {wasm_path}: {e}");
                            process::exit(1);
                        }
                    }
                }
            }
            i += slen;
        }
        if found != 1 {
            eprintln!("Expected exactly 1 '{SAB_SECTION_NAME}' section in {wasm_path}, found {found}");
            process::exit(1);
        }
        println!("verify_rsab({wasm_path}): OK (sections=1, slots={decoded_slots}, total_bytes={decoded_total})");
        return;
    }

    // Submode 2: Clean-room pure-Rust 7-layer Chromium CDP + Skia + Platform + Ridge profiler
    if args.first().map(|s| s.as_str()) == Some("--profile-cdp") {
        let Some(html_path) = args.get(1) else {
            eprintln!("Usage: rattle_wasm_opt --profile-cdp <index.html> [--port P] [--no-live-probe] [--calibrate-model] [--json <out.json>]");
            process::exit(2);
        };
        let mut port: u16 = 9360;
        let mut live_probe = true;
        let mut calibrate_model = false;
        let mut json_out: Option<&str> = None;
        let mut i = 2usize;
        while i < args.len() {
            match args[i].as_str() {
                "--no-live-probe" => live_probe = false,
                "--calibrate-model" => calibrate_model = true,
                "--port" if i + 1 < args.len() => {
                    port = args[i + 1].parse().unwrap_or(9360);
                    i += 1;
                }
                "--json" if i + 1 < args.len() => {
                    json_out = Some(args[i + 1].as_str());
                    i += 1;
                }
                _ => {}
            }
            i += 1;
        }
        let rep = run_cdp_workop_profile(Path::new(html_path), port, live_probe, calibrate_model)
            .unwrap_or_else(|e| {
                eprintln!("CDP profile failed: {e}");
                process::exit(1);
            });
        let b = &rep.browser_work_op;
        let p = &rep.platform_work_op;
        let rate = if rep.elapsed_ms > 0.0 {
            (rep.total as f64) / (rep.elapsed_ms / 1000.0)
        } else {
            0.0
        };
        println!(
            "rattle_cdp_workop: {}/{} ({:.1} ms, {:.0}/s) | L1[js_fn={} gc={}/{} raf={}] L2[svg={} attr={} ({}B) tree={} text={} q={} ev={}] L3-6[css={}/{} lay={} sync={} paint={} skia={} cc={} rast={}]",
            rep.passed,
            rep.total,
            rep.elapsed_ms,
            rate,
            b.js_func_calls,
            b.js_gc_minor_ops,
            b.js_gc_major_ops,
            b.raf_ops,
            b.svg_alloc_ops,
            b.dom_attr_ops,
            b.dom_attr_bytes,
            b.dom_tree_ops,
            b.dom_text_ops,
            b.dom_query_ops,
            b.dom_listener_ops,
            b.css_recalc_ops,
            b.css_style_ops,
            b.layout_count,
            b.layout_forced_sync_ops,
            b.paint_ops,
            b.skia_command_ops,
            b.compositor_commit_ops,
            b.raster_task_ops,
        );
        println!(
            "  platform_work_op(256B): gpu[c2d={}/rb={} gl={}/st={}/up={}B/stall={} gpu={}/up={}B/sync={}] rt[wasm={} atom={} ipc={} aud={} midi={} ser={} tmr={}] dom+[shd={} obs={} ev={} svgg={} cssom={} waapi={} refl={} font={}] io[net={}/rt={}/strm={} stor={}/idb={}/opfs={} cryp={} cod={}]",
            p.canvas2d_draw_ops,
            p.canvas2d_readback_ops,
            p.webgl_draw_ops,
            p.webgl_state_ops,
            p.webgl_upload_bytes,
            p.webgl_stall_ops,
            p.webgpu_cmd_ops,
            p.webgpu_upload_bytes,
            p.webgpu_sync_ops,
            p.wasm_runtime_ops,
            p.atomics_ops,
            p.worker_ipc_ops,
            p.audio_node_ops,
            p.midi_ops,
            p.serialization_ops,
            p.timer_and_microtask_ops,
            p.shadow_and_custom_el_ops,
            p.observer_ops,
            p.event_dispatch_ops,
            p.svg_geom_read_ops,
            p.cssom_sheet_ops,
            p.waapi_animation_ops,
            p.reflow_getter_ops,
            p.font_load_ops,
            p.fetch_and_xhr_ops,
            p.realtime_net_ops,
            p.stream_ops,
            p.web_storage_sync_ops,
            p.indexeddb_ops,
            p.cache_and_opfs_ops,
            p.crypto_ops,
            p.media_codec_ops,
        );
        if live_probe {
            let top_str: Vec<String> = rep
                .skia_top
                .iter()
                .map(|(k, v)| format!("{k}:{v}"))
                .collect();
            println!(
                "  live_probe(#pages-container): css_rules_used={} layout_objs={:+} layers={} skia_cmds={} top=[{}]",
                rep.css_rules_used,
                rep.layout_objects_delta,
                rep.layer_tree_layers,
                b.skia_command_ops,
                top_str.join(", "),
            );
        }
        if let (Some(rd), Some(ra)) = (&rep.ridge_dom, &rep.ridge_attr) {
            println!(
                "  tier1_ridge(pure-rust): dom_ops(R2={:.5}, LOO_MAPE={:.2}%, lam={}) attr_ops(R2={:.5}, LOO_MAPE={:.2}%, lam={})",
                rd.r2, rd.loo_mape_pct, rd.lambda, ra.r2, ra.loo_mape_pct, ra.lambda
            );
        }
        if let Some(outp) = json_out {
            let wrapped = format!(
                "{{\"schema\":\"rattle.full_work_op.v3\",\"passed\":{},\"total\":{},\"elapsed_ms\":{:.2},\"browser_work_op\":{},\"platform_work_op\":{}}}\n",
                rep.passed,
                rep.total,
                rep.elapsed_ms,
                b.to_json(),
                p.to_json()
            );
            fs::write(&outp, wrapped).unwrap_or_else(|e| {
                eprintln!("Failed to write {outp}: {e}");
                process::exit(1);
            });
        }
        return;
    }

    // Submode 3: Hard Pareto ratchet over 256-byte BrowserWorkOp JSON snapshots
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

    // Submode 3b: Hard Pareto ratchet over 256-byte PlatformWorkOp JSON snapshots
    if args.first().map(|s| s.as_str()) == Some("--check-platform-workop") {
        let (Some(base_path), Some(cand_path)) = (args.get(1), args.get(2)) else {
            eprintln!("Usage: rattle_wasm_opt --check-platform-workop <baseline.json> <candidate.json>");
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
        let base = PlatformWorkOp::from_json(&base_str).unwrap_or_else(|e| {
            eprintln!("Invalid baseline PlatformWorkOp JSON ({base_path}): {e}");
            process::exit(1);
        });
        let cand = PlatformWorkOp::from_json(&cand_str).unwrap_or_else(|e| {
            eprintln!("Invalid candidate PlatformWorkOp JSON ({cand_path}): {e}");
            process::exit(1);
        });
        let verdict = cand.compare(&base);
        let proj_verdict = cand.to_work_op().compare(&base.to_work_op());
        println!(
            "platform_work_op verdict={} (96B_projected={})",
            verdict.as_str(),
            proj_verdict.as_str()
        );
        let bw = base.to_words();
        let cw = cand.to_words();
        for i in 0..32 {
            if cw[i] != bw[i] {
                let delta = cw[i] as i128 - bw[i] as i128;
                println!("  {:<24} {} -> {} ({:+})", PlatformWorkOp::FIELD_NAMES[i], bw[i], cw[i], delta);
            }
        }
        if !verdict.is_non_regressing() {
            process::exit(1);
        }
        return;
    }

    // Default mode: WASM optimizer
    let mut work_op_json = false;
    let mut allow_f32_recip = false;
    let mut slots_path: Option<&str> = None;
    let mut positional: Vec<&str> = Vec::new();
    let mut idx = 0usize;
    while idx < args.len() {
        match args[idx].as_str() {
            "--work-op-json" => work_op_json = true,
            "--allow-f32-recip" => allow_f32_recip = true,
            "--slots" => {
                idx += 1;
                let Some(sp) = args.get(idx) else {
                    eprintln!("Missing path after --slots");
                    process::exit(2);
                };
                slots_path = Some(sp.as_str());
            }
            other => positional.push(other),
        }
        idx += 1;
    }

    let (in_path, out_path) = match positional.as_slice() {
        [flag, path] if *flag == "--in-place" || *flag == "-i" => (*path, *path),
        [inp, outp] => (*inp, *outp),
        _ => {
            eprintln!("Usage: rattle_wasm_opt [--slots <manifest>] <input.wasm> <output.wasm> [--work-op-json] | --in-place <file.wasm> | --verify-rsab <file.wasm> | --buildop <dir_or_file> [--json] | --antt-insights <dir_or_file> [--json] | --iterate <dir_or_file> [--baseline <prev.json>] [--save-state <out.json>] [--top <N>] [--fail-on-regression] [--json] | --ops-snapshot <dir_or_file> [--out <snapshot.json>] [--json] | --ops-diff <baseline.json> <candidate.json> [--fail-on-regression] [--json] | --fix-plan <dir_or_file> [--out <plan.json>] [--json] | --apply-fix-plan <plan.json> [--allow-rustc-gated] [--write] [--verify-cargo <dir>] [--verify-cmd <cmd>] [--json] | --mir-facts <file.mir> [--out <facts.json>] [--top <N>] [--json] | --css-cross-engine-audit <blink.json> <gecko_longhands.json> <gecko_shorthands.json> [--out <file>] | --registry-check <dir> | --registry-build <dir> [--profile <name>] [--out <file>] | --registry-diff <old.json> <new.json> | --ingest-spec <kind> <path> [--out <file>] | --analyze-web <file.html> [--json] | --analyze-project <dir> [--json] | --profile-cdp <index.html> [--calibrate-model] [--json <out.json>] | --check-browser-workop <base.json> <cand.json> | --check-platform-workop <base.json> <cand.json> | --profile-wasm <file.wasm> [--json]");
            process::exit(2);
        }
    };

    let input = fs::read(in_path).unwrap_or_else(|e| {
        eprintln!("Failed to read {in_path}: {e}");
        process::exit(1);
    });

    let mut cfg = OptConfig::default();
    if allow_f32_recip {
        cfg.allow_f32_recip = true;
    }
    let (mut optimized, rep) = optimize_wasm_bytes(&input, &cfg).unwrap_or_else(|e| {
        eprintln!("Optimization failed: {e}");
        process::exit(1);
    });

    if let Some(sp) = slots_path {
        let manifest_text = fs::read_to_string(sp).unwrap_or_else(|e| {
            eprintln!("Failed to read slots manifest {sp}: {e}");
            process::exit(1);
        });
        let decls = parse_manifest(&manifest_text).unwrap_or_else(|e| {
            eprintln!("Invalid slots manifest {sp}: {e}");
            process::exit(1);
        });
        let desc = pack_slots(&decls).unwrap_or_else(|e| {
            eprintln!("Failed to pack RSAB v1 slots from {sp}: {e}");
            process::exit(1);
        });
        optimized = append_sab_custom_section(&optimized, &desc.entries).unwrap_or_else(|e| {
            eprintln!("Failed to attach RSAB v1 custom section: {e}");
            process::exit(1);
        });
    }

    fs::write(out_path, &optimized).unwrap_or_else(|e| {
        eprintln!("Failed to write {out_path}: {e}");
        process::exit(1);
    });

    println!(
        "rattle_wasm_opt: {} -> {} bytes ({:+} B, {:.1}% saved) | memarg_folds={} (simd={}) simd_opt(cf={} id={} sign={} splat={} shuf={} logic={}) consts_pooled={} (zero_init={}) set_get_tee={} dead_locals={} dead_funcs={} types_dedup={} locals_coalesced={} dead_stores={} local_props={} assoc_folds={} self_ops={} cf_folds={} div_p2={} fdiv_p2={} fdiv_cl={} if_sel={} unused_blk={} renum={} (-{}B) intr={}",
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
        rep.fdiv_const_local_opts,
        rep.if_clamps_to_select,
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
        let sr_verdict = w_after.compare_sr(&w_before);
        println!(
            "work_op(static): br={} mem={} idiv={} fp={} fpt={} call={} grow={} | verdict={} sr_verdict={} | ext(insns={}->{} locals={} simd={} loops={} max_depth={} w_mem={})",
            w_after.branches,
            w_after.mem_ops,
            w_after.int_divs,
            w_after.fp_ops,
            w_after.fp_trans,
            w_after.calls,
            w_after.alloc_ops,
            verdict.as_str(),
            sr_verdict.as_str(),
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
                "{{\"verdict\":\"{}\",\"sr_verdict\":\"{}\",\"before\":{},\"after\":{},\"extended_before\":{},\"extended_after\":{}}}",
                verdict.as_str(),
                sr_verdict.as_str(),
                w_before.to_json(),
                w_after.to_json(),
                e_before.to_json(),
                e_after.to_json(),
            );
        }
    }
}
