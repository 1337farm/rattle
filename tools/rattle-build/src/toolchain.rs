//! Toolchain binary discovery (`rattle`, optional `antt`), release-cache `.sha256` sidecar
//! verification, pure-`std` ELF64 static-musl verification, and real-directory stdlib checks.

use crate::error::{Error, Result};
use crate::fs_safe::{assert_not_symlink, assert_real_dir_tree, hash_file};
use crate::sha256::is_valid_sha256_hex;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const EM_X86_64: u16 = 62;
pub const EM_AARCH64: u16 = 183;

#[derive(Debug, Clone)]
pub struct ResolvedToolchain {
    pub rattle_bin: PathBuf,
    pub rattle_sha256: String,
    pub antt_bin: Option<PathBuf>,
    pub antt_sha256: Option<String>,
    pub driver_sha256: String,
    pub supports_contract_list: bool,
}

impl ResolvedToolchain {
    /// Resolution precedence:
    /// - `rattle`: `--rattle-bin` -> `$RATTLE_BIN` -> `$RATTLE_RELEASE_CACHE` -> `PATH` (`rattle`)
    /// - `antt` (optional on `3237c1496`): `--antt-bin` -> `$ANTT_BIN` -> sibling ->
    ///   `$RATTLE_RELEASE_CACHE` (`antt-linux-x86_64` / `antt`) -> `PATH`
    ///
    /// On Linux, prefer static `musl`-linked `antt-linux-x86_64` verified against `.sha256`
    /// over dynamic builds requiring `GLIBC_2.38`.
    pub fn resolve(rattle_override: Option<&Path>, antt_override: Option<&Path>) -> Result<Self> {
        let release_cache = std::env::var_os("RATTLE_RELEASE_CACHE").map(PathBuf::from);
        let rattle_bin = if let Some(p) = rattle_override {
            ensure_file(p, "--rattle-bin")?
        } else if let Ok(env_p) = std::env::var("RATTLE_BIN") {
            ensure_file(Path::new(&env_p), "$RATTLE_BIN")?
        } else if let Some(cached) = release_cache
            .as_deref()
            .and_then(|c| find_in_release_cache(c, "rattle").transpose())
            .transpose()?
        {
            cached
        } else {
            find_in_path("rattle").ok_or_else(|| {
                Error::Config(
                    "could not locate `rattle` binary (pass `--rattle-bin`, set `$RATTLE_BIN`, or add `rattle` to `PATH`)"
                        .to_string(),
                )
            })?
        };
        let rattle_sha256 = hash_file(&rattle_bin)?;

        let antt_bin = if let Some(p) = antt_override {
            Some(ensure_file(p, "--antt-bin")?)
        } else if let Ok(env_p) = std::env::var("ANTT_BIN") {
            Some(ensure_file(Path::new(&env_p), "$ANTT_BIN")?)
        } else if let Some(sibling_musl) = rattle_bin
            .parent()
            .map(|d| d.join("antt-linux-x86_64"))
            .filter(|p| p.is_file())
        {
            Some(sibling_musl)
        } else if let Some(sibling) = rattle_bin
            .parent()
            .map(|d| d.join("antt"))
            .filter(|p| p.is_file())
        {
            Some(sibling)
        } else if let Some(cached) = release_cache.as_deref().and_then(|c| {
            find_in_release_cache(c, "antt-linux-x86_64")
                .transpose()
                .or_else(|| find_in_release_cache(c, "antt").transpose())
        }) {
            Some(cached?)
        } else {
            find_in_path("antt-linux-x86_64").or_else(|| find_in_path("antt"))
        };
        let antt_sha256 = match &antt_bin {
            Some(p) => Some(hash_file(p)?),
            None => None,
        };

        let driver_sha256 = std::env::current_exe()
            .ok()
            .and_then(|p| hash_file(&p).ok())
            .unwrap_or_else(|| "0".repeat(64));

        let supports_contract_list = probe_contract_list(&rattle_bin);

        Ok(Self {
            rattle_bin,
            rattle_sha256,
            antt_bin,
            antt_sha256,
            driver_sha256,
            supports_contract_list,
        })
    }
}

/// Look up a cached release binary inside `cache_root`. If a sibling `<name>.sha256`
/// sidecar exists, verify it fail-closed before returning the path.
pub fn find_in_release_cache(cache_root: &Path, binary_name: &str) -> Result<Option<PathBuf>> {
    if binary_name.is_empty()
        || binary_name == "."
        || binary_name == ".."
        || binary_name.contains('/')
        || binary_name.contains('\\')
    {
        return Err(Error::Config(format!(
            "invalid release-cache binary name `{binary_name}`"
        )));
    }
    let cand = cache_root.join(binary_name);
    if !cand.exists() {
        return Ok(None);
    }
    assert_not_symlink(&cand)?;
    if !cand.is_file() {
        return Ok(None);
    }
    let sidecar = cache_root.join(format!("{binary_name}.sha256"));
    if sidecar.exists() {
        verify_sha256_sidecar(&cand, &sidecar)?;
    }
    Ok(Some(cand))
}

/// Parse and verify a `.sha256` sidecar file against `binary_path`.
/// Supports bare 64-hex (`<hex>`) and `sha256sum` format (`<hex>  <filename>` or `<hex> *<filename>`),
/// rejecting path traversal or filename mismatch.
pub fn verify_sha256_sidecar(binary_path: &Path, sidecar_path: &Path) -> Result<String> {
    assert_not_symlink(binary_path)?;
    assert_not_symlink(sidecar_path)?;
    let raw = fs::read_to_string(sidecar_path)?;
    let mut lines = raw.lines().map(str::trim).filter(|l| !l.is_empty());
    let line = lines.next().ok_or_else(|| {
        Error::Integrity(format!(
            "empty `.sha256` sidecar `{}`",
            sidecar_path.display()
        ))
    })?;
    if lines.next().is_some() {
        return Err(Error::Integrity(format!(
            "`.sha256` sidecar `{}` must contain a single digest line",
            sidecar_path.display()
        )));
    }

    let mut parts = line.split_whitespace();
    let expected_hex = parts
        .next()
        .ok_or_else(|| Error::Integrity("missing sha256 digest in sidecar".to_string()))?
        .to_ascii_lowercase();
    if !is_valid_sha256_hex(&expected_hex) {
        return Err(Error::Integrity(format!(
            "invalid sha256 hex `{expected_hex}` in sidecar `{}`",
            sidecar_path.display()
        )));
    }
    if let Some(raw_name) = parts.next() {
        if parts.next().is_some() {
            return Err(Error::Integrity(format!(
                "unexpected trailing tokens in `.sha256` sidecar `{}`",
                sidecar_path.display()
            )));
        }
        let fname = raw_name.strip_prefix('*').unwrap_or(raw_name);
        if fname.contains('/') || fname.contains('\\') || fname == ".." || fname == "." {
            return Err(Error::Integrity(format!(
                "path traversal in `.sha256` sidecar filename `{fname}`"
            )));
        }
        let actual_name = binary_path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| Error::Integrity("binary path missing valid UTF-8 filename".to_string()))?;
        if fname != actual_name {
            return Err(Error::Integrity(format!(
                "`.sha256` sidecar filename `{fname}` != binary `{actual_name}`"
            )));
        }
    }

    let actual_hex = hash_file(binary_path)?;
    if actual_hex != expected_hex {
        return Err(Error::Integrity(format!(
            "SHA-256 mismatch for `{}`: expected `{expected_hex}`, got `{actual_hex}`",
            binary_path.display()
        )));
    }
    Ok(actual_hex)
}

/// Pure-`std`, bounds-checked ELF64 header and program-header verifier.
/// Confirms little-endian ELF64, matching `e_machine`, and absence of `PT_INTERP`
/// (verifying static musl linkage without `goblin`/`object`).
pub fn verify_elf64_static_musl(bytes: &[u8], expected_e_machine: u16) -> Result<()> {
    const ELF_MAGIC: [u8; 4] = [0x7F, b'E', b'L', b'F'];
    const ELFCLASS64: u8 = 2;
    const ELFDATA2LSB: u8 = 1;
    const PT_INTERP: u32 = 3;

    if bytes.len() < 64 || bytes[0..4] != ELF_MAGIC {
        return Err(Error::Integrity("not a valid ELF64 binary (bad magic or truncated header)".to_string()));
    }
    if bytes[4] != ELFCLASS64 {
        return Err(Error::Integrity(format!(
            "unsupported ELF class {} (expected ELFCLASS64 = 2)",
            bytes[4]
        )));
    }
    if bytes[5] != ELFDATA2LSB {
        return Err(Error::Integrity(format!(
            "unsupported ELF endianness {} (expected little-endian = 1)",
            bytes[5]
        )));
    }

    let e_machine = u16::from_le_bytes([bytes[18], bytes[19]]);
    if e_machine != expected_e_machine {
        return Err(Error::Integrity(format!(
            "ELF64 e_machine {e_machine} != expected {expected_e_machine}"
        )));
    }

    let e_phoff_u64 = u64::from_le_bytes([
        bytes[32], bytes[33], bytes[34], bytes[35], bytes[36], bytes[37], bytes[38], bytes[39],
    ]);
    let e_phoff = usize::try_from(e_phoff_u64)
        .map_err(|_| Error::Integrity("ELF64 e_phoff overflows platform usize".to_string()))?;
    let e_phentsize = u16::from_le_bytes([bytes[54], bytes[55]]) as usize;
    let e_phnum = u16::from_le_bytes([bytes[56], bytes[57]]) as usize;

    if e_phnum > 0 && e_phentsize < 56 {
        return Err(Error::Integrity(format!(
            "invalid ELF64 e_phentsize {e_phentsize} (must be >= 56)"
        )));
    }
    let table_bytes = e_phentsize
        .checked_mul(e_phnum)
        .ok_or_else(|| Error::Integrity("ELF64 program header table size overflow".to_string()))?;
    let table_end = e_phoff
        .checked_add(table_bytes)
        .ok_or_else(|| Error::Integrity("ELF64 program header offset overflow".to_string()))?;
    if table_end > bytes.len() {
        return Err(Error::Integrity(format!(
            "truncated ELF64 program header table (need {table_end}, have {})",
            bytes.len()
        )));
    }

    for i in 0..e_phnum {
        let off = e_phoff + i * e_phentsize;
        let p_type = u32::from_le_bytes([
            bytes[off],
            bytes[off + 1],
            bytes[off + 2],
            bytes[off + 3],
        ]);
        if p_type == PT_INTERP {
            return Err(Error::Integrity(
                "ELF64 binary contains PT_INTERP (dynamically linked; expected static musl binary)"
                    .to_string(),
            ));
        }
    }
    Ok(())
}

/// Verify `antt/lib` and `antt/third_party` are real directories (zero symlinks).
pub fn validate_antt_stdlib_dirs(antt_root: &Path) -> Result<()> {
    for sub in ["lib", "third_party"] {
        let dir = antt_root.join(sub);
        if dir.exists() || fs::symlink_metadata(&dir).is_ok() {
            assert_real_dir_tree(&dir)?;
        }
    }
    Ok(())
}

/// Optional fork hooks probed without failing on upstream `3237c1496`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForkCapabilities {
    pub supports_contract_list: bool,
    pub supports_prove_recipe: bool,
}

/// Parse `--help` output using strict token boundaries to avoid prose false positives.
pub fn parse_fork_hooks_help(help_text: &str) -> ForkCapabilities {
    let mut supports_contract_list = false;
    let mut supports_prove_recipe = false;
    for line in help_text.lines() {
        let mut tokens = line.split_whitespace();
        if let Some(first) = tokens.next() {
            let trimmed = first.trim_end_matches(|c: char| matches!(c, ':' | ',' | ';'));
            if trimmed == "contract-list" {
                supports_contract_list = true;
            }
            if trimmed == "--recipe" || trimmed.starts_with("--recipe=") {
                supports_prove_recipe = true;
            }
        }
        for tok in tokens {
            let trimmed = tok.trim_matches(|c: char| matches!(c, ':' | ',' | ';' | '(' | ')' | '[' | ']'));
            if trimmed == "--recipe" || trimmed.starts_with("--recipe=") {
                supports_prove_recipe = true;
            }
        }
    }
    ForkCapabilities {
        supports_contract_list,
        supports_prove_recipe,
    }
}

/// Probe optional fork hooks (`contract-list` and `prove/recipe.json` `--recipe`).
pub fn probe_fork_hooks(rattle_bin: &Path) -> ForkCapabilities {
    let text = Command::new(rattle_bin)
        .arg("--help")
        .output()
        .ok()
        .map(|out| {
            let mut s = String::from_utf8_lossy(&out.stdout).into_owned();
            s.push_str(&String::from_utf8_lossy(&out.stderr));
            s
        })
        .unwrap_or_default();
    parse_fork_hooks_help(&text)
}

/// Capability probe for fork-only `rattle contract-list` (absent from `3237c1496`).
pub fn probe_contract_list(rattle_bin: &Path) -> bool {
    probe_fork_hooks(rattle_bin).supports_contract_list
}

fn ensure_file(path: &Path, label: &str) -> Result<PathBuf> {
    if !path.is_file() {
        return Err(Error::Config(format!(
            "{label} `{}` does not exist or is not a file",
            path.display()
        )));
    }
    Ok(path.to_path_buf())
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let cand = dir.join(name);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}
