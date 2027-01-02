#![forbid(unsafe_code)]
//! First-class zero-`cc` native `rantc` compiler driver and fixpoint verifier.
//!
//! Dispatches `rantc emit-elf` (Linux `x86_64`) and `rantc emit-macho` (macOS `aarch64`),
//! verifies emitted binary headers without external tools, and runs Stage A -> Stage B
//! self-hosting fixpoint checks via [`crate::fixpoint::verify_fixpoint_dirs`].

use crate::bare_metal::HERMETIC_UNSET_VARS;
use crate::error::{Error, Result};
use crate::fixpoint::{verify_fixpoint_dirs, FixpointReport};
use crate::fs_safe::{assert_not_symlink, hash_file, set_file_mode};
use crate::json_codec::Json;
use crate::linux_guardrails::attach_linux_process_guardrails;
use crate::proc_exec::run_command;
use crate::sha256::sha256_hex;
use crate::toolchain::{find_in_release_cache, verify_elf64_static_musl, EM_X86_64};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const MH_MAGIC_64: u32 = 0xFEED_FACF;
const CPU_TYPE_ARM64: u32 = 0x0100_000C;

/// Target native binary format emitted directly by zero-`cc` `rantc`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RantcEmitMode {
    /// Static Linux `x86_64` ELF64 (`rantc emit-elf`).
    Elf,
    /// Apple Silicon `aarch64` Mach-O 64-bit (`rantc emit-macho`).
    Macho,
}

impl RantcEmitMode {
    /// CLI subcommand passed to `rantc`.
    pub fn subcommand(self) -> &'static str {
        match self {
            Self::Elf => "emit-elf",
            Self::Macho => "emit-macho",
        }
    }

    /// Short canonical mode name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Elf => "elf",
            Self::Macho => "macho",
        }
    }

    /// Detect the native zero-`cc` mode for the current host platform.
    pub fn for_host() -> Result<Self> {
        if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            Ok(Self::Elf)
        } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            Ok(Self::Macho)
        } else {
            Err(Error::Config(
                "zero-cc native `rantc` host mode requires linux/x86_64 or macos/aarch64"
                    .to_string(),
            ))
        }
    }

    /// Parse `--mode auto|elf|emit-elf|macho|emit-macho`.
    pub fn parse(raw: &str) -> Result<Self> {
        match raw.trim() {
            "auto" => Self::for_host(),
            "elf" | "emit-elf" => Ok(Self::Elf),
            "macho" | "emit-macho" => Ok(Self::Macho),
            other => Err(Error::Config(format!(
                "invalid `--mode` value `{other}` (expected auto, elf, emit-elf, macho, emit-macho)"
            ))),
        }
    }
}

/// Resolved zero-`cc` `rantc` executable and its SHA-256 digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRantc {
    pub rantc_bin: PathBuf,
    pub rantc_sha256: String,
}

impl ResolvedRantc {
    /// Resolve `rantc` via explicit override -> `$RANTC_BIN` -> `$RATTLE_RELEASE_CACHE` -> `PATH`.
    pub fn resolve(override_bin: Option<&Path>) -> Result<Self> {
        let bin = if let Some(p) = override_bin {
            p.to_path_buf()
        } else if let Ok(v) = env::var("RANTC_BIN") {
            let trimmed = v.trim();
            if trimmed.is_empty() {
                return Err(Error::Config("`RANTC_BIN` is set but empty".to_string()));
            }
            PathBuf::from(trimmed)
        } else if let Ok(cache) = env::var("RATTLE_RELEASE_CACHE") {
            let trimmed = cache.trim();
            if let Some(found) = find_in_release_cache(Path::new(trimmed), "rantc")? {
                found
            } else {
                find_in_path("rantc").ok_or_else(|| {
                    Error::Config(
                        "could not locate `rantc` (pass `--rantc-bin` or set `RANTC_BIN`)"
                            .to_string(),
                    )
                })?
            }
        } else {
            find_in_path("rantc").ok_or_else(|| {
                Error::Config(
                    "could not locate `rantc` (pass `--rantc-bin` or set `RANTC_BIN`)".to_string(),
                )
            })?
        };

        assert_not_symlink(&bin)?;
        let meta = fs::metadata(&bin)
            .map_err(|e| Error::Config(format!("`rantc` not found at `{}`: {e}", bin.display())))?;
        if !meta.is_file() {
            return Err(Error::Config(format!(
                "`rantc` path `{}` is not a regular file",
                bin.display()
            )));
        }
        let rantc_sha256 = hash_file(&bin)?;
        Ok(Self {
            rantc_bin: bin,
            rantc_sha256,
        })
    }
}

/// Receipt produced by a verified zero-`cc` `rantc` native compilation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RantcEmitReceipt {
    pub mode: RantcEmitMode,
    pub input_path: PathBuf,
    pub output_path: PathBuf,
    pub output_bytes: u64,
    pub output_sha256: String,
    pub rantc_sha256: String,
    pub zero_cc: bool,
}

impl RantcEmitReceipt {
    /// Convert receipt to deterministic JSON representation.
    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert(
            "schema".to_string(),
            Json::Str("rattle-rantc-emit-v1".to_string()),
        );
        m.insert("mode".to_string(), Json::Str(self.mode.as_str().to_string()));
        m.insert(
            "input_path".to_string(),
            Json::Str(self.input_path.display().to_string()),
        );
        m.insert(
            "output_path".to_string(),
            Json::Str(self.output_path.display().to_string()),
        );
        m.insert("output_bytes".to_string(), Json::Uint(self.output_bytes));
        m.insert(
            "output_sha256".to_string(),
            Json::Str(self.output_sha256.clone()),
        );
        m.insert(
            "rantc_sha256".to_string(),
            Json::Str(self.rantc_sha256.clone()),
        );
        m.insert("zero_cc".to_string(), Json::Bool(self.zero_cc));
        Json::Obj(m)
    }
}

/// Verify a little-endian 64-bit Apple Silicon ARM64 Mach-O header without external tools.
pub fn verify_macho64_arm64(bytes: &[u8]) -> Result<()> {
    if bytes.len() < 32 {
        return Err(Error::Integrity(format!(
            "Mach-O binary too short ({} bytes < 32-byte header)",
            bytes.len()
        )));
    }
    let magic = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if magic != MH_MAGIC_64 {
        return Err(Error::Integrity(format!(
            "invalid Mach-O magic 0x{magic:08X} (expected 0x{MH_MAGIC_64:08X})"
        )));
    }
    let cputype = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if cputype != CPU_TYPE_ARM64 {
        return Err(Error::Integrity(format!(
            "invalid Mach-O cputype 0x{cputype:08X} (expected ARM64 0x{CPU_TYPE_ARM64:08X})"
        )));
    }
    let sizeofcmds = u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]) as usize;
    let total_header = 32usize.checked_add(sizeofcmds).ok_or_else(|| {
        Error::Integrity("Mach-O header size overflow".to_string())
    })?;
    if total_header > bytes.len() {
        return Err(Error::Integrity(format!(
            "Mach-O sizeofcmds ({sizeofcmds}) exceeds binary size ({})",
            bytes.len()
        )));
    }
    Ok(())
}

/// Verify emitted native binary format and return `(byte_len, sha256_hex)`.
pub fn verify_native_output(mode: RantcEmitMode, out_path: &Path) -> Result<(u64, String)> {
    assert_not_symlink(out_path)?;
    let bytes = fs::read(out_path).map_err(|e| {
        Error::LocalIo(format!(
            "failed to read emitted binary `{}`: {e}",
            out_path.display()
        ))
    })?;
    match mode {
        RantcEmitMode::Elf => verify_elf64_static_musl(&bytes, EM_X86_64)?,
        RantcEmitMode::Macho => verify_macho64_arm64(&bytes)?,
    }
    Ok((bytes.len() as u64, sha256_hex(&bytes)))
}

/// Compile a `.rt` source directly to a native ELF64 or Mach-O binary with zero `cc`.
pub fn run_rantc_emit(
    tc: &ResolvedRantc,
    mode: RantcEmitMode,
    input_rt: &Path,
    output_bin: &Path,
    timeout: Option<Duration>,
) -> Result<RantcEmitReceipt> {
    assert_not_symlink(input_rt)?;
    if !input_rt.is_file() {
        return Err(Error::Config(format!(
            "input `.rt` source `{}` does not exist or is not a file",
            input_rt.display()
        )));
    }
    if let Some(parent) = output_bin.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                Error::LocalIo(format!(
                    "failed to create output directory `{}`: {e}",
                    parent.display()
                ))
            })?;
        }
    }
    if output_bin.exists() {
        assert_not_symlink(output_bin)?;
    }

    let mut cmd = Command::new(&tc.rantc_bin);
    cmd.arg(mode.subcommand()).arg(input_rt).arg(output_bin);
    cmd.env("LC_ALL", "C");
    for var in HERMETIC_UNSET_VARS {
        cmd.env_remove(var);
    }
    attach_linux_process_guardrails(&mut cmd, None);

    let out = run_command(&mut cmd, timeout, Duration::from_millis(10))?;
    if !out.is_success() {
        return Err(Error::RattleStepFailed {
            step: mode.subcommand().to_string(),
            exit_code: out.exit_code(),
            stderr: out.stderr().to_string(),
        });
    }

    let _ = set_file_mode(output_bin, 0o755);
    let (output_bytes, output_sha256) = verify_native_output(mode, output_bin)?;
    Ok(RantcEmitReceipt {
        mode,
        input_path: input_rt.to_path_buf(),
        output_path: output_bin.to_path_buf(),
        output_bytes,
        output_sha256,
        rantc_sha256: tc.rantc_sha256.clone(),
        zero_cc: true,
    })
}

/// Run a two-stage zero-`cc` self-hosting fixpoint check (`stage_prev -> stage_a -> stage_b`)
/// and verify exact directory/binary byte-identity via [`verify_fixpoint_dirs`].
pub fn run_rantc_fixpoint(
    stage_prev_rantc: &ResolvedRantc,
    mode: RantcEmitMode,
    compiler_src: &Path,
    work_dir: &Path,
    timeout: Option<Duration>,
) -> Result<FixpointReport> {
    let stage_a_dir = work_dir.join("stage_a");
    let stage_b_dir = work_dir.join("stage_b");
    fs::create_dir_all(&stage_a_dir).map_err(|e| {
        Error::LocalIo(format!(
            "failed to create `{}`: {e}",
            stage_a_dir.display()
        ))
    })?;
    fs::create_dir_all(&stage_b_dir).map_err(|e| {
        Error::LocalIo(format!(
            "failed to create `{}`: {e}",
            stage_b_dir.display()
        ))
    })?;

    let stage_a_bin = stage_a_dir.join("rantc");
    let stage_b_bin = stage_b_dir.join("rantc");
    run_rantc_emit(stage_prev_rantc, mode, compiler_src, &stage_a_bin, timeout)?;
    let stage_a_tc = ResolvedRantc::resolve(Some(&stage_a_bin))?;
    run_rantc_emit(&stage_a_tc, mode, compiler_src, &stage_b_bin, timeout)?;
    verify_fixpoint_dirs(&stage_a_dir, &stage_b_dir)
}

fn find_in_path(binary_name: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(binary_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
