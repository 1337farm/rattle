//! Garbage collection for `crate::cas::CasStore`.

use crate::cas::{CasStore, GcStats};
use crate::error::Result;
use crate::fs_safe::{set_file_mode, LockGuard};
use crate::json_codec::{parse_json, Json};
use crate::sha256::is_valid_sha256_hex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::fs;
use std::time::{Duration, SystemTime};

/// Garbage-collect orphan `tmp/.new-*` older than `tmp_max_age` and unreferenced
/// objects exceeding `max_bytes` via action `mtime` LRU.
pub(crate) fn gc_store(store: &CasStore, max_bytes: u64, tmp_max_age: Duration) -> Result<GcStats> {
    let mut stats = GcStats::default();
    let now = SystemTime::now();
    let gc_lock = store.locks_dir().join("gc.lock");
    let _gc_guard = LockGuard::acquire_sorted(vec![gc_lock])?;

    if store.tmp_dir().is_dir() {
        for entry in fs::read_dir(store.tmp_dir())? {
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
    if store.actions_dir().is_dir() {
        for shard in fs::read_dir(store.actions_dir())? {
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
    if store.objects_dir().is_dir() {
        for shard in fs::read_dir(store.objects_dir())? {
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
            .map(|s| store.locks_dir().join(format!("{}.lock", s.to_string_lossy())));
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
            let op = store.object_path(&s);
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
