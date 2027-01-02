//! W6-I09: Cubical interval dimensions, cofibrations, and face selection
//! (pure-`std` implementation corresponding to `antt/kernels/judge/src/cube.rs`).

use crate::w6_i12::{EvalEngine, Val};
use crate::w6_i15::{TermArena, Tm};
use crate::w6_i20::{JudgeStop, Meter};

pub const JUDGE_SLICE_ID: &str = "W6-I09";
pub const FIELDS: u32 = u32::MAX - 1;
pub const INDICES: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dim {
    Zero,
    One,
    Var(u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Cof {
    Top,
    Bot,
    Eq(Dim, Dim),
    Sym(u32),
    And(Box<Cof>, Box<Cof>),
    Or(Box<Cof>, Box<Cof>),
}

pub fn eval_cof(cof: &Cof, held: &[u32], meter: &mut Meter) -> Result<Cof, JudgeStop> {
    meter.tick(1)?;
    Ok(match cof {
        Cof::Top => Cof::Top,
        Cof::Bot => Cof::Bot,
        Cof::Eq(a, b) => match (a, b) {
            (x, y) if x == y => Cof::Top,
            (Dim::Zero, Dim::One) | (Dim::One, Dim::Zero) => Cof::Bot,
            _ => Cof::Eq(*a, *b),
        },
        Cof::Sym(p) => {
            if held.contains(p) {
                Cof::Top
            } else {
                Cof::Sym(*p)
            }
        }
        Cof::And(l, r) => {
            let lv = eval_cof(l, held, meter)?;
            if lv == Cof::Bot {
                return Ok(Cof::Bot);
            }
            let rv = eval_cof(r, held, meter)?;
            match (lv, rv) {
                (Cof::Bot, _) | (_, Cof::Bot) => Cof::Bot,
                (Cof::Top, x) | (x, Cof::Top) => x,
                (x, y) => Cof::And(Box::new(x), Box::new(y)),
            }
        }
        Cof::Or(l, r) => {
            let lv = eval_cof(l, held, meter)?;
            if lv == Cof::Top {
                return Ok(Cof::Top);
            }
            let rv = eval_cof(r, held, meter)?;
            match (lv, rv) {
                (Cof::Top, _) | (_, Cof::Top) => Cof::Top,
                (Cof::Bot, x) | (x, Cof::Bot) => x,
                (x, y) => Cof::Or(Box::new(x), Box::new(y)),
            }
        }
    })
}

pub fn cof_holds(cof: &Cof, held: &[u32], meter: &mut Meter) -> Result<bool, JudgeStop> {
    Ok(eval_cof(cof, held, meter)? == Cof::Top)
}

pub fn first_face(
    faces: &[(Cof, Tm)],
    held: &[u32],
    meter: &mut Meter,
) -> Result<Option<Tm>, JudgeStop> {
    for (cof, body) in faces {
        if cof_holds(cof, held, meter)? {
            return Ok(Some(*body));
        }
    }
    Ok(None)
}

pub fn eval_sub_out(
    arena: &TermArena,
    eval: &mut EvalEngine,
    env: &[Val],
    tm: Tm,
    meter: &mut Meter,
) -> Result<Val, JudgeStop> {
    match eval.eval(arena, env, tm, meter)? {
        Val::InS(inner) => Ok(*inner),
        other => Ok(Val::NeutralOutS(Box::new(other))),
    }
}

pub fn verify_judge_slice_09() -> bool {
    let mut m = Meter::new(100, 16);
    let faces = [
        (Cof::Eq(Dim::Zero, Dim::One), Tm(1)),
        (Cof::And(Box::new(Cof::Top), Box::new(Cof::Eq(Dim::Zero, Dim::Zero))), Tm(2)),
    ];
    matches!(first_face(&faces, &[], &mut m), Ok(Some(Tm(2))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_judge_slice_09() {
        assert!(verify_judge_slice_09());
        let mut m = Meter::new(100, 16);
        let none_faces = [(Cof::Eq(Dim::Zero, Dim::One), Tm(1)), (Cof::Sym(9), Tm(2))];
        assert_eq!(first_face(&none_faces, &[], &mut m).expect("eval"), None);
        assert_eq!(first_face(&none_faces, &[9], &mut m).expect("eval"), Some(Tm(2)));
    }
}
