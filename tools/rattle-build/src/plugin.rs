//! Generic `[[target.<triple>.plugin]]` adapter and JSON receipt contract.

use crate::error::{Error, Result};
use crate::fs_safe::{atomic_write_bytes, hash_file};
use crate::json_codec::{parse_json, Json};
use crate::manifest::TargetPluginSpec;
use crate::target::{HostFacts, TargetTriple, VerificationTier};
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginReceipt {
    pub schema_version: u64,
    pub target_triple: TargetTriple,
    pub host_facts_sha256: String,
    pub axioms: Vec<String>,
    pub input_mir_sha256: String,
    pub output_wasm_sha256: String,
    pub plugin_bin_sha256: String,
    pub verification_tier: VerificationTier,
    pub proof_holes: Option<u64>,
}

impl PluginReceipt {
    pub fn parse_and_validate(
        raw_json: &str,
        expected_triple: TargetTriple,
        expected_host_facts_sha256: &str,
        expected_input_mir_sha256: &str,
        expected_output_sha256: &str,
        expected_plugin_sha256: &str,
        has_checked_wasm_refinement_theorem: bool,
    ) -> Result<Self> {
        let j = parse_json(raw_json)
            .map_err(|e| Error::PluginFailed(format!("invalid plugin receipt JSON: {e}")))?;

        let schema_version = j
            .get("schema_version")
            .and_then(Json::as_u64)
            .ok_or_else(|| Error::PluginFailed("receipt missing `schema_version`".to_string()))?;
        if schema_version != 1 {
            return Err(Error::PluginFailed(format!(
                "unsupported receipt schema_version `{schema_version}`"
            )));
        }

        let triple_s = j
            .get("target_triple")
            .and_then(Json::as_str)
            .ok_or_else(|| Error::PluginFailed("receipt missing `target_triple`".to_string()))?;
        let target_triple = TargetTriple::parse(triple_s)?;
        if target_triple != expected_triple {
            return Err(Error::PluginFailed(format!(
                "receipt target_triple `{}` != expected `{}`",
                target_triple.as_str(),
                expected_triple.as_str()
            )));
        }

        let hf_sha = req_field(&j, "host_facts_sha256")?;
        if hf_sha != expected_host_facts_sha256 {
            return Err(Error::PluginFailed(
                "receipt `host_facts_sha256` mismatch".to_string(),
            ));
        }

        let mir_sha = req_field(&j, "input_mir_sha256")?;
        if mir_sha != expected_input_mir_sha256 {
            return Err(Error::PluginFailed(
                "receipt `input_mir_sha256` mismatch".to_string(),
            ));
        }

        let out_sha = req_field(&j, "output_wasm_sha256")?;
        if out_sha != expected_output_sha256 {
            return Err(Error::PluginFailed(
                "receipt `output_wasm_sha256` mismatch".to_string(),
            ));
        }

        let plug_sha = req_field(&j, "plugin_bin_sha256")?;
        if plug_sha != expected_plugin_sha256 {
            return Err(Error::PluginFailed(
                "receipt `plugin_bin_sha256` mismatch".to_string(),
            ));
        }

        let tier_s = req_field(&j, "verification_tier")?;
        let verification_tier = VerificationTier::parse(&tier_s)?;

        // Fail-closed: no `wasm*` target may claim `verified-e2e` without a formal
        // checked Wasm refinement theorem.
        if target_triple.is_wasm()
            && verification_tier == VerificationTier::VerifiedE2e
            && !has_checked_wasm_refinement_theorem
        {
            return Err(Error::Policy(format!(
                "target `{}` cannot claim `verified-e2e` without a checked Wasm refinement theorem",
                target_triple.as_str()
            )));
        }

        let proof_holes = match j.get("proof_holes") {
            Some(Json::Null) | None => None,
            Some(v) => Some(v.as_u64().ok_or_else(|| {
                Error::PluginFailed("receipt `proof_holes` must be uint or null".to_string())
            })?),
        };
        if let Some(holes) = proof_holes {
            if holes > 0 && verification_tier.is_proved() {
                return Err(Error::Policy(format!(
                    "plugin receipt reports `proof_holes = {holes}` for proved tier `{}`",
                    verification_tier.as_str()
                )));
            }
        }

        let axioms = j
            .get("axioms")
            .and_then(Json::as_arr)
            .map(|a| {
                a.iter()
                    .filter_map(Json::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default();

        Ok(Self {
            schema_version,
            target_triple,
            host_facts_sha256: hf_sha,
            axioms,
            input_mir_sha256: mir_sha,
            output_wasm_sha256: out_sha,
            plugin_bin_sha256: plug_sha,
            verification_tier,
            proof_holes,
        })
    }
}

fn req_field(j: &Json, name: &str) -> Result<String> {
    j.get(name)
        .and_then(Json::as_str)
        .map(ToOwned::to_owned)
        .ok_or_else(|| Error::PluginFailed(format!("receipt missing `{name}`")))
}

/// Invoke a configured target plugin, passing `host_facts.json` and validating the returned receipt.
pub fn run_target_plugin(
    spec: &TargetPluginSpec,
    triple: TargetTriple,
    host_facts: &HostFacts,
    mir_path: &Path,
    output_path: &Path,
    work_dir: &Path,
    has_checked_wasm_refinement_theorem: bool,
    verbose: bool,
) -> Result<PluginReceipt> {
    if spec.strip_custom
        && !spec
            .preserve_custom_sections
            .iter()
            .any(|s| s == "rattle_sab_layout")
    {
        return Err(Error::Policy(
            "plugin with `strip_custom = true` MUST preserve `rattle_sab_layout` custom section"
                .to_string(),
        ));
    }

    let plugin_bin = Path::new(&spec.executable);
    let plugin_sha = hash_file(plugin_bin)?;
    let mir_sha = hash_file(mir_path)?;
    let hf_path = work_dir.join("host_facts.json");
    let receipt_path = work_dir.join("receipt.json");
    atomic_write_bytes(&hf_path, host_facts.to_json().to_json_string().as_bytes())?;

    let mut cmd = Command::new(plugin_bin);
    cmd.arg("--mir")
        .arg(mir_path)
        .arg("--target")
        .arg(triple.as_str())
        .arg("--host-facts")
        .arg(&hf_path)
        .arg("--output")
        .arg(output_path)
        .arg("--receipt")
        .arg(&receipt_path);
    if spec.strip_custom {
        cmd.arg("--strip-custom");
        for sec in &spec.preserve_custom_sections {
            cmd.arg("--preserve-custom-section").arg(sec);
        }
    }
    if verbose {
        eprintln!("[rattle-build] exec plugin: {cmd:?}");
    }

    let out = cmd.output()?;
    if !out.status.success() {
        return Err(Error::PluginFailed(format!(
            "plugin `{}` exited with {:?}: {}",
            spec.executable,
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let out_sha = hash_file(output_path)?;
    let raw_receipt = fs::read_to_string(&receipt_path)?;
    PluginReceipt::parse_and_validate(
        &raw_receipt,
        triple,
        &host_facts.canonical_sha256(),
        &mir_sha,
        &out_sha,
        &plugin_sha,
        has_checked_wasm_refinement_theorem,
    )
}
