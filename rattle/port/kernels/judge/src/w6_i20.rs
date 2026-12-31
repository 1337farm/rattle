//! W6-I20: Pure-std `Meter`, `Limit`, `No`, and `JudgeStop` (deterministic gas + portable depth counter).

use std::fmt;

pub const A_STEP: u64 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    Steps,
    Stack,
    Ids,
    Memory,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum No {
    TypeMismatch,
    LevelTooLarge,
    InvalidRecordType,
    BoundaryMismatch,
    ExtBoundaryScope,
    NotKan,
    UnboundVariable,
    AuditViolation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JudgeStop {
    Refusal(No),
    Limit(Limit),
}

impl fmt::Display for JudgeStop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refusal(no) => write!(f, "judge refusal: {no:?}"),
            Self::Limit(lim) => write!(f, "judge limit exceeded: {lim:?}"),
        }
    }
}

impl std::error::Error for JudgeStop {}

#[derive(Debug, Clone)]
pub struct Meter {
    budget: u64,
    spent: u64,
    depth: u32,
    max_depth: u32,
    active_trials: u32,
}

impl Meter {
    pub const fn new(wire_steps: u64, max_depth: u32) -> Self {
        Self {
            budget: wire_steps.saturating_mul(A_STEP),
            spent: 0,
            depth: 0,
            max_depth,
            active_trials: 0,
        }
    }

    #[inline]
    pub fn tick(&mut self, units: u64) -> Result<(), JudgeStop> {
        self.spent = self.spent.saturating_add(units);
        if self.spent > self.budget {
            return Err(JudgeStop::Limit(Limit::Steps));
        }
        Ok(())
    }

    #[inline]
    pub fn rent(&mut self, words: usize) -> Result<(), JudgeStop> {
        // Charge at least 1 unit per allocation so tiny allocations cannot bypass Steps.
        let cost = ((words as u64 / 4) * 3).max(1);
        self.tick(cost)
    }

    #[inline]
    pub fn enter_depth(&mut self) -> Result<(), JudgeStop> {
        self.depth = self.depth.saturating_add(1);
        if self.depth > self.max_depth {
            self.depth = self.depth.saturating_sub(1);
            return Err(JudgeStop::Limit(Limit::Stack));
        }
        Ok(())
    }

    #[inline]
    pub fn exit_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    pub fn with_trial<T, F>(&mut self, f: F) -> Result<T, JudgeStop>
    where
        F: FnOnce(&mut Self) -> Result<T, JudgeStop>,
    {
        self.active_trials = self.active_trials.saturating_add(1);
        let res = f(self);
        self.active_trials = self.active_trials.saturating_sub(1);
        res
    }

    #[inline]
    pub const fn spent(&self) -> u64 {
        self.spent
    }

    #[inline]
    pub const fn active_trials(&self) -> u32 {
        self.active_trials
    }
}
