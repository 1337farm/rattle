//! Wave 10A.3 tests: CAS `take()` true-LRU mtime touch and accurate `gc()` removal counters.

use rattle_build::cas::CasStore;
use rattle_build::sha256::sha256_hex;
use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn mk_tmp(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let d = std::env::temp_dir().join(format!("rattle-w10-cas-{tag}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&d).expect("mkdir tmp");
    d
}

#[test]
fn cas_gc_lru_and_accurate_counters() {
    let dir = mk_tmp("lru");
    let cas = CasStore::new(&dir.join("cache"));

    // Create 3 distinct 1024-byte blobs A, B, C inserted in chronological order A < B < C.
    let mut keys = Vec::new();
    for (idx, tag) in ['A', 'B', 'C'].iter().enumerate() {
        let f = dir.join(format!("blob_{tag}.bin"));
        let payload = vec![*tag as u8; 1024];
        fs::write(&f, &payload).unwrap();
        let k = sha256_hex(format!("action-{tag}-{idx}").as_bytes());
        cas.keep(&k, &[(format!("out_{tag}.bin"), f, false)])
            .expect("keep ok");
        keys.push(k);
        // Sleep 30ms between inserts so filesystem mtime granularity orders A < B < C cleanly.
        thread::sleep(Duration::from_millis(30));
    }

    // Hit A via `take()` — must refresh A's mtime so LRU order becomes B (oldest) < C < A (newest).
    thread::sleep(Duration::from_millis(30));
    let out_a = dir.join("restore_a");
    let hit = cas.take(&keys[0], &out_a).expect("take ok");
    assert!(hit.is_some(), "A must hit");

    // GC with max_bytes = 2200 (fits 2 x 1024 = 2048 bytes, evicts exactly 1 oldest entry: B).
    let stats = cas.gc(2200, Duration::from_secs(3600)).expect("gc ok");
    assert_eq!(stats.actions_removed, 1, "exactly 1 action evicted");
    assert_eq!(stats.objects_removed, 1, "exactly 1 object evicted");

    // B must be evicted; A and C must remain.
    assert!(cas.take(&keys[1], &dir.join("check_b")).unwrap().is_none(), "B should be evicted");
    assert!(cas.take(&keys[0], &dir.join("check_a")).unwrap().is_some(), "A should be retained (LRU refreshed)");
    assert!(cas.take(&keys[2], &dir.join("check_c")).unwrap().is_some(), "C should be retained");

    let _ = fs::remove_dir_all(&dir);
}
