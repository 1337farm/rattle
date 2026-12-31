//! Safe filesystem primitives: `follow_links(false)` recursive copy/hash,
//! random-hex staging + `fsync` + atomic rename, sorted `flock` dual locks
//! (`O_NOFOLLOW | O_NONBLOCK` + `(st_ino, st_dev)`), and `check_unedited()`.

use crate::error::{Error, Result};
use crate::sha256::{to_hex, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[cfg(unix)]
use std::os::unix::fs::{MetadataExt, PermissionsExt};

/// Reject any symlink component in `path` (real-directory invariant).
pub fn assert_not_symlink(path: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Err(Error::SymlinkRejected(format!(
            "symlink forbidden at `{}`",
            path.display()
        )));
    }
    Ok(())
}

/// Assert `dir` exists and is a real directory tree containing zero symlinks.
pub fn assert_real_dir_tree(dir: &Path) -> Result<()> {
    assert_not_symlink(dir)?;
    if !dir.is_dir() {
        return Err(Error::Config(format!(
            "expected real directory at `{}`",
            dir.display()
        )));
    }
    let mut entries = collect_sorted_entries(dir)?;
    entries.sort();
    for rel in entries {
        let p = dir.join(&rel);
        assert_not_symlink(&p)?;
    }
    Ok(())
}

/// Collect relative paths of all regular files under `root`, failing fast on symlinks.
pub fn collect_sorted_entries(root: &Path) -> Result<Vec<String>> {
    assert_not_symlink(root)?;
    let mut out = Vec::new();
    walk_no_symlinks(root, root, &mut out)?;
    out.sort();
    Ok(out)
}

fn walk_no_symlinks(root: &Path, cur: &Path, out: &mut Vec<String>) -> Result<()> {
    for entry in fs::read_dir(cur)? {
        let entry = entry?;
        let p = entry.path();
        let meta = fs::symlink_metadata(&p)?;
        if meta.file_type().is_symlink() {
            return Err(Error::SymlinkRejected(format!(
                "symlink forbidden inside `{}`: `{}`",
                root.display(),
                p.display()
            )));
        }
        if meta.is_dir() {
            walk_no_symlinks(root, &p, out)?;
        } else if meta.is_file() {
            let rel = p
                .strip_prefix(root)
                .map_err(|e| Error::LocalIo(e.to_string()))?
                .to_string_lossy()
                .replace('\\', "/");
            out.push(rel);
        }
    }
    Ok(())
}

/// Deterministic Merkle-style tree digest over a real directory (zero symlinks).
pub fn hash_dir_tree(root: &Path) -> Result<String> {
    if !root.exists() {
        let mut h = Sha256::new();
        h.update(b"EMPTY_DIR");
        return Ok(h.finalize_hex());
    }
    let rels = collect_sorted_entries(root)?;
    let mut h = Sha256::new();
    h.update(b"rattle-tree-v1\0");
    let mut buf = [0u8; 64 * 1024];
    for rel in rels {
        let path = root.join(&rel);
        assert_not_symlink(&path)?;
        let mut f = open_regular_nofollow(&path)?;
        let meta = f.metadata()?;
        if !meta.is_file() {
            return Err(Error::Integrity(format!(
                "expected regular file during tree hashing: `{}`",
                path.display()
            )));
        }
        let expected_len = meta.len();
        h.update(rel.as_bytes());
        h.update(&[0u8]);
        h.update(&expected_len.to_le_bytes());
        let mut read_len = 0u64;
        loop {
            let n = match f.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e.into()),
            };
            read_len = read_len.saturating_add(n as u64);
            h.update(&buf[..n]);
        }
        if read_len != expected_len {
            return Err(Error::Integrity(format!(
                "file `{}` changed size during tree hashing (expected {expected_len}, read {read_len})",
                path.display()
            )));
        }
        h.update(&[0u8]);
    }
    Ok(h.finalize_hex())
}

/// Hash a single regular file (rejecting symlinks).
pub fn hash_file(path: &Path) -> Result<String> {
    assert_not_symlink(path)?;
    let mut f = open_regular_nofollow(path)?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize_hex())
}

/// Copy a real directory tree without following symlinks.
pub fn copy_dir_no_symlinks(src: &Path, dst: &Path) -> Result<()> {
    assert_not_symlink(src)?;
    if !src.is_dir() {
        return Err(Error::Config(format!(
            "source `{}` is not a directory",
            src.display()
        )));
    }
    fs::create_dir_all(dst)?;
    let rels = collect_sorted_entries(src)?;
    for rel in rels {
        let from = src.join(&rel);
        let to = dst.join(&rel);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&from, &to)?;
    }
    Ok(())
}

/// Recursively add owner-write (`u+w`) on copied `checked_logic` staging (`proofs.bzl:311`).
pub fn chmod_tree_user_writable(dir: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        assert_not_symlink(dir)?;
        let mut perms = fs::symlink_metadata(dir)?.permissions();
        perms.set_mode(perms.mode() | 0o200);
        fs::set_permissions(dir, perms)?;
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let p = entry.path();
            assert_not_symlink(&p)?;
            let meta = fs::symlink_metadata(&p)?;
            let mut perms = meta.permissions();
            perms.set_mode(perms.mode() | 0o200);
            fs::set_permissions(&p, perms)?;
            if meta.is_dir() {
                chmod_tree_user_writable(&p)?;
            }
        }
    }
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

/// Set exact Unix mode (`0o444` immutable data blob, `0o555` executable blob).
pub fn set_file_mode(path: &Path, mode: u32) -> Result<()> {
    #[cfg(unix)]
    {
        let mut perms = fs::metadata(path)?.permissions();
        perms.set_mode(mode);
        fs::set_permissions(path, perms)?;
    }
    #[cfg(not(unix))]
    let _ = (path, mode);
    Ok(())
}

/// Copy `src` to `dst`, fsync, and compute SHA-256 of the *copied* bytes (defeats TOCTOU).
pub fn copy_then_hash(src: &Path, dst: &Path) -> Result<String> {
    assert_not_symlink(src)?;
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut reader = open_regular_nofollow(src)?;
    let mut writer = File::create(dst)?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        writer.write_all(&buf[..n])?;
    }
    writer.sync_all()?;
    Ok(h.finalize_hex())
}

/// Generate 16 hex chars of entropy (from `/dev/urandom` on Unix, time/pid fallback otherwise).
pub fn random_hex_16() -> String {
    let mut buf = [0u8; 8];
    if let Ok(mut f) = File::open("/dev/urandom") {
        if f.read_exact(&mut buf).is_ok() {
            return to_hex(&buf);
        }
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = u64::from(std::process::id());
    let mixed = (nanos as u64) ^ pid.rotate_left(17) ^ ((nanos >> 64) as u64);
    to_hex(&mixed.to_le_bytes())
}

/// Create a random-hex temp directory `.new-<key>-<rand16>` inside `tmp_root`.
pub fn create_staging_dir(tmp_root: &Path, key_prefix: &str) -> Result<PathBuf> {
    fs::create_dir_all(tmp_root)?;
    let safe_prefix: String = key_prefix
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(16)
        .collect();
    let dir = tmp_root.join(format!(".new-{safe_prefix}-{}", random_hex_16()));
    fs::create_dir(&dir)?;
    Ok(dir)
}

/// Write bytes atomically via exclusive temp file + `fsync` + `rename` + parent dir sync.
pub fn atomic_write_bytes(dst: &Path, bytes: &[u8]) -> Result<()> {
    let raw_parent = dst
        .parent()
        .ok_or_else(|| Error::LocalIo("destination has no parent directory".to_string()))?;
    let parent = if raw_parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        fs::create_dir_all(raw_parent)?;
        raw_parent
    };
    let tmp = parent.join(format!(".tmp-{}", random_hex_16()));
    let res = (|| -> Result<()> {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, dst)?;
        #[cfg(unix)]
        if let Ok(dir) = File::open(parent) {
            let _ = dir.sync_all();
        }
        Ok(())
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}

/// Snapshot of regular file SHA-256 digests for post-run `check_unedited()`.
#[derive(Debug, Clone)]
pub struct InputSnapshot {
    roots: Vec<PathBuf>,
    digests: BTreeMap<PathBuf, String>,
}

impl InputSnapshot {
    pub fn capture(paths: &[PathBuf]) -> Result<Self> {
        let roots = paths.to_vec();
        let digests = Self::walk_digests(&roots)?;
        Ok(Self { roots, digests })
    }

    fn walk_digests(paths: &[PathBuf]) -> Result<BTreeMap<PathBuf, String>> {
        let mut digests = BTreeMap::new();
        for p in paths {
            if p.is_dir() {
                for rel in collect_sorted_entries(p)? {
                    let full = p.join(&rel);
                    digests.insert(full.clone(), hash_file(&full)?);
                }
            } else if p.exists() {
                digests.insert(p.clone(), hash_file(p)?);
            }
        }
        Ok(digests)
    }

    pub fn check_unedited(&self) -> Result<()> {
        let current = Self::walk_digests(&self.roots)?;
        for (path, expected) in &self.digests {
            match current.get(path) {
                None => {
                    return Err(Error::Integrity(format!(
                        "input `{}` was removed during step execution",
                        path.display()
                    )));
                }
                Some(actual) if actual != expected => {
                    return Err(Error::Integrity(format!(
                        "input `{}` was mutated during step execution (expected {expected}, got {actual})",
                        path.display()
                    )));
                }
                _ => {}
            }
        }
        for path in current.keys() {
            if !self.digests.contains_key(path) {
                return Err(Error::Integrity(format!(
                    "input `{}` was added during step execution",
                    path.display()
                )));
            }
        }
        Ok(())
    }
}

/// Sorted exclusive lock guard (`O_NOFOLLOW | O_NONBLOCK` + `(st_ino, st_dev)` verification).
#[derive(Debug)]
pub struct LockGuard {
    _files: Vec<File>,
}

impl LockGuard {
    /// Acquire exclusive locks in sorted path order to prevent deadlocks.
    pub fn acquire_sorted(mut paths: Vec<PathBuf>) -> Result<Self> {
        paths.sort();
        paths.dedup();
        let mut files = Vec::with_capacity(paths.len());
        for path in paths {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    fs::create_dir_all(parent)?;
                }
            }
            let file = open_lock_file_nofollow(&path)?;
            files.push(file);
        }
        Ok(Self { _files: files })
    }
}

#[cfg(unix)]
const fn unix_o_nofollow() -> i32 {
    #[cfg(target_os = "macos")]
    {
        0x0100
    }
    #[cfg(all(target_os = "linux", any(target_arch = "aarch64", target_arch = "arm")))]
    {
        0x8000
    }
    #[cfg(all(
        target_os = "linux",
        any(
            target_arch = "x86_64",
            target_arch = "x86",
            target_arch = "riscv64",
            target_arch = "s390x",
            target_arch = "loongarch64"
        )
    ))]
    {
        0x20000
    }
    #[cfg(not(any(
        target_os = "macos",
        all(
            target_os = "linux",
            any(
                target_arch = "x86_64",
                target_arch = "x86",
                target_arch = "aarch64",
                target_arch = "arm",
                target_arch = "riscv64",
                target_arch = "s390x",
                target_arch = "loongarch64"
            )
        )
    )))]
    compile_error!("unsupported Unix target: define O_NOFOLLOW");
}

#[cfg(unix)]
const fn unix_o_nonblock() -> i32 {
    #[cfg(target_os = "macos")]
    {
        0x0004
    }
    #[cfg(all(
        target_os = "linux",
        any(
            target_arch = "x86_64",
            target_arch = "x86",
            target_arch = "aarch64",
            target_arch = "arm",
            target_arch = "riscv64",
            target_arch = "s390x",
            target_arch = "loongarch64"
        )
    ))]
    {
        0x800
    }
    #[cfg(not(any(
        target_os = "macos",
        all(
            target_os = "linux",
            any(
                target_arch = "x86_64",
                target_arch = "x86",
                target_arch = "aarch64",
                target_arch = "arm",
                target_arch = "riscv64",
                target_arch = "s390x",
                target_arch = "loongarch64"
            )
        )
    )))]
    compile_error!("unsupported Unix target: define O_NONBLOCK");
}

#[cfg(unix)]
pub(crate) fn open_regular_nofollow(path: &Path) -> Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(unix_o_nofollow() | unix_o_nonblock())
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(Error::Policy(format!(
            "refusing non-regular file `{}`",
            path.display()
        )));
    }
    Ok(file)
}

#[cfg(not(unix))]
pub(crate) fn open_regular_nofollow(path: &Path) -> Result<File> {
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(Error::Policy(format!(
            "refusing non-regular file `{}`",
            path.display()
        )));
    }
    Ok(file)
}

#[cfg(unix)]
fn open_lock_file_nofollow(path: &Path) -> Result<File> {
    use std::os::unix::fs::OpenOptionsExt;

    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .custom_flags(unix_o_nofollow() | unix_o_nonblock())
        .open(path)?;

    // Zero-unsafe blocking exclusive advisory lock (Rust 1.89+ `File::lock()`).
    file.lock().map_err(|e| {
        Error::LocalIo(format!("lock failed on `{}`: {e}", path.display()))
    })?;

    // Verify `(st_ino, st_dev)` matches the path still linked at `path`.
    let fd_meta = file.metadata()?;
    let path_meta = fs::symlink_metadata(path)?;
    if path_meta.file_type().is_symlink()
        || fd_meta.ino() != path_meta.ino()
        || fd_meta.dev() != path_meta.dev()
    {
        return Err(Error::Integrity(format!(
            "lockfile `{}` inode/device mismatch (possible replacement race)",
            path.display()
        )));
    }
    Ok(file)
}

#[cfg(not(unix))]
fn open_lock_file_nofollow(path: &Path) -> Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    file.lock().map_err(|e| {
        Error::LocalIo(format!("lock failed on `{}`: {e}", path.display()))
    })?;
    Ok(file)
}


/// Validate a relative manifest path (allows nested forward-slash relative paths like
/// `src/cas.rs` or `proofs/kani/Cargo.toml`, while rejecting empty, NUL, backslash,
/// absolute paths, and `..` parent traversal).
pub(crate) fn validate_manifest_rel_path(raw: &str, field: &str) -> Result<()> {
    if raw.is_empty() || raw.contains('\0') || raw.contains('\\') {
        return Err(Error::Config(format!(
            "manifest `{field}` path `{raw}` is empty or contains forbidden characters"
        )));
    }
    let p = Path::new(raw);
    if p.is_absolute() {
        return Err(Error::Config(format!(
            "manifest `{field}` path `{raw}` must be relative"
        )));
    }
    for comp in p.components() {
        if matches!(
            comp,
            std::path::Component::ParentDir
                | std::path::Component::RootDir
                | std::path::Component::Prefix(_)
        ) {
            return Err(Error::Config(format!(
                "manifest `{field}` path `{raw}` must not traverse outside crate root"
            )));
        }
    }
    Ok(())
}

pub(crate) fn validate_opt_manifest_rel_path(opt: Option<&str>, field: &str) -> Result<()> {
    if let Some(raw) = opt {
        validate_manifest_rel_path(raw, field)?;
    }
    Ok(())
}

pub(crate) fn validate_manifest_rel_paths(paths: &[String], field: &str) -> Result<()> {
    for p in paths {
        validate_manifest_rel_path(p, field)?;
    }
    Ok(())
}

/// Read a regular file into a UTF-8 `String` without following symlinks (`O_NOFOLLOW | O_NONBLOCK`)
/// and enforcing a hard upper byte bound to prevent FIFO hangs or OOM aborts.
pub(crate) fn read_to_string_bounded_nofollow(path: &Path, max_bytes: u64) -> Result<String> {
    let file = open_regular_nofollow(path)?;
    let mut buf = Vec::new();
    file.take(max_bytes.saturating_add(1)).read_to_end(&mut buf)?;
    if buf.len() as u64 > max_bytes {
        return Err(Error::Policy(format!(
            "file `{}` exceeds maximum allowed size of {} bytes",
            path.display(),
            max_bytes
        )));
    }
    String::from_utf8(buf).map_err(|e| {
        Error::LocalIo(format!(
            "file `{}` is not valid UTF-8: {e}",
            path.display()
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_then_hash_and_check_unedited() {
        let base = std::env::temp_dir().join(format!("rb-fs-test-{}", random_hex_16()));
        fs::create_dir_all(&base).expect("mkdir");
        let src = base.join("a.txt");
        let dst = base.join("b.txt");
        fs::write(&src, b"hello rattle").expect("write");

        let digest = copy_then_hash(&src, &dst).expect("copy_then_hash");
        assert_eq!(digest, hash_file(&dst).expect("hash dst"));

        let snap = InputSnapshot::capture(std::slice::from_ref(&src)).expect("snap");
        assert!(snap.check_unedited().is_ok());
        fs::write(&src, b"tampered").expect("mutate");
        assert!(snap.check_unedited().is_err());

        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_in_real_dir_tree() {
        let base = std::env::temp_dir().join(format!("rb-sym-test-{}", random_hex_16()));
        fs::create_dir_all(&base).expect("mkdir");
        let real = base.join("real.antt");
        fs::write(&real, b"theorem T : True\n").expect("write");
        let link = base.join("link.antt");
        std::os::unix::fs::symlink(&real, &link).expect("symlink");

        let err = assert_real_dir_tree(&base).expect_err("must reject symlink");
        assert!(matches!(err, Error::SymlinkRejected(_)));
        let _ = fs::remove_dir_all(&base);
    }
}
