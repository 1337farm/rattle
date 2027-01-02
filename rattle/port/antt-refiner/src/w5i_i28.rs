//! `WP-5i` refiner slice `w5i_i28`: AllJobsFinal.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice28 { pub index: u32 }
impl RefinerSlice28 { pub const fn new() -> Self { Self { index: 28 } } }
impl Default for RefinerSlice28 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn all_jobs_last_stage(jobs: &[crate::w5i_i02::Job]) -> bool {
    jobs.iter().all(|j| j.stage == crate::w5i_i02::Stage::Last)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i28() {
        assert_eq!(RefinerSlice28::new().index, 28);
        assert!(all_jobs_last_stage(&[]));
    }
}
