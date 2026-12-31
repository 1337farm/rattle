use crate::w5d_i01::{
    OomExitConfig, SysError, SysOutcome, is_a_background_job, no_huge_pages, pid_alive,
    register_oom_exit,
};

pub fn run_unit_suite() -> bool {
    if no_huge_pages() != SysOutcome::Unsupported || is_a_background_job().is_some() {
        return false;
    }
    if pid_alive(0) != Some(false) || pid_alive(u32::MAX) != Some(false) {
        return false;
    }
    if pid_alive((i32::MAX as u32) + 1) != Some(false) {
        return false;
    }
    let cfg = OomExitConfig {
        code: 137,
        message: "oom",
    };
    let r1 = register_oom_exit(cfg);
    let r2 = register_oom_exit(cfg);
    matches!(r1, Ok(SysOutcome::Unsupported) | Err(SysError::AlreadyConfigured))
        && r2 == Err(SysError::AlreadyConfigured)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_process_sys_core() {
        assert!(run_unit_suite());
    }
}
