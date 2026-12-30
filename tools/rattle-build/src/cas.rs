//! Content-Addressed Store (`rattle-cas-v1`):
//! `<cache>/v1/{objects/<xx>/<sha256>, actions/<xx>/<action_key>.json, locks/<sha256>.lock, tmp/.new-<key>-<rand16>}`
//! Includes copy-then-hash on `keep`/`take`, `0444`/`0555` blob modes, 6-file early-cutoff
//! tuple (library steps ONLY), `tests=true` subsumption guard, and `gc --max-bytes` LRU sweep.

use crate::error::{Error, Result};
use crate::fs_safe::{
    atomic_write_bytes, copy_then_hash, create_staging_dir, hash_file, set_file_mode, LockGuard,
};
use crate::json_codec::{parse_json, Json};
use crate::sha256::{is_valid_sha256_hex, Sha256};
use crate::steps::RattleStep;
use crate::target::{HostFacts, TargetTriple, VerificationTier};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone)]
pub struct CasKeyInputs {
    pub step: RattleStep,
    pub target_triple: TargetTriple,
    pub host_facts: HostFacts,
    pub rattle_bin_sha256: String,
    pub antt_bin_sha256: Option<String>,
    pub driver_bin_sha256: String,
    pub host_syscall_table_sha256: String,
    pub plugin_bin_sha256s: Vec<String>,
    pub checked_logic_tree_sha256: String,
    pub logic_hashes_sha256: String,
    pub package_name: String,
    pub crate_name: String,
    pub uses_core: bool,
    pub sliced: bool,
    pub const_eval: bool,
    pub needs_type_depth: Option<u64>,
    pub debug_assertions: bool,
    pub edition: Option<String>,
    pub features: Vec<String>,
    pub axioms: Vec<String>,
    pub logic_axioms: Vec<String>,
    pub unproved_modules: Vec<String>,
    pub limits: BTreeMap<String, u64>,
    pub env: BTreeMap<String, String>,
    pub src_tree_sha256: String,
    pub specs_tree_sha256: String,
    pub lemmas_tree_sha256: String,
    pub proofs_tree_sha256: String,
    pub dep_digests: BTreeMap<String, String>,
    pub verification_tier: VerificationTier,
}

impl CasKeyInputs {
    pub fn action_key(&self) -> String {
        let mut h = Sha256::new();
        h.update(b"rattle-cas-v1\0");
        feed(&mut h, "step", self.step.as_str());
        feed(&mut h, "target", self.target_triple.as_str());
        feed(&mut h, "host_facts", &self.host_facts.canonical_sha256());
        feed(&mut h, "rattle_sha", &self.rattle_bin_sha256);
        feed(
            &mut h,
            "antt_sha",
            self.antt_bin_sha256.as_deref().unwrap_or("none"),
        );
        feed(&mut h, "driver_sha", &self.driver_bin_sha256);
        feed(&mut h, "host_syscall_table", &self.host_syscall_table_sha256);
        let mut plugins = self.plugin_bin_sha256s.clone();
        plugins.sort();
        plugins.dedup();
        feed(&mut h, "plugin_shas_count", &plugins.len().to_string());
        for p in &plugins {
            feed(&mut h, "plugin_sha", p);
        }
        feed(&mut h, "checked_logic", &self.checked_logic_tree_sha256);
        feed(&mut h, "logic_hashes", &self.logic_hashes_sha256);
        feed(&mut h, "pkg", &self.package_name);
        feed(&mut h, "crate", &self.crate_name);
        feed(&mut h, "uses_core", if self.uses_core { "1" } else { "0" });
        feed(&mut h, "sliced", if self.sliced { "1" } else { "0" });
        feed(&mut h, "const_eval", if self.const_eval { "1" } else { "0" });
        feed(
            &mut h,
            "needs_type_depth",
            &self
                .needs_type_depth
                .map(|d| d.to_string())
                .unwrap_or_else(|| "none".to_string()),
        );
        feed(
            &mut h,
            "debug_assertions",
            if self.debug_assertions { "1" } else { "0" },
        );
        feed(&mut h, "edition", self.edition.as_deref().unwrap_or("none"));

        let mut feats = self.features.clone();
        feats.sort();
        feats.dedup();
        feed(&mut h, "features_count", &feats.len().to_string());
        for f in &feats {
            feed(&mut h, "feature", f);
        }
        let mut axs = self.axioms.clone();
        axs.sort();
        axs.dedup();
        feed(&mut h, "axioms_count", &axs.len().to_string());
        for a in &axs {
            feed(&mut h, "axiom", a);
        }
        let mut laxs = self.logic_axioms.clone();
        laxs.sort();
        laxs.dedup();
        feed(&mut h, "logic_axioms_count", &laxs.len().to_string());
        for a in &laxs {
            feed(&mut h, "logic_axiom", a);
        }
        let mut unp = self.unproved_modules.clone();
        unp.sort();
        unp.dedup();
        feed(&mut h, "unproved_count", &unp.len().to_string());
        for u in &unp {
            feed(&mut h, "unproved", u);
        }
        for (k, v) in &self.limits {
            feed(&mut h, &format!("limit:{k}"), &v.to_string());
        }
        let scrubbed_env = scrub_env(&self.env);
        for (k, v) in &scrubbed_env {
            feed(&mut h, &format!("env:{k}"), v);
        }
        feed(&mut h, "src", &self.src_tree_sha256);
        feed(&mut h, "specs", &self.specs_tree_sha256);
        feed(&mut h, "lemmas", &self.lemmas_tree_sha256);
        feed(&mut h, "proofs", &self.proofs_tree_sha256);
        for (k, v) in &self.dep_digests {
            feed(&mut h, &format!("dep:{k}"), v);
        }
        feed(&mut h, "tier", self.verification_tier.as_str());
        h.finalize_hex()
    }
}

/// Strip non-semantic ambient environment variables while preserving `GLIBC_TUNABLES`
/// and all user-configured semantic variables.
pub fn scrub_env(env: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    const STRIP_VARS: &[&str] = &[
        "TMPDIR",
        "TMP",
        "TEMP",
        "HOME",
        "PWD",
        "OLDPWD",
        "USER",
        "LOGNAME",
        "SHELL",
        "TERM",
        "COLORTERM",
        "NO_COLOR",
        "LANG",
        "LC_ALL",
        "TZ",
        "COLUMNS",
        "LINES",
        "RUST_BACKTRACE",
        "SHLVL",
        "_",
    ];
    env.iter()
        .filter(|(k, _)| !STRIP_VARS.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

fn feed(h: &mut Sha256, k: &str, v: &str) {
    h.update(&(k.len() as u64).to_le_bytes());
    h.update(k.as_bytes());
    h.update(&(v.len() as u64).to_le_bytes());
    h.update(v.as_bytes());
}

/// Full 6-file downstream early-cutoff tuple (`KeptResults.read_above`).
/// Strictly valid for downstream library `interface`/`contracts`/`theorem`/`typing` steps;
/// NEVER for `verdict`/`object`/`link` steps consuming `.rtb`/`.rtg`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryCutoffTuple {
    pub rti_sha256: String,
    pub rtc_sha256: String,
    pub contracts_sha256: String,
    pub below_sha256: String,
    pub layouts_sha256: String,
    pub records_sha256: String,
}

impl LibraryCutoffTuple {
    pub fn from_files(
        rti: &Path,
        rtc: &Path,
        contracts: &Path,
        below: &Path,
        layouts: &Path,
        records: &Path,
    ) -> Result<Self> {
        Ok(Self {
            rti_sha256: hash_file(rti)?,
            rtc_sha256: hash_file(rtc)?,
            contracts_sha256: hash_file(contracts)?,
            below_sha256: hash_file(below)?,
            layouts_sha256: hash_file(layouts)?,
            records_sha256: hash_file(records)?,
        })
    }

    pub fn digest(&self) -> String {
        let mut h = Sha256::new();
        h.update(b"rattle-cutoff-6-v1\0");
        feed(&mut h, "rti", &self.rti_sha256);
        feed(&mut h, "rtc", &self.rtc_sha256);
        feed(&mut h, "contracts", &self.contracts_sha256);
        feed(&mut h, "below", &self.below_sha256);
        feed(&mut h, "layouts", &self.layouts_sha256);
        feed(&mut h, "records", &self.records_sha256);
        h.finalize_hex()
    }

    pub fn is_valid_for_step(step: RattleStep) -> bool {
        matches!(
            step,
            RattleStep::Interface | RattleStep::Contracts | RattleStep::Theorem | RattleStep::Typing
        )
    }
}

/// Guard against `NAME.tests` (`tests=true`, `sliced=false`, `test_deps`, `unproved_tests`)
/// substituting for a `sliced` production library.
pub fn can_subsume_tests_result(
    consumer_sliced: bool,
    consumer_deps: &[String],
    consumer_unproved: &[String],
    cached_sliced: bool,
    cached_deps: &[String],
    cached_unproved: &[String],
) -> bool {
    consumer_sliced == cached_sliced
        && consumer_deps == cached_deps
        && consumer_unproved == cached_unproved
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CasActionMeta {
    pub verification_tier: Option<VerificationTier>,
    pub proof_holes: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct CasRestore {
    pub paths: Vec<PathBuf>,
    pub meta: CasActionMeta,
}

#[derive(Debug, Clone)]
pub struct CasArtifact {
    pub name: String,
    pub sha256: String,
    pub executable: bool,
}

#[derive(Debug, Clone)]
pub struct CasStore {
    root: PathBuf,
}

impl CasStore {
    pub fn new(cache_dir: &Path) -> Self {
        Self {
            root: cache_dir.join("v1"),
        }
    }

    pub fn objects_dir(&self) -> PathBuf {
        self.root.join("objects")
    }

    pub fn actions_dir(&self) -> PathBuf {
        self.root.join("actions")
    }

    pub fn locks_dir(&self) -> PathBuf {
        self.root.join("locks")
    }

    pub fn tmp_dir(&self) -> PathBuf {
        self.root.join("tmp")
    }

    fn object_path(&self, sha256: &str) -> PathBuf {
        self.objects_dir().join(&sha256[..2]).join(sha256)
    }

    fn action_path(&self, action_key: &str) -> PathBuf {
        self.actions_dir()
            .join(&action_key[..2])
            .join(format!("{action_key}.json"))
    }

    /// Commit artifacts atomically using copy-then-hash and `0444` (data) / `0555` (exec) modes.
    pub fn keep(&self, action_key: &str, outputs: &[(String, PathBuf, bool)]) -> Result<Vec<CasArtifact>> {
        self.keep_with_meta(action_key, outputs, None)
    }

    /// Commit artifacts atomically with optional verification metadata persisted in the action JSON.
    pub fn keep_with_meta(
        &self,
        action_key: &str,
        outputs: &[(String, PathBuf, bool)],
        action_meta: Option<&CasActionMeta>,
    ) -> Result<Vec<CasArtifact>> {
        if !is_valid_sha256_hex(action_key) {
            return Err(Error::Integrity(format!("invalid action key `{action_key}`")));
        }
        for (name, _, _) in outputs {
            validate_artifact_name(name)?;
        }
        let lock_path = self.locks_dir().join(format!("{action_key}.lock"));
        let _guard = LockGuard::acquire_sorted(vec![lock_path])?;

        let stage = create_staging_dir(&self.tmp_dir(), &action_key[..8])?;
        let mut committed = Vec::with_capacity(outputs.len());
        let mut arr = Vec::with_capacity(outputs.len());

        for (name, src, executable) in outputs {
            let staged_file = stage.join(name);
            let digest = copy_then_hash(src, &staged_file)?;
            let obj_path = self.object_path(&digest);
            if !obj_path.exists() {
                if let Some(parent) = obj_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                let mode = if *executable { 0o555 } else { 0o444 };
                set_file_mode(&staged_file, mode)?;
                match fs::hard_link(&staged_file, &obj_path) {
                    Ok(()) => {
                        let _ = fs::remove_file(&staged_file);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        let _ = set_file_mode(&staged_file, 0o644);
                        let _ = fs::remove_file(&staged_file);
                    }
                    Err(_) => {
                        fs::rename(&staged_file, &obj_path)?;
                    }
                }
            } else {
                let _ = fs::remove_file(&staged_file);
            }
            let mut item = BTreeMap::new();
            item.insert("name".to_string(), Json::Str(name.clone()));
            item.insert("sha256".to_string(), Json::Str(digest.clone()));
            item.insert("executable".to_string(), Json::Bool(*executable));
            arr.push(Json::Obj(item));
            committed.push(CasArtifact {
                name: name.clone(),
                sha256: digest,
                executable: *executable,
            });
        }

        let mut meta = BTreeMap::new();
        meta.insert("schema_version".to_string(), Json::Uint(1));
        meta.insert("action_key".to_string(), Json::Str(action_key.to_string()));
        meta.insert("outputs".to_string(), Json::Arr(arr));
        if let Some(am) = action_meta {
            if let Some(vt) = am.verification_tier {
                meta.insert(
                    "verification_tier".to_string(),
                    Json::Str(vt.as_str().to_string()),
                );
            }
            if let Some(holes) = am.proof_holes {
                meta.insert("proof_holes".to_string(), Json::Uint(holes));
            }
        }
        let encoded = Json::Obj(meta).to_json_string();
        atomic_write_bytes(&self.action_path(action_key), encoded.as_bytes())?;
        let _ = fs::remove_dir_all(&stage);
        Ok(committed)
    }

    /// Restore cached artifacts using copy-then-hash verification.
    /// Integrity errors are returned as `Error::Integrity` (quarantine-safe);
    /// local disk errors are returned as `Error::LocalIo` (never poison healthy CAS).
    pub fn take(&self, action_key: &str, dest_dir: &Path) -> Result<Option<Vec<PathBuf>>> {
        Ok(self.take_with_meta(action_key, dest_dir)?.map(|r| r.paths))
    }

    /// Restore cached artifacts along with persisted verification metadata (`verification_tier`, `proof_holes`).
    pub fn take_with_meta(&self, action_key: &str, dest_dir: &Path) -> Result<Option<CasRestore>> {
        if !is_valid_sha256_hex(action_key) {
            return Err(Error::Integrity(format!("invalid action key `{action_key}`")));
        }
        let action_file = self.action_path(action_key);
        if !action_file.is_file() {
            return Ok(None);
        }
        let lock_path = self.locks_dir().join(format!("{action_key}.lock"));
        let _guard = LockGuard::acquire_sorted(vec![lock_path])?;

        let raw = match fs::read_to_string(&action_file) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let parsed = parse_json(&raw)
            .map_err(|e| Error::Integrity(format!("corrupt CAS action `{action_key}`: {e}")))?;
        let outputs = parsed
            .get("outputs")
            .and_then(Json::as_arr)
            .ok_or_else(|| Error::Integrity(format!("CAS action `{action_key}` missing outputs")))?;

        fs::create_dir_all(dest_dir)?;
        let mut restored = Vec::with_capacity(outputs.len());
        for entry in outputs {
            let name = entry
                .get("name")
                .and_then(Json::as_str)
                .ok_or_else(|| Error::Integrity("CAS output missing `name`".to_string()))?;
            validate_artifact_name(name)?;
            let expected_sha = entry
                .get("sha256")
                .and_then(Json::as_str)
                .ok_or_else(|| Error::Integrity("CAS output missing `sha256`".to_string()))?;
            if !is_valid_sha256_hex(expected_sha) {
                return Err(Error::Integrity(format!(
                    "invalid CAS object sha256 `{expected_sha}` in action `{action_key}`"
                )));
            }
            let executable = entry
                .get("executable")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let obj_path = self.object_path(expected_sha);
            if !obj_path.is_file() {
                return Err(Error::Integrity(format!(
                    "CAS object `{expected_sha}` missing for action `{action_key}`"
                )));
            }
            let dst = dest_dir.join(name);
            let got_sha = copy_then_hash(&obj_path, &dst)?;
            if got_sha != expected_sha {
                let _ = fs::remove_file(&dst);
                return Err(Error::Integrity(format!(
                    "CAS object `{expected_sha}` digest mismatch (got `{got_sha}`)"
                )));
            }
            if executable {
                set_file_mode(&dst, 0o755)?;
            }
            restored.push(dst);
        }
        // Touch action file mtime on CAS hit so LRU reflects last use (pure std, Rust 1.75+).
        if let Ok(f) = fs::OpenOptions::new().write(true).open(&action_file) {
            let _ = f.set_modified(SystemTime::now());
        }
        let verification_tier = match parsed.get("verification_tier") {
            None | Some(Json::Null) => None,
            Some(Json::Str(s)) => Some(VerificationTier::parse(s).map_err(|e| {
                Error::Integrity(format!("corrupt CAS action `{action_key}` verification_tier: {e}"))
            })?),
            Some(_) => {
                return Err(Error::Integrity(format!(
                    "corrupt CAS action `{action_key}`: `verification_tier` must be string"
                )));
            }
        };
        let proof_holes = match parsed.get("proof_holes") {
            None | Some(Json::Null) => None,
            Some(v) => Some(v.as_u64().ok_or_else(|| {
                Error::Integrity(format!(
                    "corrupt CAS action `{action_key}`: `proof_holes` must be uint"
                ))
            })?),
        };
        Ok(Some(CasRestore {
            paths: restored,
            meta: CasActionMeta {
                verification_tier,
                proof_holes,
            },
        }))
    }

    /// Garbage-collect orphan `tmp/.new-*` older than `tmp_max_age` and unreferenced
    /// objects exceeding `max_bytes` via action `mtime` LRU.
    pub fn gc(&self, max_bytes: u64, tmp_max_age: Duration) -> Result<GcStats> {
        let mut stats = GcStats::default();
        let now = SystemTime::now();
        let gc_lock = self.locks_dir().join("gc.lock");
        let _gc_guard = LockGuard::acquire_sorted(vec![gc_lock])?;

        if self.tmp_dir().is_dir() {
            for entry in fs::read_dir(self.tmp_dir())? {
                let entry = entry?;
                let p = entry.path();
                if let Ok(meta) = fs::symlink_metadata(&p) {
                    if let Ok(mtime) = meta.modified() {
                        if now.duration_since(mtime).unwrap_or_default() >= tmp_max_age {
                            let removed = if meta.is_dir() {
                                fs::remove_dir_all(&p).is_ok()
                            } else {
                                fs::remove_file(&p).is_ok()
                            };
                            if removed {
                                stats.tmp_removed += 1;
                            }
                        }
                    }
                }
            }
        }

        let mut refcounts: BTreeMap<String, usize> = BTreeMap::new();
        let mut total_bytes = 0u64;
        let mut actions: Vec<(SystemTime, PathBuf, Vec<String>)> = Vec::new();
        if self.actions_dir().is_dir() {
            for shard in fs::read_dir(self.actions_dir())? {
                let shard_p = shard?.path();
                if !shard_p.is_dir() {
                    continue;
                }
                for act in fs::read_dir(shard_p)? {
                    let act_p = act?.path();
                    if !act_p.is_file() {
                        continue;
                    }
                    let mtime = fs::metadata(&act_p)
                        .and_then(|m| m.modified())
                        .unwrap_or(SystemTime::UNIX_EPOCH);
                    if let Ok(raw) = fs::read_to_string(&act_p) {
                        if let Ok(json) = parse_json(&raw) {
                            let unique_shas: BTreeSet<String> = json
                                .get("outputs")
                                .and_then(Json::as_arr)
                                .map(|a| {
                                    a.iter()
                                        .filter_map(|i| i.get("sha256").and_then(Json::as_str))
                                        .filter(|s| is_valid_sha256_hex(s))
                                        .map(ToOwned::to_owned)
                                        .collect()
                                })
                                .unwrap_or_default();
                            let shas: Vec<String> = unique_shas.into_iter().collect();
                            for s in &shas {
                                *refcounts.entry(s.clone()).or_insert(0) += 1;
                            }
                            actions.push((mtime, act_p, shas));
                        }
                    }
                }
            }
        }

        // Remove unreferenced objects older than `tmp_max_age` (grace period protects in-flight keep()).
        let mut live_sizes: BTreeMap<String, u64> = BTreeMap::new();
        if self.objects_dir().is_dir() {
            for shard in fs::read_dir(self.objects_dir())? {
                let shard_p = shard?.path();
                if !shard_p.is_dir() {
                    continue;
                }
                for obj in fs::read_dir(shard_p)? {
                    let obj_p = obj?.path();
                    if !obj_p.is_file() {
                        continue;
                    }
                    let name = obj_p
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let meta = fs::metadata(&obj_p).ok();
                    let sz = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                    if !refcounts.contains_key(&name) {
                        let age_ok = meta
                            .and_then(|m| m.modified().ok())
                            .map(|mtime| now.duration_since(mtime).unwrap_or_default() >= tmp_max_age)
                            .unwrap_or(true);
                        if age_ok {
                            let _ = set_file_mode(&obj_p, 0o644);
                            if fs::remove_file(&obj_p).is_ok() {
                                stats.objects_removed += 1;
                            }
                        }
                    } else {
                        total_bytes = total_bytes.saturating_add(sz);
                        live_sizes.insert(name, sz);
                    }
                }
            }
        }

        // Evict oldest actions until total_bytes <= max_bytes, acquiring per-action lock
        // before unlinking and preserving objects still referenced by live actions.
        actions.sort_by_key(|(mtime, _, _)| *mtime);
        for (_, act_p, shas) in actions {
            if total_bytes <= max_bytes {
                break;
            }
            let act_lock = act_p
                .file_stem()
                .map(|s| self.locks_dir().join(format!("{}.lock", s.to_string_lossy())));
            let _act_guard = match act_lock {
                Some(lp) => Some(LockGuard::acquire_sorted(vec![lp])?),
                None => None,
            };
            if fs::remove_file(&act_p).is_ok() {
                stats.actions_removed += 1;
            } else {
                continue;
            }
            for s in shas {
                if let Some(rc) = refcounts.get_mut(&s) {
                    *rc = rc.saturating_sub(1);
                    if *rc > 0 {
                        continue;
                    }
                }
                if !is_valid_sha256_hex(&s) {
                    continue;
                }
                let op = self.object_path(&s);
                if op.exists() {
                    if let Some(sz) = live_sizes.remove(&s) {
                        total_bytes = total_bytes.saturating_sub(sz);
                    }
                    let _ = set_file_mode(&op, 0o644);
                    if fs::remove_file(&op).is_ok() {
                        stats.objects_removed += 1;
                    }
                }
            }
        }

        Ok(stats)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GcStats {
    pub tmp_removed: u64,
    pub actions_removed: u64,
    pub objects_removed: u64,
}

fn validate_artifact_name(name: &str) -> Result<()> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
        || Path::new(name).is_absolute()
    {
        return Err(Error::Integrity(format!(
            "invalid CAS artifact name `{name}`"
        )));
    }
    Ok(())
}
