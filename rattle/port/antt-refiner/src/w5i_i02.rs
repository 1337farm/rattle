//! Speculative `Trial` rollback, deterministic staged constraint queue, bounded levels, and fail-closed audit (`WP-5i`, Verifier Invariants 3, 4, 5).

use std::collections::BTreeMap;

/// Staged solver phases in strict transition order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Stage {
    Walk = 0,
    Horizon = 1,
    One = 2,
    Invert = 3,
    Last = 4,
}

/// Enum-dispatched deferred constraint job (Candidate B).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Job {
    pub job_id: u32,
    pub posted: u32,
    pub stage: Stage,
    pub lhs: u32,
    pub rhs: u32,
}

/// Snapshot mark for speculative `Trial` rollback (Verifier Invariant 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrialMark {
    pub blanks_frozen: usize,
    pub levels_frozen: usize,
    pub jobs_len: usize,
    pub woken_len: usize,
    pub woken_terms_len: usize,
    pub failed_len: usize,
    pub told_len: usize,
    pub left_apart_len: usize,
    pub met_len: usize,
}

/// Refiner engine state supporting exact rollback and deterministic scheduling.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RefinerState {
    pub blanks: Vec<u32>,
    pub levels: Vec<u32>,
    pub jobs: Vec<Job>,
    pub woken: Vec<u32>,
    pub woken_terms: Vec<u32>,
    pub failed: Vec<u32>,
    pub told: Vec<u32>,
    pub left_apart: Vec<(u32, u32)>,
    pub met: Vec<(u32, u32)>,
    pub met_set: BTreeMap<(u32, u32), bool>,
}

impl RefinerState {
    /// Start a speculative trial and capture exact truncation marks.
    pub fn begin_trial(&self) -> TrialMark {
        TrialMark {
            blanks_frozen: self.blanks.len(),
            levels_frozen: self.levels.len(),
            jobs_len: self.jobs.len(),
            woken_len: self.woken.len(),
            woken_terms_len: self.woken_terms.len(),
            failed_len: self.failed.len(),
            told_len: self.told.len(),
            left_apart_len: self.left_apart.len(),
            met_len: self.met.len(),
        }
    }

    /// Record a met pair.
    pub fn record_met(&mut self, a: u32, b: u32) {
        if !self.met_set.contains_key(&(a, b)) {
            self.met.push((a, b));
            self.met_set.insert((a, b), true);
        }
    }

    /// Completely roll back all state mutated since `begin_trial` (Verifier Invariant 3).
    pub fn drop_trial(&mut self, mark: TrialMark) {
        self.blanks.truncate(mark.blanks_frozen);
        self.levels.truncate(mark.levels_frozen);
        self.jobs.truncate(mark.jobs_len);
        self.woken.truncate(mark.woken_len);
        self.woken_terms.truncate(mark.woken_terms_len);
        self.failed.truncate(mark.failed_len);
        self.told.truncate(mark.told_len);
        self.left_apart.truncate(mark.left_apart_len);
        for pair in self.met.drain(mark.met_len..) {
            self.met_set.remove(&pair);
        }
    }

    /// Return eligible jobs up to `max_stage` strictly sorted by `(stage, posted, job_id)` (Verifier Invariant 4).
    pub fn jobs_under(&self, max_stage: Stage) -> Vec<Job> {
        let mut eligible: Vec<Job> = self
            .jobs
            .iter()
            .copied()
            .filter(|j| j.stage <= max_stage)
            .collect();
        eligible.sort_by_key(|j| (j.stage, j.posted, j.job_id));
        eligible
    }
}

/// Level constraint `lhs + delta == rhs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelEq {
    pub lhs: u32,
    pub rhs: u32,
    pub delta: i32,
}

/// Level solver error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelError {
    Unsatisfiable,
    FrozenBlank(u32),
}

/// Order-independent bounded level solver (Verifier Invariant 4).
pub fn solve_levels(
    mut eqs: Vec<LevelEq>,
    frozen_limit: u32,
) -> Result<BTreeMap<u32, i32>, LevelError> {
    eqs.sort_by_key(|e| (e.lhs, e.rhs, e.delta));
    let mut vals: BTreeMap<u32, i32> = BTreeMap::new();
    for e in &eqs {
        if e.lhs == e.rhs {
            if e.delta != 0 {
                return Err(LevelError::Unsatisfiable);
            }
            continue;
        }
        if e.lhs < frozen_limit && e.rhs < frozen_limit {
            return Err(LevelError::FrozenBlank(e.lhs));
        }
        let target = vals.get(&e.lhs).copied().unwrap_or(0).checked_add(e.delta).ok_or(LevelError::Unsatisfiable)?;
        if let Some(&prev) = vals.get(&e.rhs) {
            if prev != target {
                return Err(LevelError::Unsatisfiable);
            }
        } else {
            if e.rhs < frozen_limit {
                return Err(LevelError::FrozenBlank(e.rhs));
            }
            vals.entry(e.lhs).or_insert(0);
            vals.insert(e.rhs, target);
        }
    }
    Ok(vals)
}

/// Kernel answer for closed-pair comparison audit (Verifier Invariant 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KernelAnswer {
    Yes,
    Differ,
    NoAllowed,
    NoHard,
}

/// Audit verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditVerdict {
    Ok(Option<bool>),
    FailTheAudit,
    RefuseLeftApart,
}

/// Fail-closed audit comparison & admission gate (Verifier Invariant 5).
pub fn audit_comparison(
    local_eq: bool,
    reads_empty_types: bool,
    kernel: KernelAnswer,
) -> AuditVerdict {
    if reads_empty_types && kernel == KernelAnswer::Yes {
        return AuditVerdict::Ok(None);
    }
    match (local_eq, kernel) {
        (false, KernelAnswer::Yes) => AuditVerdict::FailTheAudit,
        (true, KernelAnswer::Differ) => AuditVerdict::FailTheAudit,
        (true, KernelAnswer::NoHard) => AuditVerdict::FailTheAudit,
        (true, KernelAnswer::Yes) => AuditVerdict::Ok(Some(true)),
        (false, KernelAnswer::Differ) => AuditVerdict::Ok(Some(false)),
        (_, KernelAnswer::NoAllowed) => AuditVerdict::Ok(None),
        (false, KernelAnswer::NoHard) => AuditVerdict::Ok(Some(false)),
    }
}

/// Admission gate refusing whenever `whole && stop.is_none() && !left_apart.is_empty()` (Verifier Invariant 5).
pub fn check_admission(whole: bool, stopped: bool, left_apart: &[(u32, u32)]) -> AuditVerdict {
    if whole && !stopped && !left_apart.is_empty() {
        AuditVerdict::RefuseLeftApart
    } else {
        AuditVerdict::Ok(Some(true))
    }
}
