use std::fmt;

use crate::TestOutcome;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InvariantId(pub &'static str);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn next_usize_bounded(&mut self, bound: usize) -> usize {
        if bound == 0 {
            return 0;
        }
        (self.next_u64() as usize) % bound
    }
}

pub struct PropertyTest<T> {
    pub name: &'static str,
    pub iterations: usize,
    pub generator: fn(usize) -> T,
    pub check: fn(&T) -> bool,
}

impl<T> fmt::Debug for PropertyTest<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PropertyTest")
            .field("name", &self.name)
            .field("iterations", &self.iterations)
            .finish()
    }
}

impl<T: fmt::Debug> PropertyTest<T> {
    pub fn run(&self) -> TestOutcome {
        for i in 0..self.iterations {
            let input = (self.generator)(i);
            if !(self.check)(&input) {
                return TestOutcome::Failure {
                    iteration: i,
                    detail: format!("{}:{:?}", self.name, input),
                };
            }
        }
        TestOutcome::Pass
    }
}

#[derive(Debug, Default)]
pub struct PropertySuite {
    results: Vec<(InvariantId, TestOutcome)>,
}

impl PropertySuite {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, id: InvariantId, outcome: TestOutcome) {
        self.results.push((id, outcome));
    }

    pub fn counts(&self) -> (usize, usize) {
        let passed = self
            .results
            .iter()
            .filter(|(_, o)| *o == TestOutcome::Pass)
            .count();
        (passed, self.results.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gen_u64(i: usize) -> u64 {
        i as u64
    }
    fn always_true(_: &u64) -> bool {
        true
    }
    fn lt_three(v: &u64) -> bool {
        *v < 3
    }

    #[test]
    fn property_test_pass_fail_and_zero_iters() {
        let pass = PropertyTest {
            name: "I_PASS",
            iterations: 8,
            generator: gen_u64,
            check: always_true,
        };
        assert_eq!(pass.run(), TestOutcome::Pass);
        assert!(format!("{:?}", pass).contains("I_PASS"));

        let fail = PropertyTest {
            name: "I_FAIL",
            iterations: 5,
            generator: gen_u64,
            check: lt_three,
        };
        assert_eq!(
            fail.run(),
            TestOutcome::Failure {
                iteration: 3,
                detail: "I_FAIL:3".to_string()
            }
        );

        let empty = PropertyTest {
            name: "I_ZERO",
            iterations: 0,
            generator: gen_u64,
            check: lt_three,
        };
        assert_eq!(empty.run(), TestOutcome::Pass);
    }

    #[test]
    fn splitmix_deterministic_and_bounded() {
        let mut a = SplitMix64::new(42);
        let mut b = SplitMix64::new(42);
        for _ in 0..16 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        assert_eq!(a.next_usize_bounded(0), 0);
        assert!(a.next_usize_bounded(7) < 7);

        let mut suite = PropertySuite::new();
        suite.record(InvariantId("I_1"), TestOutcome::Pass);
        suite.record(
            InvariantId("I_2"),
            TestOutcome::Failure {
                iteration: 0,
                detail: "x".to_string(),
            },
        );
        assert_eq!(suite.counts(), (1, 2));
    }
}
