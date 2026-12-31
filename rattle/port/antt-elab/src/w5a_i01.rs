//! Atomic cache write and failure cleanup (`WP-5a`, Verifier Invariant 1).

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Maximum sibling temporary names attempted on `AlreadyExists`.
pub const TEMPORARY_NAMES_TRIED: u32 = 16;

fn build_tmp_path(target: &Path, pid: u32, nonce: u64) -> PathBuf {
    let mut os = OsString::from(target.as_os_str());
    os.push(format!(".tmp.{pid}.{nonce:016x}"));
    PathBuf::from(os)
}

/// Atomically write `bytes` to `path` via `create_new(true)` sibling temp file + `rename`.
/// Always removes the temp file on write or rename failure so partial writes are never visible.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let pid = std::process::id();
    let base_nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x5eed_1234_5678_9abc);

    let mut chosen: Option<(fs::File, PathBuf)> = None;
    for attempt in 0..TEMPORARY_NAMES_TRIED {
        let candidate = build_tmp_path(path, pid, base_nonce.wrapping_add(u64::from(attempt)));
        match OpenOptions::new().write(true).create_new(true).open(&candidate) {
            Ok(file) => {
                chosen = Some((file, candidate));
                break;
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    }

    let (mut file, tmp_path) = chosen.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::AlreadyExists,
            "exhausted temporary sibling names in write_atomic",
        )
    })?;

    if let Err(err) = file.write_all(bytes) {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    drop(file);

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(())
}
