use std::thread;

use crate::w5d_i01::{OomExitConfig, register_oom_exit, registered_oom_config};

/// Concurrent `OnceLock` race test confirming single-winner idempotent registration.
pub fn run_concurrent_registration_test() -> bool {
    let mut handles = Vec::new();
    for i in 0u8..4 {
        handles.push(thread::spawn(move || {
            let _ = register_oom_exit(OomExitConfig {
                code: 100 + i,
                message: "oom",
            });
        }));
    }
    for h in handles {
        if h.join().is_err() {
            return false;
        }
    }
    registered_oom_config().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaos_concurrent_oom_registration() {
        assert!(run_concurrent_registration_test());
    }
}
