//! `WP-5i` refiner slice `w5i_i26`: InvertStageJobs.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice26 { pub index: u32 }
impl RefinerSlice26 { pub const fn new() -> Self { Self { index: 26 } } }
impl Default for RefinerSlice26 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn count_invert_stage_jobs(jobs: &[crate::w5i_i02::Job]) -> usize {
    jobs.iter().filter(|j| j.stage == crate::w5i_i02::Stage::Invert).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i26() {
        assert_eq!(RefinerSlice26::new().index, 26);
        assert_eq!(count_invert_stage_jobs(&[]), 0);
    }
}
