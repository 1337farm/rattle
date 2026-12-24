// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.
//
// Clean-room, zero-dependency BuildOp Registry v2 checker, builder, and semantic
// spec differ. Reuses `cdp_workop::parse_json`. Zero `.unwrap()`, zero warnings.

use std::fmt::Write as _;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::cdp_workop::{parse_json, JsonVal};

const REQUIRED_LICENSE: &str = "LicenseRef-DanielWhite-Mandatory-Attribution-1.0";

fn push_json_esc(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = std::fmt::Write::write_fmt(out, format_args!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
}

fn json_esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    push_json_esc(&mut out, s);
    out
}

/// Deterministic 64-bit FNV-1a hash rendered as 16 lowercase hex chars.
pub fn fnv1a_hex(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn jstr<'a>(v: &'a JsonVal, key: &str) -> Option<&'a str> {
    match v.get(key) {
        Some(JsonVal::Str(s)) => Some(s.as_str()),
        _ => None,
    }
}

fn jarr<'a>(v: &'a JsonVal, key: &str) -> &'a [JsonVal] {
    match v.get(key) {
        Some(JsonVal::Arr(a)) => a.as_slice(),
        _ => &[],
    }
}

fn severity_rank(s: &str) -> u8 {
    match s {
        "Info" => 1,
        "Warn" => 2,
        "Error" => 3,
        _ => 0,
    }
}

#[derive(Clone, Debug)]
struct PackMeta {
    id: String,
    axis: String,
    version: String,
    extends: Vec<String>,
    proof_refs: Vec<String>,
    content_hash: String,
    approx_tokens: u64,
    facts_raw: Vec<JsonVal>,
    rules_raw: Vec<JsonVal>,
    overrides_raw: Vec<JsonVal>,
}

fn discover_pack_dirs(root: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut stack = vec![root.to_path_buf()];
    let mut entries: Vec<PathBuf> = Vec::with_capacity(8);
    let mut visited: usize = 0;
    while let Some(dir) = stack.pop() {
        if !dir.is_dir() {
            continue;
        }
        visited += 1;
        if visited > 16_384 {
            return Err("registry directory scan limit (16384) exceeded".into());
        }
        if dir.join("pack.json").is_file() {
            out.push(dir.to_path_buf());
        }
        entries.clear();
        for entry in fs::read_dir(&dir)
            .map_err(|e| format!("read_dir {}: {e}", dir.display()))?
            .flatten()
        {
            let p = entry.path();
            if p.is_dir() {
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if name != "fixtures" && name != "diffs" && name != "cache" && name != "dist" {
                    entries.push(p);
                }
            }
        }
        entries.sort();
        stack.extend(entries.drain(..).rev());
    }
    Ok(())
}

fn load_pack(dir: &Path) -> Result<PackMeta, String> {
    let pack_txt = fs::read_to_string(dir.join("pack.json"))
        .map_err(|e| format!("read {}/pack.json: {e}", dir.display()))?;
    let pv = parse_json(&pack_txt)
        .map_err(|e| format!("parse {}/pack.json: {e}", dir.display()))?;
    let id = jstr(&pv, "id")
        .ok_or_else(|| format!("{}/pack.json missing string `id`", dir.display()))?
        .to_string();
    let axis = jstr(&pv, "axis")
        .ok_or_else(|| format!("{id}: missing string `axis`"))?
        .to_string();
    if !matches!(axis.as_str(), "language" | "runtime" | "contract") {
        return Err(format!("{id}: invalid `axis` `{axis}` (expected language|runtime|contract)"));
    }
    let version = jstr(&pv, "version")
        .ok_or_else(|| format!("{id}: missing string `version`"))?
        .to_string();
    let license = jstr(&pv, "license")
        .ok_or_else(|| format!("{id}: missing string `license`"))?;
    if license != REQUIRED_LICENSE {
        return Err(format!("{id}: license `{license}` != `{REQUIRED_LICENSE}`"));
    }
    let extends: Vec<String> = jarr(&pv, "extends")
        .iter()
        .filter_map(|x| match x {
            JsonVal::Str(s) => Some(s.to_owned()),
            _ => None,
        })
        .collect();
    let proof_refs: Vec<String> = jarr(&pv, "proof_refs")
        .iter()
        .filter_map(|x| match x {
            JsonVal::Str(s) => Some(s.to_owned()),
            _ => None,
        })
        .collect();
    for pr in &proof_refs {
        if !pr.starts_with("antt://") {
            return Err(format!("{id}: proof_ref `{pr}` must use logical `antt://` URI"));
        }
    }

    let facts_txt = fs::read_to_string(dir.join("facts.json"))
        .map_err(|e| format!("{id}: missing facts.json: {e}"))?;
    let fv = parse_json(&facts_txt).map_err(|e| format!("{id}/facts.json: {e}"))?;
    let facts_raw = match fv {
        JsonVal::Obj(_) => jarr(&fv, "facts").to_vec(),
        JsonVal::Arr(a) => a,
        _ => return Err(format!("{id}/facts.json must be object or array")),
    };

    let rules_txt = fs::read_to_string(dir.join("rules.json"))
        .map_err(|e| format!("{id}: missing rules.json: {e}"))?;
    let rv = parse_json(&rules_txt).map_err(|e| format!("{id}/rules.json: {e}"))?;
    let rules_raw = match rv {
        JsonVal::Obj(_) => jarr(&rv, "rules").to_vec(),
        JsonVal::Arr(a) => a,
        _ => return Err(format!("{id}/rules.json must be object or array")),
    };

    let overrides_path = dir.join("overrides.json");
    let (overrides_txt, overrides_raw) = if overrides_path.is_file() {
        let t = fs::read_to_string(&overrides_path)
            .map_err(|e| format!("{id}: read overrides.json: {e}"))?;
        let ov = parse_json(&t).map_err(|e| format!("{id}/overrides.json: {e}"))?;
        let list = match ov {
            JsonVal::Obj(_) => jarr(&ov, "overrides").to_vec(),
            JsonVal::Arr(a) => a,
            _ => return Err(format!("{id}/overrides.json must be object or array")),
        };
        (t, list)
    } else {
        (String::new(), Vec::with_capacity(0))
    };

    let agent_path = dir.join("AGENT.md");
    if !agent_path.is_file() {
        return Err(format!("{id}: missing AGENT.md"));
    }
    let agent_txt =
        fs::read_to_string(&agent_path).map_err(|e| format!("{id}: read AGENT.md: {e}"))?;
    let fixture_path = dir.join("fixtures").join("expect.json");
    if !fixture_path.is_file() {
        return Err(format!("{id}: missing fixtures/expect.json"));
    }
    let fx_txt = fs::read_to_string(&fixture_path)
        .map_err(|e| format!("{id}: read fixtures/expect.json: {e}"))?;
    let fx_val = parse_json(&fx_txt).map_err(|e| format!("{id}/fixtures/expect.json: {e}"))?;
    let cases = jarr(&fx_val, "cases");
    if cases.is_empty() {
        return Err(format!("{id}: fixtures/expect.json must contain at least 1 case"));
    }
    for (ci, case) in cases.iter().enumerate() {
        let cname = jstr(case, "name").unwrap_or("");
        if cname.trim().is_empty() {
            return Err(format!("{id}: fixtures/expect.json cases[{ci}] missing non-empty `name`"));
        }
        if jstr(case, "input").is_none() {
            return Err(format!("{id}: fixtures/expect.json case `{cname}` missing string `input`"));
        }
        let has_present = jstr(case, "expect_present").map(|s| !s.trim().is_empty()).unwrap_or(false);
        let has_absent = jstr(case, "expect_absent").map(|s| !s.trim().is_empty()).unwrap_or(false);
        if !has_present && !has_absent {
            return Err(format!(
                "{id}: fixtures/expect.json case `{cname}` must specify `expect_present` or `expect_absent`"
            ));
        }
    }

    let mut hash_buf = Vec::with_capacity(256);
    hash_buf.extend_from_slice(pack_txt.as_bytes());
    hash_buf.extend_from_slice(facts_txt.as_bytes());
    hash_buf.extend_from_slice(rules_txt.as_bytes());
    hash_buf.extend_from_slice(overrides_txt.as_bytes());
    let content_hash = fnv1a_hex(&hash_buf);
    let total_bytes = (pack_txt.len() + facts_txt.len() + rules_txt.len() + agent_txt.len()) as u64;
    let approx_tokens = (total_bytes + 3) / 4;

    Ok(PackMeta {
        id,
        axis,
        version,
        extends,
        proof_refs,
        content_hash,
        approx_tokens,
        facts_raw,
        rules_raw,
        overrides_raw,
    })
}

fn load_all_packs(root: &Path) -> Result<BTreeMap<String, PackMeta>, String> {
    let mut dirs = Vec::new();
    discover_pack_dirs(&root.join("packs"), &mut dirs)?;
    let mut packs = BTreeMap::new();
    for d in dirs {
        let meta = load_pack(&d)?;
        if packs.contains_key(&meta.id) {
            return Err(format!("duplicate pack id `{}`", meta.id));
        }
        packs.insert(meta.id.to_owned(), meta);
    }
    Ok(packs)
}

fn topo_resolve(
    wanted: &[String],
    packs: &BTreeMap<String, PackMeta>,
) -> Result<Vec<String>, String> {
    let mut state: BTreeMap<&str, u8> = BTreeMap::new();
    let mut order = Vec::new();

    fn dfs<'a>(
        id: &'a str,
        packs: &'a BTreeMap<String, PackMeta>,
        state: &mut BTreeMap<&'a str, u8>,
        order: &mut Vec<String>,
    ) -> Result<(), String> {
        let st = state.get(id).copied().unwrap_or(0);
        if st == 2 {
            return Ok(());
        }
        if st == 1 {
            return Err(format!("cycle detected in pack `extends` DAG at `{id}`"));
        }
        let meta = packs
            .get(id)
            .ok_or_else(|| format!("unknown pack `{id}` referenced in extends/profile"))?;
        state.insert(meta.id.as_str(), 1);
        for dep in &meta.extends {
            dfs(dep.as_str(), packs, state, order)?;
        }
        state.insert(meta.id.as_str(), 2);
        order.push(meta.id.clone());
        Ok(())
    }

    for id in wanted {
        dfs(id, packs, &mut state, &mut order)?;
    }
    Ok(order)
}

fn json_val_to_string(root: &JsonVal) -> String {
    enum Frame<'a> {
        Val(&'a JsonVal),
        Raw(&'static str),
        Key(&'a str),
    }
    let mut out = String::new();
    let mut stack = vec![Frame::Val(root)];
    while let Some(frame) = stack.pop() {
        match frame {
            Frame::Raw(s) => out.push_str(s),
            Frame::Key(k) => {
                out.push('"');
                push_json_esc(&mut out, k);
                out.push_str("\":");
            }
            Frame::Val(v) => match v {
                JsonVal::Null => out.push_str("null"),
                JsonVal::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
                JsonVal::Num(n) => {
                    if n.is_finite() && n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
                        let _ = std::fmt::Write::write_fmt(&mut out, format_args!("{}", *n as i64));
                    } else if n.is_finite() {
                        let _ = std::fmt::Write::write_fmt(&mut out, format_args!("{n}"));
                    } else {
                        out.push_str("null");
                    }
                }
                JsonVal::Str(s) => {
                    out.push('"');
                    push_json_esc(&mut out, s);
                    out.push('"');
                }
                JsonVal::Arr(a) => {
                    out.push('[');
                    stack.push(Frame::Raw("]"));
                    for (idx, item) in a.iter().enumerate().rev() {
                        stack.push(Frame::Val(item));
                        if idx > 0 {
                            stack.push(Frame::Raw(","));
                        }
                    }
                }
                JsonVal::Obj(pairs) => {
                    out.push('{');
                    stack.push(Frame::Raw("}"));
                    for (idx, (k, val)) in pairs.iter().enumerate().rev() {
                        stack.push(Frame::Val(val));
                        stack.push(Frame::Key(k));
                        if idx > 0 {
                            stack.push(Frame::Raw(","));
                        }
                    }
                }
            },
        }
    }
    out
}

pub fn check_registry(root: &Path) -> Result<(usize, usize, usize), String> {
    let packs = load_all_packs(root)?;
    let all_ids: Vec<String> = packs.keys().cloned().collect();
    let _ = topo_resolve(&all_ids, &packs)?;

    let mut fact_ids: BTreeSet<&str> = BTreeSet::new();
    let mut rule_codes: BTreeSet<&str> = BTreeSet::new();
    for meta in packs.values() {
        for f in &meta.facts_raw {
            let fid = jstr(f, "id")
                .ok_or_else(|| format!("{}: fact missing string `id`", meta.id))?;
            if !fact_ids.insert(fid) {
                return Err(format!("duplicate fact id `{fid}` (in `{}`)", meta.id));
            }
            if jstr(f, "status").is_none() {
                return Err(format!("{}: fact `{fid}` missing string `status`", meta.id));
            }
            let sh = jstr(f, "semantic_hash")
                .ok_or_else(|| format!("{}: fact `{fid}` missing string `semantic_hash`", meta.id))?;
            if sh.len() != 16
                || !sh.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return Err(format!(
                    "{}: fact `{fid}` invalid `semantic_hash` `{sh}` (expected 16 lowercase hex chars)",
                    meta.id
                ));
            }
        }
        for r in &meta.rules_raw {
            let code = jstr(r, "code")
                .ok_or_else(|| format!("{}: rule missing string `code`", meta.id))?;
            if !rule_codes.insert(code) {
                return Err(format!("duplicate rule code `{code}` (in `{}`)", meta.id));
            }
            let sev = jstr(r, "severity")
                .ok_or_else(|| format!("{}: rule `{code}` missing string `severity`", meta.id))?;
            if severity_rank(sev) == 0 {
                return Err(format!(
                    "{}: rule `{code}` invalid severity `{sev}` (expected Info|Warn|Error)",
                    meta.id
                ));
            }
            if jstr(r, "remediation").map(|s| s.trim().is_empty()).unwrap_or(true) {
                return Err(format!("{}: rule `{code}` missing non-empty `remediation`", meta.id));
            }
        }
    }

    // Verify every rule's `triggers` reference an actually declared fact id.
    for meta in packs.values() {
        for r in &meta.rules_raw {
            let code = jstr(r, "code").unwrap_or("?");
            for trig in jarr(r, "triggers") {
                if let JsonVal::Str(tid) = trig {
                    if !fact_ids.contains(tid.as_str()) {
                        return Err(format!(
                            "{}: rule `{code}` references undeclared trigger fact `{tid}`",
                            meta.id
                        ));
                    }
                }
            }
        }
    }

    let profiles_dir = root.join("profiles");
    if profiles_dir.is_dir() {
        let mut profs: Vec<PathBuf> = fs::read_dir(&profiles_dir)
            .map_err(|e| format!("read_dir profiles: {e}"))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
            .collect();
        profs.sort();
        for pp in profs {
            let txt = fs::read_to_string(&pp)
                .map_err(|e| format!("read {}: {e}", pp.display()))?;
            let pv = parse_json(&txt).map_err(|e| format!("parse {}: {e}", pp.display()))?;
            let wanted: Vec<String> = jarr(&pv, "packs")
                .iter()
                .filter_map(|x| match x {
                    JsonVal::Str(s) => Some(s.to_owned()),
                    _ => None,
                })
                .collect();
            let _ = topo_resolve(&wanted, &packs)?;
        }
    }

    // Verify every `antt://wasm_refinement/<Mod>#<thm>` resolves to a real declaration
    // when the sibling `plugins/wasm-backend/specs/src` directory is present.
    let antt_src = root
        .parent()
        .map(|p| p.join("plugins").join("wasm-backend").join("specs").join("src"));
    if let Some(asrc) = antt_src.filter(|p| p.is_dir()) {
        let mut decl_buf = String::new();
        for meta in packs.values() {
            for pr in &meta.proof_refs {
                if let Some(rest) = pr.strip_prefix("antt://wasm_refinement/") {
                    if let Some((mod_name, thm)) = rest.split_once('#') {
                        let mut fname = String::with_capacity(mod_name.len() + 5); let _ = write!(fname, "{mod_name}.antt"); let mpath = asrc.join(fname);
                        let txt = fs::read_to_string(&mpath).map_err(|e| {
                            { let mut em = String::with_capacity(meta.id.len() + pr.len() + 32); let _ = write!(em, "{}: proof_ref `{pr}` module missing ({e})", meta.id); em }
                        })?;
                        decl_buf.clear();
                        decl_buf.push_str("pub ");
                        decl_buf.push_str(thm);
                        decl_buf.push(' ');
                        let has_sp = txt.contains(&decl_buf);
                        decl_buf.pop();
                        decl_buf.push(':');
                        let has_col = txt.contains(&decl_buf);
                        if !has_sp && !has_col {
                            return Err(format!(
                                "{}: proof_ref `{pr}` theorem `{thm}` not found in {}.antt",
                                meta.id, mod_name
                            ));
                        }
                    }
                }
            }
        }
    }

    Ok((packs.len(), fact_ids.len(), rule_codes.len()))
}

fn render_profile_spec(
    profile_name: &str,
    resolved: &[String],
    packs: &BTreeMap<String, PackMeta>,
) -> String {
    use std::fmt::Write;
    let mut facts_map: BTreeMap<&str, String> = BTreeMap::new();
    let mut rules_map: BTreeMap<&str, String> = BTreeMap::new();
    let mut proof_refs: BTreeSet<&str> = BTreeSet::new();
    let mut packs_buf = String::new();

    for pid in resolved {
        if let Some(m) = packs.get(pid) {
            if !packs_buf.is_empty() {
                packs_buf.push(',');
            }
            let _ = write!(
                packs_buf,
                "{{\"id\":\"{}\",\"version\":\"{}\",\"hash\":\"{}\"}}",
                json_esc(&m.id),
                json_esc(&m.version),
                json_esc(&m.content_hash)
            );
            for pr in &m.proof_refs {
                proof_refs.insert(pr.as_str());
            }
            for f in &m.facts_raw {
                if let Some(fid) = jstr(f, "id") {
                    facts_map.insert(fid, json_val_to_string(f));
                }
            }
            for r in &m.rules_raw {
                if let Some(code) = jstr(r, "code") {
                    rules_map.insert(code, json_val_to_string(r));
                }
            }
            for ov in &m.overrides_raw {
                if let Some(fid) = jstr(ov, "id") {
                    facts_map.insert(fid, json_val_to_string(ov));
                }
                if let Some(code) = jstr(ov, "code") {
                    rules_map.insert(code, json_val_to_string(ov));
                }
            }
        }
    }

    let mut hash_input = String::with_capacity(packs_buf.len() + 64);
    hash_input.push_str(&packs_buf);
    hash_input.push('\n');
    for (i, v) in facts_map.values().enumerate() {
        if i > 0 {
            hash_input.push(',');
        }
        hash_input.push_str(v);
    }
    hash_input.push('\n');
    for (i, v) in rules_map.values().enumerate() {
        if i > 0 {
            hash_input.push(',');
        }
        hash_input.push_str(v);
    }
    let body_hash = fnv1a_hex(hash_input.as_bytes());

    let mut out = String::with_capacity(hash_input.len() + 256);
    let _ = write!(
        out,
        "{{\"schema\":\"buildop.spec.v1\",\"license\":\"{}\",\"profile\":\"{}\",\"spec_hash\":\"{}\",\"packs\":[{}],\"proof_refs\":[",
        REQUIRED_LICENSE,
        json_esc(profile_name),
        body_hash,
        packs_buf,
    );
    for (i, pr) in proof_refs.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('"');
        out.push_str(&json_esc(pr));
        out.push('"');
    }
    out.push_str("],\"facts\":[");
    for (i, v) in facts_map.values().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(v);
    }
    out.push_str("],\"rules\":[");
    for (i, v) in rules_map.values().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(v);
    }
    out.push_str("]}\n");
    out
}

pub fn build_registry(
    root: &Path,
    only_profile: Option<&str>,
    out_override: Option<&Path>,
) -> Result<Vec<(String, PathBuf)>, String> {
    let packs = load_all_packs(root)?;
    let _ = check_registry(root)?;

    let mut written = Vec::new();
    if out_override.is_none() {
        use std::fmt::Write;
        let mut idx_json = String::new();
        let _ = write!(
            idx_json,
            "{{\"schema\":\"buildop.index.v1\",\"license\":\"{}\",\"note\":\"Read dist/<profile>.spec.json instead of crawling all packs/diffs.\",\"packs\":[",
            REQUIRED_LICENSE,
        );
        for (i, m) in packs.values().enumerate() {
            if i > 0 {
                idx_json.push(',');
            }
            let _ = write!(
                idx_json,
                "{{\"id\":\"{}\",\"axis\":\"{}\",\"version\":\"{}\",\"hash\":\"{}\",\"approx_tokens\":{},\"facts\":{},\"rules\":{}}}",
                json_esc(&m.id),
                json_esc(&m.axis),
                json_esc(&m.version),
                json_esc(&m.content_hash),
                m.approx_tokens,
                m.facts_raw.len(),
                m.rules_raw.len(),
            );
        }
        idx_json.push_str("]}\n");
        let dist_dir = root.join("dist");
        fs::create_dir_all(&dist_dir).map_err(|e| format!("create dist/: {e}"))?;
        let idx_path = root.join("INDEX.json");
        fs::write(&idx_path, idx_json).map_err(|e| format!("write INDEX.json: {e}"))?;
        written.push(("INDEX".to_string(), idx_path));
    }

    let profiles_dir = root.join("profiles");
    let mut profs: Vec<PathBuf> = fs::read_dir(&profiles_dir)
        .map_err(|e| format!("read_dir profiles: {e}"))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    profs.sort();

    for pp in profs {
        let stem = pp
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("profile")
            .to_owned();
        if let Some(target) = only_profile {
            if stem != target {
                continue;
            }
        }
        let txt = fs::read_to_string(&pp).map_err(|e| format!("read {}: {e}", pp.display()))?;
        let pv = parse_json(&txt).map_err(|e| format!("parse {}: {e}", pp.display()))?;
        let wanted: Vec<String> = jarr(&pv, "packs")
            .iter()
            .filter_map(|x| match x {
                JsonVal::Str(s) => Some(s.to_owned()),
                _ => None,
            })
            .collect();
        let resolved = topo_resolve(&wanted, &packs)?;
        let rendered = render_profile_spec(&stem, &resolved, &packs);
        let out_path = if let Some(ov) = out_override {
            ov.to_path_buf()
        } else {
            { let mut fname = String::with_capacity(stem.len() + 10); let _ = write!(fname, "{stem}.spec.json"); root.join("dist").join(fname) }
        };
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
            }
        }
        fs::write(&out_path, rendered).map_err(|e| format!("write {}: {e}", out_path.display()))?;
        written.push((stem, out_path));
    }
    Ok(written)
}

/// Computes a structured delta (`breaking`, `lifecycle`, `added`, `metadata`)
/// across BOTH `facts[]` and `rules[]` between two built `buildop.spec.v1` JSON files.
pub fn diff_built_specs(old_json: &str, new_json: &str) -> Result<String, String> {
    let ov = parse_json(old_json).map_err(|e| format!("parse old spec: {e}"))?;
    let nv = parse_json(new_json).map_err(|e| format!("parse new spec: {e}"))?;

    use std::fmt::Write;
    let mut old_facts: BTreeMap<&str, &JsonVal> = BTreeMap::new();
    let mut new_facts: BTreeMap<&str, &JsonVal> = BTreeMap::new();
    for f in jarr(&ov, "facts") {
        if let Some(id) = jstr(f, "id") {
            old_facts.insert(id, f);
        }
    }
    for f in jarr(&nv, "facts") {
        if let Some(id) = jstr(f, "id") {
            new_facts.insert(id, f);
        }
    }

    let mut old_rules: BTreeMap<&str, &JsonVal> = BTreeMap::new();
    let mut new_rules: BTreeMap<&str, &JsonVal> = BTreeMap::new();
    for r in jarr(&ov, "rules") {
        if let Some(code) = jstr(r, "code") {
            old_rules.insert(code, r);
        }
    }
    for r in jarr(&nv, "rules") {
        if let Some(code) = jstr(r, "code") {
            new_rules.insert(code, r);
        }
    }

    let mut breaking = String::new();
    let mut removed = String::new();
    let mut lifecycle = String::new();
    let mut cost_class_changes = String::new();
    let mut semantic_hash_changes = String::new();
    let mut added = String::new();
    let mut metadata = String::new();

    let mut added_count: usize = 0;
    let mut removed_count: usize = 0;
    let mut changed_status_count: usize = 0;
    let mut changed_cost_class_count: usize = 0;
    let mut changed_semantic_hash_count: usize = 0;
    let mut metadata_count: usize = 0;

    let push_quoted = |buf: &mut String, prefix: &str, val: &str| {
        if !buf.is_empty() {
            buf.push(',');
        }
        buf.push('"');
        buf.push_str(prefix);
        buf.push_str(&json_esc(val));
        buf.push('"');
    };
    let push_change = |buf: &mut String, id: &str, from: &str, to: &str| {
        if !buf.is_empty() {
            buf.push(',');
        }
        let _ = write!(
            buf,
            "{{\"id\":\"{}\",\"from\":\"{}\",\"to\":\"{}\"}}",
            json_esc(id),
            json_esc(from),
            json_esc(to)
        );
    };

    for (&id, &nf) in &new_facts {
        match old_facts.get(id) {
            None => {
                push_quoted(&mut added, "", id);
                added_count += 1;
            }
            Some(&of) => {
                let os = jstr(of, "status").unwrap_or("");
                let ns = jstr(nf, "status").unwrap_or("");
                let oc = jstr(of, "cost_class").unwrap_or("");
                let nc = jstr(nf, "cost_class").unwrap_or("");
                let oh = jstr(of, "semantic_hash").unwrap_or("");
                let nh = jstr(nf, "semantic_hash").unwrap_or("");

                let mut any_structured = false;
                if os != ns {
                    push_change(&mut lifecycle, id, os, ns);
                    changed_status_count += 1;
                    any_structured = true;
                }
                if oc != nc {
                    push_change(&mut cost_class_changes, id, oc, nc);
                    changed_cost_class_count += 1;
                    any_structured = true;
                }
                if !oh.is_empty() && !nh.is_empty() && oh != nh {
                    push_change(&mut semantic_hash_changes, id, oh, nh);
                    changed_semantic_hash_count += 1;
                    if os == ns {
                        push_quoted(&mut breaking, "", id);
                    }
                    any_structured = true;
                }
                if !any_structured && json_val_to_string(of) != json_val_to_string(nf) {
                    push_quoted(&mut metadata, "", id);
                    metadata_count += 1;
                }
            }
        }
    }
    for &id in old_facts.keys() {
        if !new_facts.contains_key(id) {
            push_quoted(&mut removed, "", id);
            push_quoted(&mut breaking, "", id);
            removed_count += 1;
        }
    }

    for (&code, &nr) in &new_rules {
        match old_rules.get(code) {
            None => {
                push_quoted(&mut added, "rule:", code);
                added_count += 1;
            }
            Some(&or) => {
                let osev = severity_rank(jstr(or, "severity").unwrap_or(""));
                let nsev = severity_rank(jstr(nr, "severity").unwrap_or(""));
                if nsev > osev {
                    push_quoted(&mut breaking, "rule:", code);
                } else if json_val_to_string(or) != json_val_to_string(nr) {
                    push_quoted(&mut metadata, "rule:", code);
                    metadata_count += 1;
                }
            }
        }
    }
    for &code in old_rules.keys() {
        if !new_rules.contains_key(code) {
            push_quoted(&mut removed, "rule:", code);
            push_quoted(&mut breaking, "rule:", code);
            removed_count += 1;
        }
    }

    let bump = if !breaking.is_empty() || changed_cost_class_count > 0 {
        "major"
    } else if !lifecycle.is_empty() || !added.is_empty() {
        "minor"
    } else if !metadata.is_empty() {
        "patch"
    } else {
        "none"
    };

    Ok(format!(
        "{{\"schema\":\"buildop.diff.v1\",\"recommended_bump\":\"{}\",\"counts\":{{\"old_facts\":{},\"new_facts\":{},\"added\":{},\"removed\":{},\"changed_status\":{},\"changed_cost_class\":{},\"changed_semantic_hash\":{},\"metadata\":{}}},\"breaking\":[{}],\"removed\":[{}],\"lifecycle\":[{}],\"cost_class_changes\":[{}],\"semantic_hash_changes\":[{}],\"added\":[{}],\"metadata\":[{}]}}\n",
        bump,
        old_facts.len(),
        new_facts.len(),
        added_count,
        removed_count,
        changed_status_count,
        changed_cost_class_count,
        changed_semantic_hash_count,
        metadata_count,
        breaking,
        removed,
        lifecycle,
        cost_class_changes,
        semantic_hash_changes,
        added,
        metadata
    ))
}
