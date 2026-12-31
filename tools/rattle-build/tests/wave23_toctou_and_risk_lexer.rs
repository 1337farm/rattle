//! Wave 23: Fixpoint TOCTOU hardening (root symlink rejection + O_NOFOLLOW/O_NONBLOCK
//! + post-open regular-file verification) and `risk.rs` lexer soundness fixes
//! (nested block comments, `br#"..."#`/`cr#"..."#`, UTF-8 identifiers, indented
//! `#[cfg(test)]` + doc comments, and `pub extern "C" fn` FFI detection).

use rattle_build::bare_metal::verify_fixpoint_dirs;
use rattle_build::risk::analyze_rust_source;
use std::fs;
use std::path::PathBuf;

fn unique_tmp(label: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "rattle_build_w23_{label}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).expect("mkdir");
    p
}

#[test]
fn fixpoint_rejects_root_directory_symlinks() {
    let dir = unique_tmp("root_symlink");
    let real4 = dir.join("real4");
    let real5 = dir.join("real5");
    fs::create_dir_all(&real4).expect("real4");
    fs::create_dir_all(&real5).expect("real5");
    fs::write(real4.join("a.bin"), b"ok").expect("w4");
    fs::write(real5.join("a.bin"), b"ok").expect("w5");

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let link4 = dir.join("link4");
        symlink(&real4, &link4).expect("symlink root");
        let err = verify_fixpoint_dirs(&link4, &real5).expect_err("root symlink must fail");
        assert!(err.to_string().contains("symlink"), "{err}");
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn risk_lexer_handles_raw_byte_strings_nested_comments_utf8_cfg_test_and_pub_extern() {
    // 1. br#"..."# and cr#"..."# raw byte/C strings with embedded quotes and `unsafe { }`
    let src_raw = r###"
pub fn safe_raw() {
    let a = br#"https://example.com " unsafe { } " extern "C" { fn x(); } end"#;
    let b = cr#"unsafe { let _ = 1; } " still string "#;
    let _ = (a, b);
}
"###;
    let m_raw = analyze_rust_source("raw.rs", src_raw);
    assert_eq!(m_raw.unsafe_blocks, 0, "br#/cr# leaked unsafe");
    assert_eq!(m_raw.ffi_externs, 0, "br#/cr# leaked extern");

    // 2. Nested block comments /* outer /* inner */ unsafe { } */
    let src_nested = r#"
pub fn safe_nested() {
    /* outer /* inner */ unsafe { extern "C" { fn f(); } } */
    let _ = 1;
}
"#;
    let m_nested = analyze_rust_source("nested.rs", src_nested);
    assert_eq!(m_nested.unsafe_blocks, 0, "nested comment leaked unsafe");
    assert_eq!(m_nested.ffi_externs, 0, "nested comment leaked extern");

    // 3. Multi-byte UTF-8 identifier must not split into fake `fn` keyword
    let src_utf8 = "pub fn real_one() {\n    let caféfn = 42;\n    let _ = caféfn;\n}\n";
    let m_utf8 = analyze_rust_source("utf8.rs", src_utf8);
    assert_eq!(m_utf8.functions, 1, "UTF-8 identifier split into fake fn");

    // 4. Indented #[cfg(test)] with intervening doc comment before mod tests
    let src_cfg = r#"
pub fn prod() -> u32 { 1 }

  #[cfg(test)]
  /// Doc comment before test module
  mod tests {
      fn t() { unsafe { let _ = 1; } }
  }
"#;
    let m_cfg = analyze_rust_source("cfg.rs", src_cfg);
    assert_eq!(m_cfg.unsafe_blocks, 0, "indented cfg(test) not stripped");
    assert_eq!(m_cfg.functions, 1, "test fn leaked into prod count");

    // 5. Real FFI variants: pub extern "C" fn, pub unsafe extern "C" fn, extern "system" {
    let src_ffi = r#"
pub extern "C" fn exported_a() {}
pub unsafe extern "C" fn exported_b() {}
extern "system" {
    fn sys_call();
}
extern crate alloc;
"#;
    let m_ffi = analyze_rust_source("ffi.rs", src_ffi);
    assert_eq!(m_ffi.ffi_externs, 3, "expected 3 FFI declarations, got {}", m_ffi.ffi_externs);
}
