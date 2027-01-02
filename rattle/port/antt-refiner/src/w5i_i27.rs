//! `WP-5i` refiner slice `w5i_i27`: WalkStageJobs.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice27 { pub index: u32 }
impl RefinerSlice27 { pub const fn new() -> Self { Self { index: 27 } } }
impl Default for RefinerSlice27 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn count_walk_stage_jobs(jobs: &[crate::w5i_i02::Job]) -> usize {
    jobs.iter().filter(|j| j.stage == crate::w5i_i02::Stage::Walk).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i27() {
        assert_eq!(RefinerSlice27::new().index, 27);
        assert_eq!(count_walk_stage_jobs(&[]), 0);
    }
}
