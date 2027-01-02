//! `WP-5i` refiner slice `w5i_i25`: LastStageJobs.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice25 { pub index: u32 }
impl RefinerSlice25 { pub const fn new() -> Self { Self { index: 25 } } }
impl Default for RefinerSlice25 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn count_last_stage_jobs(jobs: &[crate::w5i_i02::Job]) -> usize {
    jobs.iter().filter(|j| j.stage == crate::w5i_i02::Stage::Last).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i25() {
        assert_eq!(RefinerSlice25::new().index, 25);
        assert_eq!(count_last_stage_jobs(&[]), 0);
    }
}
