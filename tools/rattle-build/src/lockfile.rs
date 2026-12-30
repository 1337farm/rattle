//! Portable committed `Rattle.lock` (schema_version = 1).
//! NEVER pins locally compiled `driver_bin_sha256` — `rattle_bin_sha256` and
//! `antt_bin_sha256` are optional release-artifact pins; active binary digests
//! always live in local `rattle-cas-v1` action keys and build receipts.

use crate::error::{Error, Result};
use crate::sha256::is_valid_sha256_hex;
use crate::toml_codec::{escape_toml_str, parse_toml, TomlVal};
use std::path::Path;

pub const LOCKFILE_SCHEMA_VERSION: u64 = 1;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LockedToolchain {
    pub rattle_bin_sha256: Option<String>,
    pub antt_bin_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockedPackage {
    pub name: String,
    pub crate_name: String,
    pub tree_sha256: String,
    pub logic_hashes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lockfile {
    pub schema_version: u64,
    pub toolchain: LockedToolchain,
    pub packages: Vec<LockedPackage>,
}

impl Lockfile {
    pub fn from_file(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Self::parse(&text)
    }

    pub fn parse(input: &str) -> Result<Self> {
        let doc = parse_toml(input)?;
        let schema_version = doc
            .get("schema_version")
            .and_then(TomlVal::as_u64)
            .ok_or_else(|| Error::LockMismatch("missing `schema_version`".to_string()))?;
        if schema_version != LOCKFILE_SCHEMA_VERSION {
            return Err(Error::LockMismatch(format!(
                "unsupported Rattle.lock schema_version `{schema_version}` (expected `{LOCKFILE_SCHEMA_VERSION}`)"
            )));
        }

        let mut toolchain = LockedToolchain::default();
        if let Some(tv) = doc.get("toolchain") {
            let tt = tv.as_table().ok_or_else(|| {
                Error::LockMismatch("`[toolchain]` must be a table".to_string())
            })?;
            if tt.contains_key("driver_bin_sha256") {
                return Err(Error::LockMismatch(
                    "`driver_bin_sha256` must NOT be pinned in committed Rattle.lock (keep it in local CAS keys and receipts)"
                        .to_string(),
                ));
            }
            if let Some(v) = tt.get("rattle_bin_sha256") {
                let s = v.as_str().ok_or_else(|| {
                    Error::LockMismatch(
                        "`toolchain.rattle_bin_sha256` must be a string".to_string(),
                    )
                })?;
                if !is_valid_sha256_hex(s) {
                    return Err(Error::LockMismatch(
                        "invalid `toolchain.rattle_bin_sha256` hex digest".to_string(),
                    ));
                }
                toolchain.rattle_bin_sha256 = Some(s.to_string());
            }
            if let Some(v) = tt.get("antt_bin_sha256") {
                let s = v.as_str().ok_or_else(|| {
                    Error::LockMismatch("`toolchain.antt_bin_sha256` must be a string".to_string())
                })?;
                if !is_valid_sha256_hex(s) {
                    return Err(Error::LockMismatch(
                        "invalid `toolchain.antt_bin_sha256` hex digest".to_string(),
                    ));
                }
                toolchain.antt_bin_sha256 = Some(s.to_string());
            }
        }

        let mut packages = Vec::new();
        if let Some(pv) = doc.get("package") {
            let arr = pv.as_arr().ok_or_else(|| {
                Error::LockMismatch("`[[package]]` must be an array of tables".to_string())
            })?;
            for item in arr {
                let pt = item.as_table().ok_or_else(|| {
                    Error::LockMismatch("`[[package]]` must be a table".to_string())
                })?;
                let name = pt
                    .get("name")
                    .and_then(TomlVal::as_str)
                    .ok_or_else(|| Error::LockMismatch("package missing `name`".to_string()))?
                    .to_string();
                let crate_name = pt
                    .get("crate_name")
                    .and_then(TomlVal::as_str)
                    .ok_or_else(|| Error::LockMismatch("package missing `crate_name`".to_string()))?
                    .to_string();
                let tree_sha256 = pt
                    .get("tree_sha256")
                    .and_then(TomlVal::as_str)
                    .ok_or_else(|| {
                        Error::LockMismatch("package missing `tree_sha256`".to_string())
                    })?
                    .to_string();
                if !is_valid_sha256_hex(&tree_sha256) {
                    return Err(Error::LockMismatch(format!(
                        "invalid `tree_sha256` for package `{name}`"
                    )));
                }
                let mut logic_hashes = Vec::new();
                if let Some(v) = pt.get("logic_hashes") {
                    let larr = v.as_arr().ok_or_else(|| {
                        Error::LockMismatch(format!(
                            "`logic_hashes` for package `{name}` must be an array"
                        ))
                    })?;
                    for elem in larr {
                        let s = elem.as_str().ok_or_else(|| {
                            Error::LockMismatch(format!(
                                "non-string `logic_hashes` entry for package `{name}`"
                            ))
                        })?;
                        if !is_valid_sha256_hex(s) {
                            return Err(Error::LockMismatch(format!(
                                "invalid `logic_hashes` digest for package `{name}`"
                            )));
                        }
                        logic_hashes.push(s.to_string());
                    }
                }
                packages.push(LockedPackage {
                    name,
                    crate_name,
                    tree_sha256,
                    logic_hashes,
                });
            }
        }
        packages.sort_by(|a, b| a.name.cmp(&b.name));
        for pair in packages.windows(2) {
            if pair[0].name == pair[1].name {
                return Err(Error::LockMismatch(format!(
                    "duplicate package `{}` in Rattle.lock",
                    pair[0].name
                )));
            }
        }

        Ok(Self {
            schema_version,
            toolchain,
            packages,
        })
    }

    pub fn to_toml_string(&self) -> String {
        let mut out = format!("schema_version = {}\n", self.schema_version);
        if self.toolchain.rattle_bin_sha256.is_some() || self.toolchain.antt_bin_sha256.is_some() {
            out.push_str("\n[toolchain]\n");
            if let Some(ref s) = self.toolchain.rattle_bin_sha256 {
                out.push_str(&format!("rattle_bin_sha256 = {}\n", escape_toml_str(s)));
            }
            if let Some(ref s) = self.toolchain.antt_bin_sha256 {
                out.push_str(&format!("antt_bin_sha256 = {}\n", escape_toml_str(s)));
            }
        }
        let mut pkgs = self.packages.clone();
        pkgs.sort_by(|a, b| a.name.cmp(&b.name));
        for pkg in pkgs {
            out.push_str("\n[[package]]\n");
            out.push_str(&format!("name = {}\n", escape_toml_str(&pkg.name)));
            out.push_str(&format!(
                "crate_name = {}\n",
                escape_toml_str(&pkg.crate_name)
            ));
            out.push_str(&format!(
                "tree_sha256 = {}\n",
                escape_toml_str(&pkg.tree_sha256)
            ));
            let mut lh = pkg.logic_hashes.clone();
            lh.sort();
            let list = lh
                .iter()
                .map(|s| escape_toml_str(s))
                .collect::<Vec<_>>()
                .join(", ");
            out.push_str(&format!("logic_hashes = [{list}]\n"));
        }
        out
    }

    /// Strict verification against observed toolchain digests and package tree hash.
    pub fn verify_toolchain(
        &self,
        rattle_sha256: &str,
        antt_sha256: Option<&str>,
    ) -> Result<()> {
        if let Some(ref expected) = self.toolchain.rattle_bin_sha256 {
            if expected != rattle_sha256 {
                return Err(Error::LockMismatch(format!(
                    "rattle_bin_sha256 mismatch: lock expects {expected}, got {rattle_sha256}"
                )));
            }
        }
        if let Some(ref expected) = self.toolchain.antt_bin_sha256 {
            match antt_sha256 {
                Some(got) if got == expected => {}
                Some(got) => {
                    return Err(Error::LockMismatch(format!(
                        "antt_bin_sha256 mismatch: lock expects {expected}, got {got}"
                    )))
                }
                None => {
                    return Err(Error::LockMismatch(
                        "lockfile pins `antt_bin_sha256` but no `antt` binary was resolved"
                            .to_string(),
                    ))
                }
            }
        }
        Ok(())
    }

    pub fn verify_package_tree(&self, name: &str, observed_tree_sha256: &str) -> Result<()> {
        let pkg = self
            .packages
            .iter()
            .find(|p| p.name == name)
            .ok_or_else(|| Error::LockMismatch(format!("package `{name}` missing from Rattle.lock")))?;
        if pkg.tree_sha256 != observed_tree_sha256 {
            return Err(Error::LockMismatch(format!(
                "tree_sha256 mismatch for `{name}`: lock expects {}, got {observed_tree_sha256}",
                pkg.tree_sha256
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sha256::sha256_hex;

    #[test]
    fn rejects_driver_bin_sha256_and_checks_optional_antt() {
        let h = sha256_hex(b"bin");
        let bad = format!(
            "schema_version = 1\n[toolchain]\ndriver_bin_sha256 = \"{h}\"\n"
        );
        assert!(Lockfile::parse(&bad).is_err());

        let lf = Lockfile {
            schema_version: 1,
            toolchain: LockedToolchain {
                rattle_bin_sha256: Some(h.clone()),
                antt_bin_sha256: None,
            },
            packages: vec![LockedPackage {
                name: "demo".to_string(),
                crate_name: "demo".to_string(),
                tree_sha256: h.clone(),
                logic_hashes: vec![],
            }],
        };
        let rendered = lf.to_toml_string();
        let reparsed = Lockfile::parse(&rendered).expect("reparse ok");
        assert_eq!(reparsed, lf);
        assert!(reparsed.verify_toolchain(&h, None).is_ok());
        assert!(reparsed.verify_toolchain(&sha256_hex(b"other"), None).is_err());
    }
}
