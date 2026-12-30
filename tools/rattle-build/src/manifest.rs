//! Normative `Rattle.toml` schema parser.

use crate::error::{Error, Result};
use crate::target::{HostFactRequirements, HostFacts, TargetTriple};
use crate::toml_codec::{parse_toml, TomlDoc, TomlVal};
use std::collections::BTreeMap;
use std::path::Path;

/// Exact 16 flag names from `rattle/bazel/limits.bzl@3237c1496`.
pub const LIMIT_KEYS: [&str; 16] = [
    "max_constant_steps",
    "max_copied_static_bytes",
    "max_expanded_bytes",
    "max_foreign_types",
    "max_guarded_alternatives",
    "max_implied_bounds",
    "max_interpreted_block_bytes",
    "max_interpreted_call_depth",
    "max_interpreted_elements",
    "max_interpreted_steps",
    "max_macro_depth",
    "max_macro_steps",
    "max_nested_screenings",
    "max_nested_solvers",
    "max_type_depth",
    "search_depth",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrateKind {
    Lib,
    Bin,
    AnttOnly,
}

impl CrateKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lib => "lib",
            Self::Bin => "bin",
            Self::AnttOnly => "antt-only",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckedReleaseMode {
    Off,
    Take,
    Record,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageConfig {
    pub name: String,
    pub crate_name: String,
    pub kind: CrateKind,
    pub root: Option<String>,
    pub edition: Option<String>,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildConfig {
    pub uses_core: bool,
    pub sliced: bool,
    pub const_eval: bool,
    pub large: bool,
    pub needs_type_depth: Option<u64>,
    pub proof_megabytes: Option<u64>,
    pub threads: u32,
    pub processor: Option<String>,
    pub unproved_modules: Vec<String>,
    pub features: Vec<String>,
    pub debug_assertions: bool,
    pub env: BTreeMap<String, String>,
    pub limits: BTreeMap<String, u64>,
    pub is_compiler_crate: bool,
}

impl Default for BuildConfig {
    fn default() -> Self {
        Self {
            uses_core: true,
            sliced: false,
            const_eval: false,
            large: false,
            needs_type_depth: None,
            proof_megabytes: None,
            threads: 1,
            processor: None,
            unproved_modules: Vec::new(),
            features: Vec::new(),
            debug_assertions: true,
            env: BTreeMap::new(),
            limits: BTreeMap::new(),
            is_compiler_crate: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofConfig {
    pub checked_logic: Option<String>,
    pub checked_release_mode: CheckedReleaseMode,
    pub axioms: Vec<String>,
    pub logic_axioms: Vec<String>,
    pub host_requirements: HostFactRequirements,
}

impl Default for ProofConfig {
    fn default() -> Self {
        Self {
            checked_logic: None,
            checked_release_mode: CheckedReleaseMode::Off,
            axioms: Vec::new(),
            logic_axioms: Vec::new(),
            host_requirements: HostFactRequirements::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetPluginSpec {
    pub executable: String,
    pub strip_custom: bool,
    pub preserve_custom_sections: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetConfig {
    pub host_facts: HostFacts,
    pub plugins: Vec<TargetPluginSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestConfig {
    pub name: String,
    pub harness: Option<String>,
    pub io_harness: Option<String>,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub package: PackageConfig,
    pub dependencies: BTreeMap<String, String>,
    pub dev_dependencies: BTreeMap<String, String>,
    pub build: BuildConfig,
    pub proof: ProofConfig,
    pub targets: BTreeMap<TargetTriple, TargetConfig>,
    pub tests: Vec<TestConfig>,
}

impl Manifest {
    pub fn from_file(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Self::parse(&text)
    }

    pub fn parse(input: &str) -> Result<Self> {
        let doc = parse_toml(input)?;
        let pkg_tbl = doc
            .get("package")
            .and_then(TomlVal::as_table)
            .ok_or_else(|| Error::Config("missing required `[package]` table".to_string()))?;

        let name = req_str(pkg_tbl, "name")?;
        let crate_name = opt_str(pkg_tbl, "crate_name").unwrap_or_else(|| name.replace('-', "_"));
        let kind = match opt_str(pkg_tbl, "kind").as_deref().unwrap_or("lib") {
            "lib" => CrateKind::Lib,
            "bin" => CrateKind::Bin,
            "antt-only" => CrateKind::AnttOnly,
            other => {
                return Err(Error::Config(format!(
                    "invalid package.kind `{other}` (expected `lib`, `bin`, or `antt-only`)"
                )))
            }
        };
        let package = PackageConfig {
            name,
            crate_name,
            kind,
            root: opt_str(pkg_tbl, "root"),
            edition: opt_str(pkg_tbl, "edition"),
            version: opt_str(pkg_tbl, "version").unwrap_or_else(|| "0.1.0".to_string()),
        };

        let dependencies = parse_dep_map(doc.get("dependencies"))?;
        let dev_dependencies = parse_dep_map(doc.get("dev-dependencies"))?;

        let mut build = BuildConfig::default();
        if let Some(bt) = doc.get("build").and_then(TomlVal::as_table) {
            if let Some(v) = bt.get("uses_core").and_then(TomlVal::as_bool) {
                build.uses_core = v;
            }
            if let Some(v) = bt.get("sliced").and_then(TomlVal::as_bool) {
                build.sliced = v;
            }
            if let Some(v) = bt.get("const_eval").and_then(TomlVal::as_bool) {
                build.const_eval = v;
            }
            if let Some(v) = bt.get("large").and_then(TomlVal::as_bool) {
                build.large = v;
            }
            if let Some(v) = bt.get("is_compiler_crate").and_then(TomlVal::as_bool) {
                build.is_compiler_crate = v;
            }
            if let Some(v) = bt.get("needs_type_depth").and_then(TomlVal::as_u64) {
                build.needs_type_depth = Some(v);
            }
            if let Some(v) = bt.get("proof_megabytes").and_then(TomlVal::as_u64) {
                build.proof_megabytes = Some(v);
            }
            if let Some(raw_t) = bt.get("threads") {
                let v = raw_t.as_u64().ok_or_else(|| {
                    Error::Config("`build.threads` must be a positive integer".to_string())
                })?;
                let clamped = u32::try_from(v.max(1)).map_err(|_| {
                    Error::Config(format!("`build.threads` exceeds u32::MAX: {v}"))
                })?;
                build.threads = clamped;
            }
            build.processor = opt_str(bt, "processor");
            build.unproved_modules = parse_str_arr(bt.get("unproved_modules"), "build.unproved_modules")?;
            build.features = parse_str_arr(bt.get("features"), "build.features")?;
            if let Some(v) = bt.get("debug_assertions").and_then(TomlVal::as_bool) {
                build.debug_assertions = v;
            }
            build.env = parse_str_map(bt.get("env"), "build.env")?;

            if let Some(lt) = bt.get("limits").and_then(TomlVal::as_table) {
                for (k, v) in lt {
                    if !LIMIT_KEYS.contains(&k.as_str()) {
                        return Err(Error::Config(format!(
                            "unknown `[build.limits]` key `{k}`"
                        )));
                    }
                    let num = v.as_u64().ok_or_else(|| {
                        Error::Config(format!("`[build.limits].{k}` must be an unsigned integer"))
                    })?;
                    build.limits.insert(k.clone(), num);
                }
            }
        }

        let mut proof = ProofConfig::default();
        if let Some(pt) = doc.get("proof").and_then(TomlVal::as_table) {
            proof.checked_logic = opt_str(pt, "checked_logic");
            if let Some(mode) = opt_str(pt, "checked_release_mode") {
                proof.checked_release_mode = match mode.as_str() {
                    "off" => CheckedReleaseMode::Off,
                    "take" => CheckedReleaseMode::Take,
                    "record" => CheckedReleaseMode::Record,
                    other => {
                        return Err(Error::Config(format!(
                            "invalid `proof.checked_release_mode` `{other}`"
                        )))
                    }
                };
            }
            proof.axioms = parse_str_arr(pt.get("axioms"), "proof.axioms")?;
            proof.logic_axioms = parse_str_arr(pt.get("logic_axioms"), "proof.logic_axioms")?;
            proof.host_requirements = HostFactRequirements {
                requires_64bit_pointers: pt
                    .get("requires_64bit_pointers")
                    .and_then(TomlVal::as_bool)
                    .unwrap_or(false),
                requires_mapping: pt
                    .get("requires_mapping")
                    .and_then(TomlVal::as_bool)
                    .unwrap_or(false),
                requires_threads: pt
                    .get("requires_threads")
                    .and_then(TomlVal::as_bool)
                    .unwrap_or(false),
                requires_syscalls: pt
                    .get("requires_syscalls")
                    .and_then(TomlVal::as_bool)
                    .unwrap_or(false),
            };
        }

        let mut targets = BTreeMap::new();
        if let Some(tt) = doc.get("target").and_then(TomlVal::as_table) {
            for (raw_triple, tv) in tt {
                let triple = TargetTriple::parse(raw_triple)?;
                let tbl = tv.as_table().ok_or_else(|| {
                    Error::Config(format!("`[target.\"{raw_triple}\"]` must be a table"))
                })?;
                let mut facts = triple.default_host_facts();
                if let Some(b) = tbl.get("has_64bit_pointers").and_then(TomlVal::as_bool) {
                    facts.has_64bit_pointers = b;
                }
                if let Some(b) = tbl.get("supports_mapping").and_then(TomlVal::as_bool) {
                    facts.supports_mapping = b;
                }
                if let Some(b) = tbl.get("supports_threads").and_then(TomlVal::as_bool) {
                    facts.supports_threads = b;
                }
                if let Some(b) = tbl.get("supports_syscalls").and_then(TomlVal::as_bool) {
                    facts.supports_syscalls = b;
                }
                let mut plugins = Vec::new();
                if let Some(arr) = tbl.get("plugin").and_then(TomlVal::as_arr) {
                    for item in arr {
                        let pt = item.as_table().ok_or_else(|| {
                            Error::Config("`[[target.*.plugin]]` must be a table".to_string())
                        })?;
                        let executable = req_str(pt, "executable")?;
                        let strip_custom = pt
                            .get("strip_custom")
                            .and_then(TomlVal::as_bool)
                            .unwrap_or(false);
                        let mut preserve = parse_str_arr(pt.get("preserve_custom_sections"), "target.plugin.preserve_custom_sections")?;
                        if !preserve.iter().any(|s| s == "rattle_sab_layout") {
                            preserve.push("rattle_sab_layout".to_string());
                        }
                        plugins.push(TargetPluginSpec {
                            executable,
                            strip_custom,
                            preserve_custom_sections: preserve,
                        });
                    }
                }
                targets.insert(
                    triple,
                    TargetConfig {
                        host_facts: facts,
                        plugins,
                    },
                );
            }
        }

        let mut tests = Vec::new();
        if let Some(arr) = doc.get("test").and_then(TomlVal::as_arr) {
            for item in arr {
                let tt = item
                    .as_table()
                    .ok_or_else(|| Error::Config("`[[test]]` must be a table".to_string()))?;
                tests.push(TestConfig {
                    name: req_str(tt, "name")?,
                    harness: opt_str(tt, "harness"),
                    io_harness: opt_str(tt, "io_harness"),
                    timeout_secs: tt
                        .get("timeout_secs")
                        .and_then(TomlVal::as_u64)
                        .unwrap_or(60),
                });
            }
        }

        Ok(Self {
            package,
            dependencies,
            dev_dependencies,
            build,
            proof,
            targets,
            tests,
        })
    }

    pub fn host_facts_for(&self, triple: TargetTriple) -> HostFacts {
        self.targets
            .get(&triple)
            .map(|t| t.host_facts.clone())
            .unwrap_or_else(|| triple.default_host_facts())
    }
}

fn req_str(tbl: &TomlDoc, key: &str) -> Result<String> {
    tbl.get(key)
        .and_then(TomlVal::as_str)
        .map(ToOwned::to_owned)
        .ok_or_else(|| Error::Config(format!("missing required string key `{key}`")))
}

fn opt_str(tbl: &TomlDoc, key: &str) -> Option<String> {
    tbl.get(key).and_then(TomlVal::as_str).map(ToOwned::to_owned)
}

fn parse_str_arr(val: Option<&TomlVal>, key: &str) -> Result<Vec<String>> {
    let Some(v) = val else {
        return Ok(Vec::new());
    };
    let arr = v
        .as_arr()
        .ok_or_else(|| Error::Config(format!("`{key}` must be an array of strings")))?;
    let mut out = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let s = item.as_str().ok_or_else(|| {
            Error::Config(format!("`{key}[{idx}]` must be a string"))
        })?;
        out.push(s.to_owned());
    }
    Ok(out)
}

fn parse_dep_map(val: Option<&TomlVal>) -> Result<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    if let Some(tbl) = val.and_then(TomlVal::as_table) {
        for (k, v) in tbl {
            if let Some(s) = v.as_str() {
                out.insert(k.clone(), s.to_string());
            } else if let Some(sub) = v.as_table() {
                if let Some(p) = sub.get("path").and_then(TomlVal::as_str) {
                    out.insert(k.clone(), format!("path:{p}"));
                } else {
                    return Err(Error::Config(format!(
                        "invalid dependency entry for `{k}`: table must include string `path`"
                    )));
                }
            } else {
                return Err(Error::Config(format!(
                    "invalid dependency entry for `{k}`: expected string or {{ path = ... }} table"
                )));
            }
        }
    }
    Ok(out)
}

fn parse_str_map(val: Option<&TomlVal>, key: &str) -> Result<BTreeMap<String, String>> {
    let Some(v) = val else {
        return Ok(BTreeMap::new());
    };
    let tbl = v
        .as_table()
        .ok_or_else(|| Error::Config(format!("`{key}` must be a table of strings")))?;
    let mut out = BTreeMap::new();
    for (k, entry) in tbl {
        let s = entry.as_str().ok_or_else(|| {
            Error::Config(format!("`{key}.{k}` must be a string"))
        })?;
        out.insert(k.clone(), s.to_string());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_manifest_and_rejects_unknown_limit() {
        let m = Manifest::parse(
            r#"
[package]
name = "hello-world"
kind = "bin"

[build]
sliced = false
[build.limits]
max_type_depth = 128

[target."wasm32-unknown-unknown"]
has_64bit_pointers = false

[[target."wasm32-unknown-unknown".plugin]]
executable = "/bin/true"
strip_custom = true
"#,
        )
        .expect("manifest ok");
        assert_eq!(m.package.crate_name, "hello_world");
        assert_eq!(m.build.limits.get("max_type_depth"), Some(&128));
        let p = &m.targets[&TargetTriple::Wasm32UnknownUnknown].plugins[0];
        assert!(p.preserve_custom_sections.iter().any(|s| s == "rattle_sab_layout"));

        let bad = Manifest::parse(
            r#"
[package]
name = "bad"
[build.limits]
not_a_real_limit = 5
"#,
        );
        assert!(bad.is_err());
    }
}
