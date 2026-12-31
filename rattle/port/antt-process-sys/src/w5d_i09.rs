use crate::w5d_i04::process_sys_contract;

pub const PROCESS_SYS_DELTAS: &[(&str, &str)] = &[
    ("exit_now", "std::process::exit (runs atexit vs libc::_exit)"),
    ("register_oom_exit", "OnceLock recorded; SIGABRT FFI Unsupported in pure-std"),
    ("no_huge_pages", "prctl(PR_SET_THP_DISABLE) Unsupported in pure-std"),
    ("is_a_background_job", "tcgetpgrp/getpgrp None in pure-std"),
    ("pid_alive", "Linux /proc/<pid> safe check; macOS None without FFI"),
];

pub fn verify_process_sys_deltas() -> bool {
    let c = process_sys_contract();
    c.pure_std_forbid_unsafe && c.explicit_capability_deltas && PROCESS_SYS_DELTAS.len() == 5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_process_sys_deltas_documented() {
        assert!(verify_process_sys_deltas());
    }
}
