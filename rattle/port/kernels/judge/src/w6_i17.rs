//! W6-I17: Pure-std Kan operations (`coe`/`hcom`) rule table and type-directed rule selection.

use crate::w6_i12::Val;
use crate::w6_i15::WordsHasher;
use crate::w6_i20::{JudgeStop, Meter, No};

pub const JUDGE_SLICE_ID: &str = "W6-I17";

/// Primitive Kan operation kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prim {
    Coe,
    Hcom,
}

/// Complete 23-variant Kan reduction rule table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rule {
    CoePi,
    CoeSigma,
    CoeSum,
    CoeSub,
    CoePath,
    CoeNat,
    CoeCircle,
    CoeUniv,
    CoeRecord,
    CoeData,
    CoeGlue,
    CoeConst,
    HcomPi,
    HcomSigma,
    HcomSum,
    HcomSub,
    HcomPath,
    HcomNat,
    HcomCircle,
    HcomUniv,
    HcomRecord,
    HcomData,
    HcomGlue,
}

impl Rule {
    /// All 23 Kan reduction rules in canonical order.
    pub const ALL: [Rule; 23] = [
        Self::CoePi,
        Self::CoeSigma,
        Self::CoeSum,
        Self::CoeSub,
        Self::CoePath,
        Self::CoeNat,
        Self::CoeCircle,
        Self::CoeUniv,
        Self::CoeRecord,
        Self::CoeData,
        Self::CoeGlue,
        Self::CoeConst,
        Self::HcomPi,
        Self::HcomSigma,
        Self::HcomSum,
        Self::HcomSub,
        Self::HcomPath,
        Self::HcomNat,
        Self::HcomCircle,
        Self::HcomUniv,
        Self::HcomRecord,
        Self::HcomData,
        Self::HcomGlue,
    ];

    /// Primitive operation associated with this rule.
    #[must_use]
    pub const fn prim(self) -> Prim {
        match self {
            Self::CoePi
            | Self::CoeSigma
            | Self::CoeSum
            | Self::CoeSub
            | Self::CoePath
            | Self::CoeNat
            | Self::CoeCircle
            | Self::CoeUniv
            | Self::CoeRecord
            | Self::CoeData
            | Self::CoeGlue
            | Self::CoeConst => Prim::Coe,
            Self::HcomPi
            | Self::HcomSigma
            | Self::HcomSum
            | Self::HcomSub
            | Self::HcomPath
            | Self::HcomNat
            | Self::HcomCircle
            | Self::HcomUniv
            | Self::HcomRecord
            | Self::HcomData
            | Self::HcomGlue => Prim::Hcom,
        }
    }
}

/// Select the coercion (`coe`) rule for a type value, charging 1 meter tick.
/// Returns `No::NotKan` when the value is not a recognized type former.
pub fn select_coe_rule(ty: &Val, meter: &mut Meter) -> Result<Rule, JudgeStop> {
    meter.tick(1)?;
    match ty {
        Val::Pi(..) => Ok(Rule::CoePi),
        Val::Sub(..) => Ok(Rule::CoeSub),
        Val::NatTy => Ok(Rule::CoeNat),
        Val::RecTy(..) => Ok(Rule::CoeRecord),
        Val::Type(..) => Ok(Rule::CoeUniv),
        _ => Err(JudgeStop::Refusal(No::NotKan)),
    }
}

/// Select the homogeneous composition (`hcom`) rule for a type value, charging 1 meter tick.
/// Returns `No::NotKan` when the value is not a recognized type former.
pub fn select_hcom_rule(ty: &Val, meter: &mut Meter) -> Result<Rule, JudgeStop> {
    meter.tick(1)?;
    match ty {
        Val::Pi(..) => Ok(Rule::HcomPi),
        Val::Sub(..) => Ok(Rule::HcomSub),
        Val::NatTy => Ok(Rule::HcomNat),
        Val::RecTy(..) => Ok(Rule::HcomRecord),
        Val::Type(..) => Ok(Rule::HcomUniv),
        _ => Err(JudgeStop::Refusal(No::NotKan)),
    }
}

pub fn verify_judge_slice_17() -> bool {
    let mut meter = Meter::new(32, 16);
    let count_ok = Rule::ALL.len() == 23;
    let coe_ok = matches!(select_coe_rule(&Val::NatTy, &mut meter), Ok(Rule::CoeNat));
    let hcom_ok = matches!(select_hcom_rule(&Val::NatTy, &mut meter), Ok(Rule::HcomNat));
    let non_kan_ok = matches!(
        select_coe_rule(&Val::NatLit(0), &mut meter),
        Err(JudgeStop::Refusal(No::NotKan))
    );
    let prim_ok = Rule::CoePi.prim() == Prim::Coe && Rule::HcomPi.prim() == Prim::Hcom;
    let mut h = WordsHasher::new(0x5750_364A);
    h.mix(17u64);
    h.mix(u64::from(
        count_ok && coe_ok && hcom_ok && non_kan_ok && prim_ok,
    ));
    count_ok && coe_ok && hcom_ok && non_kan_ok && prim_ok && h.finish() != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_judge_slice_17() {
        assert_eq!(JUDGE_SLICE_ID, "W6-I17");
        assert!(verify_judge_slice_17());
    }
}
