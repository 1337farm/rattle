use rattle_build::bazel_migrate::migrate_bazel_text;
use rattle_build::fs_safe::{atomic_write_bytes, random_hex_16, LockGuard};
use rattle_build::json_codec::parse_json;
use rattle_build::lockfile::{LockedPackage, LockedToolchain, Lockfile};
use rattle_build::sha256::sha256_hex;
use rattle_build::test_runner::{decode_hex_utf8, run_single_test, TestEntry, TestOutcome};
use rattle_build::toml_codec::{escape_toml_str, parse_toml};
use std::fs;
use std::time::Duration;

#[test]
fn fs_safe_atomic_write_cleans_tmp_on_failure_and_lock_rejects_symlink() {
    let base = std::env::temp_dir().join(format!("rb-w8-fs-{}", random_hex_16()));
    fs::create_dir_all(&base).expect("mkdir");

    // Make dst a non-empty directory so rename(&tmp, &dst) fails.
    let dst_dir = base.join("occupied_dir");
    fs::create_dir_all(&dst_dir).expect("mkdir dst");
    fs::write(dst_dir.join("child.txt"), b"stay").expect("write child");

    assert!(atomic_write_bytes(&dst_dir, b"payload").is_err());

    // Zero leaked .tmp-* files in parent.
    let leaked: Vec<_> = fs::read_dir(&base)
        .expect("readdir")
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_name()
                .to_str()
                .is_some_and(|n| n.starts_with(".tmp-"))
        })
        .collect();
    assert!(leaked.is_empty(), "leaked temp files: {leaked:?}");

    // LockGuard must reject symlinks via platform-correct O_NOFOLLOW and allow re-locking real files.
    let real_lock = base.join("real.lock");
    fs::write(&real_lock, b"").expect("create lock");
    let guard1 = LockGuard::acquire_sorted(vec![real_lock.clone()]).expect("lock real");
    drop(guard1);
    let guard2 = LockGuard::acquire_sorted(vec![real_lock.clone()]).expect("relock real");
    drop(guard2);

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let sym_lock = base.join("sym.lock");
        symlink(&real_lock, &sym_lock).expect("symlink");
        assert!(
            LockGuard::acquire_sorted(vec![sym_lock]).is_err(),
            "symlink lock must fail"
        );
    }

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn json_codec_hardening_surrogates_depth_duplicates_and_numbers() {
    // Valid UTF-16 surrogate pair -> 😀
    let v = parse_json(r#""\uD83D\uDE00""#).expect("surrogate pair ok");
    assert_eq!(v.as_str(), Some("😀"));

    // Lone surrogates & signed \u+041 rejected
    assert!(parse_json(r#""\uD83D""#).is_err());
    assert!(parse_json(r#""\uDE00""#).is_err());
    assert!(parse_json(r#""\u+041""#).is_err());

    // Leading zeros rejected
    assert!(parse_json("01").is_err());
    assert!(parse_json("-01").is_err());
    assert!(parse_json("00").is_err());
    assert_eq!(parse_json("0").expect("zero").as_u64(), Some(0));

    // Duplicate object keys rejected
    assert!(parse_json(r#"{"a":1,"a":2}"#).is_err());

    // Nesting depth > 128 rejected cleanly without stack overflow
    let deep = format!("{}{}", "[".repeat(140), "]".repeat(140));
    assert!(parse_json(&deep).is_err());

    // Linear-time multi-byte UTF-8 string
    let many_accent = format!("\"{}\"", "é".repeat(4000));
    let parsed = parse_json(&many_accent).expect("utf8 ok");
    assert_eq!(parsed.as_str().map(|s| s.chars().count()), Some(4000));
}

#[test]
fn toml_codec_hardening_escapes_quotes_keys_depth_and_u64() {
    // Unescaped interior quote and raw control char rejected
    assert!(parse_toml("a = \"foo\" \"bar\"").is_err());
    assert!(parse_toml("a = \"bad\x01ctrl\"").is_err());

    // Control-char escaping round-trips cleanly
    let ctrl = "a\x00b\x08c\x0cd\x1be\x7ff";
    let escaped = escape_toml_str(ctrl);
    assert!(!escaped.bytes().any(|b| b < 0x20 || b == 0x7f));
    let doc = parse_toml(&format!("s = {escaped}")).expect("roundtrip ctrl");
    assert_eq!(doc["s"].as_str(), Some(ctrl));

    // Unterminated quoted key & inline duplicate key rejected
    assert!(parse_toml("[a.\"unclosed]").is_err());
    assert!(parse_toml("t = { a = 1, a = 2 }").is_err());

    // Malformed u64 & overflow rejected
    assert!(parse_toml("n = +42").is_err());
    assert!(parse_toml("n = 007").is_err());
    assert!(parse_toml("n = 1__2").is_err());
    assert!(parse_toml("n = _1").is_err());
    assert!(parse_toml("n = 18446744073709551616").is_err());
    assert_eq!(parse_toml("n = 1_000").expect("u64 ok")["n"].as_u64(), Some(1000));

    // Deep nesting rejected without stack overflow
    let deep = format!("a = {}{}", "[".repeat(140), "]".repeat(140));
    assert!(parse_toml(&deep).is_err());
}

#[test]
fn lockfile_rejects_wrong_types_bad_logic_hashes_and_duplicate_packages() {
    let h = sha256_hex(b"ok");

    // Non-string toolchain pin must error (not silently unpin)
    let bad_tc = "schema_version = 1\n[toolchain]\nrattle_bin_sha256 = 123\n";
    assert!(Lockfile::parse(bad_tc).is_err());

    // Non-table [toolchain] must error
    let bad_tc_val = "schema_version = 1\ntoolchain = \"oops\"\n";
    assert!(Lockfile::parse(bad_tc_val).is_err());

    // Invalid logic_hashes entries must error
    let bad_lh_type = format!(
        "schema_version = 1\n[[package]]\nname = \"p\"\ncrate_name = \"p\"\ntree_sha256 = \"{h}\"\nlogic_hashes = [123]\n"
    );
    assert!(Lockfile::parse(&bad_lh_type).is_err());

    let bad_lh_hex = format!(
        "schema_version = 1\n[[package]]\nname = \"p\"\ncrate_name = \"p\"\ntree_sha256 = \"{h}\"\nlogic_hashes = [\"not-hex\"]\n"
    );
    assert!(Lockfile::parse(&bad_lh_hex).is_err());

    // Duplicate [[package]] name must error
    let dup_pkg = format!(
        "schema_version = 1\n[[package]]\nname = \"dup\"\ncrate_name = \"dup\"\ntree_sha256 = \"{h}\"\n[[package]]\nname = \"dup\"\ncrate_name = \"dup\"\ntree_sha256 = \"{h}\"\n"
    );
    assert!(Lockfile::parse(&dup_pkg).is_err());

    // Control chars in package name round-trip safely through escape_toml_str
    let lf = Lockfile {
        schema_version: 1,
        toolchain: LockedToolchain::default(),
        packages: vec![LockedPackage {
            name: "pkg\x07x".to_string(),
            crate_name: "pkg_x".to_string(),
            tree_sha256: h.clone(),
            logic_hashes: vec![h],
        }],
    };
    let reparsed = Lockfile::parse(&lf.to_toml_string()).expect("ctrl roundtrip");
    assert_eq!(reparsed, lf);
}

#[test]
fn test_runner_no_utf8_panic_and_drains_large_stderr_without_deadlock() {
    // Previously panicked on byte boundary inside "aéa" (4 bytes)
    assert!(decode_hex_utf8("aéa").is_err());
    assert!(decode_hex_utf8("+0").is_err());
    assert_eq!(decode_hex_utf8("626f6f6d").expect("hex ok"), "boom");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("rb-w8-runner-{}", random_hex_16()));
        fs::create_dir_all(&base).expect("mkdir");

        // Harness that writes 192 KiB (> 64 KiB pipe buffer) + non-UTF-8 byte to stderr,
        // then exits 132 with "panicked: boom".
        let script = base.join("noisy_harness.sh");
        fs::write(
            &script,
            "#!/bin/sh\n\
             dd if=/dev/zero bs=1024 count=192 2>/dev/null | tr '\\0' 'A' >&2\n\
             printf '\\377panicked: boom\\n' >&2\n\
             exit 132\n",
        )
        .expect("write script");
        let mut perms = fs::metadata(&script).expect("meta").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&script, perms).expect("chmod");

        let entry = TestEntry {
            id: "0".to_string(),
            name: "noisy_panic".to_string(),
            expected: "panics".to_string(),
            expected_hex_text: "626f6f6d".to_string(), // "boom"
        };
        let outcome = run_single_test(
            &entry,
            &script,
            None,
            &base.join("tmp"),
            Duration::from_secs(5),
        )
        .expect("run ok");
        assert_eq!(
            outcome,
            TestOutcome::Passed {
                used_io_harness: false
            }
        );

        let _ = fs::remove_dir_all(&base);
    }
}

#[test]
fn bazel_migrate_handles_multiline_comments_escapes_and_multiple_rules() {
    let bazel = r#"
rattle_library(
    name = "my-pkg", # trailing comment
    uses_core = True,
    sliced = False,
    unproved = [
        'mod_a',
        "mod#b",
    ],
)

filegroup(
    name = "should_not_overwrite",
)
"#;
    let toml_text = migrate_bazel_text(bazel).expect("migrate ok");
    let parsed = parse_toml(&toml_text).expect("valid toml");
    let pkg = parsed["package"].as_table().expect("pkg");
    assert_eq!(pkg["name"].as_str(), Some("my-pkg"));
    assert_eq!(pkg["crate_name"].as_str(), Some("my_pkg"));
    let build = parsed["build"].as_table().expect("build");
    let unproved = build["unproved_modules"].as_arr().expect("arr");
    assert_eq!(unproved.len(), 2);
    assert_eq!(unproved[0].as_str(), Some("mod_a"));
    assert_eq!(unproved[1].as_str(), Some("mod#b"));
    let manifest = rattle_build::manifest::Manifest::parse(&toml_text).expect("Manifest::parse round-trip");
    assert!(manifest.build.uses_core);
    assert!(!manifest.build.sliced);
    assert_eq!(manifest.build.unproved_modules, vec!["mod_a", "mod#b"]);

    // Invalid names & booleans rejected
    assert!(migrate_bazel_text("rattle_library(\n name = \"../evil\",\n)\n").is_err());
    assert!(migrate_bazel_text("rattle_library(\n name = \"ok\",\n uses_core = true,\n)\n").is_err());
}
