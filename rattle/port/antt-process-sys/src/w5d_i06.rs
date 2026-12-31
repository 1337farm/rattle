use std::fmt;

use crate::w5d_i01::{
    OomExitConfig, SysError, SysOutcome, is_a_background_job, no_huge_pages, pid_alive,
    register_oom_exit,
};

pub trait ProcessBackend: fmt::Debug {
    fn set_oom_exit(&self, cfg: OomExitConfig) -> Result<SysOutcome, SysError>;
    fn disable_thp(&self) -> SysOutcome;
    fn is_background_job(&self) -> Option<bool>;
    fn is_pid_alive(&self, pid: u32) -> Option<bool>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct StdProcessBackend;

impl ProcessBackend for StdProcessBackend {
    fn set_oom_exit(&self, cfg: OomExitConfig) -> Result<SysOutcome, SysError> {
        register_oom_exit(cfg)
    }

    fn disable_thp(&self) -> SysOutcome {
        no_huge_pages()
    }

    fn is_background_job(&self) -> Option<bool> {
        is_a_background_job()
    }

    fn is_pid_alive(&self, pid: u32) -> Option<bool> {
        pid_alive(pid)
    }
}
