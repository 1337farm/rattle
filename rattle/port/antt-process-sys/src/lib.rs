#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

pub mod w5d_i01;
pub mod w5d_i02;
pub mod w5d_i03;
pub mod w5d_i04;
pub mod w5d_i05;
pub mod w5d_i06;
pub mod w5d_i07;
pub mod w5d_i08;
pub mod w5d_i09;

pub use w5d_i01::{
    OomExitConfig, SysError, SysOutcome, exit_now, is_a_background_job, no_huge_pages, pid_alive,
    register_oom_exit,
};
pub use w5d_i06::{ProcessBackend, StdProcessBackend};
