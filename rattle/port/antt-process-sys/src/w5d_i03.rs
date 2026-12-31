use crate::w5d_i01::pid_alive;

pub fn run_property_suite() -> usize {
    let invalid_pids = [0u32, (i32::MAX as u32) + 1, u32::MAX - 1, u32::MAX];
    for p in invalid_pids {
        assert_eq!(pid_alive(p), Some(false));
    }
    let self_pid = std::process::id();
    let res = pid_alive(self_pid);
    #[cfg(target_os = "linux")]
    assert_eq!(res, Some(true));
    #[cfg(not(target_os = "linux"))]
    assert_eq!(res, None);
    5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn property_pid_boundaries() {
        assert_eq!(run_property_suite(), 5);
    }
}
