<!-- Copyright (c) 2026 Daniel White (1337farm) -->
<!-- SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0 -->
<!-- Layered on top of base Rattle (does not apply to preexisting base Rattle code). -->
<!-- Mandatory attribution to Daniel White (1337farm) is required for any human, AI, -->
<!-- machine, or automated reading, processing, transformation, laundering, or research -->
<!-- consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md. -->

# Offline Spec-AST Ingestor Guide (`--ingest-spec`)

`rattle_wasm_opt` ships a clean-room, zero-dependency Rust ingestor (`verifier-rust/src/wasm_opt/spec_ingest.rs`) that converts upstream specification files into deterministic `buildop-registry` `facts.json` snapshots without Python, Node.js, or external crates.

## Supported Formats

| Flag | Source Format | Emitted Fact ID Prefix | Extracted Metadata |
| --- | --- | --- | --- |
| `idl` | Blink WebIDL (`.idl`) | `blink.idl.<snake_name>` | `[Exposed=...]`, `[RuntimeEnabled=...]` (`experimental`), `[CEReactions]`, `[AllowShared]`, `[Transferable]`, comment stripping |
| `css-json5` | Blink `css_properties.json5` | `blink.css.<snake_name>` | Precedence (matches `WorkOp.antt::css_cost_rank_v2` & `computed_style.cc`): `compositor_thread` (`compositor_only`/`compositor`/`is_compositable`/`compositable`) → `forced_reflow` (`layout_trigger`/`invalidate:{layout,reshape,inset,scrollbar-style}`) → `paint_invalidation` (`paint_trigger`/`paint_only`/`invalidate:{paint,visual-overflow,border-visual,color,text-decoration,border-outline-visited-color,outline,background-color,box-paint-property,accent-color,clip,filter-data,z-index}`) → `compositor_thread` (`invalidate:{compositing,transform-other,transform-data,has-transform}`) → `unspecified` (`layout_dependent` excluded); JSON5 key quoting, trailing-comma & comment stripping |
| `pdl` | CDP `.pdl` (`browser_protocol.pdl`, `js_protocol.pdl`) | `cdp.<domain>.<member>` | Domain inheritance, `deprecated > experimental > standard` precedence, acronym-aware `to_snake_case` |

## Commands

```bash
# Ingest to stdout
./verifier-rust/target/release/rattle_wasm_opt --ingest-spec pdl /path/to/browser_protocol.pdl

# Ingest to a facts.json file
./verifier-rust/target/release/rattle_wasm_opt --ingest-spec idl /path/to/spec.idl --out /tmp/idl.facts.json
./verifier-rust/target/release/rattle_wasm_opt --ingest-spec css-json5 /path/to/css_properties.json5 --out /tmp/css.facts.json
./verifier-rust/target/release/rattle_wasm_opt --ingest-spec pdl /path/to/browser_protocol.pdl --out /tmp/pdl.facts.json

# Diff two ingested snapshots (semantic semver bump classification)
./verifier-rust/target/release/rattle_wasm_opt --registry-diff /tmp/old.facts.json /tmp/new.facts.json

# Validate & rebuild committed registry artifacts
./verifier-rust/target/release/rattle_wasm_opt --registry-check buildop-registry
./verifier-rust/target/release/rattle_wasm_opt --registry-build buildop-registry
```

## Semantic Hash Stability

Every ingested fact carries a 16-character lowercase hex FNV-1a 64-bit `semantic_hash` (`registry::fnv1a_hex`) computed exclusively from:

```text
<id>\x1f<status>\x1f<sorted_exposed_in>\x1f<cost_class>
```

Formatting, comments, and whitespace changes leave `semantic_hash` untouched (`recommended_bump: "none"`). Changes to `exposed_in` or `cost_class` produce `breaking[]` (`recommended_bump: "major"`), `status` changes emit `lifecycle[]`, and newly added facts emit `added[]` (`recommended_bump: "minor"`).
