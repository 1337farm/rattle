// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//
// Application-specific Rattle WebAssembly engines (`rattle_dom_showcase.wasm`
// and `urtext_engine.wasm`), isolated from the generic `rattle-wasm-verifier`
// compiler/optimizer crate at compile time.

pub mod dom_showcase;
pub mod urtext_wasm;

pub use dom_showcase::emit_dom_showcase_module;

#[cfg(test)]
mod tests {
    use rattle_wasm_verifier::wasm_opt::{optimize_wasm_bytes, OptConfig};
    use std::process::Command;

    #[test]
    fn test_generic_wasm_opt_preserves_v8_semantics_and_shrinks_binaries() {
        let raw_urtext = crate::urtext_wasm::emit_urtext_engine_module();
        let (opt_urtext, rep_u) =
            optimize_wasm_bytes(&raw_urtext, &OptConfig::default()).expect("optimize urtext failed");
        assert!(
            opt_urtext.len() < raw_urtext.len(),
            "expected urtext shrink: {} -> {}",
            raw_urtext.len(),
            opt_urtext.len()
        );
        assert_eq!(
            rep_u.memarg_folds, 0,
            "OptConfig::default() must keep wrapping memarg_fold disabled"
        );
        assert!(rep_u.consts_pooled > 0);

        let raw_show = crate::emit_dom_showcase_module();
        let (opt_show, rep_s) =
            optimize_wasm_bytes(&raw_show, &OptConfig::default()).expect("optimize showcase failed");
        assert!(
            opt_show.len() + 400 < raw_show.len(),
            "expected deep showcase shrink (>400 B): {} -> {}",
            raw_show.len(),
            opt_show.len()
        );
        assert!(rep_s.consts_pooled > 0);

        let dir = std::env::temp_dir();
        let u_raw_p = dir.join("rattle_opt_u_raw.wasm");
        let u_opt_p = dir.join("rattle_opt_u_opt.wasm");
        let s_raw_p = dir.join("rattle_opt_s_raw.wasm");
        let s_opt_p = dir.join("rattle_opt_s_opt.wasm");
        std::fs::write(&u_raw_p, &raw_urtext).unwrap();
        std::fs::write(&u_opt_p, &opt_urtext).unwrap();
        std::fs::write(&s_raw_p, &raw_show).unwrap();
        std::fs::write(&s_opt_p, &opt_show).unwrap();

        let js = format!(
            r#"
const fs = require('fs');
(async () => {{
  async function runUrtext(path) {{
    const bytes = fs.readFileSync(path);
    const mem = new WebAssembly.Memory({{ initial: 4, maximum: 8, shared: true }});
    const {{ instance }} = await WebAssembly.instantiate(bytes, {{ env: {{ memory: mem }} }});
    const ex = instance.exports;
    const buf = mem.buffer;
    const kpIn = new Float32Array(buf, 0x0100, 512);
    for (let i = 0; i < 16; i++) {{ kpIn[i*2] = 15.5 + (i % 4); kpIn[i*2+1] = 10.2; }}
    const kpSys = ex.solve_knuth_plass(16, 68.0, 9.5, 5.2);
    const kpPrev = Array.from(new Int32Array(buf, 0x1140, 17));

    const vitIn = new Float32Array(buf, 0x3000, 512 * 24);
    for (let i = 0; i < 8; i++) {{
      for (let j = 0; j < 12; j++) {{
        vitIn[i*24 + j*2] = j < 4 ? (j * 0.7 + ((i+j)%3)*0.5) : 1e20;
        vitIn[i*24 + j*2 + 1] = j * 2.0;
      }}
    }}
    const vitLast = ex.solve_guitar_viterbi(8, 12);
    const vitOut = Array.from(new Int32Array(buf, 0x1B000, 8));

    const pcm = new Float32Array(buf, 0x1C000, 1024);
    for (let i = 0; i < 1024; i++) pcm[i] = 0.6 * Math.sin(2*Math.PI*440*i/48000);
    const hz = ex.pitch_yin_f32(1024, 48000, 0.14);

    const ekf = new Float32Array(buf, 0x1D840, 4);
    ekf[0] = 100; ekf[1] = 16; ekf[2] = 100; ekf[3] = 0.08;
    const bpm = ex.ekf_tempo_step(112, 0.9, 0, 0.5);
    const sig = ex.signal_commit(0);
    return JSON.stringify({{ kpSys, kpPrev, vitLast, vitOut, hz, bpm, sig }});
  }}

  async function runShowcase(path) {{
    const bytes = fs.readFileSync(path);
    const mem = new WebAssembly.Memory({{ initial: 4, maximum: 16, shared: true }});
    const {{ instance }} = await WebAssembly.instantiate(bytes, {{
      env: {{ memory: mem }},
      dom: {{
        create_element: () => 1,
        set_text_utf8: () => {{}},
        set_attr_utf8: () => {{}},
        append_child: () => {{}},
        flush_ring: () => 0,
      }}
    }});
    const ex = instance.exports;
    ex.seed_boids(24);
    for (let f = 0; f < 5; f++) ex.step_boids_flock(24, 0.016);
    const state = new Float32Array(mem.buffer, 0x4000, 24 * 4);
    return Array.from(state.slice(0, 16)).map(v => Math.fround(v)).join(',');
  }}

  const a = await runUrtext({u_raw:?});
  const b = await runUrtext({u_opt:?});
  if (a !== b) {{ console.error('URTEXT MISMATCH', a, b); process.exit(1); }}

  const sa = await runShowcase({s_raw:?});
  const sb = await runShowcase({s_opt:?});
  if (sa !== sb) {{ console.error('SHOWCASE MISMATCH', sa, sb); process.exit(1); }}
  console.log('DEEP_OPT_EQUIV_OK');
}})();
"#,
            u_raw = u_raw_p.to_string_lossy(),
            u_opt = u_opt_p.to_string_lossy(),
            s_raw = s_raw_p.to_string_lossy(),
            s_opt = s_opt_p.to_string_lossy(),
        );

        let out = Command::new("node")
            .arg("-e")
            .arg(&js)
            .output()
            .expect("node execution failed");
        let _ = std::fs::remove_file(&u_raw_p);
        let _ = std::fs::remove_file(&u_opt_p);
        let _ = std::fs::remove_file(&s_raw_p);
        let _ = std::fs::remove_file(&s_opt_p);

        assert!(
            out.status.success(),
            "V8 deep equivalence failed:\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(String::from_utf8_lossy(&out.stdout).contains("DEEP_OPT_EQUIV_OK"));
    }

}
