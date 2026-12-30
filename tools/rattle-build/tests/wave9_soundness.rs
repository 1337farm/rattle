//! Wave 9 falsifiable soundness tests:
//! - W9.1a: Injective CAS key framing, dedup, env scrubbing, logic_axioms & host_syscall_table_sha256
//! - W9.2: Monolithic-vs-cutoff guard & transitive `unproved_modules` taint
//! - W9.3a: Plugin `VerifiedWasmRefinement` gate, strict `axioms` parsing, pure-`std` LEB128 `.wasm` scanner
//! - W9.4: `HostFacts` full capability poset & explicit `VerificationTier::rank`/`is_at_least`/`weakest`
//! - W9.6: Strict `Manifest` string array/map type checking
//! - W9.7: Multi-plugin chaining + CAS-hit `effective_tier` & `proof_holes` preservation

use rattle_build::cas::{scrub_env, CasKeyInputs};
use rattle_build::error::Error;
use rattle_build::manifest::{CrateKind, Manifest};
use rattle_build::pipeline::{run_crate_pipeline, BuildOptions};
use rattle_build::plugin::{wasm_has_custom_section, PluginReceipt};
use rattle_build::sha256::sha256_hex;
use rattle_build::steps::RattleStep;
use rattle_build::target::{HostFactRequirements, HostFacts, TargetTriple, VerificationTier};
use rattle_build::toolchain::ResolvedToolchain;
use rattle_build::workspace::{run_workspace_pipeline, upstream_dep_digest, WorkspaceOptions};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn mk_tmp(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let d = std::env::temp_dir().join(format!("rattle-w9-{tag}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&d).expect("mkdir tmp");
    d
}

fn write_exec(path: &Path, body: &str) {
    fs::write(path, body).expect("write script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod");
    }
}

fn make_mock_rattle(dir: &Path) -> PathBuf {
    let p = dir.join("mock-rattle");
    write_exec(
        &p,
        r#"#!/bin/sh
set -eu
out=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --output) out="$2"; shift 2 ;;
    *) shift ;;
  esac
done
if [ -n "$out" ]; then
  mkdir -p "$(dirname "$out")"
  printf "rattle-ok:%s\n" "$(basename "$out")" > "$out"
fi
exit 0
"#,
    );
    p
}

fn make_mock_plugin(dir: &Path, name: &str, tier: &str, with_sab: bool) -> PathBuf {
    let wasm_emit = if with_sab {
        r#"printf '\000asm\001\000\000\000\000\022\021rattle_sab_layout' > "$out""#
    } else {
        r#"printf '\000asm\001\000\000\000' > "$out""#
    };
    let script = format!(
        r#"#!/bin/sh
set -eu
mir=""; target=""; hf=""; out=""; receipt=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --mir) mir="$2"; shift 2 ;;
    --target) target="$2"; shift 2 ;;
    --host-facts) hf="$2"; shift 2 ;;
    --output) out="$2"; shift 2 ;;
    --receipt) receipt="$2"; shift 2 ;;
    *) shift ;;
  esac
done
{wasm_emit}
hf_sha=$(sha256sum "$hf" | awk '{{print $1}}')
mir_sha=$(sha256sum "$mir" | awk '{{print $1}}')
out_sha=$(sha256sum "$out" | awk '{{print $1}}')
plug_sha=$(sha256sum "$0" | awk '{{print $1}}')
printf '{{"schema_version":1,"target_triple":"%s","host_facts_sha256":"%s","axioms":[],"input_mir_sha256":"%s","output_wasm_sha256":"%s","plugin_bin_sha256":"%s","verification_tier":"%s","proof_holes":0}}\n' \
  "$target" "$hf_sha" "$mir_sha" "$out_sha" "$plug_sha" "{tier}" > "$receipt"
exit 0
"#
    );
    let p = dir.join(name);
    write_exec(&p, &script);
    p
}

fn base_cas_inputs() -> CasKeyInputs {
    CasKeyInputs {
        step: RattleStep::Verdict,
        target_triple: TargetTriple::X86_64Linux,
        host_facts: TargetTriple::X86_64Linux.default_host_facts(),
        rattle_bin_sha256: sha256_hex(b"rattle"),
        antt_bin_sha256: None,
        driver_bin_sha256: sha256_hex(b"driver"),
        host_syscall_table_sha256: sha256_hex(b"syscalls-v1"),
        plugin_bin_sha256s: vec![],
        checked_logic_tree_sha256: sha256_hex(b"logic"),
        logic_hashes_sha256: sha256_hex(b"lh"),
        package_name: "demo".to_string(),
        crate_name: "demo".to_string(),
        uses_core: true,
        sliced: true,
        const_eval: false,
        needs_type_depth: None,
        debug_assertions: true,
        edition: None,
        features: vec![],
        axioms: vec![],
        logic_axioms: vec![],
        unproved_modules: vec![],
        limits: BTreeMap::new(),
        env: BTreeMap::new(),
        src_tree_sha256: sha256_hex(b"src"),
        specs_tree_sha256: sha256_hex(b"specs"),
        lemmas_tree_sha256: sha256_hex(b"lemmas"),
        proofs_tree_sha256: sha256_hex(b"proofs"),
        dep_digests: BTreeMap::new(),
        verification_tier: VerificationTier::VerifiedE2e,
    }
}

#[test]
fn cas_key_injective_dedup_and_scrub() {
    // 1. Injective framing prevents delimiter collisions (`\0` and `=`).
    let mut a = base_cas_inputs();
    a.env.insert("a\0b".to_string(), "c".to_string());
    let mut b = base_cas_inputs();
    b.env.insert("a".to_string(), "b\0c".to_string());
    assert_ne!(a.action_key(), b.action_key());

    let mut c = base_cas_inputs();
    c.env.insert("a=b".to_string(), "c".to_string());
    let mut d = base_cas_inputs();
    d.env.insert("a".to_string(), "b=c".to_string());
    assert_ne!(c.action_key(), d.action_key());

    // 2. Duplicate list entries produce identical keys.
    let mut dedup1 = base_cas_inputs();
    dedup1.features = vec!["f1".to_string(), "f2".to_string()];
    dedup1.axioms = vec!["ax1".to_string()];
    dedup1.logic_axioms = vec!["lax1".to_string()];
    dedup1.unproved_modules = vec!["m1".to_string()];

    let mut dedup2 = base_cas_inputs();
    dedup2.features = vec!["f2".to_string(), "f1".to_string(), "f1".to_string()];
    dedup2.axioms = vec!["ax1".to_string(), "ax1".to_string()];
    dedup2.logic_axioms = vec!["lax1".to_string(), "lax1".to_string()];
    dedup2.unproved_modules = vec!["m1".to_string(), "m1".to_string()];
    assert_eq!(dedup1.action_key(), dedup2.action_key());

    // 3. Ambient env vars are scrubbed while GLIBC_TUNABLES & user semantic vars are kept.
    let mut e1 = base_cas_inputs();
    e1.env.insert("TMPDIR".to_string(), "/tmp/a".to_string());
    e1.env.insert("HOME".to_string(), "/home/a".to_string());
    e1.env
        .insert("GLIBC_TUNABLES".to_string(), "glibc.malloc.check=1".to_string());
    let mut e2 = base_cas_inputs();
    e2.env.insert("TMPDIR".to_string(), "/tmp/b".to_string());
    e2.env.insert("HOME".to_string(), "/home/b".to_string());
    e2.env
        .insert("GLIBC_TUNABLES".to_string(), "glibc.malloc.check=1".to_string());
    assert_eq!(e1.action_key(), e2.action_key());

    let scrubbed = scrub_env(&e1.env);
    assert!(!scrubbed.contains_key("TMPDIR"));
    assert!(scrubbed.contains_key("GLIBC_TUNABLES"));

    // 4. logic_axioms and host_syscall_table_sha256 affect the CAS key.
    let base_k = base_cas_inputs().action_key();
    let mut with_lax = base_cas_inputs();
    with_lax.logic_axioms = vec!["extra_logic_axiom".to_string()];
    assert_ne!(base_k, with_lax.action_key());

    let mut with_sys = base_cas_inputs();
    with_sys.host_syscall_table_sha256 = sha256_hex(b"syscalls-v2");
    assert_ne!(base_k, with_sys.action_key());
}

#[test]
fn workspace_cutoff_disabled_for_monolithic_and_taints_unproved() {
    let dir = mk_tmp("ws-taint");
    // Cutoff check: true disables cutoff even when all 6 files exist.
    let up_dir = dir.join("up");
    fs::create_dir_all(&up_dir).unwrap();
    for ext in [
        "rti",
        "rtc",
        "contracts",
        "contracts.below",
        "contracts.layouts",
        "contracts.records",
    ] {
        fs::write(up_dir.join(format!("a.{ext}")), ext.as_bytes()).unwrap();
    }
    let cutoff = upstream_dep_digest(CrateKind::Lib, CrateKind::Lib, &up_dir, "a", "full_sha", false);
    assert_ne!(cutoff, "full_sha");
    let mono = upstream_dep_digest(CrateKind::Lib, CrateKind::Lib, &up_dir, "a", "full_sha", true);
    assert_eq!(mono, "full_sha");

    // Transitive unproved_modules taint: A (unproved) -> B (clean) -> C (clean bin).
    for (name, toml) in [
        (
            "crate_a",
            "[package]\nname = \"crate_a\"\nkind = \"lib\"\n[build]\nunproved_modules = [\"unsafe_low\"]\n",
        ),
        (
            "crate_b",
            "[package]\nname = \"crate_b\"\nkind = \"lib\"\n[dependencies]\ncrate_a = { path = \"../crate_a\" }\n",
        ),
        (
            "crate_c",
            "[package]\nname = \"crate_c\"\nkind = \"bin\"\n[dependencies]\ncrate_b = { path = \"../crate_b\" }\n",
        ),
    ] {
        fs::create_dir_all(dir.join(name).join("src")).unwrap();
        fs::write(dir.join(name).join("src/lib.rt"), "pub fn f() {}\n").unwrap();
        fs::write(dir.join(name).join("Rattle.toml"), toml).unwrap();
    }
    let mock = make_mock_rattle(&dir);
    let tc = ResolvedToolchain {
        rattle_bin: mock.clone(),
        rattle_sha256: sha256_hex(b"mock"),
        antt_bin: None,
        antt_sha256: None,
        driver_sha256: sha256_hex(b"drv"),
        supports_contract_list: false,
    };
    let ws_opts = WorkspaceOptions {
        root_manifest: None,
        member_manifests: vec![
            dir.join("crate_a/Rattle.toml"),
            dir.join("crate_b/Rattle.toml"),
            dir.join("crate_c/Rattle.toml"),
        ],
        base_opts: BuildOptions {
            manifest_path: dir.join("crate_a/Rattle.toml"),
            target: TargetTriple::X86_64Linux,
            cache_dir: dir.join("cache"),
            out_dir: dir.join("out"),
            allow_unproved: false,
            dev_trial: false,
            keep_intermediates: false,
            checked_logic_dir: None,
            logic_hashes_file: None,
            json_receipt: None,
            jobs: Some(1),
            max_mem_mb: Some(1024),
            dep_digests: BTreeMap::new(),
            verbose: false,
        },
    };
    let err = run_workspace_pipeline(&tc, &ws_opts)
        .expect_err("transitive unproved dependency must fail closed without --allow-unproved");
    assert!(matches!(err, Error::Policy(_)));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn plugin_blocks_spoofed_refinement_and_checks_sab_section() {
    let hf = TargetTriple::Wasm32UnknownUnknown
        .default_host_facts()
        .canonical_sha256();
    let mir = sha256_hex(b"mir");
    let out = sha256_hex(b"out");
    let plug = sha256_hex(b"plug");

    // Spoofed verified-wasm-refinement without checked theorem must fail closed.
    let spoof_json = format!(
        r#"{{"schema_version":1,"target_triple":"wasm32-unknown-unknown","host_facts_sha256":"{hf}","axioms":[],"input_mir_sha256":"{mir}","output_wasm_sha256":"{out}","plugin_bin_sha256":"{plug}","verification_tier":"verified-wasm-refinement","proof_holes":0}}"#
    );
    let err = PluginReceipt::parse_and_validate(
        &spoof_json,
        TargetTriple::Wasm32UnknownUnknown,
        &hf,
        &mir,
        &out,
        &plug,
        false,
    )
    .expect_err("must reject spoofed verified-wasm-refinement");
    assert!(matches!(err, Error::Policy(_)));

    // Non-string entry in axioms must fail closed.
    let bad_axioms = format!(
        r#"{{"schema_version":1,"target_triple":"wasm32-unknown-unknown","host_facts_sha256":"{hf}","axioms":["ok", 42],"input_mir_sha256":"{mir}","output_wasm_sha256":"{out}","plugin_bin_sha256":"{plug}","verification_tier":"verified-mir-only","proof_holes":0}}"#
    );
    assert!(PluginReceipt::parse_and_validate(
        &bad_axioms,
        TargetTriple::Wasm32UnknownUnknown,
        &hf,
        &mir,
        &out,
        &plug,
        false,
    )
    .is_err());

    // Valid custom section id=0 "rattle_sab_layout".
    let mut valid_wasm = vec![0x00, b'a', b's', b'm', 0x01, 0x00, 0x00, 0x00];
    let name = b"rattle_sab_layout";
    valid_wasm.push(0x00); // custom section id
    valid_wasm.push((1 + name.len()) as u8); // section payload length
    valid_wasm.push(name.len() as u8); // name length
    valid_wasm.extend_from_slice(name);
    assert_eq!(wasm_has_custom_section(&valid_wasm, "rattle_sab_layout").unwrap(), true);
    assert_eq!(wasm_has_custom_section(&valid_wasm, "other").unwrap(), false);

    // Bare header has no custom section.
    assert_eq!(
        wasm_has_custom_section(&[0x00, b'a', b's', b'm', 0x01, 0x00, 0x00, 0x00], "rattle_sab_layout")
            .unwrap(),
        false
    );

    // Truncated LEB128 / truncated section fails cleanly without panic.
    let truncated = vec![0x00, b'a', b's', b'm', 0x01, 0x00, 0x00, 0x00, 0x00, 0x80];
    assert!(wasm_has_custom_section(&truncated, "rattle_sab_layout").is_err());

    let truncated_payload = vec![0x00, b'a', b's', b'm', 0x01, 0x00, 0x00, 0x00, 0x00, 0x20, 0x03, b'a', b'b'];
    assert!(wasm_has_custom_section(&truncated_payload, "rattle_sab_layout").is_err());
}

#[test]
fn host_facts_contradictions_and_tier_rank() {
    let req = HostFactRequirements::default();
    // All default host facts are valid.
    for t in [
        TargetTriple::X86_64Linux,
        TargetTriple::Wasm32UnknownUnknown,
        TargetTriple::Wasm32Wasip1,
        TargetTriple::Wasm64UnknownUnknown,
    ] {
        assert!(t.default_host_facts().validate_requirements(&req).is_ok());
    }

    // Contradictions must fail closed.
    let bad_map = HostFacts {
        supports_mapping: true,
        ..TargetTriple::Wasm32UnknownUnknown.default_host_facts()
    };
    assert!(bad_map.validate_requirements(&req).is_err());

    let bad_threads = HostFacts {
        supports_threads: true,
        ..TargetTriple::Wasm32Wasip1.default_host_facts()
    };
    assert!(bad_threads.validate_requirements(&req).is_err());

    let bad_syscalls = HostFacts {
        supports_syscalls: true,
        ..TargetTriple::Wasm64UnknownUnknown.default_host_facts()
    };
    assert!(bad_syscalls.validate_requirements(&req).is_err());

    let bad_ptr64 = HostFacts {
        has_64bit_pointers: false,
        ..TargetTriple::X86_64Linux.default_host_facts()
    };
    assert!(bad_ptr64.validate_requirements(&req).is_err());

    // VerificationTier explicit rank & monotone weakest/is_at_least.
    assert!(VerificationTier::VerifiedE2e.is_at_least(VerificationTier::VerifiedWasmRefinement));
    assert!(VerificationTier::VerifiedWasmRefinement.is_at_least(VerificationTier::VerifiedMirOnly));
    assert!(VerificationTier::VerifiedMirOnly.is_at_least(VerificationTier::Unproved));
    assert!(!VerificationTier::Unproved.is_at_least(VerificationTier::VerifiedMirOnly));
    assert_eq!(
        VerificationTier::weakest(VerificationTier::VerifiedMirOnly, VerificationTier::Unproved),
        VerificationTier::Unproved
    );
    assert_eq!(
        VerificationTier::weakest(VerificationTier::VerifiedE2e, VerificationTier::VerifiedMirOnly),
        VerificationTier::VerifiedMirOnly
    );
}

#[test]
fn manifest_rejects_non_string_array_and_env_entries() {
    let bad_unproved = r#"
[package]
name = "demo"
[build]
unproved_modules = ["ok", 123]
"#;
    assert!(Manifest::parse(bad_unproved).is_err());

    let bad_features = r#"
[package]
name = "demo"
[build]
features = [true]
"#;
    assert!(Manifest::parse(bad_features).is_err());

    let bad_env = r#"
[package]
name = "demo"
[build.env]
FOO = 42
"#;
    assert!(Manifest::parse(bad_env).is_err());

    let bad_axioms = r#"
[package]
name = "demo"
[proof]
axioms = ["a", false]
"#;
    assert!(Manifest::parse(bad_axioms).is_err());
}

#[test]
fn pipeline_runs_all_plugins_and_preserves_tier_on_cas_hit() {
    let dir = mk_tmp("multi-plugin");
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/main.rt"), "fn main() {}\n").unwrap();

    let mock_rattle = make_mock_rattle(&dir);
    let p1 = make_mock_plugin(&dir, "plug1", "verified-mir-only", true);
    let p2 = make_mock_plugin(&dir, "plug2", "unproved", true);

    let mpath = dir.join("Rattle.toml");
    let toml = format!(
        r#"
[package]
name = "demo"
kind = "bin"

[[target."wasm32-unknown-unknown".plugin]]
executable = "{}"
strip_custom = true
preserve_custom_sections = ["rattle_sab_layout"]

[[target."wasm32-unknown-unknown".plugin]]
executable = "{}"
strip_custom = true
preserve_custom_sections = ["rattle_sab_layout"]
"#,
        p1.display(),
        p2.display()
    );
    fs::write(&mpath, &toml).unwrap();
    let manifest = Manifest::parse(&toml).unwrap();

    let tc = ResolvedToolchain {
        rattle_bin: mock_rattle,
        rattle_sha256: sha256_hex(b"rattle"),
        antt_bin: None,
        antt_sha256: None,
        driver_sha256: sha256_hex(b"driver"),
        supports_contract_list: false,
    };
    let opts = BuildOptions {
        manifest_path: mpath,
        target: TargetTriple::Wasm32UnknownUnknown,
        cache_dir: dir.join("cache"),
        out_dir: dir.join("out"),
        allow_unproved: false,
        dev_trial: false,
        keep_intermediates: false,
        checked_logic_dir: None,
            logic_hashes_file: None,
        json_receipt: None,
        jobs: Some(1),
        max_mem_mb: Some(1024),
        dep_digests: BTreeMap::new(),
        verbose: false,
    };

    // First run executes both plugins and folds VerifiedMirOnly + Unproved => Unproved.
    let r1 = run_crate_pipeline(&manifest, &tc, &opts).expect("first run ok");
    assert!(!r1.cas_hit);
    assert_eq!(r1.verification_tier, VerificationTier::Unproved);
    assert_eq!(r1.proof_holes, Some(0));

    // Second run hits CAS and MUST preserve effective_tier = Unproved (never upgrade to VerifiedMirOnly!).
    let r2 = run_crate_pipeline(&manifest, &tc, &opts).expect("second run cas hit");
    assert!(r2.cas_hit);
    assert_eq!(r2.verification_tier, VerificationTier::Unproved);
    assert_eq!(r2.proof_holes, Some(0));

    let _ = fs::remove_dir_all(&dir);
}
