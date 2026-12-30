//! Pure-Rust parity with `rattle/bazel/hash_library.sh`, `rattle logic` command builder,
//! and optional fork-only `prove/recipe.json` parser.

use crate::error::{Error, Result};
use crate::fs_safe::{assert_not_symlink, chmod_tree_user_writable, collect_sorted_entries, copy_dir_no_symlinks};
use crate::json_codec::{parse_json, Json};
use crate::sha256::Sha256;
use std::fs;
use std::path::{Path, PathBuf};

/// Exact target-agnostic parity with `rattle/bazel/hash_library.sh`:
/// - payload = file_1 || 0x00 || file_2 || 0x00 || ... || file_n || 0x00
/// - digest  = sha256(u64_le(len(payload)) || payload)
/// - line    = `<NAME> <64-hex> <PATH_1> <PATH_2> ...`
pub fn hash_library_bytes(name: &str, files: &[(String, Vec<u8>)]) -> String {
    let mut payload_len: u64 = 0;
    for (_, data) in files {
        payload_len = payload_len.wrapping_add(data.len() as u64).wrapping_add(1);
    }
    let mut h = Sha256::new();
    h.update(&payload_len.to_le_bytes());
    for (_, data) in files {
        h.update(data);
        h.update(&[0u8]);
    }
    let hex = h.finalize_hex();
    let mut line = format!("{name} {hex}");
    for (rel, _) in files {
        line.push(' ');
        line.push_str(rel);
    }
    line
}

/// Hash all `.antt` files under `src_dir` using `hash_library.sh` format (no symlinks).
pub fn hash_library_dir(name: &str, src_dir: &Path) -> Result<String> {
    let rels = collect_sorted_entries(src_dir)?;
    let mut files = Vec::new();
    for rel in rels {
        if rel.ends_with(".antt") {
            let bytes = fs::read(src_dir.join(&rel))?;
            files.push((rel, bytes));
        }
    }
    Ok(hash_library_bytes(name, &files))
}

/// Stage a `checked_logic` base directory into `dst`, enforcing no symlinks and `chmod -R u+w`
/// (`rattle/bazel/proofs.bzl:311`).
pub fn stage_checked_logic(src: &Path, dst: &Path) -> Result<()> {
    match fs::symlink_metadata(dst) {
        Ok(_) => {
            assert_not_symlink(dst)?;
            fs::remove_dir_all(dst)?;
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    copy_dir_no_symlinks(src, dst)?;
    chmod_tree_user_writable(dst)?;
    Ok(())
}

/// Build `rattle logic` command arguments.
pub fn build_logic_args(
    name: &str,
    src_files: &[PathBuf],
    deps: &[(String, PathBuf)],
    checked_logic_out: &Path,
) -> Vec<String> {
    let mut args = vec![
        "logic".to_string(),
        "--name".to_string(),
        name.to_string(),
        "--output".to_string(),
        checked_logic_out.to_string_lossy().into_owned(),
    ];
    for (dep_name, dep_dir) in deps {
        args.push("--logic".to_string());
        args.push(format!("{dep_name}={}", dep_dir.display()));
    }
    for f in src_files {
        args.push(f.to_string_lossy().into_owned());
    }
    args
}

/// Optional fork-only `prove/recipe.json` entry (`rattle-foundation/rattle` convention;
/// absent from upstream `3237c1496`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecipeLogicStep {
    pub name: String,
    pub src_dir: String,
    pub deps: Vec<String>,
}

pub fn parse_optional_recipe_json(path: &Path) -> Result<Option<Vec<RecipeLogicStep>>> {
    if !path.is_file() {
        return Ok(None);
    }
    let raw = fs::read_to_string(path)?;
    let json = parse_json(&raw)?;
    let mut steps = Vec::new();
    if let Some(arr) = json.get("logic").and_then(Json::as_arr) {
        for item in arr {
            let name = item
                .get("name")
                .and_then(Json::as_str)
                .ok_or_else(|| Error::Config("recipe.json logic step missing `name`".to_string()))?
                .to_string();
            let src_dir = item
                .get("src_dir")
                .and_then(Json::as_str)
                .ok_or_else(|| {
                    Error::Config(format!("recipe.json logic step `{name}` missing `src_dir`"))
                })?
                .to_string();
            let deps = match item.get("deps") {
                None | Some(Json::Null) => Vec::new(),
                Some(Json::Arr(a)) => {
                    let mut out = Vec::with_capacity(a.len());
                    for entry in a {
                        let dep = entry.as_str().ok_or_else(|| {
                            Error::Config(format!(
                                "recipe.json logic step `{name}` has non-string entry in `deps`"
                            ))
                        })?;
                        out.push(dep.to_string());
                    }
                    out
                }
                _ => {
                    return Err(Error::Config(format!(
                        "recipe.json logic step `{name}` field `deps` must be an array of strings"
                    )));
                }
            };
            steps.push(RecipeLogicStep {
                name,
                src_dir,
                deps,
            });
        }
    }
    Ok(Some(steps))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sha256::sha256_hex;

    #[test]
    fn hash_library_matches_upstream_format() {
        let files = vec![
            ("A.antt".to_string(), b"def a := 1\n".to_vec()),
            ("B.antt".to_string(), b"def b := 2\n".to_vec()),
        ];
        let mut expected_buf = Vec::new();
        let payload_len = (files[0].1.len() + 1 + files[1].1.len() + 1) as u64;
        expected_buf.extend_from_slice(&payload_len.to_le_bytes());
        expected_buf.extend_from_slice(&files[0].1);
        expected_buf.push(0);
        expected_buf.extend_from_slice(&files[1].1);
        expected_buf.push(0);
        let expected_hex = sha256_hex(&expected_buf);
        assert_eq!(
            hash_library_bytes("core_logic", &files),
            format!("core_logic {expected_hex} A.antt B.antt")
        );
    }
}
