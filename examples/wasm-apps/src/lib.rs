// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//
// Application-specific Rattle WebAssembly engine (`rattle_dom_showcase.wasm`),
// isolated from the generic `rattle-wasm-verifier` compiler/optimizer crate at compile time.

pub mod dom_showcase;

pub use dom_showcase::emit_dom_showcase_module;

#[cfg(test)]
mod tests {
    use rattle_wasm_verifier::wasm_opt::{optimize_wasm_bytes, OptConfig};
    use std::process::Command;

    #[test]
    fn test_generic_wasm_opt_preserves_v8_semantics_and_shrinks_binaries() {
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
        let s_raw_p = dir.join("rattle_opt_s_raw.wasm");
        let s_opt_p = dir.join("rattle_opt_s_opt.wasm");
        std::fs::write(&s_raw_p, &raw_show).unwrap();
        std::fs::write(&s_opt_p, &opt_show).unwrap();

        let js = format!(
            r#"
const fs = require('fs');
(async () => {{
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

  const sa = await runShowcase({s_raw:?});
  const sb = await runShowcase({s_opt:?});
  if (sa !== sb) {{ console.error('SHOWCASE MISMATCH', sa, sb); process.exit(1); }}
  console.log('DEEP_OPT_EQUIV_OK');
}})();
"#,
            s_raw = s_raw_p.to_string_lossy(),
            s_opt = s_opt_p.to_string_lossy(),
        );

        let out = Command::new("node")
            .arg("-e")
            .arg(&js)
            .output()
            .expect("node execution failed");
        let _ = std::fs::remove_file(&s_raw_p);
        let _ = std::fs::remove_file(&s_opt_p);

        assert!(
            out.status.success(),
            "V8 deep equivalence failed:
stdout: {}
stderr: {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(String::from_utf8_lossy(&out.stdout).contains("DEEP_OPT_EQUIV_OK"));
    }
}
