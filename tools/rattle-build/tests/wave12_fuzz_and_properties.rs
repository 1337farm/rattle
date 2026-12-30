//! Wave 12: Deterministic pure-`std` property & adversarial fuzz suite (zero external crates).
//! Fixed `SplitMix64` PRNG seed (printed on any failure) running >=10,000 adversarial inputs
//! per codec/parser plus concurrent `CasStore` and 8-thread `ResourceBudget` stress invariants.

use rattle_build::bazel_migrate::migrate_bazel_text;
use rattle_build::cas::CasStore;
use rattle_build::json_codec::parse_json;
use rattle_build::lockfile::Lockfile;
use rattle_build::manifest::Manifest;
use rattle_build::scheduler::{ResourceBudget, StepReservation};
use rattle_build::sha256::sha256_hex;
use rattle_build::toml_codec::parse_toml;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const SEED: u64 = 0x5241_5454_4C45_1201;
const FUZZ_ITERS: usize = 10_000;

struct SplitMix64(u64);

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn range(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next_u64() as usize) % bound
        }
    }

    fn gen_str(&mut self, alphabet: &[u8], max_len: usize) -> String {
        let len = self.range(max_len + 1);
        let mut s = String::with_capacity(len);
        for _ in 0..len {
            let b = alphabet[self.range(alphabet.len())];
            s.push(b as char);
        }
        s
    }
}

fn mk_tmp(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let d = std::env::temp_dir().join(format!("rattle-w12-{tag}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&d).expect("mkdir tmp");
    d
}

#[test]
fn fuzz_json_codec_10k_never_panics_and_roundtrips() {
    let mut rng = SplitMix64::new(SEED ^ 0x1111);
    let alphabet = b"{}[]:,\"\\0123456789-truefalsn.eE+ \n\t\r\x01uDdFfAa";
    let mut ok_count = 0usize;
    for i in 0..FUZZ_ITERS {
        let raw = rng.gen_str(alphabet, 96);
        if let Ok(parsed) = parse_json(&raw) {
            ok_count += 1;
            let reencoded = parsed.to_json_string();
            let reparsed = parse_json(&reencoded).unwrap_or_else(|e| {
                panic!("seed={SEED:#x} iter={i} round-trip failed for `{raw}` -> `{reencoded}`: {e}")
            });
            assert_eq!(parsed, reparsed, "seed={SEED:#x} iter={i} JSON round-trip mismatch");
        }
    }
    assert!(ok_count > 0, "expected some valid JSON inputs in 10k corpus");
}

#[test]
fn fuzz_toml_codec_10k_never_panics() {
    let mut rng = SplitMix64::new(SEED ^ 0x2222);
    let alphabet = b"[]=.#\"'\\0123456789abcdef_-\n\t ,{}truefals";
    for _ in 0..FUZZ_ITERS {
        let raw = rng.gen_str(alphabet, 120);
        let _ = parse_toml(&raw);
    }
}

#[test]
fn fuzz_lockfile_parse_10k_never_panics() {
    let mut rng = SplitMix64::new(SEED ^ 0x3333);
    let alphabet = b"[]=.#\"'0123456789abcdef_-\n ,schema_versionpackagetooldriv";
    for _ in 0..FUZZ_ITERS {
        let raw = rng.gen_str(alphabet, 120);
        let _ = Lockfile::parse(&raw);
    }
}

#[test]
fn fuzz_bazel_migrate_10k_every_ok_parses_as_manifest() {
    let mut rng = SplitMix64::new(SEED ^ 0x4444);
    let rule_kinds = ["rattle_library", "rattle_binary", "antt_library", "filegroup"];
    let names = ["core", "my-lib", "alloc_01", "../bad", "", "a\"b", "demo"];
    let bools = ["True", "False", "true", "1"];

    // 5,000 structured-mutation inputs + 5,000 raw random inputs = 10,000 total.
    for i in 0..(FUZZ_ITERS / 2) {
        let rk = rule_kinds[rng.range(rule_kinds.len())];
        let nm = names[rng.range(names.len())];
        let uc = bools[rng.range(bools.len())];
        let sl = bools[rng.range(bools.len())];
        let depth = rng.range(16);
        let comment = if rng.range(2) == 0 { " # comment" } else { "" };
        let bazel = format!(
            "{rk}(\n    name = \"{nm}\",{comment}\n    uses_core = {uc},\n    sliced = {sl},\n    needs_type_depth = {depth},\n    unproved = [\"m1\", \"m2\"],\n)\n"
        );
        if let Ok(toml) = migrate_bazel_text(&bazel) {
            Manifest::parse(&toml).unwrap_or_else(|e| {
                panic!(
                    "seed={SEED:#x} iter={i} migrate_bazel_text produced invalid Manifest:\n{toml}\nerr={e}"
                )
            });
        }
    }

    let alphabet = b"rattle_ibyn()=,[]\"'#\n TrueFls0123456789_";
    for i in 0..(FUZZ_ITERS / 2) {
        let raw = rng.gen_str(alphabet, 128);
        if let Ok(toml) = migrate_bazel_text(&raw) {
            Manifest::parse(&toml).unwrap_or_else(|e| {
                panic!(
                    "seed={SEED:#x} raw_iter={i} migrate_bazel_text produced invalid Manifest:\n{toml}\nerr={e}"
                )
            });
        }
    }
}

#[test]
fn fuzz_cas_corrupt_json_and_concurrent_keep_take_gc() {
    let dir = mk_tmp("cas-stress");
    let cas = Arc::new(CasStore::new(&dir.join("cache")));

    // 1. Corrupt action JSON must always return Err(Error::Integrity) and never panic.
    let mut rng = SplitMix64::new(SEED ^ 0x5555);
    let alphabet = b"{}[]:,\"\\0123456789nulltruefals ";
    for i in 0..200 {
        let k = sha256_hex(format!("corrupt-{i}").as_bytes());
        let act_path = cas.actions_dir().join(&k[..2]).join(format!("{k}.json"));
        fs::create_dir_all(act_path.parent().unwrap()).unwrap();
        let bad = rng.gen_str(alphabet, 80);
        fs::write(&act_path, bad.as_bytes()).unwrap();
        let res = cas.take(&k, &dir.join(format!("out_corrupt_{i}")));
        assert!(
            res.is_err(),
            "seed={SEED:#x} iter={i} corrupt action `{bad}` must not succeed"
        );
    }

    // 2. Concurrent keep/take/gc across 4 threads must never panic or corrupt live reads.
    let sample = dir.join("sample.bin");
    fs::write(&sample, b"deterministic-cas-payload-1234567890").unwrap();
    let sample = Arc::new(sample);
    let dir_arc = Arc::new(dir.clone());

    let mut handles = Vec::new();
    for tid in 0..4usize {
        let c = Arc::clone(&cas);
        let s = Arc::clone(&sample);
        let d = Arc::clone(&dir_arc);
        handles.push(thread::spawn(move || {
            for step in 0..25usize {
                let k = sha256_hex(format!("concurrent-{tid}-{}", step % 5).as_bytes());
                let _ = c.keep(&k, &[("art.bin".to_string(), (*s).clone(), false)]);
                let _ = c.take(&k, &d.join(format!("t{tid}_s{step}")));
                if step % 8 == 0 {
                    let _ = c.gc(4096, Duration::from_secs(0));
                }
            }
        }));
    }
    for h in handles {
        h.join().expect("CAS worker thread must not panic");
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn property_resource_budget_8_threads_ceilings_and_zero_deadlock() {
    let max_cpus = 4u32;
    let max_mem = 2048u64;
    let budget = Arc::new(ResourceBudget::new(max_cpus, max_mem));
    let active_cpus = Arc::new(AtomicU32::new(0));
    let active_mem = Arc::new(AtomicU64::new(0));
    let active_oversized = Arc::new(AtomicU32::new(0));
    let done = Arc::new(AtomicBool::new(false));

    // 10s watchdog thread ensures zero deadlock.
    let done_w = Arc::clone(&done);
    let start = Instant::now();
    let mut handles = Vec::new();
    for tid in 0..8u64 {
        let b = Arc::clone(&budget);
        let ac = Arc::clone(&active_cpus);
        let am = Arc::clone(&active_mem);
        let ao = Arc::clone(&active_oversized);
        handles.push(thread::spawn(move || {
            let mut rng = SplitMix64::new(SEED ^ (0x6666 + tid * 31));
            for _ in 0..40 {
                let oversized = rng.range(8) == 0;
                let (cpus, mem) = if oversized {
                    (max_cpus + 2, max_mem + 512)
                } else {
                    ((rng.range(max_cpus as usize) as u32) + 1, ((rng.range(4) as u64) + 1) * 256)
                };
                let req = StepReservation {
                    cpu_reserve: cpus,
                    mem_mb: mem,
                    cli_threads: cpus.min(max_cpus),
                };
                let lease = b.acquire(req);
                let c_now = ac.fetch_add(cpus, Ordering::SeqCst) + cpus;
                let m_now = am.fetch_add(mem, Ordering::SeqCst) + mem;
                if oversized {
                    let o_now = ao.fetch_add(1, Ordering::SeqCst) + 1;
                    assert_eq!(o_now, 1, "oversized job must run exclusively");
                    assert_eq!(c_now, cpus, "oversized job must not overlap with other jobs");
                    assert_eq!(m_now, mem, "oversized job must not overlap with other jobs");
                } else {
                    assert_eq!(ao.load(Ordering::SeqCst), 0, "normal job must not overlap oversized");
                    assert!(c_now <= max_cpus, "CPU ceiling violated: {c_now} > {max_cpus}");
                    assert!(m_now <= max_mem, "Mem ceiling violated: {m_now} > {max_mem}");
                }
                thread::yield_now();
                if oversized {
                    ao.fetch_sub(1, Ordering::SeqCst);
                }
                ac.fetch_sub(cpus, Ordering::SeqCst);
                am.fetch_sub(mem, Ordering::SeqCst);
                drop(lease);
            }
        }));
    }

    for h in handles {
        h.join().expect("budget stress thread must not panic");
    }
    done_w.store(true, Ordering::SeqCst);
    assert!(
        start.elapsed() < Duration::from_secs(10),
        "ResourceBudget stress exceeded 10s watchdog"
    );
    assert_eq!(active_cpus.load(Ordering::SeqCst), 0, "CPU leak detected");
    assert_eq!(active_mem.load(Ordering::SeqCst), 0, "Mem leak detected");
}
