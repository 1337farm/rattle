use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FuzzBranchId(pub &'static str);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FuzzStrategy {
    XorSingleByte,
    BitFlip,
    BoundaryByte,
    LengthMutate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FuzzConfig {
    pub iterations: usize,
    pub max_input_len: usize,
    pub strategy: FuzzStrategy,
}

impl Default for FuzzConfig {
    fn default() -> Self {
        Self {
            iterations: 1024,
            max_input_len: 16 * 1024 * 1024,
            strategy: FuzzStrategy::XorSingleByte,
        }
    }
}

#[derive(Debug, Default)]
pub struct BranchCoverage {
    hits: BTreeMap<FuzzBranchId, usize>,
}

impl BranchCoverage {
    pub fn with_registered(branches: &[FuzzBranchId]) -> Self {
        let mut hits = BTreeMap::new();
        for &b in branches {
            hits.insert(b, 0);
        }
        Self { hits }
    }

    pub fn record(&mut self, branch: FuzzBranchId) {
        let entry = self.hits.entry(branch).or_insert(0);
        *entry = entry.saturating_add(1);
    }

    pub fn covered(&self) -> usize {
        self.hits.values().filter(|&&c| c > 0).count()
    }

    pub fn total(&self) -> usize {
        self.hits.len()
    }

    pub fn is_complete(&self) -> bool {
        !self.hits.is_empty() && self.covered() == self.total()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzz_config_and_branch_coverage() {
        let cfg = FuzzConfig::default();
        assert_eq!(cfg.iterations, 1024);
        assert_eq!(cfg.strategy, FuzzStrategy::XorSingleByte);

        let mut cov = BranchCoverage::with_registered(&[FuzzBranchId("B_1"), FuzzBranchId("B_2")]);
        assert!(!cov.is_complete());
        assert_eq!((cov.covered(), cov.total()), (0, 2));
        cov.record(FuzzBranchId("B_1"));
        assert!(!cov.is_complete());
        cov.record(FuzzBranchId("B_2"));
        cov.record(FuzzBranchId("B_2"));
        assert!(cov.is_complete());
    }
}
