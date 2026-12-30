//! Exact `rattle/bazel/proofs.bzl` decimal MB memory & CPU scheduling formula,
//! cgroup v2-first (+ v1 fallback, `/proc/meminfo`) probing, glibc-scoped
//! `GLIBC_TUNABLES`, and Linux process guardrails (`PR_SET_PDEATHSIG`, `RLIMIT_AS`).

use crate::steps::RattleStep;
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepReservation {
    pub cpu_reserve: u32,
    pub mem_mb: u64,
    pub cli_threads: u32,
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

/// Probe available host memory in decimal MB:
/// 1. Linux cgroup v2 (`memory.max - memory.current`)
/// 2. Linux cgroup v1 (`memory.limit_in_bytes - memory.usage_in_bytes`)
/// 3. `/proc/meminfo` (`MemAvailable`)
/// 4. Conservative fallback (4096 MB) on Tier 2 hosts
pub fn probe_available_mem_mb() -> u64 {
    if let Some(mb) = probe_cgroup_v2_mb() {
        return mb;
    }
    if let Some(mb) = probe_cgroup_v1_mb() {
        return mb;
    }
    if let Some(mb) = probe_proc_meminfo_mb() {
        return mb;
    }
    4096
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
            return Some(kb * 1024 / 1_000_000);
        }
    }
    None
}

/// Apply `GLIBC_TUNABLES` from `rattle/bazel/malloc.bzl:9` strictly on glibc Linux.
pub fn maybe_apply_glibc_tunables(cmd: &mut Command) {
    if cfg!(all(target_os = "linux", target_env = "gnu"))
        && Path::new("/lib/x86_64-linux-gnu/libc.so.6").exists()
    {
        cmd.env(
            "GLIBC_TUNABLES",
            "glibc.malloc.top_pad=67108864:glibc.malloc.hugetlb=1:glibc.malloc.tcache_count=1000",
        );
    }
}

/// Apply Linux `PR_SET_PDEATHSIG=SIGKILL` and optional `RLIMIT_AS` in `pre_exec`.
#[cfg(target_os = "linux")]
pub fn attach_linux_process_guardrails(cmd: &mut Command, rlimit_as_bytes: Option<u64>) {
    use std::os::unix::process::CommandExt;

    const PR_SET_PDEATHSIG: i32 = 1;
    const SIGKILL: i32 = 9;
    const RLIMIT_AS: u32 = 9;

    #[repr(C)]
    struct RLimit {
        rlim_cur: u64,
        rlim_max: u64,
    }

    extern "C" {
        fn prctl(option: i32, arg2: u64, arg3: u64, arg4: u64, arg5: u64) -> i32;
        fn setrlimit(resource: u32, rlim: *const RLimit) -> i32;
    }

    // SAFETY: `pre_exec` invokes async-signal-safe `prctl` and `setrlimit` only.
    unsafe {
        cmd.pre_exec(move || {
            let _ = prctl(PR_SET_PDEATHSIG, SIGKILL as u64, 0, 0, 0);
            if let Some(lim) = rlimit_as_bytes {
                let rl = RLimit {
                    rlim_cur: lim,
                    rlim_max: lim,
                };
                let _ = setrlimit(RLIMIT_AS, &rl);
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

    #[test]
    fn matches_proofs_bzl_reservation_formulas() {
        let normal_thm = compute_step_reservation(RattleStep::Theorem, false, false, false, false, None, 8);
        assert_eq!(normal_thm.mem_mb, 4400 * 80 / 100);
        assert_eq!(normal_thm.cpu_reserve, 5);
        assert_eq!(normal_thm.cli_threads, 12);

        let large_lib_thm = compute_step_reservation(RattleStep::Theorem, true, true, false, false, None, 4);
        assert_eq!(large_lib_thm.mem_mb, 7900 * 135 / 100);
        assert_eq!(large_lib_thm.cpu_reserve, 4);
        assert_eq!(large_lib_thm.cli_threads, 12);

        let large_bin_thm = compute_step_reservation(RattleStep::Theorem, false, true, false, false, None, 16);
        assert_eq!(large_bin_thm.mem_mb, 12500 * 80 / 100);
        assert_eq!(large_bin_thm.cli_threads, 4);

        let compiler_contracts =
            compute_step_reservation(RattleStep::Contracts, false, true, true, false, None, 4);
        assert_eq!(compiler_contracts.mem_mb, 6700);
        assert_eq!(compiler_contracts.cpu_reserve, 2);

        // IO harness forces is_large = false
        let io_thm = compute_step_reservation(RattleStep::Theorem, false, true, false, true, None, 4);
        assert_eq!(io_thm.mem_mb, 4400 * 80 / 100);
    }
}
