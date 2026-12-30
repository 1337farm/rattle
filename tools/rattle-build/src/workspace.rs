//! Multi-crate workspace DAG planner and parallel executor bounded by a single
//! shared `ResourceBudget` (`std::thread::scope`, zero external crates).

use crate::cas::LibraryCutoffTuple;
use crate::error::{Error, Result};
use crate::manifest::{CrateKind, Manifest};
use crate::pipeline::{run_crate_pipeline_with_budget, BuildOptions, BuildReceipt};
use crate::scheduler::{probe_available_mem_mb, ResourceBudget};
use crate::toml_codec::{parse_toml, TomlVal};
use crate::toolchain::ResolvedToolchain;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

#[derive(Debug, Clone)]
pub struct WorkspaceOptions {
    pub root_manifest: Option<PathBuf>,
    pub member_manifests: Vec<PathBuf>,
    pub base_opts: BuildOptions,
}

#[derive(Debug, Clone)]
pub struct WorkspacePlan {
    pub manifests: BTreeMap<String, (PathBuf, Manifest)>,
    /// Topologically ordered levels; crates within the same level are independent.
    pub levels: Vec<Vec<String>>,
    /// Direct in-workspace dependencies per package name.
    pub deps: BTreeMap<String, Vec<String>>,
}

/// Parse `[workspace].members` from a root `Rattle.toml` into concrete member manifest paths.
pub fn parse_workspace_members(manifest_path: &Path) -> Result<Vec<PathBuf>> {
    let raw = fs::read_to_string(manifest_path)?;
    let doc = parse_toml(&raw)?;
    let ws = doc
        .get("workspace")
        .and_then(TomlVal::as_table)
        .ok_or_else(|| Error::Config("missing `[workspace]` table in workspace manifest".to_string()))?;
    let members = ws
        .get("members")
        .and_then(TomlVal::as_arr)
        .ok_or_else(|| Error::Config("missing `[workspace].members` array".to_string()))?;
    let root_dir = manifest_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut out = Vec::with_capacity(members.len());
    for entry in members {
        let rel = entry.as_str().ok_or_else(|| {
            Error::Config("`[workspace].members` entries must be strings".to_string())
        })?;
        let candidate = root_dir.join(rel);
        let manifest_file = if candidate.is_file() {
            candidate
        } else {
            candidate.join("Rattle.toml")
        };
        if !manifest_file.is_file() {
            return Err(Error::Config(format!(
                "workspace member manifest not found: `{}`",
                manifest_file.display()
            )));
        }
        out.push(manifest_file);
    }
    Ok(out)
}

/// Build a validated topological execution plan across workspace member manifests.
/// Rejects duplicate `package.name`, duplicate `crate_name`, missing `path:` deps, and cycles.
pub fn build_workspace_plan(manifest_paths: &[PathBuf]) -> Result<WorkspacePlan> {
    let mut manifests: BTreeMap<String, (PathBuf, Manifest)> = BTreeMap::new();
    let mut seen_crate_names: BTreeMap<String, String> = BTreeMap::new();

    for path in manifest_paths {
        let m = Manifest::from_file(path)?;
        if manifests.contains_key(&m.package.name) {
            return Err(Error::Config(format!(
                "duplicate workspace package name `{}`",
                m.package.name
            )));
        }
        if let Some(prev) = seen_crate_names.insert(m.package.crate_name.clone(), m.package.name.clone()) {
            return Err(Error::Config(format!(
                "duplicate workspace crate_name `{}` shared by `{prev}` and `{}`",
                m.package.crate_name, m.package.name
            )));
        }
        manifests.insert(m.package.name.clone(), (path.clone(), m));
    }

    // Validate path dependencies and construct adjacency lists.
    let mut deps: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for name in manifests.keys() {
        indegree.insert(name.clone(), 0);
        dependents.insert(name.clone(), Vec::new());
    }

    for (name, (mpath, m)) in &manifests {
        let mdir = mpath
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut crate_deps = BTreeSet::new();
        for (dep_name, spec) in &m.dependencies {
            if let Some(rel_path) = spec.strip_prefix("path:") {
                let target = mdir.join(rel_path);
                let dep_manifest = if target.is_file() {
                    target
                } else {
                    target.join("Rattle.toml")
                };
                if !dep_manifest.is_file() {
                    return Err(Error::Config(format!(
                        "package `{name}` dependency `{dep_name}` path not found: `{}`",
                        dep_manifest.display()
                    )));
                }
            }
            if manifests.contains_key(dep_name) {
                crate_deps.insert(dep_name.clone());
            }
        }
        if m.build.uses_core && name != "core" && manifests.contains_key("core") {
            crate_deps.insert("core".to_string());
        }
        for d in &crate_deps {
            if d == name {
                return Err(Error::Config(format!(
                    "dependency cycle detected in workspace: `{name}` depends on itself"
                )));
            }
            if let Some(list) = dependents.get_mut(d) {
                list.push(name.clone());
            }
            if let Some(deg) = indegree.get_mut(name) {
                *deg += 1;
            }
        }
        deps.insert(name.clone(), crate_deps.into_iter().collect());
    }

    // Kahn's algorithm producing parallelizable topological levels.
    let mut levels = Vec::new();
    let mut ready: Vec<String> = indegree
        .iter()
        .filter(|(_, &deg)| deg == 0)
        .map(|(k, _)| k.clone())
        .collect();
    ready.sort();

    let mut visited = 0usize;
    while !ready.is_empty() {
        let current_level = ready;
        ready = Vec::new();
        visited += current_level.len();
        for node in &current_level {
            if let Some(children) = dependents.get(node) {
                for child in children {
                    if let Some(deg) = indegree.get_mut(child) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.push(child.clone());
                        }
                    }
                }
            }
        }
        ready.sort();
        levels.push(current_level);
    }

    if visited != manifests.len() {
        let stuck: Vec<String> = indegree
            .into_iter()
            .filter(|(_, deg)| *deg > 0)
            .map(|(k, _)| k)
            .collect();
        return Err(Error::Config(format!(
            "dependency cycle detected in workspace involving: {}",
            stuck.join(", ")
        )));
    }

    Ok(WorkspacePlan {
        manifests,
        levels,
        deps,
    })
}

/// Compute upstream digest for a downstream crate:
/// - Only when BOTH upstream and downstream are `Lib` crates and all 6 cutoff files exist,
///   use the 6-file `LibraryCutoffTuple::digest()` (sound per `LibraryCutoffTuple::is_valid_for_step`).
/// - Downstream `Bin` crates (or `verdict` consumers of `.rtb`/`.rtg`) always receive the full
///   upstream `artifact_sha256`.
pub fn upstream_dep_digest(
    upstream_kind: CrateKind,
    downstream_kind: CrateKind,
    upstream_out_dir: &Path,
    upstream_crate_name: &str,
    artifact_sha256: &str,
    consumer_runs_verdict_or_body_step: bool,
) -> String {
    if upstream_kind == CrateKind::Lib
        && downstream_kind == CrateKind::Lib
        && !consumer_runs_verdict_or_body_step
    {
        let rti = upstream_out_dir.join(format!("{upstream_crate_name}.rti"));
        let rtc = upstream_out_dir.join(format!("{upstream_crate_name}.rtc"));
        let contracts = upstream_out_dir.join(format!("{upstream_crate_name}.contracts"));
        let below = upstream_out_dir.join(format!("{upstream_crate_name}.contracts.below"));
        let layouts = upstream_out_dir.join(format!("{upstream_crate_name}.contracts.layouts"));
        let records = upstream_out_dir.join(format!("{upstream_crate_name}.contracts.records"));
        if rti.is_file()
            && rtc.is_file()
            && contracts.is_file()
            && below.is_file()
            && layouts.is_file()
            && records.is_file()
        {
            if let Ok(tuple) =
                LibraryCutoffTuple::from_files(&rti, &rtc, &contracts, &below, &layouts, &records)
            {
                return tuple.digest();
            }
        }
    }
    artifact_sha256.to_string()
}

/// Execute all workspace crates in topological levels, running independent crates in parallel
/// via `std::thread::scope` under one shared `ResourceBudget`.
/// INVARIANT: Each worker executes child processes synchronously (`cmd.output()`), reaping
/// every child before the worker thread exits so Linux `PR_SET_PDEATHSIG` never fires early.
pub fn run_workspace_pipeline(
    tc: &ResolvedToolchain,
    opts: &WorkspaceOptions,
) -> Result<BTreeMap<String, BuildReceipt>> {
    let paths = if !opts.member_manifests.is_empty() {
        opts.member_manifests.clone()
    } else if let Some(ref root) = opts.root_manifest {
        parse_workspace_members(root)?
    } else {
        return Err(Error::Config(
            "WorkspaceOptions requires `member_manifests` or `root_manifest`".to_string(),
        ));
    };
    let plan = build_workspace_plan(&paths)?;

    let max_cpus = opts.base_opts.jobs.unwrap_or_else(|| {
        thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(1)
    });
    let max_mem_mb = opts
        .base_opts
        .max_mem_mb
        .unwrap_or_else(probe_available_mem_mb);
    let budget = ResourceBudget::new(max_cpus, max_mem_mb);

    let mut receipts: BTreeMap<String, BuildReceipt> = BTreeMap::new();
    let mut crate_out_dirs: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut tainted_unproved: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    for level in &plan.levels {
        // Pre-level transitive unproved_modules taint enforcement (fail-closed before spawning).
        let mut level_taint: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for pkg_name in level {
            let (_, manifest) = &plan.manifests[pkg_name];
            let mut dep_taint: BTreeSet<String> = BTreeSet::new();
            if let Some(pkg_deps) = plan.deps.get(pkg_name) {
                for dep in pkg_deps {
                    if let Some(t) = tainted_unproved.get(dep) {
                        dep_taint.extend(t.iter().cloned());
                    }
                }
            }
            if !opts.base_opts.allow_unproved
                && manifest.package.kind != CrateKind::AnttOnly
                && !dep_taint.is_empty()
            {
                let list: Vec<String> = dep_taint.into_iter().collect();
                return Err(Error::Policy(format!(
                    "workspace crate `{pkg_name}` transitively depends on unproved modules [{}] (pass `--allow-unproved` to opt out)",
                    list.join(", ")
                )));
            }
            let mut combined = dep_taint;
            combined.extend(manifest.build.unproved_modules.iter().cloned());
            level_taint.insert(pkg_name.clone(), combined);
        }
        let mut level_results: Vec<(String, Result<(BuildReceipt, PathBuf)>)> = Vec::new();
        thread::scope(|s| {
            let mut handles = Vec::with_capacity(level.len());
            for pkg_name in level {
                let (mpath, manifest) = &plan.manifests[pkg_name];
                let mut crate_opts = opts.base_opts.clone();
                crate_opts.manifest_path = mpath.clone();
                let per_crate_out = opts.base_opts.out_dir.join(&manifest.package.crate_name);
                crate_opts.out_dir = per_crate_out.clone();
                crate_opts.json_receipt = None;

                // Propagate upstream digests into `dep_digests`.
                let mut dep_digests = crate_opts.dep_digests.clone();
                if let Some(pkg_deps) = plan.deps.get(pkg_name) {
                    for dep in pkg_deps {
                        if let Some(up_receipt) = receipts.get(dep) {
                            let (_, up_manifest) = &plan.manifests[dep];
                            let up_out = &crate_out_dirs[dep];
                            // Current workspace pipeline executes a monolithic CAS action that
                            // includes `verdict`, so 6-file cutoff is disabled until step-level CAS split.
                            let digest = upstream_dep_digest(
                                up_manifest.package.kind,
                                manifest.package.kind,
                                up_out,
                                &up_manifest.package.crate_name,
                                &up_receipt.artifact_sha256,
                                true,
                            );
                            dep_digests.insert(dep.clone(), digest);
                        }
                    }
                }
                crate_opts.dep_digests = dep_digests;

                let budget_ref = &budget;
                let pkg_owned = pkg_name.clone();
                handles.push(s.spawn(move || {
                    let res = run_crate_pipeline_with_budget(manifest, tc, &crate_opts, budget_ref)
                        .map(|r| (r, per_crate_out));
                    (pkg_owned, res)
                }));
            }
            for h in handles {
                match h.join() {
                    Ok(pair) => level_results.push(pair),
                    Err(_) => level_results.push((
                        "<panicked>".to_string(),
                        Err(Error::LocalIo("workspace worker thread panicked".to_string())),
                    )),
                }
            }
        });

        for (pkg_name, res) in level_results {
            let (receipt, out_dir) = res?;
            receipts.insert(pkg_name.clone(), receipt);
            if let Some(t) = level_taint.remove(&pkg_name) {
                tainted_unproved.insert(pkg_name.clone(), t);
            }
            crate_out_dirs.insert(pkg_name, out_dir);
        }
    }

    Ok(receipts)
}
