//! Wave 7 regression tests: streaming `hash_dir_tree` bit-identity and CAS object
//! `0o444`/`0o555` mode preservation across `hard_link`.

use rattle_build::cas::CasStore;
use rattle_build::fs_safe::hash_dir_tree;
use rattle_build::sha256::{sha256_hex, Sha256};
use std::fs;
use std::path::PathBuf;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rattle-build-w7-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn w7_streaming_hash_dir_tree_matches_reference_framing() {
    let dir = temp_dir("stream_tree");
    fs::create_dir_all(dir.join("sub")).unwrap();
    let empty_bytes: &[u8] = b"";
    let boundary_bytes = vec![0x5au8; 64 * 1024 + 17];
    fs::write(dir.join("a_empty.txt"), empty_bytes).unwrap();
    fs::write(dir.join("sub/b_large.bin"), &boundary_bytes).unwrap();

    let got = hash_dir_tree(&dir).unwrap();

    // Independent reference computation of `rattle-tree-v1\0`
    let mut h = Sha256::new();
    h.update(b"rattle-tree-v1\0");
    for (rel, data) in [
        ("a_empty.txt", empty_bytes),
        ("sub/b_large.bin", boundary_bytes.as_slice()),
    ] {
        h.update(rel.as_bytes());
        h.update(&[0u8]);
        h.update(&(data.len() as u64).to_le_bytes());
        h.update(data);
        h.update(&[0u8]);
    }
    assert_eq!(got, h.finalize_hex());
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn w7_cas_keep_preserves_0444_and_0555_modes_on_hard_link() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_dir("cas_mode");
    let cas = CasStore::new(&dir.join("cas"));

    let data_src = dir.join("data.bin");
    fs::write(&data_src, b"immutable-data-blob").unwrap();
    let exec_src = dir.join("tool.bin");
    fs::write(&exec_src, b"immutable-exec-blob").unwrap();

    let k = sha256_hex(b"mode-check-action");
    let committed = cas
        .keep(
            &k,
            &[
                ("data.bin".to_string(), data_src, false),
                ("tool.bin".to_string(), exec_src, true),
            ],
        )
        .unwrap();

    let data_obj = cas
        .objects_dir()
        .join(&committed[0].sha256[..2])
        .join(&committed[0].sha256);
    let exec_obj = cas
        .objects_dir()
        .join(&committed[1].sha256[..2])
        .join(&committed[1].sha256);

    let data_mode = fs::metadata(&data_obj).unwrap().permissions().mode() & 0o777;
    let exec_mode = fs::metadata(&exec_obj).unwrap().permissions().mode() & 0o777;
    assert_eq!(data_mode, 0o444, "data CAS object must remain 0o444");
    assert_eq!(exec_mode, 0o555, "exec CAS object must remain 0o555");

    // Restore write bit so temp_dir cleanup succeeds cleanly
    let _ = fs::set_permissions(&data_obj, fs::Permissions::from_mode(0o644));
    let _ = fs::set_permissions(&exec_obj, fs::Permissions::from_mode(0o644));
    let _ = fs::remove_dir_all(&dir);
}
