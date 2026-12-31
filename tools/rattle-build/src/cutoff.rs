//! WP-4: Sound contracts-only incremental cutoff attribution and `proofs.bzl`
//! memory-gated scheduling admission (pure `std`, zero external dependencies).
//!
//! Enforces the upstream soundness invariants from `rattle/bazel/proofs.bzl:5-9`:
//! - Cutoff eligibility MUST be keyed on the emitted 6-file `read_above` tuple
//!   (including `contracts`, `passed_on`, and private-field `layouts`), never on
//!   syntactic `pub` source signatures alone (guards against private body/static
//!   feeding `pub const`/`pub static` and thread-local footprint changes).
//! - Monolithic or sliced crates cannot claim contracts-only theorem cutoff.
//! - Program-level `verdict` (and `object`/`link`) is NEVER skipped when any
//!   crate body or proof changes.

use crate::bare_metal::ProofBudgetClass;
use crate::error::{Error, Result};
use crate::json_codec::Json;
use std::collections::BTreeMap;

/// Per-crate build/proof observation for contracts-only cutoff attribution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofUnitSample {
    pub unit_id: String,
    pub budget_class: ProofBudgetClass,
    pub full_proof_ms: u64,
    pub contract_only_ms: u64,
    pub peak_rss_mb: u64,
    /// True iff this crate's own body or proof was modified in this build.
    pub body_or_proof_changed: bool,
    /// True iff all upstream dependencies' emitted 6-file `read_above` tuples
    /// (`contracts`, `passed_on`, `layouts`, etc.) are unchanged in CAS.
    pub read_above_unchanged: bool,
    /// True iff crate is monolithic or `is_sliced` (cutoff disallowed).
    pub is_monolithic_or_sliced: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutoffReason {
    ContractBoundarySkipped,
    OwnBodyOrProofChanged,
    UpstreamReadAboveChanged,
    MonolithicOrSlicedDisallowed,
    NoPositiveSavings,
}

impl CutoffReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ContractBoundarySkipped => "contract_boundary_skipped",
            Self::OwnBodyOrProofChanged => "own_body_or_proof_changed",
            Self::UpstreamReadAboveChanged => "upstream_read_above_changed",
            Self::MonolithicOrSlicedDisallowed => "monolithic_or_sliced_disallowed",
            Self::NoPositiveSavings => "no_positive_savings",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitCutoffAttribution {
    pub unit_id: String,
    pub budget_class: ProofBudgetClass,
    pub saved_ms: u64,
    pub ram_avoided_mb: u64,
    /// Basis points (0..=10_000) for deterministic integer percentages.
    pub savings_bps: u16,
    pub theorem_skipped: bool,
    pub reason: CutoffReason,
}

impl UnitCutoffAttribution {
    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert("unit_id".to_string(), Json::Str(self.unit_id.clone()));
        m.insert(
            "budget_class".to_string(),
            Json::Str(self.budget_class.as_str().to_string()),
        );
        m.insert("saved_ms".to_string(), Json::Uint(self.saved_ms));
        m.insert(
            "ram_avoided_mb".to_string(),
            Json::Uint(self.ram_avoided_mb),
        );
        m.insert(
            "savings_bps".to_string(),
            Json::Uint(u64::from(self.savings_bps)),
        );
        m.insert(
            "theorem_skipped".to_string(),
            Json::Bool(self.theorem_skipped),
        );
        m.insert(
            "reason".to_string(),
            Json::Str(self.reason.as_str().to_string()),
        );
        Json::Obj(m)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutoffReport {
    pub total_units: usize,
    pub theorems_skipped: usize,
    pub verdict_still_required: bool,
    pub total_full_ms: u64,
    pub total_projected_ms: u64,
    pub total_saved_ms: u64,
    pub total_ram_avoided_mb: u64,
    pub savings_bps: u16,
    pub attributions: Vec<UnitCutoffAttribution>,
}

impl CutoffReport {
    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert(
            "schema".to_string(),
            Json::Str("rattle-cutoff-report-v1".to_string()),
        );
        m.insert(
            "total_units".to_string(),
            Json::Uint(self.total_units as u64),
        );
        m.insert(
            "theorems_skipped".to_string(),
            Json::Uint(self.theorems_skipped as u64),
        );
        m.insert(
            "verdict_still_required".to_string(),
            Json::Bool(self.verdict_still_required),
        );
        m.insert("total_full_ms".to_string(), Json::Uint(self.total_full_ms));
        m.insert(
            "total_projected_ms".to_string(),
            Json::Uint(self.total_projected_ms),
        );
        m.insert(
            "total_saved_ms".to_string(),
            Json::Uint(self.total_saved_ms),
        );
        m.insert(
            "total_ram_avoided_mb".to_string(),
            Json::Uint(self.total_ram_avoided_mb),
        );
        m.insert(
            "savings_bps".to_string(),
            Json::Uint(u64::from(self.savings_bps)),
        );
        m.insert(
            "attributions".to_string(),
            Json::Arr(
                self.attributions
                    .iter()
                    .map(UnitCutoffAttribution::to_json)
                    .collect(),
            ),
        );
        Json::Obj(m)
    }

    pub fn render_text(&self) -> String {
        let mut out = format!(
            "Contracts-Only Cutoff Report (units={}, theorems_skipped={}, verdict_required={}, saved={}ms [{}.{:02}%], ram_avoided={} MB)\n",
            self.total_units,
            self.theorems_skipped,
            self.verdict_still_required,
            self.total_saved_ms,
            self.savings_bps / 100,
            self.savings_bps % 100,
            self.total_ram_avoided_mb,
        );
        for a in &self.attributions {
            out.push_str(&format!(
                "  {:<24} skipped={:<5} saved={:>6}ms ram_avoided={:>5}MB ({})\n",
                a.unit_id,
                a.theorem_skipped,
                a.saved_ms,
                a.ram_avoided_mb,
                a.reason.as_str(),
            ));
        }
        out
    }
}

/// Compute sound contracts-only cutoff savings across crate samples.
///
/// Guarantees:
/// - `verdict_still_required` is `true` if any crate has `body_or_proof_changed`.
/// - `verdict` budget classes are never counted as skipped.
pub fn estimate_cutoff_savings(samples: &[ProofUnitSample]) -> CutoffReport {
    let mut attributions = Vec::with_capacity(samples.len());
    let mut total_full_ms_u128: u128 = 0;
    let mut total_saved_ms_u128: u128 = 0;
    let mut total_ram_avoided_mb: u64 = 0;
    let mut theorems_skipped: usize = 0;
    let mut verdict_still_required = false;

    for s in samples {
        total_full_ms_u128 = total_full_ms_u128.saturating_add(u128::from(s.full_proof_ms));
        if s.body_or_proof_changed || !s.read_above_unchanged {
            verdict_still_required = true;
        }

        let is_verdict_step = matches!(
            s.budget_class,
            ProofBudgetClass::Crate3kVerdict | ProofBudgetClass::CompilerVerdict
        );

        let (theorem_skipped, reason, saved_ms, ram_avoided_mb) = if s.body_or_proof_changed {
            (false, CutoffReason::OwnBodyOrProofChanged, 0, 0)
        } else if s.is_monolithic_or_sliced || is_verdict_step {
            (false, CutoffReason::MonolithicOrSlicedDisallowed, 0, 0)
        } else if !s.read_above_unchanged {
            (false, CutoffReason::UpstreamReadAboveChanged, 0, 0)
        } else if s.full_proof_ms <= s.contract_only_ms {
            (false, CutoffReason::NoPositiveSavings, 0, 0)
        } else {
            let saved = s.full_proof_ms.saturating_sub(s.contract_only_ms);
            let ram = s.budget_class.budget_mb();
            (true, CutoffReason::ContractBoundarySkipped, saved, ram)
        };

        if theorem_skipped {
            theorems_skipped += 1;
            total_saved_ms_u128 = total_saved_ms_u128.saturating_add(u128::from(saved_ms));
            total_ram_avoided_mb = total_ram_avoided_mb.saturating_add(ram_avoided_mb);
        }

        let bps = compute_bps(saved_ms, s.full_proof_ms);
        attributions.push(UnitCutoffAttribution {
            unit_id: s.unit_id.clone(),
            budget_class: s.budget_class,
            saved_ms,
            ram_avoided_mb,
            savings_bps: bps,
            theorem_skipped,
            reason,
        });
    }

    attributions.sort_by(|a, b| {
        b.saved_ms
            .cmp(&a.saved_ms)
            .then_with(|| a.unit_id.cmp(&b.unit_id))
    });

    let total_projected_ms_u128 = total_full_ms_u128.saturating_sub(total_saved_ms_u128);
    let savings_bps = compute_bps_u128(total_saved_ms_u128, total_full_ms_u128);
    let total_full_ms = total_full_ms_u128.min(u128::from(u64::MAX)) as u64;
    let total_saved_ms = total_saved_ms_u128.min(u128::from(u64::MAX)) as u64;
    let total_projected_ms = total_projected_ms_u128.min(u128::from(u64::MAX)) as u64;

    CutoffReport {
        total_units: samples.len(),
        theorems_skipped,
        verdict_still_required,
        total_full_ms,
        total_projected_ms,
        total_saved_ms,
        total_ram_avoided_mb,
        savings_bps,
        attributions,
    }
}

fn compute_bps(saved: u64, full: u64) -> u16 {
    compute_bps_u128(u128::from(saved), u128::from(full))
}

fn compute_bps_u128(saved: u128, full: u128) -> u16 {
    if full == 0 || saved == 0 {
        return 0;
    }
    let num = saved.saturating_mul(10_000);
    (num / full).min(10_000) as u16
}

/// Parse strict `key=value` lines (one crate sample per non-empty, non-`#` line).
const ALLOWED_SAMPLE_KEYS: &[&str] = &[
    "unit",
    "class",
    "full_ms",
    "contract_ms",
    "peak_rss_mb",
    "body_changed",
    "read_above_unchanged",
    "monolithic",
];

/// Parse strict `key=value` lines (one crate sample per non-empty, non-`#` line).
/// Fails closed on unknown keys, duplicate keys within a line, and duplicate `unit` IDs.
pub fn parse_samples_kv(raw: &str) -> Result<Vec<ProofUnitSample>> {
    let mut out = Vec::new();
    let mut seen_units = std::collections::BTreeSet::new();
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut fields = BTreeMap::new();
        for tok in trimmed.split_whitespace() {
            let Some((k, v)) = tok.split_once('=') else {
                return Err(Error::Config(format!(
                    "cutoff sample line {}: expected key=value token, got `{tok}`",
                    idx + 1
                )));
            };
            if !ALLOWED_SAMPLE_KEYS.contains(&k) {
                return Err(Error::Config(format!(
                    "cutoff sample line {}: unknown key `{k}`",
                    idx + 1
                )));
            }
            if fields.insert(k, v).is_some() {
                return Err(Error::Config(format!(
                    "cutoff sample line {}: duplicate key `{k}`",
                    idx + 1
                )));
            }
        }
        let unit_id = req_field(&fields, "unit", idx + 1)?.to_string();
        if !seen_units.insert(unit_id.clone()) {
            return Err(Error::Config(format!(
                "cutoff sample line {}: duplicate unit `{unit_id}`",
                idx + 1
            )));
        }
        let budget_class = ProofBudgetClass::parse(req_field(&fields, "class", idx + 1)?)?;
        let full_proof_ms = parse_u64_field(&fields, "full_ms", idx + 1)?;
        let contract_only_ms = parse_u64_field(&fields, "contract_ms", idx + 1)?;
        let peak_rss_mb = fields
            .get("peak_rss_mb")
            .map(|v| {
                let parsed = v.parse::<u64>().map_err(|_| {
                    Error::Config(format!("line {}: invalid peak_rss_mb `{v}`", idx + 1))
                })?;
                if parsed == 0 {
                    return Err(Error::Config(format!(
                        "line {}: peak_rss_mb must be > 0",
                        idx + 1
                    )));
                }
                Ok(parsed)
            })
            .transpose()?
            .unwrap_or_else(|| budget_class.budget_mb());
        let body_or_proof_changed = parse_bool_field(&fields, "body_changed", idx + 1, false)?;
        let read_above_unchanged = parse_bool_field(&fields, "read_above_unchanged", idx + 1, true)?;
        let is_monolithic_or_sliced = parse_bool_field(&fields, "monolithic", idx + 1, false)?;

        out.push(ProofUnitSample {
            unit_id,
            budget_class,
            full_proof_ms,
            contract_only_ms,
            peak_rss_mb,
            body_or_proof_changed,
            read_above_unchanged,
            is_monolithic_or_sliced,
        });
    }
    Ok(out)
}

fn req_field<'a>(fields: &BTreeMap<&str, &'a str>, key: &str, line: usize) -> Result<&'a str> {
    fields
        .get(key)
        .copied()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| Error::Config(format!("cutoff sample line {line}: missing `{key}`")))
}

fn parse_u64_field(fields: &BTreeMap<&str, &str>, key: &str, line: usize) -> Result<u64> {
    let raw = req_field(fields, key, line)?;
    raw.parse::<u64>()
        .map_err(|_| Error::Config(format!("cutoff sample line {line}: invalid `{key}={raw}`")))
}

fn parse_bool_field(
    fields: &BTreeMap<&str, &str>,
    key: &str,
    line: usize,
    default: bool,
) -> Result<bool> {
    match fields.get(key).copied() {
        None => Ok(default),
        Some("true") | Some("1") => Ok(true),
        Some("false") | Some("0") => Ok(false),
        Some(other) => Err(Error::Config(format!(
            "cutoff sample line {line}: invalid boolean `{key}={other}`"
        ))),
    }
}

/// Memory-gated scheduling admission decision (WP-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateDecision {
    Admit,
    Defer { required_mib: u64, available_mib: u64 },
    RejectExceedsCeiling { required_mib: u64, ceiling_mib: u64 },
}

impl GateDecision {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admit => "admit",
            Self::Defer { .. } => "defer",
            Self::RejectExceedsCeiling { .. } => "reject_exceeds_ceiling",
        }
    }

    pub fn exit_code(self) -> i32 {
        match self {
            Self::Admit => 0,
            Self::Defer { .. } => 10,
            Self::RejectExceedsCeiling { .. } => 20,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryGatePolicy {
    pub hard_ceiling_mib: u64,
    pub reserve_mib: u64,
    pub max_concurrent_heavy: usize,
    pub allow_oversubscribe: bool,
}

impl Default for MemoryGatePolicy {
    fn default() -> Self {
        Self {
            hard_ceiling_mib: 2_048,
            reserve_mib: 256,
            max_concurrent_heavy: 1,
            allow_oversubscribe: false,
        }
    }
}

/// Convert `proofs.bzl` decimal MB conservatively to MiB (rounding up so we never
/// under-provision binary RAM against decimal reservations).
pub fn decimal_mb_to_mib_ceil(mb: u64) -> u64 {
    (u128::from(mb) * 1_000_000)
        .div_ceil(1_048_576)
        .min(u128::from(u64::MAX)) as u64
}

/// Evaluate whether a step of `class` can be admitted given live `active_rss_mib`,
/// active heavy job count, and live `available_host_mib`.
pub fn check_memory_gate(
    class: ProofBudgetClass,
    active_rss_mib: u64,
    active_heavy_jobs: usize,
    available_host_mib: u64,
    policy: &MemoryGatePolicy,
) -> GateDecision {
    let required_mib = decimal_mb_to_mib_ceil(class.budget_mb());
    let is_heavy = required_mib >= 2_048;

    if required_mib > policy.hard_ceiling_mib && !policy.allow_oversubscribe {
        return GateDecision::RejectExceedsCeiling {
            required_mib,
            ceiling_mib: policy.hard_ceiling_mib,
        };
    }

    let effective_available = available_host_mib.saturating_sub(policy.reserve_mib);
    let projected = active_rss_mib.saturating_add(required_mib);

    if is_heavy && active_heavy_jobs >= policy.max_concurrent_heavy {
        return GateDecision::Defer {
            required_mib,
            available_mib: effective_available,
        };
    }
    if (!policy.allow_oversubscribe && projected > policy.hard_ceiling_mib)
        || required_mib > effective_available
    {
        return GateDecision::Defer {
            required_mib,
            available_mib: effective_available,
        };
    }

    GateDecision::Admit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cutoff_enforces_verdict_required_and_read_above_guard() {
        let samples = vec![
            ProofUnitSample {
                unit_id: "core_mutated".to_string(),
                budget_class: ProofBudgetClass::SmallStdlibTheorem,
                full_proof_ms: 4_000,
                contract_only_ms: 400,
                peak_rss_mb: 2_000,
                body_or_proof_changed: true,
                read_above_unchanged: true,
                is_monolithic_or_sliced: false,
            },
            ProofUnitSample {
                unit_id: "downstream_ok".to_string(),
                budget_class: ProofBudgetClass::Crate3kTheorem,
                full_proof_ms: 8_000,
                contract_only_ms: 500,
                peak_rss_mb: 4_400,
                body_or_proof_changed: false,
                read_above_unchanged: true,
                is_monolithic_or_sliced: false,
            },
            ProofUnitSample {
                unit_id: "downstream_tls_changed".to_string(),
                budget_class: ProofBudgetClass::Crate3kTheorem,
                full_proof_ms: 8_000,
                contract_only_ms: 500,
                peak_rss_mb: 4_400,
                body_or_proof_changed: false,
                read_above_unchanged: false,
                is_monolithic_or_sliced: false,
            },
            ProofUnitSample {
                unit_id: "program_verdict".to_string(),
                budget_class: ProofBudgetClass::CompilerVerdict,
                full_proof_ms: 10_000,
                contract_only_ms: 0,
                peak_rss_mb: 8_000,
                body_or_proof_changed: false,
                read_above_unchanged: true,
                is_monolithic_or_sliced: false,
            },
        ];

        let report = estimate_cutoff_savings(&samples);
        assert_eq!(report.total_units, 4);
        assert_eq!(report.theorems_skipped, 1);
        assert!(report.verdict_still_required);
        assert_eq!(report.total_saved_ms, 7_500);
        assert_eq!(report.total_ram_avoided_mb, 4_400);
    }

    #[test]
    fn memory_gate_admits_defers_and_rejects_deterministically() {
        let pol = MemoryGatePolicy::default();
        assert_eq!(
            check_memory_gate(ProofBudgetClass::SmallStdlibTyping, 0, 0, 4_096, &pol),
            GateDecision::Admit
        );
        assert!(matches!(
            check_memory_gate(ProofBudgetClass::SmallStdlibTyping, 1_600, 0, 4_096, &pol),
            GateDecision::Defer { .. }
        ));
        assert!(matches!(
            check_memory_gate(ProofBudgetClass::CompilerVerdict, 0, 0, 16_384, &pol),
            GateDecision::RejectExceedsCeiling { .. }
        ));
    }
}
