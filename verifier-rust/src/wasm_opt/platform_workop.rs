// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//! Extended 256-byte `#[repr(C)] PlatformWorkOp` ledger (32 x u64, 4 cache lines)
//! covering Canvas 2D, WebGL/WebGL2, WebGPU, WASM runtime, Atomics/Workers,
//! Web Audio/MIDI, ShadowDOM/Observers, CSSOM/WAAPI/Reflow getters, Network/Streams,
//! Storage/IndexedDB/OPFS, WebCrypto, and WebCodecs — plus a zero-dependency
//! recursive static project scanner (`.html`, `.svg`, `.css`, `.js`/`.mjs`/`.ts`/`.tsx`,
//! `.wasm`, `.wgsl`/`.glsl`).

use std::fmt::Write as _;
use super::work_op::{
    analyze_wasm_work_op_extended, analyze_web_static, scan_css_block, scan_js_block,
    StaticWebWorkOp, WasmExtendedStats, WorkOp, WorkOpVerdict,
};
use std::fs;
use std::path::Path;

/// Frozen 256-byte (`#[repr(C)]`, 32 x u64 = 4 cache lines) companion ledger to
/// `BrowserWorkOp` covering all remaining valid browser platform subsystems.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct PlatformWorkOp {
    // Cache Line 0 — Graphics & Compute: Canvas 2D + WebGL/2 + WebGPU (64 B)
    pub canvas2d_draw_ops: u64,
    pub canvas2d_readback_ops: u64,
    pub webgl_draw_ops: u64,
    pub webgl_state_ops: u64,
    pub webgl_upload_bytes: u64,
    pub webgl_stall_ops: u64,
    pub webgpu_cmd_ops: u64,
    pub webgpu_upload_bytes: u64,

    // Cache Line 1 — WebGPU Sync + WASM/Atomics/Workers + Audio/MIDI + Serialization/Timers (64 B)
    pub webgpu_sync_ops: u64,
    pub wasm_runtime_ops: u64,
    pub atomics_ops: u64,
    pub worker_ipc_ops: u64,
    pub audio_node_ops: u64,
    pub midi_ops: u64,
    pub serialization_ops: u64,
    pub timer_and_microtask_ops: u64,

    // Cache Line 2 — ShadowDOM/Observers/Events/SVG Geom/CSSOM/WAAPI/Reflow Getters/Fonts (64 B)
    pub shadow_and_custom_el_ops: u64,
    pub observer_ops: u64,
    pub event_dispatch_ops: u64,
    pub svg_geom_read_ops: u64,
    pub cssom_sheet_ops: u64,
    pub waapi_animation_ops: u64,
    pub reflow_getter_ops: u64,
    pub font_load_ops: u64,

    // Cache Line 3 — Network/Streams/Storage/IndexedDB/Cache+OPFS/Crypto/Media+Codecs (64 B)
    pub fetch_and_xhr_ops: u64,
    pub realtime_net_ops: u64,
    pub stream_ops: u64,
    pub web_storage_sync_ops: u64,
    pub indexeddb_ops: u64,
    pub cache_and_opfs_ops: u64,
    pub crypto_ops: u64,
    pub media_codec_ops: u64,
}

const _: () = assert!(core::mem::size_of::<PlatformWorkOp>() == PlatformWorkOp::BYTE_SIZE);
const _: () = assert!(core::mem::align_of::<PlatformWorkOp>() == 8);

impl PlatformWorkOp {
    pub const BYTE_SIZE: usize = 256;

    pub const FIELD_NAMES: [&'static str; 32] = [
        "canvas2d_draw_ops",
        "canvas2d_readback_ops",
        "webgl_draw_ops",
        "webgl_state_ops",
        "webgl_upload_bytes",
        "webgl_stall_ops",
        "webgpu_cmd_ops",
        "webgpu_upload_bytes",
        "webgpu_sync_ops",
        "wasm_runtime_ops",
        "atomics_ops",
        "worker_ipc_ops",
        "audio_node_ops",
        "midi_ops",
        "serialization_ops",
        "timer_and_microtask_ops",
        "shadow_and_custom_el_ops",
        "observer_ops",
        "event_dispatch_ops",
        "svg_geom_read_ops",
        "cssom_sheet_ops",
        "waapi_animation_ops",
        "reflow_getter_ops",
        "font_load_ops",
        "fetch_and_xhr_ops",
        "realtime_net_ops",
        "stream_ops",
        "web_storage_sync_ops",
        "indexeddb_ops",
        "cache_and_opfs_ops",
        "crypto_ops",
        "media_codec_ops",
    ];

    pub fn to_words(&self) -> [u64; 32] {
        [
            self.canvas2d_draw_ops,
            self.canvas2d_readback_ops,
            self.webgl_draw_ops,
            self.webgl_state_ops,
            self.webgl_upload_bytes,
            self.webgl_stall_ops,
            self.webgpu_cmd_ops,
            self.webgpu_upload_bytes,
            self.webgpu_sync_ops,
            self.wasm_runtime_ops,
            self.atomics_ops,
            self.worker_ipc_ops,
            self.audio_node_ops,
            self.midi_ops,
            self.serialization_ops,
            self.timer_and_microtask_ops,
            self.shadow_and_custom_el_ops,
            self.observer_ops,
            self.event_dispatch_ops,
            self.svg_geom_read_ops,
            self.cssom_sheet_ops,
            self.waapi_animation_ops,
            self.reflow_getter_ops,
            self.font_load_ops,
            self.fetch_and_xhr_ops,
            self.realtime_net_ops,
            self.stream_ops,
            self.web_storage_sync_ops,
            self.indexeddb_ops,
            self.cache_and_opfs_ops,
            self.crypto_ops,
            self.media_codec_ops,
        ]
    }

    pub fn from_words(w: [u64; 32]) -> Self {
        Self {
            canvas2d_draw_ops: w[0],
            canvas2d_readback_ops: w[1],
            webgl_draw_ops: w[2],
            webgl_state_ops: w[3],
            webgl_upload_bytes: w[4],
            webgl_stall_ops: w[5],
            webgpu_cmd_ops: w[6],
            webgpu_upload_bytes: w[7],
            webgpu_sync_ops: w[8],
            wasm_runtime_ops: w[9],
            atomics_ops: w[10],
            worker_ipc_ops: w[11],
            audio_node_ops: w[12],
            midi_ops: w[13],
            serialization_ops: w[14],
            timer_and_microtask_ops: w[15],
            shadow_and_custom_el_ops: w[16],
            observer_ops: w[17],
            event_dispatch_ops: w[18],
            svg_geom_read_ops: w[19],
            cssom_sheet_ops: w[20],
            waapi_animation_ops: w[21],
            reflow_getter_ops: w[22],
            font_load_ops: w[23],
            fetch_and_xhr_ops: w[24],
            realtime_net_ops: w[25],
            stream_ops: w[26],
            web_storage_sync_ops: w[27],
            indexeddb_ops: w[28],
            cache_and_opfs_ops: w[29],
            crypto_ops: w[30],
            media_codec_ops: w[31],
        }
    }

    pub fn compare(&self, baseline: &Self) -> WorkOpVerdict {
        let a = self.to_words();
        let b = baseline.to_words();
        let mut any_lt = false;
        let mut any_gt = false;
        for i in 0..32 {
            if a[i] < b[i] {
                any_lt = true;
            } else if a[i] > b[i] {
                any_gt = true;
            }
        }
        match (any_lt, any_gt) {
            (false, false) => WorkOpVerdict::Equal,
            (true, false) => WorkOpVerdict::Dominates,
            (false, true) => WorkOpVerdict::Regressed,
            (true, true) => WorkOpVerdict::Tradeoff,
        }
    }

    pub fn dominates(&self, baseline: &Self) -> bool {
        self.compare(baseline) == WorkOpVerdict::Dominates
    }

    pub fn non_regressing(&self, baseline: &Self) -> bool {
        self.compare(baseline).is_non_regressing()
    }

    /// Projects the 4 cache lines into the frozen 96-byte `WorkOp` domain[0..4] slots.
    pub fn to_work_op(&self) -> WorkOp {
        let gpu_draw_and_cmd = self
            .canvas2d_draw_ops
            .saturating_add(self.canvas2d_readback_ops)
            .saturating_add(self.webgl_draw_ops)
            .saturating_add(self.webgl_state_ops)
            .saturating_add(self.webgl_stall_ops)
            .saturating_add(self.webgpu_cmd_ops)
            .saturating_add(self.webgpu_sync_ops);
        let runtime_and_audio = self
            .wasm_runtime_ops
            .saturating_add(self.atomics_ops)
            .saturating_add(self.worker_ipc_ops)
            .saturating_add(self.audio_node_ops)
            .saturating_add(self.midi_ops)
            .saturating_add(self.serialization_ops)
            .saturating_add(self.timer_and_microtask_ops);
        let dom_css_ext = self
            .shadow_and_custom_el_ops
            .saturating_add(self.observer_ops)
            .saturating_add(self.event_dispatch_ops)
            .saturating_add(self.svg_geom_read_ops)
            .saturating_add(self.cssom_sheet_ops)
            .saturating_add(self.waapi_animation_ops)
            .saturating_add(self.reflow_getter_ops)
            .saturating_add(self.font_load_ops);
        let net_storage_media = self
            .fetch_and_xhr_ops
            .saturating_add(self.realtime_net_ops)
            .saturating_add(self.stream_ops)
            .saturating_add(self.web_storage_sync_ops)
            .saturating_add(self.indexeddb_ops)
            .saturating_add(self.cache_and_opfs_ops)
            .saturating_add(self.crypto_ops)
            .saturating_add(self.media_codec_ops);
        WorkOp {
            alloc_bytes: self
                .webgl_upload_bytes
                .saturating_add(self.webgpu_upload_bytes),
            domain: [
                gpu_draw_and_cmd,
                runtime_and_audio,
                dom_css_ext,
                net_storage_media,
            ],
            ..WorkOp::default()
        }
    }

    pub fn to_json(&self) -> String {
        let w = self.to_words();
        let mut out = String::with_capacity(896);
        out.push('{');
        for i in 0..32 {
            if i > 0 {
                out.push(',');
            }
            out.push('"');
            out.push_str(Self::FIELD_NAMES[i]);
            out.push_str("\":");
            let _ = write!(out, "{}", w[i]);
        }
        out.push('}');
        out
    }

    pub fn from_json(input: &str) -> Result<Self, String> {
        let trimmed = input.trim();
        let slice = if let Some(idx) = trimmed.find("\"platform_work_op\"") {
            let after = trimmed[idx + "\"platform_work_op\"".len()..].trim_start();
            let after = after
                .strip_prefix(':')
                .ok_or_else(|| "missing ':' after platform_work_op".to_string())?
                .trim_start();
            if !after.starts_with('{') {
                return Err("missing '{' after platform_work_op".into());
            }
            let sub = after;
            let mut depth = 0usize;
            let mut in_str = false;
            let mut esc = false;
            let mut end = None;
            for (pos, ch) in sub.char_indices() {
                if in_str {
                    if esc {
                        esc = false;
                    } else if ch == '\\' {
                        esc = true;
                    } else if ch == '"' {
                        in_str = false;
                    }
                    continue;
                }
                match ch {
                    '"' => in_str = true,
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(pos + 1);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let e = end.ok_or_else(|| "unterminated platform_work_op object".to_string())?;
            &sub[..e]
        } else {
            trimmed
        };
        if !slice.starts_with('{') || !slice.ends_with('}') {
            return Err("expected JSON object for PlatformWorkOp".into());
        }
        let inner = slice[1..slice.len() - 1].trim();
        if inner.is_empty() {
            return Err("empty PlatformWorkOp JSON object".into());
        }
        let mut words = [0u64; 32];
        let mut seen = [false; 32];
        for pair in inner.split(',') {
            let pair = pair.trim();
            if pair.is_empty() {
                continue;
            }
            let (k_raw, v_raw) = pair
                .split_once(':')
                .ok_or_else(|| err_pwop_malformed(pair))?;
            let k = k_raw.trim();
            if !k.starts_with('"') || !k.ends_with('"') || k.len() < 2 {
                return Err(err_pwop_quoted(k));
            }
            let key = &k[1..k.len() - 1];
            let idx = Self::FIELD_NAMES
                .iter()
                .position(|&name| name == key)
                .ok_or_else(|| err_pwop_unknown(key))?;
            if seen[idx] {
                return Err(err_pwop_dup(key));
            }
            let v_str = v_raw.trim();
            if v_str.starts_with('-') || v_str.contains('.') {
                return Err(err_pwop_uint(key, v_str));
            }
            words[idx] = v_str
                .parse::<u64>()
                .map_err(|_| err_pwop_u64(key, v_str))?;
            seen[idx] = true;
        }
        for (i, was_seen) in seen.iter().enumerate() {
            if !was_seen {
                return Err(err_pwop_missing(Self::FIELD_NAMES[i]));
            }
        }
        Ok(Self::from_words(words))
    }
}

// =============================================================================
// Universal Zero-Execution Static Project Scanner (HTML/SVG/CSS/JS/TS/WASM/WGSL/GLSL)
// =============================================================================

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct StaticShaderWorkOp {
    pub shader_files: u64,
    pub entry_points: u64,
    pub branches: u64,
    pub loops: u64,
    pub texture_ops: u64,
    pub barrier_ops: u64,
    pub transcendental_ops: u64,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct StaticPlatformSinks {
    pub ts_type_decls: u64,
    pub canvas2d_sinks: u64,
    pub webgl_sinks: u64,
    pub webgpu_sinks: u64,
    pub audio_sinks: u64,
    pub midi_sinks: u64,
    pub worker_and_atomics_sinks: u64,
    pub observer_and_shadow_sinks: u64,
    pub reflow_getter_sinks: u64,
    pub net_and_stream_sinks: u64,
    pub storage_and_idb_sinks: u64,
    pub crypto_and_codec_sinks: u64,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct StaticProjectWorkOp {
    pub html_files: u64,
    pub css_files: u64,
    pub js_ts_files: u64,
    pub wasm_files: u64,
    pub web: StaticWebWorkOp,
    pub platform_sinks: StaticPlatformSinks,
    pub shader: StaticShaderWorkOp,
    pub wasm_op: WorkOp,
    pub wasm_ext: WasmExtendedStats,
}

fn is_ident_b(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

fn strip_c_like_comments(src: &str) -> String {
    // Operate on raw UTF-8 bytes so multi-byte characters (>= 0x80) are preserved verbatim
    let b = src.as_bytes();
    let mut out = Vec::with_capacity(src.len());
    let mut i = 0usize;
    while i < b.len() {
        let c = b[i];
        if c == b'\'' || c == b'"' || c == b'`' {
            let q = c;
            out.push(c);
            i += 1;
            while i < b.len() {
                let ch = b[i];
                out.push(ch);
                i += 1;
                if ch == b'\\' && i < b.len() {
                    out.push(b[i]);
                    i += 1;
                } else if ch == q {
                    break;
                }
            }
        } else if c == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            i += 2;
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if c == b'/' && i + 1 < b.len() && b[i + 1] == b'*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(b.len());
        } else {
            out.push(c);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn scan_html_script_platform_sinks(html: &str, out: &mut StaticPlatformSinks) {
    let lower = html.to_ascii_lowercase();
    let mut pos = 0usize;
    while let Some(rel_open) = lower[pos..].find("<script") {
        let open_start = pos + rel_open;
        let Some(rel_gt) = lower[open_start..].find('>') else {
            break;
        };
        let body_start = open_start + rel_gt + 1;
        let Some(rel_close) = lower[body_start..].find("</script>") else {
            break;
        };
        let body_end = body_start + rel_close;
        let clean = strip_c_like_comments(&html[body_start..body_end]);
        scan_js_ts_platform_sinks(&clean, out, false);
        pos = body_end + "</script>".len();
    }
}

fn count_tok(src: &str, tok: &str) -> u64 {
    let b = src.as_bytes();
    let n = tok.as_bytes();
    if n.is_empty() || b.len() < n.len() {
        return 0;
    }
    let mut c = 0u64;
    let mut i = 0usize;
    while i + n.len() <= b.len() {
        if &b[i..i + n.len()] == n {
            let prev_ok = i == 0 || !is_ident_b(b[i - 1]);
            let next_ok = i + n.len() == b.len() || !is_ident_b(b[i + n.len()]);
            if prev_ok && next_ok {
                c += 1;
            }
            i += n.len();
        } else {
            i += 1;
        }
    }
    c
}

fn scan_js_ts_platform_sinks(code: &str, out: &mut StaticPlatformSinks, is_ts: bool) {
    if is_ts {
        out.ts_type_decls += count_tok(code, "interface") + count_tok(code, "type") + count_tok(code, "enum");
    }
    for t in ["fillRect", "strokeRect", "drawImage", "getImageData", "putImageData", "measureText", "OffscreenCanvas", "Path2D"] {
        out.canvas2d_sinks += count_tok(code, t);
    }
    for t in ["drawArrays", "drawElements", "drawArraysInstanced", "drawElementsInstanced", "useProgram", "bindBuffer", "bindTexture", "bufferData", "texImage2D", "readPixels", "compileShader", "linkProgram"] {
        out.webgl_sinks += count_tok(code, t);
    }
    for t in ["requestAdapter", "requestDevice", "createBuffer", "createTexture", "createRenderPipeline", "createComputePipeline", "writeBuffer", "dispatchWorkgroups", "mapAsync"] {
        out.webgpu_sinks += count_tok(code, t);
    }
    for t in ["AudioContext", "OfflineAudioContext", "AudioWorkletNode", "createOscillator", "createGain", "createBiquadFilter", "createBufferSource", "decodeAudioData"] {
        out.audio_sinks += count_tok(code, t);
    }
    for t in ["requestMIDIAccess", "onmidimessage"] {
        out.midi_sinks += count_tok(code, t);
    }
    for t in ["Worker", "SharedWorker", "postMessage", "MessageChannel", "BroadcastChannel", "Atomics", "SharedArrayBuffer"] {
        out.worker_and_atomics_sinks += count_tok(code, t);
    }
    for t in ["attachShadow", "customElements", "MutationObserver", "ResizeObserver", "IntersectionObserver", "PerformanceObserver", "DOMParser"] {
        out.observer_and_shadow_sinks += count_tok(code, t);
    }
    for t in ["offsetWidth", "offsetHeight", "clientWidth", "clientHeight", "scrollWidth", "scrollHeight", "scrollTop", "getComputedStyle", "getTotalLength", "getPointAtLength"] {
        out.reflow_getter_sinks += count_tok(code, t);
    }
    for t in ["fetch", "XMLHttpRequest", "WebSocket", "EventSource", "RTCPeerConnection", "ReadableStream", "WritableStream", "CompressionStream"] {
        out.net_and_stream_sinks += count_tok(code, t);
    }
    for t in ["localStorage", "sessionStorage", "indexedDB", "caches", "getDirectory"] {
        out.storage_and_idb_sinks += count_tok(code, t);
    }
    for t in ["subtle", "getRandomValues", "VideoEncoder", "VideoDecoder", "AudioEncoder", "AudioDecoder", "createImageBitmap"] {
        out.crypto_and_codec_sinks += count_tok(code, t);
    }
}

pub fn analyze_shader_static(src: &str) -> StaticShaderWorkOp {
    let clean = strip_c_like_comments(src);
    let mut s = StaticShaderWorkOp {
        shader_files: 1,
        ..StaticShaderWorkOp::default()
    };
    s.entry_points = (clean.matches("@vertex").count()
        + clean.matches("@fragment").count()
        + clean.matches("@compute").count()
        + count_tok(&clean, "main") as usize) as u64;
    s.branches = count_tok(&clean, "if") + count_tok(&clean, "switch");
    s.loops = count_tok(&clean, "for") + count_tok(&clean, "while") + count_tok(&clean, "loop");
    for t in ["textureSample", "textureLoad", "textureStore", "texture2D", "texelFetch", "texture"] {
        s.texture_ops += count_tok(&clean, t);
    }
    for t in ["workgroupBarrier", "storageBarrier", "barrier", "memoryBarrier"] {
        s.barrier_ops += count_tok(&clean, t);
    }
    for t in ["sin", "cos", "tan", "asin", "acos", "atan", "atan2", "sqrt", "inverseSqrt", "inversesqrt", "pow", "exp", "exp2", "log", "log2"] {
        s.transcendental_ops += count_tok(&clean, t);
    }
    s
}

fn add_web(dst: &mut StaticWebWorkOp, src: StaticWebWorkOp) {
    dst.html_elements += src.html_elements;
    dst.html_max_depth = dst.html_max_depth.max(src.html_max_depth);
    dst.html_inline_styles += src.html_inline_styles;
    dst.html_inline_handlers += src.html_inline_handlers;
    dst.css_rules += src.css_rules;
    dst.css_selectors += src.css_selectors;
    dst.css_declarations += src.css_declarations;
    dst.css_combinator_cost += src.css_combinator_cost;
    dst.css_paint_props += src.css_paint_props;
    dst.js_el_calls += src.js_el_calls;
    dst.js_el_static_attrs += src.js_el_static_attrs;
    dst.js_svg_filter_primitives += src.js_svg_filter_primitives;
    dst.js_create_element_ns += src.js_create_element_ns;
    dst.js_create_element += src.js_create_element;
    dst.js_set_attribute += src.js_set_attribute;
    dst.js_append_child += src.js_append_child;
    dst.js_classlist_ops += src.js_classlist_ops;
    dst.js_forced_layout_reads += src.js_forced_layout_reads;
    dst.js_raf_calls += src.js_raf_calls;
    dst.js_listener_calls += src.js_listener_calls;
    dst.js_inner_html_writes += src.js_inner_html_writes;
    dst.js_text_content_writes += src.js_text_content_writes;
}

fn add_wasm(dst: &mut WorkOp, src: WorkOp) {
    dst.branches += src.branches;
    dst.mem_ops += src.mem_ops;
    dst.int_divs += src.int_divs;
    dst.fp_ops += src.fp_ops;
    dst.fp_trans += src.fp_trans;
    dst.calls += src.calls;
    dst.alloc_ops += src.alloc_ops;
    dst.alloc_bytes += src.alloc_bytes;
}

fn add_wasm_ext(dst: &mut WasmExtendedStats, src: WasmExtendedStats) {
    dst.total_insns += src.total_insns;
    dst.local_ops += src.local_ops;
    dst.global_ops += src.global_ops;
    dst.simd_ops += src.simd_ops;
    dst.simd_fp_ops += src.simd_fp_ops;
    dst.simd_fp_trans += src.simd_fp_trans;
    dst.atomic_ops += src.atomic_ops;
    dst.bulk_mem_ops += src.bulk_mem_ops;
    dst.table_ops += src.table_ops;
    dst.loop_blocks += src.loop_blocks;
    dst.max_loop_depth = dst.max_loop_depth.max(src.max_loop_depth);
    dst.weighted_branches = dst.weighted_branches.saturating_add(src.weighted_branches);
    dst.weighted_mem_ops = dst.weighted_mem_ops.saturating_add(src.weighted_mem_ops);
    dst.weighted_fp_ops = dst.weighted_fp_ops.saturating_add(src.weighted_fp_ops);
    dst.weighted_simd_ops = dst.weighted_simd_ops.saturating_add(src.weighted_simd_ops);
}

fn visit_project_path(root: &Path, out: &mut StaticProjectWorkOp) -> Result<(), String> {
    let mut stack = vec![root.to_path_buf()];
    let mut entries: Vec<std::path::PathBuf> = Vec::new();
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if matches!(name, ".git" | ".agents" | "node_modules" | "target" | "__pycache__" | ".venv") {
                continue;
            }
            entries.clear();
            for entry in fs::read_dir(&path)
                .map_err(|e| err_pwop_readdir(&path, e))?
                .flatten()
            {
                entries.push(entry.path());
            }
            entries.sort();
            stack.extend(entries.drain(..).rev());
            continue;
        }
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "html" | "htm" | "svg" => {
            if let Ok(txt) = fs::read_to_string(path) {
                out.html_files += 1;
                add_web(&mut out.web, analyze_web_static(&txt));
                scan_html_script_platform_sinks(&txt, &mut out.platform_sinks);
            }
        }
        "css" => {
            if let Ok(txt) = fs::read_to_string(path) {
                out.css_files += 1;
                scan_css_block(&txt, &mut out.web);
            }
        }
        "js" | "mjs" | "cjs" | "jsx" | "ts" | "tsx" => {
            if let Ok(txt) = fs::read_to_string(path) {
                out.js_ts_files += 1;
                scan_js_block(&txt, &mut out.web);
                let clean = strip_c_like_comments(&txt);
                let is_ts = matches!(ext.as_str(), "ts" | "tsx");
                scan_js_ts_platform_sinks(&clean, &mut out.platform_sinks, is_ts);
            }
        }
        "wasm" => {
            if let Ok(bytes) = fs::read(path) {
                if let Ok((wop, wext)) = analyze_wasm_work_op_extended(&bytes) {
                    out.wasm_files += 1;
                    add_wasm(&mut out.wasm_op, wop);
                    add_wasm_ext(&mut out.wasm_ext, wext);
                }
            }
        }
        "wgsl" | "glsl" | "vert" | "frag" | "comp" => {
            if let Ok(txt) = fs::read_to_string(path) {
                let sh = analyze_shader_static(&txt);
                out.shader.shader_files += sh.shader_files;
                out.shader.entry_points += sh.entry_points;
                out.shader.branches += sh.branches;
                out.shader.loops += sh.loops;
                out.shader.texture_ops += sh.texture_ops;
                out.shader.barrier_ops += sh.barrier_ops;
                out.shader.transcendental_ops += sh.transcendental_ops;
            }
        }
        _ => {}
        }
    }
    Ok(())
}

/// Recursively scans a web/WASM/shader project directory or single file in pure Rust
/// (zero external crates, zero Chrome).
pub fn analyze_project_static(root: &Path) -> Result<StaticProjectWorkOp, String> {
    let mut out = StaticProjectWorkOp::default();
    visit_project_path(root, &mut out)?;
    Ok(out)
}

impl StaticProjectWorkOp {
    pub fn to_json(&self) -> String {
        let ps = &self.platform_sinks;
        let sh = &self.shader;
        format!(
            "{{\"files\":{{\"html\":{},\"css\":{},\"js_ts\":{},\"wasm\":{},\"shader\":{}}},\"web\":{},\"platform_sinks\":{{\"ts_type_decls\":{},\"canvas2d\":{},\"webgl\":{},\"webgpu\":{},\"audio\":{},\"midi\":{},\"worker_atomics\":{},\"observer_shadow\":{},\"reflow_getters\":{},\"net_streams\":{},\"storage_idb\":{},\"crypto_codecs\":{}}},\"shader\":{{\"entry_points\":{},\"branches\":{},\"loops\":{},\"texture_ops\":{},\"barrier_ops\":{},\"transcendental_ops\":{}}},\"wasm\":{},\"wasm_extended\":{}}}",
            self.html_files,
            self.css_files,
            self.js_ts_files,
            self.wasm_files,
            sh.shader_files,
            self.web.to_json(),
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
            self.wasm_op.to_json(),
            self.wasm_ext.to_json(),
        )
    }
}

#[cold] fn err_pwop_malformed(p: &str) -> String { format!("malformed JSON entry: {p}") }
#[cold] fn err_pwop_quoted(k: &str) -> String { format!("expected quoted key, got: {k}") }
#[cold] fn err_pwop_unknown(k: &str) -> String { format!("unknown PlatformWorkOp field: {k}") }
#[cold] fn err_pwop_dup(k: &str) -> String { format!("duplicate PlatformWorkOp field: {k}") }
#[cold] fn err_pwop_uint(k: &str, v: &str) -> String { format!("invalid unsigned integer for {k}: {v}") }
#[cold] fn err_pwop_u64(k: &str, v: &str) -> String { format!("invalid u64 for {k}: {v}") }
#[cold] fn err_pwop_missing(k: &str) -> String { format!("missing PlatformWorkOp field: {k}") }
#[cold] fn err_pwop_readdir(p: &Path, e: std::io::Error) -> String { format!("read_dir {}: {e}", p.display()) }
