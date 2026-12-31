use std::fmt::Debug;

use crate::w5d_i01::{OomExitConfig, SysError, SysOutcome};
use crate::w5d_i04::ProcessSysContract;

fn assert_bounds<T: Debug + Send + Sync>() {}

pub fn verify_static_hygiene() -> bool {
    assert_bounds::<SysOutcome>();
    assert_bounds::<SysError>();
    assert_bounds::<OomExitConfig>();
    assert_bounds::<ProcessSysContract>();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_process_sys_hygiene() {
        assert!(verify_static_hygiene());
    }
}
