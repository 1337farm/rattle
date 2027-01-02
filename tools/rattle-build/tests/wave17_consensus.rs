use rattle_build::checked_tar::{verify_and_extract_checked_tar, write_checked_tar};
use rattle_build::manifest::{CheckedReleaseMode, Manifest};
use rattle_build::op_debug::{OpEvent, OpKind, OpPhase, OpTrace};
use rattle_build::pipeline::{run_crate_pipeline, BuildOptions};
use rattle_build::proc_exec::{run_command, ProcOutcome};
use rattle_build::risk::{analyze_path, analyze_rust_source};
use rattle_build::target::TargetTriple;
use rattle_build::toolchain::ResolvedToolchain;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "rattle-wave17-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|t| t.as_nanos())
            .unwrap_or(0)
    ));
    let _ = fs::create_dir_all(&d);
    d
}

fn write_exec_script(path: &Path, body: &str) {
    fs::write(path, body).expect("write script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod script");
    }
}

fn make_raw_ustar_header(name: &str, size: u64, mode: u64, typeflag: u8) -> [u8; 512] {
    let mut hdr = [0u8; 512];
    hdr[..name.len()].copy_from_slice(name.as_bytes());
    let mode_s = format!("{mode:07o}\0");
    hdr[100..108].copy_from_slice(mode_s.as_bytes());
    hdr[108..116].copy_from_slice(b"0000000\0");
    hdr[116..124].copy_from_slice(b"0000000\0");
    let size_s = format!("{size:011o}\0");
    hdr[124..136].copy_from_slice(size_s.as_bytes());
    hdr[136..148].copy_from_slice(b"00000000000\0");
    hdr[148..156].fill(b' ');
    hdr[156] = typeflag;
    hdr[257..263].copy_from_slice(b"ustar\0");
    hdr[263..265].copy_from_slice(b"00");
    let cksum: u32 = hdr.iter().map(|&b| b as u32).sum();
    let ck_s = format!("{cksum:06o}\0 ");
    hdr[148..156].copy_from_slice(ck_s.as_bytes());
    hdr
}

fn append_tar_member(buf: &mut Vec<u8>, name: &str, mode: u64, data: &[u8]) {
    buf.extend_from_slice(&make_raw_ustar_header(name, data.len() as u64, mode, b'0'));
    buf.extend_from_slice(data);
    let rem = data.len() % 512;
    if rem != 0 {
        buf.resize(buf.len() + (512 - rem), 0);
    }
}

#[cfg(unix)]
#[test]
fn proc_exec_enforces_bounded_timeout_and_kills_process_group() {
    // Serialize with env-mutating tests in this binary so fork()+pre_exec()
    // cannot race with concurrent setenv()/unsetenv() on macOS/Unix.
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut cmd = Command::new("/bin/sh");
    cmd.env("PATH", "/usr/bin:/bin");
    cmd.args([
        "-c",
        r#"S=/bin/sleep; [ -x "$S" ] || S=sleep; ("$S" 30) & "$S" 30"#,
    ]);
    let start = Instant::now();
    let out = run_command(&mut cmd, Some(Duration::from_millis(250)), Duration::from_millis(10))
        .expect("run_command");
    let elapsed = start.elapsed();
    assert!(
        matches!(out, ProcOutcome::TimedOut { .. }),
        "expected ProcOutcome::TimedOut, got {out:?} in {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(3),
        "timeout teardown stalled: {elapsed:?}"
    );
}

#[test]
fn checked_tar_hardening_rejects_oom_size_non_trailing_key_dupes_and_preserves_exec() {
    let dir = temp_dir("tar");
    let out = dir.join("out");

    // 1. Forged huge octal size must error cleanly without OOM abort.
    let oom_tar = dir.join("oom.tar");
    let mut oom_bytes = Vec::new();
    oom_bytes.extend_from_slice(&make_raw_ustar_header("a.bin", 999_999_999, 0o644, b'0'));
    oom_bytes.extend_from_slice(&[0u8; 1024]);
    fs::write(&oom_tar, &oom_bytes).expect("write oom tar");
    assert!(verify_and_extract_checked_tar(&oom_tar, "k", &out).is_err());

    // 2. Non-trailing `key` must fail closed.
    let nontrail = dir.join("nontrail.tar");
    let mut nt_bytes = Vec::new();
    append_tar_member(&mut nt_bytes, "key", 0o644, b"k\n");
    append_tar_member(&mut nt_bytes, "extra.bin", 0o644, b"hi");
    nt_bytes.extend_from_slice(&[0u8; 1024]);
    fs::write(&nontrail, &nt_bytes).expect("write nontrail tar");
    assert!(verify_and_extract_checked_tar(&nontrail, "k", &out).is_err());

    // 3. Duplicate member must fail closed.
    let dupe = dir.join("dupe.tar");
    let mut d_bytes = Vec::new();
    append_tar_member(&mut d_bytes, "dup.bin", 0o644, b"1");
    append_tar_member(&mut d_bytes, "dup.bin", 0o644, b"2");
    append_tar_member(&mut d_bytes, "key", 0o644, b"k\n");
    d_bytes.extend_from_slice(&[0u8; 1024]);
    fs::write(&dupe, &d_bytes).expect("write dupe tar");
    assert!(verify_and_extract_checked_tar(&dupe, "k", &out).is_err());

    // 4. Executable mode bit (0o755) must survive round-trip.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let src = dir.join("src");
        fs::create_dir_all(&src).expect("mkdir src");
        let bin = src.join("tool.verdict");
        write_exec_script(&bin, "#!/bin/sh\nexit 0\n");
        let tar_path = dir.join("exec.tar");
        write_checked_tar(&tar_path, &src, &["tool.verdict".to_string()], "k").expect("write tar");
        let extract_dir = dir.join("extracted");
        verify_and_extract_checked_tar(&tar_path, "k", &extract_dir).expect("extract tar");
        let mode = fs::metadata(extract_dir.join("tool.verdict"))
            .expect("stat")
            .permissions()
            .mode();
        assert_ne!(mode & 0o111, 0, "executable bit was lost: {mode:#o}");
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn op_debug_enforces_strict_lifecycle_and_jsonl_types() {
    let mut t = OpTrace::new();
    t.record("s1", None, OpKind::SuperOp, "pipe", OpPhase::Start, 0, None, "");
    t.record(
        "s1",
        Some("s1".to_string()),
        OpKind::SuperOp,
        "pipe",
        OpPhase::Ok,
        10,
        None,
        "",
    );
    t.record("s1", None, OpKind::SuperOp, "pipe", OpPhase::CacheMiss, 20, None, "");
    t.record(
        "c1",
        Some("s1".to_string()),
        OpKind::BuildOp,
        "step",
        OpPhase::Start,
        25,
        None,
        "",
    );
    let vs = t.validate_invariants();
    let codes: Vec<&str> = vs.iter().map(|v| v.code).collect();
    assert!(codes.contains(&"SELF_PARENT"));
    assert!(codes.contains(&"EVENT_AFTER_TERMINAL"));
    assert!(codes.contains(&"CHILD_AFTER_PARENT_TERMINAL"));
    let orphan = vs.iter().find(|v| v.code == "ORPHAN_OPEN_OP").expect("orphan");
    assert_eq!(orphan.seq, 4);

    // Wrong JSONL types for elapsed_us and detail must be rejected.
    let bad_elapsed = r#"{"seq":1,"op_id":"a","kind":"buildop","step":"s","phase":"start","elapsed_us":"nope"}"#;
    assert!(OpEvent::from_json_line(bad_elapsed).is_err());
    let bad_detail = r#"{"seq":1,"op_id":"a","kind":"buildop","step":"s","phase":"start","detail":123}"#;
    assert!(OpEvent::from_json_line(bad_detail).is_err());
}

#[test]
fn risk_analyzer_scans_itself_and_ignores_comments_and_strings() {
    let sample = r#"
pub fn safe_demo() -> &'static str {
    // unsafe { let _ = 1; }
    let _url = "https://example.com"; let _u = "unsafe { }";
    "extern \"C\" { fn fake(); }"
}
"#;
    let m = analyze_rust_source("sample.rs", sample);
    assert_eq!(m.unsafe_blocks, 0);
    assert_eq!(m.ffi_externs, 0);

    // Scanning src/risk.rs must NOT truncate at the string literal `"#[cfg(test)]"`.
    let report = analyze_path(Path::new("src/risk.rs")).expect("analyze risk.rs");
    assert_eq!(report.files.len(), 1);
    assert!(
        report.files[0].loc > 200,
        "risk.rs truncated itself: loc={}",
        report.files[0].loc
    );
    assert_eq!(report.files[0].unsafe_blocks, 0);
}

#[cfg(unix)]
#[test]
fn pipeline_checked_release_guards_and_live_op_trace() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = temp_dir("pipeline");
    let crate_dir = dir.join("crate");
    fs::create_dir_all(crate_dir.join("src")).expect("mkdir src");
    fs::write(crate_dir.join("src/main.rs"), "fn main() {}\n").expect("write main.rs");

    let manifest_toml = r#"
[package]
name = "w17_app"
version = "0.1.0"
edition = "2024"
kind = "bin"

[proof]
checked_release_mode = "record"
"#;
    let manifest_path = crate_dir.join("Rattle.toml");
    fs::write(&manifest_path, manifest_toml).expect("write manifest");
    let manifest = Manifest::parse(manifest_toml).expect("parse manifest");
    assert_eq!(manifest.proof.checked_release_mode, CheckedReleaseMode::Record);

    let fake_rattle = dir.join("fake_rattle.sh");
    write_exec_script(
        &fake_rattle,
        r#"#!/bin/sh
out=""
prev=""
for a in "$@"; do
  if [ "$prev" = "--output" ] || [ "$prev" = "--codegen-output" ] || [ "$prev" = "--export-output" ]; then
    printf '%s\n' "ok:$1" > "$a"
  fi
  prev="$a"
done
exit 0
"#,
    );
    let tc = ResolvedToolchain {
        rattle_bin: fake_rattle.clone(),
        rattle_sha256: "1111111111111111111111111111111111111111111111111111111111111111".to_string(),
        antt_bin: None,
        antt_sha256: None,
        supports_contract_list: false,
        driver_sha256: "2222222222222222222222222222222222222222222222222222222222222222".to_string(),
    };

    let checked_dir = dir.join("checked");
    let trace_path = dir.join("trace.jsonl");
    std::env::set_var("RATTLE_CHECKED_DIR", &checked_dir);
    std::env::set_var("RATTLE_OP_TRACE", &trace_path);

    let base_opts = BuildOptions {
        manifest_path: manifest_path.clone(),
        target: TargetTriple::X86_64Linux,
        allow_unproved: false,
        dev_trial: true,
        verbose: false,
        keep_intermediates: false,
        cache_dir: dir.join("cas"),
        out_dir: dir.join("out"),
        json_receipt: None,
        checked_logic_dir: None,
        logic_hashes_file: None,
        jobs: Some(1),
        max_mem_mb: Some(1024),
        dep_digests: BTreeMap::new(),
    };

    // [BLOCKER 1]: dev_trial must NOT write to RATTLE_CHECKED_DIR.
    let trial_res = run_crate_pipeline(&manifest, &tc, &base_opts).expect("trial build");
    assert!(!trial_res.cas_hit);
    let checked_count_after_trial = fs::read_dir(&checked_dir)
        .map(|it| it.count())
        .unwrap_or(0);
    assert_eq!(checked_count_after_trial, 0, "dev_trial poisoned RATTLE_CHECKED_DIR");

    // Cold real run: populates CAS and RATTLE_CHECKED_DIR, writes clean OpTrace.
    let mut prod_opts = base_opts.clone();
    prod_opts.dev_trial = false;
    let cold_res = run_crate_pipeline(&manifest, &tc, &prod_opts).expect("cold build");
    assert!(!cold_res.cas_hit);
    let cold_trace_text = fs::read_to_string(&trace_path).expect("read cold trace");
    let cold_trace = OpTrace::from_jsonl(&cold_trace_text).expect("parse cold trace");
    assert!(
        cold_trace.validate_invariants().is_empty(),
        "cold trace violations: {:?}",
        cold_trace.validate_invariants()
    );

    // [BLOCKER 2]: Warm CAS hit must still record into a fresh RATTLE_CHECKED_DIR.
    let checked_dir_2 = dir.join("checked2");
    std::env::set_var("RATTLE_CHECKED_DIR", &checked_dir_2);
    let warm_res = run_crate_pipeline(&manifest, &tc, &prod_opts).expect("warm build");
    assert!(warm_res.cas_hit);
    let warm_checked_count = fs::read_dir(&checked_dir_2)
        .map(|it| it.count())
        .unwrap_or(0);
    assert_eq!(warm_checked_count, 1, "warm CAS hit skipped checked tar record");
    let warm_trace_text = fs::read_to_string(&trace_path).expect("read warm trace");
    let warm_trace = OpTrace::from_jsonl(&warm_trace_text).expect("parse warm trace");
    assert!(
        warm_trace.validate_invariants().is_empty(),
        "warm trace violations: {:?}",
        warm_trace.validate_invariants()
    );

    // [HIGH 3]: Target with plugins + checked_release_mode != off must fail closed.
    let plugin_toml = r#"
[package]
name = "w17_wasm"
version = "0.1.0"
edition = "2024"
kind = "bin"

[proof]
checked_release_mode = "record"

[[target."wasm32-unknown-unknown".plugin]]
name = "stub"
executable = "/bin/true"
"#;
    let plugin_manifest = Manifest::parse(plugin_toml).expect("parse plugin manifest");
    let mut wasm_opts = prod_opts;
    wasm_opts.target = TargetTriple::Wasm32UnknownUnknown;
    assert!(run_crate_pipeline(&plugin_manifest, &tc, &wasm_opts).is_err());

    std::env::remove_var("RATTLE_CHECKED_DIR");
    std::env::remove_var("RATTLE_OP_TRACE");
    let _ = fs::remove_dir_all(&dir);
}
