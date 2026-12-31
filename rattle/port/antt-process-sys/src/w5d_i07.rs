use crate::w5d_i01::{OomExitConfig, SysError, SysOutcome};
use crate::w5d_i06::{ProcessBackend, StdProcessBackend};

#[derive(Debug, Clone, Copy)]
pub struct MockProcessBackend {
    pub alive: Option<bool>,
}

impl ProcessBackend for MockProcessBackend {
    fn set_oom_exit(&self, _cfg: OomExitConfig) -> Result<SysOutcome, SysError> {
        Ok(SysOutcome::Applied)
    }

    fn disable_thp(&self) -> SysOutcome {
        SysOutcome::Applied
    }

    fn is_background_job(&self) -> Option<bool> {
        Some(false)
    }

    fn is_pid_alive(&self, pid: u32) -> Option<bool> {
        if pid == 0 {
            Some(false)
        } else {
            self.alive
        }
    }
}

pub fn run_backend_tests() -> bool {
    let std_b = StdProcessBackend;
    if std_b.disable_thp() != SysOutcome::Unsupported || std_b.is_pid_alive(0) != Some(false) {
        return false;
    }
    let mock = MockProcessBackend { alive: Some(true) };
    mock.disable_thp() == SysOutcome::Applied
        && mock.is_background_job() == Some(false)
        && mock.is_pid_alive(42) == Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_process_backend() {
        assert!(run_backend_tests());
    }
}
