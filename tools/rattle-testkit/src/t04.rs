use std::fmt;
use std::panic::{catch_unwind, AssertUnwindSafe};

use crate::TestOutcome;

pub struct Fuzzer {
    pub iterations: usize,
    pub target: fn(&[u8]),
}

impl fmt::Debug for Fuzzer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fuzzer")
            .field("iterations", &self.iterations)
            .finish()
    }
}

impl Fuzzer {
    /// Candidate A (Normative §4 baseline): allocates a fresh Vec<u8> per iteration.
    pub fn run(&self, seed: &[u8]) -> TestOutcome {
        for i in 0..self.iterations {
            let mutated = Self::mutate(seed, i);
            let target = self.target;
            let res = catch_unwind(AssertUnwindSafe(|| target(&mutated)));
            if res.is_err() {
                return TestOutcome::Crash {
                    iteration: i,
                    input_len: mutated.len(),
                };
            }
        }
        TestOutcome::Pass
    }

    pub fn mutate(seed: &[u8], iter: usize) -> Vec<u8> {
        let mut buf = seed.to_vec();
        if buf.is_empty() {
            buf.push((iter & 0xff) as u8);
        } else {
            let idx = iter % buf.len();
            if let Some(slot) = buf.get_mut(idx) {
                *slot ^= ((iter.wrapping_mul(31).wrapping_add(1)) & 0xff) as u8;
            }
        }
        buf
    }

    /// Candidate B (Zero-Alloc Scratch): mutates into a reusable scratch buffer.
    pub fn mutate_into(seed: &[u8], iter: usize, scratch: &mut Vec<u8>) {
        scratch.clear();
        scratch.extend_from_slice(seed);
        if scratch.is_empty() {
            scratch.push((iter & 0xff) as u8);
        } else {
            let idx = iter % scratch.len();
            if let Some(slot) = scratch.get_mut(idx) {
                *slot ^= ((iter.wrapping_mul(31).wrapping_add(1)) & 0xff) as u8;
            }
        }
    }

    /// Candidate B (Zero-Alloc Scratch Runner): 1 allocation upfront, 0 per-iteration allocations,
    /// unconditional panic-safe rollback of scratch bytes.
    pub fn run_scratch(&self, seed: &[u8]) -> TestOutcome {
        let target = self.target;
        if seed.is_empty() {
            let mut single = [0u8; 1];
            for i in 0..self.iterations {
                single[0] = (i & 0xff) as u8;
                let res = catch_unwind(AssertUnwindSafe(|| target(&single)));
                if res.is_err() {
                    return TestOutcome::Crash {
                        iteration: i,
                        input_len: 1,
                    };
                }
            }
            return TestOutcome::Pass;
        }

        let mut scratch = seed.to_vec();
        let len = scratch.len();
        for i in 0..self.iterations {
            let idx = i % len;
            let mask = ((i.wrapping_mul(31).wrapping_add(1)) & 0xff) as u8;
            let prev = match scratch.get_mut(idx) {
                Some(slot) => {
                    let p = *slot;
                    *slot ^= mask;
                    p
                }
                None => continue,
            };
            let res = catch_unwind(AssertUnwindSafe(|| target(&scratch)));
            if let Some(slot) = scratch.get_mut(idx) {
                *slot = prev;
            }
            if res.is_err() {
                return TestOutcome::Crash {
                    iteration: i,
                    input_len: len,
                };
            }
        }
        TestOutcome::Pass
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noop(_: &[u8]) {}
    fn crash_on_zero(buf: &[u8]) {
        if buf.first() == Some(&0) {
            panic!("intentional test crash");
        }
    }

    #[test]
    fn candidate_a_and_b_byte_identical_across_edge_seeds() {
        let seeds: [&[u8]; 4] = [&[], &[0x42], &[1, 2, 3, 4], &[0xff; 64]];
        let mut scratch = Vec::new();
        for seed in seeds {
            for iter in [0usize, 1, 2, 7, 63, 64, 255, usize::MAX] {
                let a = Fuzzer::mutate(seed, iter);
                Fuzzer::mutate_into(seed, iter, &mut scratch);
                assert_eq!(a, scratch);
            }
        }
    }

    #[test]
    fn fuzzer_pass_and_crash_both_candidates() {
        let f_ok = Fuzzer {
            iterations: 32,
            target: noop,
        };
        assert_eq!(f_ok.run(&[]), TestOutcome::Pass);
        assert_eq!(f_ok.run_scratch(&[]), TestOutcome::Pass);
        assert_eq!(f_ok.run(&[1, 2, 3]), TestOutcome::Pass);
        assert_eq!(f_ok.run_scratch(&[1, 2, 3]), TestOutcome::Pass);
        assert!(format!("{:?}", f_ok).contains("Fuzzer"));

        let f_crash = Fuzzer {
            iterations: 4,
            target: crash_on_zero,
        };
        assert_eq!(
            f_crash.run(&[]),
            TestOutcome::Crash {
                iteration: 0,
                input_len: 1
            }
        );
        assert_eq!(
            f_crash.run_scratch(&[]),
            TestOutcome::Crash {
                iteration: 0,
                input_len: 1
            }
        );
        assert_eq!(
            f_crash.run(&[1, 2]),
            TestOutcome::Crash {
                iteration: 0,
                input_len: 2
            }
        );
        assert_eq!(
            f_crash.run_scratch(&[1, 2]),
            TestOutcome::Crash {
                iteration: 0,
                input_len: 2
            }
        );
    }
}
