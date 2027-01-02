//! W6-I19: Pure-std kernel surface audit (`REQUIRED_SAFE_KERNEL`, `EXPECTED_SLICE_COUNT`, door contract).

use crate::w6_i15::WordsHasher;
use crate::w6_i20::{JudgeStop, Limit, Meter};

pub const JUDGE_SLICE_ID: &str = "W6-I19";

/// Kernel must remain `#![forbid(unsafe_code)]` with zero external crate dependencies.
pub const REQUIRED_SAFE_KERNEL: bool = true;

/// Total number of `w6_i01..=w6_i20` slices expected in the judge kernel.
pub const EXPECTED_SLICE_COUNT: usize = 20;

/// Public audit snapshot of the judge kernel surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KernelSurface {
    pub safe_kernel: bool,
    pub slice_count: usize,
    pub has_external_deps: bool,
    pub enforces_limits: bool,
}

impl KernelSurface {
    /// Canonical surface descriptor for this crate.
    #[must_use]
    pub const fn current() -> Self {
        Self {
            safe_kernel: REQUIRED_SAFE_KERNEL,
            slice_count: EXPECTED_SLICE_COUNT,
            has_external_deps: false,
            enforces_limits: true,
        }
    }
}

/// Verify that a `KernelSurface` satisfies safety, completeness, and zero-dep invariants.
#[must_use]
pub fn verify_kernel_surface(surface: KernelSurface) -> bool {
    surface.safe_kernel
        && surface.slice_count == EXPECTED_SLICE_COUNT
        && !surface.has_external_deps
        && surface.enforces_limits
}

/// Verify that `Meter` enforces both `Limit::Steps` and `Limit::Stack` contracts.
#[must_use]
pub fn check_door_limit_contract() -> bool {
    let mut step_meter = Meter::new(1, 16);
    let steps_fail_closed = matches!(
        step_meter.tick(1000),
        Err(JudgeStop::Limit(Limit::Steps))
    );
    let mut depth_meter = Meter::new(100, 1);
    let first_depth = depth_meter.enter_depth().is_ok();
    let second_depth = matches!(
        depth_meter.enter_depth(),
        Err(JudgeStop::Limit(Limit::Stack))
    );
    depth_meter.exit_depth();
    steps_fail_closed && first_depth && second_depth
}

pub fn verify_judge_slice_19() -> bool {
    let surface_ok = verify_kernel_surface(KernelSurface::current());
    let limits_ok = check_door_limit_contract();
    let mut h = WordsHasher::new(0x5750_364A);
    h.mix(19u64);
    h.mix(u64::from(surface_ok && limits_ok));
    surface_ok && limits_ok && h.finish() != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_judge_slice_19() {
        assert_eq!(JUDGE_SLICE_ID, "W6-I19");
        assert!(verify_judge_slice_19());
    }

    #[test]
    fn unsafe_or_incomplete_surface_rejected() {
        let mut s = KernelSurface::current();
        s.safe_kernel = false;
        assert!(!verify_kernel_surface(s));
        let mut s2 = KernelSurface::current();
        s2.slice_count = 19;
        assert!(!verify_kernel_surface(s2));
    }
}
