//! Wave 11 portability, zero-unsafe File::lock() contention, O_NOFOLLOW reads,
//! and Unix process-group timeout kill tests.

use rattle_build::fs_safe::{chmod_tree_user_writable, copy_then_hash, hash_dir_tree, hash_file, LockGuard};
use rattle_build::test_runner::{run_single_test, TestEntry, TestOutcome};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn mk_tmp(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let d = std::env::temp_dir().join(format!("rattle-w11-{tag}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&d).expect("mkdir tmp");
    d
}

#[test]
fn fs_safe_lock_contention_and_nofollow_reads() {
    let dir = mk_tmp("lock-nofollow");
    let lock_path = dir.join("shared.lock");

    // Verify `File::lock()` on an `O_NOFOLLOW | O_NONBLOCK` fd truly blocks a second thread
    // until the first thread releases the guard.
    let guard = LockGuard::acquire_sorted(vec![lock_path.clone()]).expect("acquire 1");
    let acquired_second = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&acquired_second);
    let lp = lock_path.clone();

    let t = thread::spawn(move || {
        let _g2 = LockGuard::acquire_sorted(vec![lp]).expect("acquire 2");
        flag.store(true, Ordering::SeqCst);
    });

    thread::sleep(Duration::from_millis(80));
    assert!(
        !acquired_second.load(Ordering::SeqCst),
        "second thread MUST block while first LockGuard is held"
    );
    drop(guard);
    t.join().expect("join thread 2");
    assert!(
        acquired_second.load(Ordering::SeqCst),
        "second thread MUST acquire lock after first drops"
    );

    // Verify O_NOFOLLOW rejects symlinks on hash_file, copy_then_hash, hash_dir_tree, and chmod_tree.
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let real = dir.join("real.txt");
        fs::write(&real, b"hello").unwrap();
        let link = dir.join("link.txt");
        symlink(&real, &link).unwrap();

        assert!(hash_file(&link).is_err(), "hash_file must reject symlink");
        assert!(
            copy_then_hash(&link, &dir.join("out.txt")).is_err(),
            "copy_then_hash must reject symlink"
        );
        let sub = dir.join("tree");
        fs::create_dir_all(&sub).unwrap();
        symlink(&real, sub.join("sym.txt")).unwrap();
        assert!(hash_dir_tree(&sub).is_err(), "hash_dir_tree must reject symlink");
        assert!(
            chmod_tree_user_writable(&sub).is_err(),
            "chmod_tree_user_writable must reject symlink"
        );
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn timeout_kills_grandchild_and_joins_stderr() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = mk_tmp("pgid-kill");
        let harness = dir.join("spawn_grandchild.sh");
        let pid_file = dir.join("grandchild.pid");
        fs::write(
            &harness,
            format!(
                "#!/bin/sh\n(sleep 30) &\necho $! > \"{}\"\nwait\n",
                pid_file.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&harness, fs::Permissions::from_mode(0o755)).unwrap();

        let entry = TestEntry {
            id: "0".to_string(),
            name: "grandchild_timeout".to_string(),
            expected: String::new(),
            expected_hex_text: String::new(),
        };
        let start = Instant::now();
        let outcome = run_single_test(
            &entry,
            &harness,
            None,
            &dir.join("tmp"),
            Duration::from_millis(250),
        )
        .expect("run_single_test ok");
        assert!(
            matches!(outcome, TestOutcome::Failed { exit_code: 124, .. }),
            "expected timeout exit 124, got {outcome:?}"
        );
        // Must return promptly (not hang 30s waiting on grandchild holding stderr pipe!).
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "process-group kill should prevent 30s stderr hang (took {:?})",
            start.elapsed()
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
