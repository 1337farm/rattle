#![forbid(unsafe_code)]

pub mod t02;
pub mod t03;
pub mod t04;
pub mod t05;
pub mod t06;
pub mod t07;
pub mod t08;
pub mod t09;
pub mod t10;
pub mod t11;
pub mod t12;
pub mod t13;
pub mod t14;

pub use t02::{InvariantId, PropertySuite, PropertyTest, SplitMix64};
pub use t03::{BranchCoverage, FuzzBranchId, FuzzConfig, FuzzStrategy};
pub use t04::Fuzzer;
pub use t05::{FaultKind, FaultSpec, ALL_FAULTS, FAULT_CATALOG};
pub use t06::{ChaosScenario, FaultRegistry};
pub use t07::{MutationOperator, MutationScore, Mutator, TokenMutant};
pub use t08::{
    ArithmeticTokenMutator, CatalogTokenMutator, MutationRunner, SliceTokenMutator,
    TokenMutantRef,
};
pub use t09::{VariantCase, VariantOutcome, VariantSuite};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestOutcome {
    Pass,
    Failure { iteration: usize, detail: String },
    Crash { iteration: usize, input_len: usize },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outcome_variants_eq_and_clone() {
        let p = TestOutcome::Pass;
        let f = TestOutcome::Failure {
            iteration: 2,
            detail: "bad".to_string(),
        };
        let c = TestOutcome::Crash {
            iteration: 4,
            input_len: 8,
        };
        assert_eq!(p.clone(), TestOutcome::Pass);
        assert_ne!(f, c);
        assert!(!format!("{:?}{:?}{:?}", p, f, c).is_empty());
    }
}
