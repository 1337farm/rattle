//! W6-I13: Pure-std forcing mode, head-form inspection, and bounded trial evaluation.

use crate::w6_i12::Val;
use crate::w6_i15::WordsHasher;
use crate::w6_i20::{JudgeStop, Limit, Meter};

pub const JUDGE_SLICE_ID: &str = "W6-I13";

/// Maximum number of forced unfoldings permitted per top-level query.
pub const UNROLLED: u64 = 1 << 17;

/// Default work cap for speculative trial evaluation.
pub const TRIAL_WORK: u64 = 1 << 13;

/// Evaluation strategy when forcing a value toward weak-head normal form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForceMode {
    /// Unfold definitions and apply reductions eagerly.
    Eager,
    /// Preserve folded head forms unless explicitly eliminated.
    Folded,
}

/// Extracted head identifier of a forced value, if recognizable as a canonical or neutral head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadTag {
    Type,
    Pi,
    Lam,
    NatTy,
    NatLit,
    EmptyTy,
    RecTy,
    RecVal,
    Sub,
    InS,
    OutS,
    Neutral,
}

/// Inspect whether a value is already in canonical head form without further unfolding.
#[must_use]
pub fn is_head_form(val: &Val) -> bool {
    matches!(
        val,
        Val::Type(..)
            | Val::Pi(..)
            | Val::Lam(..)
            | Val::NatTy
            | Val::NatLit(..)
            | Val::BigNatLit(..)
            | Val::EmptyTy
            | Val::RecTy(..)
            | Val::RecVal(..)
            | Val::Sub(..)
            | Val::InS(..)
    )
}

/// Return the structural head tag of a value.
#[must_use]
pub fn head_tm(val: &Val) -> HeadTag {
    match val {
        Val::Type(..) => HeadTag::Type,
        Val::Pi(..) => HeadTag::Pi,
        Val::Lam(..) => HeadTag::Lam,
        Val::NatTy => HeadTag::NatTy,
        Val::NatLit(..) | Val::BigNatLit(..) => HeadTag::NatLit,
        Val::EmptyTy => HeadTag::EmptyTy,
        Val::RecTy(..) => HeadTag::RecTy,
        Val::RecVal(..) => HeadTag::RecVal,
        Val::Sub(..) => HeadTag::Sub,
        Val::InS(..) => HeadTag::InS,
        Val::NeutralOutS(..) => HeadTag::OutS,
        Val::NeutralVar(..)
        | Val::NeutralApp(..)
        | Val::NeutralProj(..)
        | Val::NeutralNatBin(..) => HeadTag::Neutral,
    }
}

/// Force a value under the given `ForceMode`, metering depth and work.
///
/// Unwraps `Val::NeutralOutS` only when the inner value is `Val::InS`, leaving genuinely
/// neutral eliminations intact.
pub fn force_val(val: &Val, mode: ForceMode, meter: &mut Meter) -> Result<Val, JudgeStop> {
    meter.enter_depth()?;
    let res = force_val_inner(val, mode, meter, 0);
    meter.exit_depth();
    res
}

fn force_val_inner(
    val: &Val,
    mode: ForceMode,
    meter: &mut Meter,
    unfolds: u64,
) -> Result<Val, JudgeStop> {
    if unfolds > UNROLLED {
        return Err(JudgeStop::Limit(Limit::Steps));
    }
    meter.tick(1)?;
    match val {
        Val::NeutralOutS(inner) if mode == ForceMode::Eager => {
            if let Val::InS(payload) = inner.as_ref() {
                force_val_inner(payload, mode, meter, unfolds.saturating_add(1))
            } else {
                Ok(val.clone())
            }
        }
        _ => Ok(val.clone()),
    }
}

/// Run a speculative evaluation closure under a bounded trial meter.
///
/// Returns `Ok(None)` **only** when the trial hits `JudgeStop::Limit(Limit::Steps)`.
/// All other stops (such as `Limit::Stack` or `Refusal(_)`) propagate unchanged.
pub fn try_eval<T, F>(meter: &mut Meter, work_cap: u64, f: F) -> Result<Option<T>, JudgeStop>
where
    F: FnOnce(&mut Meter) -> Result<T, JudgeStop>,
{
    let cap = work_cap.min(TRIAL_WORK);
    let mut trial = Meter::new(cap, 64);
    meter.with_trial(|outer| {
        outer.tick(1)?;
        match f(&mut trial) {
            Ok(v) => {
                outer.tick(trial.spent())?;
                Ok(Some(v))
            }
            Err(JudgeStop::Limit(Limit::Steps)) => Ok(None),
            Err(other) => Err(other),
        }
    })
}

pub fn verify_judge_slice_13() -> bool {
    let mut meter = Meter::new(128, 32);
    let nat_ok = is_head_form(&Val::NatTy) && head_tm(&Val::NatTy) == HeadTag::NatTy;
    let out_ins = Val::NeutralOutS(Box::new(Val::InS(Box::new(Val::NatLit(0)))));
    let eager_ok = matches!(
        force_val(&out_ins, ForceMode::Eager, &mut meter),
        Ok(Val::NatLit(0))
    );
    let folded_ok = matches!(
        force_val(&out_ins, ForceMode::Folded, &mut meter),
        Ok(Val::NeutralOutS(..))
    );
    let trial_ok = matches!(
        try_eval(&mut meter, 16, |m| {
            m.tick(10_000)?;
            Ok(())
        }),
        Ok(None)
    );
    let mut h = WordsHasher::new(0x5750_364A);
    h.mix(13u64);
    h.mix(u64::from(nat_ok && eager_ok && folded_ok && trial_ok));
    nat_ok && eager_ok && folded_ok && trial_ok && h.finish() != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_judge_slice_13() {
        assert_eq!(JUDGE_SLICE_ID, "W6-I13");
        assert!(verify_judge_slice_13());
    }

    #[test]
    fn try_eval_propagates_non_step_errors() {
        let mut meter = Meter::new(128, 32);
        let err = try_eval::<(), _>(&mut meter, 32, |_| Err(JudgeStop::Limit(Limit::Stack)));
        assert_eq!(err, Err(JudgeStop::Limit(Limit::Stack)));
    }
}
