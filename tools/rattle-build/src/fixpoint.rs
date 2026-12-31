//! WP-6: Streaming 64 KiB Stage 4 == Stage 5 fixpoint verification.
//! Extracted from `bare_metal.rs` with fail-closed non-UTF-8 path rejection,
//! reusable 64 KiB I/O buffers, and asymmetric-EOF read short-circuiting.

use crate::error::{Error, Result};
use crate::json_codec::Json;
use crate::sha256::Sha256;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

const STREAM_CHUNK_BYTES: usize = 64 * 1024;

/// WP-6: Streaming 64 KiB Stage 4 == Stage 5 fixpoint verification report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixpointReport {
    pub byte_identical: bool,
    pub files_compared: usize,
    pub total_bytes_compared: u64,
    pub stage4_tree_sha256: String,
    pub stage5_tree_sha256: String,
    pub mismatches: Vec<String>,
    pub rattle_binary_formally_verified: bool,
}

impl FixpointReport {
    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert(
            "schema".to_string(),
            Json::Str("rattle-fixpoint-v1".to_string()),
        );
        m.insert(
            "byte_identical".to_string(),
            Json::Bool(self.byte_identical),
        );
        m.insert(
            "files_compared".to_string(),
            Json::Uint(self.files_compared as u64),
        );
        m.insert(
            "total_bytes_compared".to_string(),
            Json::Uint(self.total_bytes_compared),
        );
        m.insert(
            "stage4_tree_sha256".to_string(),
            Json::Str(self.stage4_tree_sha256.clone()),
        );
        m.insert(
            "stage5_tree_sha256".to_string(),
            Json::Str(self.stage5_tree_sha256.clone()),
        );
        m.insert(
            "mismatches".to_string(),
            Json::Arr(
                self.mismatches
                    .iter()
                    .map(|s| Json::Str(s.clone()))
                    .collect(),
            ),
        );
        m.insert(
            "rattle_binary_formally_verified".to_string(),
            Json::Bool(self.rattle_binary_formally_verified),
        );
        Json::Obj(m)
    }

    pub fn render_text(&self) -> String {
        let mut out = format!(
            "Fixpoint Verification (byte_identical={}, files={}, bytes={}, formally_verified={})\n  stage4={}\n  stage5={}\n",
            self.byte_identical,
            self.files_compared,
            self.total_bytes_compared,
            self.rattle_binary_formally_verified,
            self.stage4_tree_sha256,
            self.stage5_tree_sha256,
        );
        for mm in &self.mismatches {
            out.push_str(&format!("  MISMATCH: {mm}\n"));
        }
        out
    }
}

fn collect_plain_files(root: &Path, cur: &Path, out: &mut Vec<(String, PathBuf)>) -> Result<()> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(cur)? {
        entries.push(entry?.path());
    }
    entries.sort();
    for path in entries {
        let meta = fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink() {
            return Err(Error::Policy(format!(
                "fixpoint verification rejects symlink `{}`",
                path.display()
            )));
        }
        if meta.file_type().is_dir() {
            collect_plain_files(root, &path, out)?;
        } else if meta.file_type().is_file() {
            let rel = path
                .strip_prefix(root)
                .map_err(|e| Error::Config(format!("strip_prefix failed: {e}")))?;
            // Fail closed on non-UTF-8 paths so lossy conversion can never collapse
            // two distinct filenames onto the same BTreeMap key.
            let key = rel.to_str().ok_or_else(|| {
                Error::Policy(format!(
                    "fixpoint verification rejects non-UTF-8 path `{}`",
                    path.display()
                ))
            })?;
            out.push((key.to_string(), rel.to_path_buf()));
        } else {
            return Err(Error::Policy(format!(
                "fixpoint verification rejects non-plain file `{}`",
                path.display()
            )));
        }
    }
    Ok(())
}

fn stream_hash_file_64k(path: &Path, buf: &mut [u8]) -> Result<(String, u64)> {
    let mut f = crate::fs_safe::open_regular_nofollow(path)?;
    let mut h = Sha256::new();
    let mut total: u64 = 0;
    loop {
        let n = read_full_chunk(&mut f, buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        total = total.saturating_add(n as u64);
    }
    Ok((h.finalize_hex(), total))
}

struct DualStreamResult {
    sha4: String,
    sz4: u64,
    sha5: String,
    sz5: u64,
    bytes_equal: bool,
}

/// Single-pass 64 KiB streaming hash + exact byte-equality comparison.
/// Never breaks early on mismatch so both file SHA-256 digests and tree hashes
/// remain bit-identical to the two-pass baseline even on differing or
/// asymmetric-length files. Reuses caller-owned buffers and skips redundant
/// `read()` calls once either side reaches EOF.
fn stream_hash_and_compare_64k(
    a: &Path,
    b: &Path,
    ba: &mut [u8],
    bb: &mut [u8],
) -> Result<DualStreamResult> {
    let mut fa = crate::fs_safe::open_regular_nofollow(a)?;
    let mut fb = crate::fs_safe::open_regular_nofollow(b)?;
    let mut ha = Sha256::new();
    let mut hb: Option<Sha256> = None;
    let mut sz4: u64 = 0;
    let mut sz5: u64 = 0;
    let mut eof_a = false;
    let mut eof_b = false;

    loop {
        let na = if eof_a {
            0
        } else {
            let n = read_full_chunk(&mut fa, ba)?;
            if n == 0 {
                eof_a = true;
            }
            n
        };
        let nb = if eof_b {
            0
        } else {
            let n = read_full_chunk(&mut fb, bb)?;
            if n == 0 {
                eof_b = true;
            }
            n
        };
        if na == 0 && nb == 0 {
            break;
        }
        sz4 = sz4.saturating_add(na as u64);
        sz5 = sz5.saturating_add(nb as u64);
        if let Some(ref mut diverged) = hb {
            if na > 0 {
                ha.update(&ba[..na]);
            }
            if nb > 0 {
                diverged.update(&bb[..nb]);
            }
        } else if na == nb && ba[..na] == bb[..nb] {
            if na > 0 {
                ha.update(&ba[..na]);
            }
        } else {
            let mut diverged = ha.clone();
            if na > 0 {
                ha.update(&ba[..na]);
            }
            if nb > 0 {
                diverged.update(&bb[..nb]);
            }
            hb = Some(diverged);
        }
    }

    let bytes_equal = hb.is_none();
    let sha4 = ha.finalize_hex();
    let sha5 = match hb {
        Some(diverged) => diverged.finalize_hex(),
        None => sha4.clone(),
    };
    Ok(DualStreamResult {
        sha4,
        sz4,
        sha5,
        sz5,
        bytes_equal,
    })
}

fn read_full_chunk(f: &mut File, buf: &mut [u8]) -> Result<usize> {
    let mut filled = 0usize;
    while filled < buf.len() {
        match f.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Ok(filled)
}

fn validate_root_dir_no_symlink(root: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(root)?;
    if meta.file_type().is_symlink() {
        return Err(Error::Policy(format!(
            "fixpoint verification rejects symlink root `{}`",
            root.display()
        )));
    }
    if !meta.file_type().is_dir() {
        return Err(Error::Policy(format!(
            "fixpoint verification requires directory root `{}`",
            root.display()
        )));
    }
    Ok(())
}

/// Compare Stage 4 and Stage 5 output directories using single-pass bounded
/// 64 KiB streaming I/O with reusable buffers and fail-closed path validation.
pub fn verify_fixpoint_dirs(stage4: &Path, stage5: &Path) -> Result<FixpointReport> {
    validate_root_dir_no_symlink(stage4)?;
    validate_root_dir_no_symlink(stage5)?;
    let mut f4 = Vec::new();
    let mut f5 = Vec::new();
    collect_plain_files(stage4, stage4, &mut f4)?;
    collect_plain_files(stage5, stage5, &mut f5)?;

    let mut merged: BTreeMap<String, (Option<PathBuf>, Option<PathBuf>)> = BTreeMap::new();
    for (key, rel) in f4 {
        merged.entry(key).or_insert((None, None)).0 = Some(rel);
    }
    for (key, rel) in f5 {
        merged.entry(key).or_insert((None, None)).1 = Some(rel);
    }

    let mut mismatches = Vec::new();
    let mut extra_mismatches = Vec::new();
    let mut h4 = Sha256::new();
    let mut h5 = Sha256::new();
    h4.update(b"rattle-fixpoint-tree-v1\0");
    h5.update(b"rattle-fixpoint-tree-v1\0");

    let mut ba = vec![0u8; STREAM_CHUNK_BYTES];
    let mut bb = vec![0u8; STREAM_CHUNK_BYTES];
    let mut files_compared = 0usize;
    let mut total_bytes_compared = 0u64;

    for (key, (rel4_opt, rel5_opt)) in merged {
        match (rel4_opt, rel5_opt) {
            (Some(rel4), Some(rel5)) => {
                let res = stream_hash_and_compare_64k(
                    &stage4.join(&rel4),
                    &stage5.join(&rel5),
                    &mut ba,
                    &mut bb,
                )?;
                h4.update(&(key.len() as u64).to_le_bytes());
                h4.update(key.as_bytes());
                h4.update(res.sha4.as_bytes());

                h5.update(&(key.len() as u64).to_le_bytes());
                h5.update(key.as_bytes());
                h5.update(res.sha5.as_bytes());

                files_compared += 1;
                total_bytes_compared = total_bytes_compared.saturating_add(res.sz4);
                if res.sz4 != res.sz5 || res.sha4 != res.sha5 {
                    mismatches.push(format!(
                        "content differs for `{key}` (stage4={}B/{}, stage5={}B/{})",
                        res.sz4, res.sha4, res.sz5, res.sha5
                    ));
                } else if !res.bytes_equal {
                    mismatches.push(format!("byte comparison failed for `{key}`"));
                }
            }
            (Some(rel4), None) => {
                let (sha4, _) = stream_hash_file_64k(&stage4.join(&rel4), &mut ba)?;
                h4.update(&(key.len() as u64).to_le_bytes());
                h4.update(key.as_bytes());
                h4.update(sha4.as_bytes());
                mismatches.push(format!("missing in stage5: {key}"));
            }
            (None, Some(rel5)) => {
                let (sha5, _) = stream_hash_file_64k(&stage5.join(&rel5), &mut ba)?;
                h5.update(&(key.len() as u64).to_le_bytes());
                h5.update(key.as_bytes());
                h5.update(sha5.as_bytes());
                extra_mismatches.push(format!("extra in stage5: {key}"));
            }
            (None, None) => {}
        }
    }
    mismatches.extend(extra_mismatches);

    let stage4_tree_sha256 = h4.finalize_hex();
    let stage5_tree_sha256 = h5.finalize_hex();
    let byte_identical = mismatches.is_empty() && stage4_tree_sha256 == stage5_tree_sha256;

    Ok(FixpointReport {
        byte_identical,
        files_compared,
        total_bytes_compared,
        stage4_tree_sha256,
        stage5_tree_sha256,
        mismatches,
        rattle_binary_formally_verified: false,
    })
}
