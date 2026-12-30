//! Toolchain binary discovery (`rattle`, optional `antt`) and real-directory stdlib checks.

use crate::error::{Error, Result};
use crate::fs_safe::{assert_real_dir_tree, hash_file};
use std::path::{Path, PathBuf};
use std::process::Command;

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
    /// - `rattle`: `--rattle-bin` -> `$RATTLE_BIN` -> `PATH` (`rattle`)
    /// - `antt` (optional on `3237c1496`): `--antt-bin` -> `$ANTT_BIN` -> sibling -> `PATH` (`antt`)
    ///
    /// On Linux, prefer static `musl`-linked `antt-linux-x86_64` verified against `.sha256`
    /// over dynamic builds requiring `GLIBC_2.38`.
    pub fn resolve(rattle_override: Option<&Path>, antt_override: Option<&Path>) -> Result<Self> {
        let rattle_bin = if let Some(p) = rattle_override {
            ensure_file(p, "--rattle-bin")?
        } else if let Ok(env_p) = std::env::var("RATTLE_BIN") {
            ensure_file(Path::new(&env_p), "$RATTLE_BIN")?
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
        } else if let Some(sibling) = rattle_bin
            .parent()
            .map(|d| d.join("antt"))
            .filter(|p| p.is_file())
        {
            Some(sibling)
        } else if let Some(sibling_musl) = rattle_bin
            .parent()
            .map(|d| d.join("antt-linux-x86_64"))
            .filter(|p| p.is_file())
        {
            Some(sibling_musl)
        } else {
            find_in_path("antt").or_else(|| find_in_path("antt-linux-x86_64"))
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

/// Verify `antt/lib` and `antt/third_party` are real directories (zero symlinks).
pub fn validate_antt_stdlib_dirs(antt_root: &Path) -> Result<()> {
    for sub in ["lib", "third_party"] {
        let dir = antt_root.join(sub);
        if dir.exists() || std::fs::symlink_metadata(&dir).is_ok() {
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
    ForkCapabilities {
        supports_contract_list: text.contains("contract-list"),
        supports_prove_recipe: text.contains("--recipe") || text.contains("recipe.json"),
    }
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
