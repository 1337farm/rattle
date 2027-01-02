//! `WP-6 T2` proved-kernel slice `w6_i31`: Transactional rollback journal for session commits.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice31 { pub index: u32 }
impl ProvedKernelSlice31 { pub const fn new() -> Self { Self { index: 31 } } }
impl Default for ProvedKernelSlice31 { fn default() -> Self { Self::new() } }

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommitJournal {
    committed: Vec<u32>,
    checkpoints: Vec<usize>,
}

impl CommitJournal {
    #[must_use]
    pub fn new() -> Self { Self::default() }
    pub fn begin(&mut self) { self.checkpoints.push(self.committed.len()); }
    pub fn record(&mut self, id: u32) { self.committed.push(id); }
    pub fn commit(&mut self) -> bool { self.checkpoints.pop().is_some() }
    pub fn rollback(&mut self) -> bool {
        let Some(len) = self.checkpoints.pop() else { return false; };
        self.committed.truncate(len);
        true
    }
    #[must_use]
    pub fn ids(&self) -> &[u32] { &self.committed }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn commit_journal_rolls_back_nested_tx() {
        let mut j = CommitJournal::new();
        j.record(1);
        j.begin();
        j.record(2);
        j.record(3);
        assert!(j.rollback());
        assert_eq!(j.ids(), &[1]);
    }
}
