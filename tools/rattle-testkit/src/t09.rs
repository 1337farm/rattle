use std::fmt;
use std::panic::{catch_unwind, AssertUnwindSafe};

pub struct VariantCase {
    pub id: &'static str,
    pub run: fn() -> bool,
}

impl fmt::Debug for VariantCase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VariantCase").field("id", &self.id).finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VariantOutcome {
    Pass,
    Fail,
    Panic,
}

#[derive(Debug, Default)]
pub struct VariantSuite {
    pub cases: Vec<VariantCase>,
}

impl VariantSuite {
    pub fn run_all(&self) -> (usize, usize) {
        let passed = self.cases.iter().filter(|c| (c.run)()).count();
        (passed, self.cases.len())
    }

    pub fn run_all_detailed(&self) -> Vec<(&'static str, VariantOutcome)> {
        self.cases
            .iter()
            .map(|c| {
                let run_fn = c.run;
                let outcome = match catch_unwind(AssertUnwindSafe(run_fn)) {
                    Ok(true) => VariantOutcome::Pass,
                    Ok(false) => VariantOutcome::Fail,
                    Err(_) => VariantOutcome::Panic,
                };
                (c.id, outcome)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok_case() -> bool { true }
    fn bad_case() -> bool { false }
    fn panic_case() -> bool { panic!("variant panic") }

    #[test]
    fn variant_suite_runs_and_isolates_panics() {
        let suite = VariantSuite {
            cases: vec![
                VariantCase { id: "V_1", run: ok_case },
                VariantCase { id: "V_2", run: bad_case },
            ],
        };
        assert_eq!(suite.run_all(), (1, 2));

        let detailed_suite = VariantSuite {
            cases: vec![
                VariantCase { id: "V_1", run: ok_case },
                VariantCase { id: "V_2", run: bad_case },
                VariantCase { id: "V_3", run: panic_case },
            ],
        };
        assert_eq!(
            detailed_suite.run_all_detailed(),
            vec![
                ("V_1", VariantOutcome::Pass),
                ("V_2", VariantOutcome::Fail),
                ("V_3", VariantOutcome::Panic),
            ]
        );
    }
}
