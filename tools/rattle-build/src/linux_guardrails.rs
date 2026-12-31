//! Platform-specific child process guardrails (Linux `PR_SET_PDEATHSIG` + `RLIMIT_AS`).
//! Re-exported from `crate::scheduler::attach_linux_process_guardrails`.

use std::process::Command;

/// Apply Linux `PR_SET_PDEATHSIG=SIGKILL` (with `getppid()` race check) and opt-in `RLIMIT_AS`.
#[cfg(target_os = "linux")]
pub fn attach_linux_process_guardrails(cmd: &mut Command, rlimit_as_bytes: Option<u64>) {
    use std::io;
    use std::os::unix::process::CommandExt;

    const PR_SET_PDEATHSIG: i32 = 1;
    const SIGKILL: i32 = 9;
    const ESRCH: i32 = 3;

    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    const RLIMIT_AS: u32 = 9;

    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[repr(C)]
    struct RLimit {
        rlim_cur: u64,
        rlim_max: u64,
    }

    extern "C" {
        fn getppid() -> i32;
        fn prctl(option: i32, arg2: u64, arg3: u64, arg4: u64, arg5: u64) -> i32;
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        fn setrlimit(resource: u32, rlim: *const RLimit) -> i32;
    }

    let expected_ppid = std::process::id() as i32;
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    let _ = rlimit_as_bytes;

    // SAFETY: `pre_exec` invokes only async-signal-safe `prctl`, `getppid`, and `setrlimit`
    // and returns only stack-allocated raw OS errors (no heap allocation in post-fork child).
    unsafe {
        cmd.pre_exec(move || {
            if prctl(PR_SET_PDEATHSIG, SIGKILL as u64, 0, 0, 0) != 0 {
                return Err(io::Error::last_os_error());
            }
            if getppid() != expected_ppid {
                return Err(io::Error::from_raw_os_error(ESRCH));
            }
            #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
            if let Some(lim) = rlimit_as_bytes {
                let rl = RLimit {
                    rlim_cur: lim,
                    rlim_max: lim,
                };
                if setrlimit(RLIMIT_AS, &rl) != 0 {
                    return Err(io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
}

#[cfg(not(target_os = "linux"))]
pub fn attach_linux_process_guardrails(_cmd: &mut Command, _rlimit_as_bytes: Option<u64>) {}
