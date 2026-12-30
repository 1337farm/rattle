//! Pure-`std` deterministic POSIX `ustar` reader/writer implementing the pinned
//! `rattle/bazel/checked.sh` archive contract (`docs/upstream_3237c1496_contract.md` §6).

use crate::error::{Error, Result};
use crate::fs_safe::atomic_write_bytes;
use crate::sha256::Sha256;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

const TAR_BLOCK: usize = 512;

/// Normalize a path or CLI argument according to `checked.sh:19-23` (`portable`).
pub fn portable_word(word: &str, bin_dir: &str, repository: &str) -> String {
    let mut s = word.to_string();
    if !repository.is_empty() {
        let ext_slash = format!("external/{repository}/");
        let ext_plus = format!("external/{repository}+");
        s = s.replace(&ext_slash, "/");
        s = s.replace(&ext_plus, "external/+");
    }
    if !bin_dir.is_empty() {
        let bin_slash = format!("{}/", bin_dir.trim_end_matches('/'));
        s = s.replace(&bin_slash, "/BIN/");
    }
    s
}

/// Reject forbidden substrings per `checked.sh:25-33`.
pub fn validate_checked_inputs_and_args(
    bin_dir: &str,
    repository: &str,
    input_paths: &[&str],
    args: &[&str],
) -> Result<()> {
    if !repository.is_empty() {
        let ext_slash = format!("external/{repository}/");
        let ext_plus = format!("external/{repository}+");
        let bin_prefix = format!("{}/", bin_dir.trim_end_matches('/'));
        for p in input_paths {
            let trimmed = p.strip_prefix(&bin_prefix).unwrap_or(p);
            if trimmed.contains(&ext_slash) || trimmed.contains(&ext_plus) {
                return Err(Error::Integrity(format!(
                    "checked.sh input path would collide under portable normalization: `{p}`"
                )));
            }
        }
    }
    for a in args {
        if a.contains("BIN/") {
            return Err(Error::Integrity(format!(
                "checked.sh argument contains reserved `BIN/` marker: `{a}`"
            )));
        }
    }
    Ok(())
}

/// Compute the deterministic `checked.sh` cache key (`checked.sh:35-38`).
///
/// Format: `sha256(compiler_sha256_line || portable(argc, args...) || sort_z(portable(input_sha256_lines)...))`
pub fn compute_checked_key(
    compiler_sha256_hex: &str,
    bin_dir: &str,
    repository: &str,
    args: &[&str],
    input_sha256_lines: &[(&str, &str)],
) -> Result<String> {
    let paths: Vec<&str> = input_sha256_lines.iter().map(|(_, p)| *p).collect();
    validate_checked_inputs_and_args(bin_dir, repository, &paths, args)?;

    let mut h = Sha256::new();
    h.update(compiler_sha256_hex.as_bytes());
    h.update(b"  -\n");

    let argc_s = args.len().to_string();
    h.update(portable_word(&argc_s, bin_dir, repository).as_bytes());
    h.update(&[0u8]);
    for a in args {
        h.update(portable_word(a, bin_dir, repository).as_bytes());
        h.update(&[0u8]);
    }

    let mut normalized_sums: Vec<String> = input_sha256_lines
        .iter()
        .map(|(hex, path)| {
            let line = format!("{hex}  {path}");
            portable_word(&line, bin_dir, repository)
        })
        .collect();
    normalized_sums.sort();
    for line in normalized_sums {
        h.update(line.as_bytes());
        h.update(&[0u8]);
    }
    Ok(h.finalize_hex())
}

fn validate_safe_rel_path(name: &str) -> Result<()> {
    if name.is_empty() || name.starts_with('/') || name.contains('\0') {
        return Err(Error::Integrity(format!(
            "unsafe tar member path: `{name}`"
        )));
    }
    for comp in Path::new(name).components() {
        match comp {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(Error::Integrity(format!(
                    "unsafe tar member path component in `{name}`"
                )));
            }
        }
    }
    Ok(())
}

fn write_octal(buf: &mut [u8], val: u64) {
    let width = buf.len();
    let s = format!("{:0width$o}", val, width = width.saturating_sub(1));
    let bytes = s.as_bytes();
    let start = width.saturating_sub(1).saturating_sub(bytes.len());
    for b in buf.iter_mut() {
        *b = b'0';
    }
    let copy_len = bytes.len().min(width.saturating_sub(1));
    buf[start..start + copy_len].copy_from_slice(&bytes[..copy_len]);
    if let Some(last) = buf.last_mut() {
        *last = 0;
    }
}

fn make_ustar_header(name: &str, size: u64, mode: u64, typeflag: u8) -> Result<[u8; TAR_BLOCK]> {
    validate_safe_rel_path(name)?;
    let name_bytes = name.as_bytes();
    if name_bytes.len() > 100 {
        return Err(Error::Config(format!(
            "tar member path exceeds 100-byte ustar limit: `{name}`"
        )));
    }
    let mut hdr = [0u8; TAR_BLOCK];
    hdr[..name_bytes.len()].copy_from_slice(name_bytes);
    write_octal(&mut hdr[100..108], mode);
    write_octal(&mut hdr[108..116], 0); // uid = 0
    write_octal(&mut hdr[116..124], 0); // gid = 0
    write_octal(&mut hdr[124..136], size);
    write_octal(&mut hdr[136..148], 0); // mtime = @0
    hdr[148..156].fill(b' '); // checksum placeholder
    hdr[156] = typeflag;
    hdr[257..263].copy_from_slice(b"ustar\0");
    hdr[263..265].copy_from_slice(b"00");
    let cksum: u32 = hdr.iter().map(|&b| b as u32).sum();
    let ck_s = format!("{cksum:06o}\0 ");
    hdr[148..156].copy_from_slice(ck_s.as_bytes());
    Ok(hdr)
}

fn parse_octal(field: &[u8]) -> Result<u64> {
    let trimmed = field
        .iter()
        .copied()
        .take_while(|&b| b != 0)
        .collect::<Vec<u8>>();
    let s = std::str::from_utf8(&trimmed)
        .map_err(|_| Error::Integrity("invalid UTF-8 in tar octal field".to_string()))?
        .trim();
    if s.is_empty() {
        return Ok(0);
    }
    u64::from_str_radix(s, 8)
        .map_err(|_| Error::Integrity(format!("invalid octal field in tar header: `{s}`")))
}

fn verify_header_checksum(hdr: &[u8; TAR_BLOCK]) -> Result<()> {
    let expected = parse_octal(&hdr[148..156])?;
    let mut sum: u32 = 0;
    for (i, &b) in hdr.iter().enumerate() {
        if (148..156).contains(&i) {
            sum += b' ' as u32;
        } else {
            sum += b as u32;
        }
    }
    if u64::from(sum) != expected {
        return Err(Error::Integrity(format!(
            "tar header checksum mismatch (expected {expected}, got {sum})"
        )));
    }
    Ok(())
}

fn is_zero_block(block: &[u8; TAR_BLOCK]) -> bool {
    block.iter().all(|&b| b == 0)
}

fn write_member(out: &mut File, name: &str, mode: u64, data: &[u8]) -> Result<()> {
    let hdr = make_ustar_header(name, data.len() as u64, mode, b'0')?;
    out.write_all(&hdr)?;
    out.write_all(data)?;
    let rem = data.len() % TAR_BLOCK;
    if rem != 0 {
        let pad = vec![0u8; TAR_BLOCK - rem];
        out.write_all(&pad)?;
    }
    Ok(())
}

fn collect_regular_entries(
    base_dir: &Path,
    rel_prefix: &str,
    out: &mut BTreeMap<String, (bool, Vec<u8>)>,
) -> Result<()> {
    let full = base_dir.join(rel_prefix);
    let meta = fs::symlink_metadata(&full)?;
    if meta.file_type().is_symlink() {
        return Err(Error::Integrity(format!(
            "checked tar refuses symlink: `{}`",
            full.display()
        )));
    }
    if meta.file_type().is_dir() {
        let mut names = Vec::new();
        for ent in fs::read_dir(&full)? {
            let ent = ent?;
            names.push(ent.file_name().to_string_lossy().into_owned());
        }
        names.sort();
        for name in names {
            let child_rel = format!("{rel_prefix}/{name}");
            collect_regular_entries(base_dir, &child_rel, out)?;
        }
        return Ok(());
    }
    if !meta.file_type().is_file() {
        return Err(Error::Integrity(format!(
            "checked tar refuses special file: `{}`",
            full.display()
        )));
    }
    let data = fs::read(&full)?;
    let is_exec = is_executable(&meta);
    out.insert(rel_prefix.replace('\\', "/"), (is_exec, data));
    Ok(())
}

#[cfg(unix)]
fn is_executable(meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_executable(_meta: &fs::Metadata) -> bool {
    false
}

/// Write a deterministic `checked.sh`-compatible `.tar` archive ending with a `key` member.
pub fn write_checked_tar(
    entry_path: &Path,
    base_dir: &Path,
    rel_paths: &[String],
    key: &str,
) -> Result<()> {
    if let Some(parent) = entry_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut entries = BTreeMap::new();
    for rel in rel_paths {
        validate_safe_rel_path(rel)?;
        if rel == "key" {
            return Err(Error::Integrity(
                "reserved tar member name `key` cannot be overridden".to_string(),
            ));
        }
        collect_regular_entries(base_dir, rel, &mut entries)?;
    }
    let tmp_path = entry_path.with_extension("tar.tmp");
    let mut out = File::create(&tmp_path)?;
    for (rel, (is_exec, data)) in entries {
        let mode = if is_exec { 0o755 } else { 0o644 };
        write_member(&mut out, &rel, mode, &data)?;
    }
    let key_payload = format!("{key}\n");
    write_member(&mut out, "key", 0o644, key_payload.as_bytes())?;
    out.write_all(&[0u8; TAR_BLOCK * 2])?;
    out.sync_all()?;
    drop(out);
    fs::rename(&tmp_path, entry_path)?;
    Ok(())
}

/// Strictly verify a `checked.sh` `.tar` archive (no links/specials/traversal, matching trailing
/// `key` member) and atomically extract the expected outputs into `dest_dir`.
pub fn verify_and_extract_checked_tar(
    entry_path: &Path,
    expected_key: &str,
    dest_dir: &Path,
) -> Result<Vec<PathBuf>> {
    let mut f = File::open(entry_path)?;
    let mut hdr = [0u8; TAR_BLOCK];
    let mut parsed_files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut found_key: Option<String> = None;

    loop {
        let mut read = 0usize;
        while read < TAR_BLOCK {
            let n = f.read(&mut hdr[read..])?;
            if n == 0 {
                if read == 0 {
                    break;
                }
                return Err(Error::Integrity(
                    "truncated tar archive header".to_string(),
                ));
            }
            read += n;
        }
        if read == 0 || is_zero_block(&hdr) {
            break;
        }
        verify_header_checksum(&hdr)?;
        let raw_name = hdr[..100]
            .iter()
            .copied()
            .take_while(|&b| b != 0)
            .collect::<Vec<u8>>();
        let name = std::str::from_utf8(&raw_name)
            .map_err(|_| Error::Integrity("non-UTF-8 tar member name".to_string()))?;
        validate_safe_rel_path(name)?;
        let typeflag = hdr[156];
        if !matches!(typeflag, 0 | b'0' | b'5') {
            return Err(Error::Integrity(format!(
                "checked tar forbids link or special member `{name}` (typeflag={typeflag})"
            )));
        }
        let size = parse_octal(&hdr[124..136])? as usize;
        let mut data = vec![0u8; size];
        f.read_exact(&mut data)?;
        let rem = size % TAR_BLOCK;
        if rem != 0 {
            let mut pad = vec![0u8; TAR_BLOCK - rem];
            f.read_exact(&mut pad)?;
        }
        if typeflag == b'5' {
            continue;
        }
        if name == "key" {
            let k = std::str::from_utf8(&data)
                .map_err(|_| Error::Integrity("non-UTF-8 `key` member in checked tar".to_string()))?
                .trim()
                .to_string();
            found_key = Some(k);
        } else {
            parsed_files.push((name.to_string(), data));
        }
    }

    match found_key.as_deref() {
        Some(k) if k == expected_key => {}
        Some(k) => {
            return Err(Error::Integrity(format!(
                "checked tar key mismatch: expected `{expected_key}`, got `{k}`"
            )));
        }
        None => {
            return Err(Error::Integrity(
                "checked tar missing trailing `key` integrity member".to_string(),
            ));
        }
    }

    fs::create_dir_all(dest_dir)?;
    let mut written = Vec::with_capacity(parsed_files.len());
    for (rel, data) in parsed_files {
        let target = dest_dir.join(&rel);
        atomic_write_bytes(&target, &data)?;
        let meta = fs::symlink_metadata(&target)?;
        if !meta.file_type().is_file() || meta.file_type().is_symlink() {
            return Err(Error::Integrity(format!(
                "extracted member is not a regular file: `{}`",
                target.display()
            )));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if meta.nlink() != 1 {
                return Err(Error::Integrity(format!(
                    "extracted member has unexpected hardlink count {}: `{}`",
                    meta.nlink(),
                    target.display()
                )));
            }
        }
        written.push(target);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "rattle-checked-tar-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|t| t.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::create_dir_all(&d);
        d
    }

    #[test]
    fn portable_key_and_deterministic_roundtrip() {
        let dir = temp_dir("roundtrip");
        let src = dir.join("src");
        let _ = fs::create_dir_all(&src);
        let _ = fs::write(src.join("a.theorem"), b"thm-bytes");

        let key = compute_checked_key(
            "deadbeef",
            "bazel-out/k8/bin",
            "rattle_repo",
            &["bazel-out/k8/bin/foo", "--threads", "4"],
            &[("1111", "bazel-out/k8/bin/in.rs")],
        )
        .unwrap_or_default();
        assert_eq!(key.len(), 64);

        let tar_path = dir.join("entry.tar");
        assert!(write_checked_tar(&tar_path, &src, &["a.theorem".to_string()], &key).is_ok());
        let out = dir.join("out");
        let files = verify_and_extract_checked_tar(&tar_path, &key, &out).unwrap_or_default();
        assert_eq!(files.len(), 1);
        assert_eq!(fs::read(out.join("a.theorem")).unwrap_or_default(), b"thm-bytes");

        // Wrong key must fail closed.
        assert!(verify_and_extract_checked_tar(&tar_path, "0000", &out).is_err());

        // Traversal path must fail closed.
        assert!(validate_safe_rel_path("../escape").is_err());
        assert!(validate_safe_rel_path("/abs").is_err());

        // Forbidden BIN/ arg must fail closed.
        assert!(validate_checked_inputs_and_args("bazel-out/k8/bin", "", &[], &["BIN/foo"]).is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
