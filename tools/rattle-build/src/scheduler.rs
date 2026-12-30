//! Exact `rattle/bazel/proofs.bzl` decimal MB memory & CPU scheduling formula,
//! deadlock-free `ResourceBudget` admission controller, cgroup v2/v1 + `/proc/meminfo`
//! probing, glibc-scoped `GLIBC_TUNABLES`, and Linux process guardrails
//! (`PR_SET_PDEATHSIG` with parent-exit race check, opt-in `RLIMIT_AS`).

use crate::steps::RattleStep;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::{Condvar, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepReservation {
    pub cpu_reserve: u32,
    pub mem_mb: u64,
    pub cli_threads: u32,
}

#[derive(Debug)]
struct BudgetState {
    used_cpus: u32,
    used_mem_mb: u64,
    active_steps: usize,
    active_oversized: bool,
    waiting_oversized: usize,
}

/// Decimal-MB memory and CPU-slot admission controller.
/// Oversized single steps (`cpu > max_cpus` or `mem_mb > max_mem_mb`) are
/// admitted exclusively when `active_steps == 0` so scheduling never deadlocks,
/// and `waiting_oversized` prevents starvation under continuous small steps.
#[derive(Debug)]
pub struct ResourceBudget {
    max_cpus: u32,
    max_mem_mb: u64,
    inner: Mutex<BudgetState>,
    cv: Condvar,
}

/// RAII reservation guard; releases CPU/memory slots on drop.
#[derive(Debug)]
pub struct BudgetPermit<'a> {
    budget: &'a ResourceBudget,
    cpu: u32,
    mem_mb: u64,
    oversized: bool,
}

impl ResourceBudget {
    pub fn new(max_cpus: u32, max_mem_mb: u64) -> Self {
        Self {
            max_cpus: max_cpus.max(1),
            max_mem_mb: max_mem_mb.max(1),
            inner: Mutex::new(BudgetState {
                used_cpus: 0,
                used_mem_mb: 0,
                active_steps: 0,
                active_oversized: false,
                waiting_oversized: 0,
            }),
            cv: Condvar::new(),
        }
    }

    pub fn max_cpus(&self) -> u32 {
        self.max_cpus
    }

    pub fn max_mem_mb(&self) -> u64 {
        self.max_mem_mb
    }

    fn is_oversized(&self, req: StepReservation) -> bool {
        req.cpu_reserve > self.max_cpus || req.mem_mb > self.max_mem_mb
    }

    fn can_admit(
        st: &BudgetState,
        max_cpus: u32,
        max_mem_mb: u64,
        req: StepReservation,
        oversized: bool,
    ) -> bool {
        if st.active_oversized {
            return false;
        }
        if oversized {
            return st.active_steps == 0;
        }
        if st.waiting_oversized > 0 {
            return false;
        }
        let next_cpus = match st.used_cpus.checked_add(req.cpu_reserve) {
            Some(v) => v,
            None => return false,
        };
        let next_mem = match st.used_mem_mb.checked_add(req.mem_mb) {
            Some(v) => v,
            None => return false,
        };
        next_cpus <= max_cpus && next_mem <= max_mem_mb
    }

    /// Non-blocking admission attempt (useful for deterministic unit tests).
    pub fn try_acquire(&self, req: StepReservation) -> Option<BudgetPermit<'_>> {
        let oversized = self.is_oversized(req);
        let mut st = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if Self::can_admit(&st, self.max_cpus, self.max_mem_mb, req, oversized) {
            st.used_cpus = st.used_cpus.saturating_add(req.cpu_reserve);
            st.used_mem_mb = st.used_mem_mb.saturating_add(req.mem_mb);
            st.active_steps += 1;
            if oversized {
                st.active_oversized = true;
            }
            Some(BudgetPermit {
                budget: self,
                cpu: req.cpu_reserve,
                mem_mb: req.mem_mb,
                oversized,
            })
        } else {
            None
        }
    }

    /// Block until `req` can be admitted without violating budget (or exclusively if oversized).
    pub fn acquire(&self, req: StepReservation) -> BudgetPermit<'_> {
        let oversized = self.is_oversized(req);
        let mut st = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut registered_waiter = false;
        while !Self::can_admit(&st, self.max_cpus, self.max_mem_mb, req, oversized) {
            if oversized && !registered_waiter {
                st.waiting_oversized += 1;
                registered_waiter = true;
            }
            st = self.cv.wait(st).unwrap_or_else(|e| e.into_inner());
        }
        if registered_waiter {
            st.waiting_oversized = st.waiting_oversized.saturating_sub(1);
        }
        st.used_cpus = st.used_cpus.saturating_add(req.cpu_reserve);
        st.used_mem_mb = st.used_mem_mb.saturating_add(req.mem_mb);
        st.active_steps += 1;
        if oversized {
            st.active_oversized = true;
        }
        BudgetPermit {
            budget: self,
            cpu: req.cpu_reserve,
            mem_mb: req.mem_mb,
            oversized,
        }
    }
}

impl Drop for BudgetPermit<'_> {
    fn drop(&mut self) {
        let mut st = self.budget.inner.lock().unwrap_or_else(|e| e.into_inner());
        st.used_cpus = st.used_cpus.saturating_sub(self.cpu);
        st.used_mem_mb = st.used_mem_mb.saturating_sub(self.mem_mb);
        st.active_steps = st.active_steps.saturating_sub(1);
        if self.oversized {
            st.active_oversized = false;
        }
        self.budget.cv.notify_all();
    }
}

/// Mirror `rattle/bazel/proofs.bzl:35-65, 112-129` (all values in decimal MB).
pub fn compute_step_reservation(
    step: RattleStep,
    is_library: bool,
    mut is_large: bool,
    is_compiler_crate: bool,
    is_io_harness: bool,
    proof_megabytes: Option<u64>,
    requested_threads: u32,
) -> StepReservation {
    if is_io_harness {
        is_large = false; // proofs.bzl:112
    }
    let key = step.as_str();
    let base_mb: u64 = match (is_large, is_library, key) {
        (true, true, "contracts") => 3100,
        (true, true, "theorem") => 7900,
        (true, true, "typing") => 2500,
        (true, false, "contracts") => 7500,
        (true, false, "theorem") => 12500,
        (true, false, "typing") => 3500,
        (false, true, "contracts") => 1200,
        (false, true, "theorem") => 2000,
        (false, true, "typing") => 800,
        (_, _, "verdict") => 5000,
        (false, false, "contracts") => 1900,
        (false, false, "theorem") => 4400,
        (false, false, "typing") => 1100,
        _ => 3600,
    };

    let percent: u64 = if is_library && matches!(key, "contracts" | "theorem" | "typing") {
        135
    } else {
        80
    };
    let mut mem_mb = base_mb * percent / 100;

    if is_compiler_crate {
        let floor = match key {
            "contracts" if is_large => 6700,
            "contracts" => 2400,
            "theorem" => 3600,
            "typing" => 2000,
            "verdict" => 8000,
            _ => 0,
        };
        if floor > mem_mb {
            mem_mb = floor;
        }
    }

    if let Some(override_mb) = proof_megabytes {
        if key == "theorem" || !is_large {
            mem_mb = mem_mb.max(override_mb);
        }
    }

    let most_procs: u32 = match key {
        "contracts" => 2,
        "theorem" => 5,
        "typing" => 2,
        _ => requested_threads.max(1),
    };
    let cpu_reserve = requested_threads.max(1).min(most_procs);

    let cli_threads = if is_large && !is_library && !is_compiler_crate && key == "theorem" {
        4
    } else {
        requested_threads.max(12)
    };

    StepReservation {
        cpu_reserve,
        mem_mb,
        cli_threads,
    }
}

/// Clamp a reservation's `cpu_reserve` and `cli_threads` to an explicit `--jobs` cap.
pub fn clamp_reservation_to_jobs(mut res: StepReservation, max_jobs: Option<u32>) -> StepReservation {
    if let Some(cap) = max_jobs {
        let cap = cap.max(1);
        res.cpu_reserve = res.cpu_reserve.min(cap).max(1);
        res.cli_threads = res.cli_threads.min(cap).max(1);
    }
    res
}

/// Probe available host memory in decimal MB:
/// takes the minimum of available cgroup v2/v1 headroom and `/proc/meminfo` (`MemAvailable`),
/// falling back conservatively to 4096 MB on Tier 2 hosts.
pub fn probe_available_mem_mb() -> u64 {
    [
        probe_cgroup_v2_mb(),
        probe_cgroup_v1_mb(),
        probe_proc_meminfo_mb(),
        probe_macos_mem_mb(),
    ]
    .into_iter()
    .flatten()
    .min()
    .unwrap_or(4096)
    .max(1)
}

fn probe_cgroup_v2_mb() -> Option<u64> {
    let max_s = fs::read_to_string("/sys/fs/cgroup/memory.max").ok()?;
    let max_trimmed = max_s.trim();
    if max_trimmed == "max" {
        return None;
    }
    let max_bytes: u64 = max_trimmed.parse().ok()?;
    let cur_bytes: u64 = fs::read_to_string("/sys/fs/cgroup/memory.current")
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(max_bytes.saturating_sub(cur_bytes) / 1_000_000)
}

fn probe_cgroup_v1_mb() -> Option<u64> {
    let lim: u64 = fs::read_to_string("/sys/fs/cgroup/memory/memory.limit_in_bytes")
        .ok()?
        .trim()
        .parse()
        .ok()?;
    if lim > (1u64 << 60) {
        return None;
    }
    let usage: u64 = fs::read_to_string("/sys/fs/cgroup/memory/memory.usage_in_bytes")
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(lim.saturating_sub(usage) / 1_000_000)
}

fn probe_proc_meminfo_mb() -> Option<u64> {
    let txt = fs::read_to_string("/proc/meminfo").ok()?;
    for line in txt.lines() {
        if let Some(rest) = line.strip_prefix("MemAvailable:") {
            let kb: u64 = rest.split_whitespace().next()?.parse().ok()?;
            return Some(kb.saturating_mul(1024) / 1_000_000);
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn probe_macos_mem_mb() -> Option<u64> {
    let out = Command::new("sysctl")
        .args(["-n", "hw.memsize"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let bytes: u64 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
    Some((bytes / 1_000_000).max(1))
}

#[cfg(not(target_os = "macos"))]
fn probe_macos_mem_mb() -> Option<u64> {
    None
}

/// Apply `GLIBC_TUNABLES` from `rattle/bazel/malloc.bzl:9` strictly on glibc Linux,
/// preserving any caller-supplied `GLIBC_TUNABLES`.
pub fn maybe_apply_glibc_tunables(cmd: &mut Command) {
    if std::env::var_os("GLIBC_TUNABLES").is_some() {
        return;
    }
    if cfg!(all(target_os = "linux", target_env = "gnu"))
        && (Path::new("/lib/x86_64-linux-gnu/libc.so.6").exists()
            || Path::new("/lib/aarch64-linux-gnu/libc.so.6").exists()
            || Path::new("/lib64/libc.so.6").exists())
    {
        cmd.env(
            "GLIBC_TUNABLES",
            "glibc.malloc.top_pad=67108864:glibc.malloc.hugetlb=1:glibc.malloc.tcache_count=1000",
        );
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn matches_proofs_bzl_reservation_formulas() {
        let normal_thm =
            compute_step_reservation(RattleStep::Theorem, false, false, false, false, None, 8);
        assert_eq!(normal_thm.mem_mb, 4400 * 80 / 100);
        assert_eq!(normal_thm.cpu_reserve, 5);
        assert_eq!(normal_thm.cli_threads, 12);

        let large_lib_thm =
            compute_step_reservation(RattleStep::Theorem, true, true, false, false, None, 4);
        assert_eq!(large_lib_thm.mem_mb, 7900 * 135 / 100);
        assert_eq!(large_lib_thm.cpu_reserve, 4);
        assert_eq!(large_lib_thm.cli_threads, 12);

        let large_bin_thm =
            compute_step_reservation(RattleStep::Theorem, false, true, false, false, None, 16);
        assert_eq!(large_bin_thm.mem_mb, 12500 * 80 / 100);
        assert_eq!(large_bin_thm.cli_threads, 4);

        let compiler_contracts =
            compute_step_reservation(RattleStep::Contracts, false, true, true, false, None, 4);
        assert_eq!(compiler_contracts.mem_mb, 6700);
        assert_eq!(compiler_contracts.cpu_reserve, 2);

        // IO harness forces is_large = false
        let io_thm =
            compute_step_reservation(RattleStep::Theorem, false, true, false, true, None, 4);
        assert_eq!(io_thm.mem_mb, 4400 * 80 / 100);
    }

    #[test]
    fn clamps_cli_threads_and_cpu_reserve_to_jobs() {
        let res =
            compute_step_reservation(RattleStep::Theorem, false, false, false, false, None, 8);
        let c2 = clamp_reservation_to_jobs(res, Some(2));
        assert_eq!(c2.cpu_reserve, 2);
        assert_eq!(c2.cli_threads, 2);
        assert_eq!(c2.mem_mb, res.mem_mb);

        let c6 = clamp_reservation_to_jobs(res, Some(6));
        assert_eq!(c6.cpu_reserve, 5);
        assert_eq!(c6.cli_threads, 6);

        let none = clamp_reservation_to_jobs(res, None);
        assert_eq!(none, res);
    }

    #[test]
    fn budget_enforces_ceilings_and_exclusive_oversized_without_deadlock() {
        let budget = Arc::new(ResourceBudget::new(4, 5000));
        let p1 = budget
            .try_acquire(StepReservation {
                cpu_reserve: 2,
                mem_mb: 3000,
                cli_threads: 2,
            })
            .expect("first permit");
        // Mem exceeded
        assert!(budget
            .try_acquire(StepReservation {
                cpu_reserve: 2,
                mem_mb: 3000,
                cli_threads: 2,
            })
            .is_none());
        // CPU exceeded
        assert!(budget
            .try_acquire(StepReservation {
                cpu_reserve: 3,
                mem_mb: 1000,
                cli_threads: 3,
            })
            .is_none());
        // Fits
        let p2 = budget
            .try_acquire(StepReservation {
                cpu_reserve: 2,
                mem_mb: 2000,
                cli_threads: 2,
            })
            .expect("second permit");
        // Oversized blocked while active_steps > 0
        let oversized = StepReservation {
            cpu_reserve: 8,
            mem_mb: 12000,
            cli_threads: 8,
        };
        assert!(budget.try_acquire(oversized).is_none());
        drop(p1);
        drop(p2);

        // Oversized admitted exclusively when idle
        let big = budget.try_acquire(oversized).expect("oversized admitted");
        // Zero-cpu small step MUST NOT sneak past active_oversized
        assert!(budget
            .try_acquire(StepReservation {
                cpu_reserve: 0,
                mem_mb: 100,
                cli_threads: 1,
            })
            .is_none());
        drop(big);

        // Blocking acquire wakes on drop
        let hold = budget
            .try_acquire(StepReservation {
                cpu_reserve: 2,
                mem_mb: 1000,
                cli_threads: 2,
            })
            .expect("hold");
        let b2 = Arc::clone(&budget);
        let t = thread::spawn(move || {
            let _g = b2.acquire(oversized);
        });
        thread::sleep(Duration::from_millis(20));
        drop(hold);
        t.join().expect("oversized waiter woke and finished");
    }
}
