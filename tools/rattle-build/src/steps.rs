//! Upstream `3237c1496` Step Flag Matrix, `lemmas/` subcrate guard, transitive
//! `--contracts` pre-check (`anthropics/rattle#1471`), and `proofs/Impls*` scoping.

use crate::error::{Error, Result};
use crate::fs_safe::collect_sorted_entries;
use crate::manifest::BuildConfig;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RattleStep {
    Interface,
    Bodies,
    Mir,
    Object,
    Contracts,
    Theorem,
    Typing,
    Verdict,
    Link,
    Build,
    TestList,
}

impl RattleStep {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Interface => "interface",
            Self::Bodies => "bodies",
            Self::Mir => "mir",
            Self::Object => "object",
            Self::Contracts => "contracts",
            Self::Theorem => "theorem",
            Self::Typing => "typing",
            Self::Verdict => "verdict",
            Self::Link => "link",
            Self::Build => "build",
            Self::TestList => "test-list",
        }
    }

    pub fn is_proving_step(self) -> bool {
        matches!(
            self,
            Self::Contracts | Self::Theorem | Self::Typing | Self::Verdict
        )
    }
}

/// Enforce `arguments.rt:592-595`:
/// - `interface --codegen-output` MUST end in `.rtc`
/// - `bodies --export-output` MUST end in `.rtg`
pub fn validate_sidecar_extension(step: RattleStep, path: &Path) -> Result<()> {
    let s = path.to_string_lossy();
    match step {
        RattleStep::Interface if !s.ends_with(".rtc") => Err(Error::Config(format!(
            "`interface --codegen-output` must end in `.rtc`, got `{s}`"
        ))),
        RattleStep::Bodies if !s.ends_with(".rtg") => Err(Error::Config(format!(
            "`bodies --export-output` must end in `.rtg`, got `{s}`"
        ))),
        _ => Ok(()),
    }
}

/// Enforce `proofs.bzl:262-269`:
/// When `sliced = true`, `verdict` consumes the *untyped* `NAME.theorem` output,
/// while `typing` still runs with `--sliced` for standalone library verification.
pub fn select_verdict_linked_input<'a>(
    sliced: bool,
    untyped_theorem: &'a Path,
    typed_theorem: &'a Path,
) -> &'a Path {
    if sliced {
        untyped_theorem
    } else {
        typed_theorem
    }
}

/// Enforce `arguments.rt:490-496, 598-599`:
/// Dotless foreign `--axiom` entries are hard-rejected by `rattle verdict` unless `--image` is set.
pub fn validate_axioms_for_verdict(axioms: &[String], has_image: bool) -> Result<()> {
    for ax in axioms {
        if !ax.contains('.') && !has_image {
            return Err(Error::Policy(format!(
                "dotless foreign `--axiom {ax}` is rejected by `rattle verdict` without `--image`"
            )));
        }
    }
    Ok(())
}

/// Enforce `proofs.bzl:146-148` & `limits.bzl:44-49`:
/// `needs_type_depth` overrides `--max-type-depth` ONLY on `contracts` and `theorem`.
pub fn emit_limit_flags(step: RattleStep, cfg: &BuildConfig) -> Vec<String> {
    let mut args = Vec::new();
    let override_depth = if matches!(step, RattleStep::Contracts | RattleStep::Theorem) {
        cfg.needs_type_depth
    } else {
        None
    };
    for (k, v) in &cfg.limits {
        if k == "max_type_depth" && override_depth.is_some() {
            continue;
        }
        args.push(format!("--{}", k.replace('_', "-")));
        args.push(v.to_string());
    }
    if let Some(d) = override_depth {
        args.push("--max-type-depth".to_string());
        args.push(d.to_string());
    }
    args
}

/// Enforce `proofs.bzl:219` / `arguments.rt:65-67`:
/// `--untracked` is emitted on proved `contracts` and `theorem` steps ONLY when
/// `complete_cas_hashing` is guaranteed by the orchestrator.
pub fn maybe_untracked_flag(step: RattleStep, complete_cas_hashing: bool) -> Option<&'static str> {
    if complete_cas_hashing && matches!(step, RattleStep::Contracts | RattleStep::Theorem) {
        Some("--untracked")
    } else {
        None
    }
}

/// Mitigate `anthropics/rattle#1471`: ensure every transitive dependency has a `.contracts`
/// artifact before invoking `rattle typing`.
pub fn validate_transitive_contracts_before_typing(
    required_deps: &[String],
    provided_contracts: &[(String, PathBuf)],
) -> Result<()> {
    let present: BTreeSet<&str> = provided_contracts
        .iter()
        .filter(|(_, p)| std::fs::symlink_metadata(p).map(|m| m.file_type().is_file()).unwrap_or(false))
        .map(|(n, _)| n.as_str())
        .collect();
    for dep in required_deps {
        if !present.contains(dep.as_str()) {
            return Err(Error::Policy(format!(
                "missing transitive `.contracts` artifact for `{dep}` before `rattle typing` (anthropics/rattle#1471)"
            )));
        }
    }
    Ok(())
}

/// Guard against subcrate `lemmas/` polluting a parent crate's `specs/Lemmas/`.
pub fn is_subcrate_root(dir: &Path) -> bool {
    dir.join("BUILD.bazel").is_file()
        || dir.join("Rattle.toml").is_file()
        || dir.join("src").is_dir()
}

/// Collect `lemmas/**/*.antt` strictly belonging to `crate_dir` (skipping nested subcrates).
pub fn collect_crate_lemmas(crate_dir: &Path) -> Result<Vec<PathBuf>> {
    let lemmas_root = crate_dir.join("lemmas");
    if !lemmas_root.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for rel in collect_sorted_entries(&lemmas_root)? {
        if !rel.ends_with(".antt") {
            continue;
        }
        let full = lemmas_root.join(&rel);
        // Check intermediate ancestor dirs under `lemmas/` for subcrate markers.
        let mut inside_subcrate = false;
        let mut cur = full.parent();
        while let Some(dir) = cur {
            if dir == lemmas_root {
                break;
            }
            if is_subcrate_root(dir) {
                inside_subcrate = true;
                break;
            }
            cur = dir.parent();
        }
        if !inside_subcrate {
            out.push(full);
        }
    }
    Ok(out)
}

/// Identify `proofs/Impls.antt` and `proofs/Impls/**/*.antt`, which MUST remain in
/// the crate's own `contracts` input key (never skipped as proof-only).
/// Hash only the crate-local lemma files (excluding nested subcrates) using the canonical tree format.
pub fn hash_crate_lemmas(crate_dir: &Path) -> Result<String> {
    let files = collect_crate_lemmas(crate_dir)?;
    let lemmas_root = crate_dir.join("lemmas");
    let mut h = crate::sha256::Sha256::new();
    if files.is_empty() {
        h.update(b"EMPTY_DIR");
        return Ok(h.finalize_hex());
    }
    h.update(b"rattle-tree-v1\0");
    for full in files {
        let rel = full
            .strip_prefix(&lemmas_root)
            .map_err(|e| Error::LocalIo(e.to_string()))?
            .to_string_lossy()
            .replace('\\', "/");
        let bytes = std::fs::read(&full)?;
        h.update(rel.as_bytes());
        h.update(&[0u8]);
        h.update(&(bytes.len() as u64).to_le_bytes());
        h.update(&bytes);
        h.update(&[0u8]);
    }
    Ok(h.finalize_hex())
}

/// Emit exact upstream `crate_words` condition flags (`proofs.bzl:86-99`):
/// `--feature CRATE/NAME`, `--no-debug-assertions CRATE`, `--edition CRATE/YEAR`, `--env CRATE/NAME=VALUE`.
pub fn emit_crate_condition_flags(
    crate_name: &str,
    edition: Option<&str>,
    cfg: &BuildConfig,
) -> Vec<String> {
    let mut out = Vec::new();
    for feat in &cfg.features {
        out.push("--feature".to_string());
        out.push(format!("{crate_name}/{feat}"));
    }
    if !cfg.debug_assertions {
        out.push("--no-debug-assertions".to_string());
        out.push(crate_name.to_string());
    }
    if let Some(ed) = edition {
        out.push("--edition".to_string());
        out.push(format!("{crate_name}/{ed}"));
    }
    for (k, v) in &cfg.env {
        out.push("--env".to_string());
        out.push(format!("{crate_name}/{k}={v}"));
    }
    out
}

/// Emit `--processor <NAME>` when configured (`proofs.bzl:223-224`).
pub fn emit_processor_flag(cfg: &BuildConfig) -> Vec<String> {
    match &cfg.processor {
        Some(proc_name) if !proc_name.is_empty() => {
            vec!["--processor".to_string(), proc_name.clone()]
        }
        _ => Vec::new(),
    }
}

/// Emit `--unproved-module <MODULE>` flags (`proofs.bzl:196-197`).
pub fn emit_unproved_module_flags(modules: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(modules.len() * 2);
    for m in modules {
        out.push("--unproved-module".to_string());
        out.push(m.clone());
    }
    out
}

/// Emit `--if-io-tests <INTERFACE>` flags for IO test harnesses (`proofs.bzl:204-206`).
pub fn emit_if_io_tests_flags(interfaces: &[PathBuf]) -> Vec<String> {
    let mut out = Vec::with_capacity(interfaces.len() * 2);
    for iface in interfaces {
        out.push("--if-io-tests".to_string());
        out.push(iface.to_string_lossy().into_owned());
    }
    out
}

/// Emit `--logic <NAME>=<FOLDER>` flag (`proofs.bzl:133-134`).
pub fn emit_logic_flag(name: &str, dir: &Path) -> Vec<String> {
    vec!["--logic".to_string(), format!("{name}={}", dir.display())]
}

/// Collect `proofs/Impls.antt` and `proofs/Impls/**/*.antt` relative paths and full paths
/// using `is_impls_proof_path` (`proofs.bzl:177-183`).
pub fn collect_impls_proof_files(crate_dir: &Path) -> Result<Vec<(String, PathBuf)>> {
    let proofs_root = crate_dir.join("proofs");
    if !proofs_root.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for rel in collect_sorted_entries(&proofs_root)? {
        let pkg_rel = format!("proofs/{rel}");
        if is_impls_proof_path(&pkg_rel) {
            out.push((pkg_rel, proofs_root.join(&rel)));
        }
    }
    Ok(out)
}

/// Emit `--axiom <name>` flags for `rattle verdict`.
pub fn emit_axiom_flags(axioms: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(axioms.len() * 2);
    for ax in axioms {
        out.push("--axiom".to_string());
        out.push(ax.clone());
    }
    out
}

pub fn is_impls_proof_path(rel_path: &str) -> bool {
    let norm = rel_path.replace('\\', "/");
    norm == "proofs/Impls.antt" || norm.starts_with("proofs/Impls/")
}

/// Delete `<output>.cache/` unconditionally before every proved step (including retries)
/// per `rattle/bazel/proofs.bzl:165-166`.
pub fn wipe_sidecar_cache(output_path: &Path) -> Result<PathBuf> {
    let cache_dir = PathBuf::from(format!("{}.cache", output_path.display()));
    match std::fs::symlink_metadata(&cache_dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
        Ok(meta) => {
            if meta.file_type().is_dir() && !meta.file_type().is_symlink() {
                std::fs::remove_dir_all(&cache_dir)?;
            } else {
                std::fs::remove_file(&cache_dir)?;
            }
        }
    }
    Ok(cache_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_all_five_upstream_matrix_invariants() {
        assert!(validate_sidecar_extension(RattleStep::Interface, Path::new("foo.rtc")).is_ok());
        assert!(validate_sidecar_extension(RattleStep::Interface, Path::new("foo.rtg")).is_err());
        assert!(validate_sidecar_extension(RattleStep::Bodies, Path::new("foo.rtg")).is_ok());
        assert!(validate_sidecar_extension(RattleStep::Bodies, Path::new("foo.rtc")).is_err());

        let u = Path::new("a.theorem");
        let t = Path::new("a.typed");
        assert_eq!(select_verdict_linked_input(true, u, t), u);
        assert_eq!(select_verdict_linked_input(false, u, t), t);

        assert!(validate_axioms_for_verdict(&["Prim.Axiom.lem".to_string()], false).is_ok());
        assert!(validate_axioms_for_verdict(&["foreign_ax".to_string()], false).is_err());
        assert!(validate_axioms_for_verdict(&["foreign_ax".to_string()], true).is_ok());

        let mut cfg = BuildConfig::default();
        cfg.needs_type_depth = Some(6);
        cfg.limits.insert("max_type_depth".to_string(), 64);
        assert_eq!(
            emit_limit_flags(RattleStep::Contracts, &cfg),
            vec!["--max-type-depth", "6"]
        );
        assert_eq!(
            emit_limit_flags(RattleStep::Typing, &cfg),
            vec!["--max-type-depth", "64"]
        );

        assert_eq!(
            maybe_untracked_flag(RattleStep::Contracts, true),
            Some("--untracked")
        );
        assert_eq!(maybe_untracked_flag(RattleStep::Contracts, false), None);
        assert_eq!(maybe_untracked_flag(RattleStep::Typing, true), None);

        assert!(is_impls_proof_path("proofs/Impls.antt"));
        assert!(is_impls_proof_path("proofs/Impls/Foo.antt"));
        assert!(!is_impls_proof_path("proofs/Other.antt"));
    }
}
