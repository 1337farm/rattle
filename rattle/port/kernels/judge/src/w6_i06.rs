//! W6-I06: Pure-std lazy thunk specialization, binding capture check, and unroll gating.

use crate::w6_i05::{Lowered, Op, Reg};
use crate::w6_i15::WordsHasher;

pub const JUDGE_SLICE_ID: &str = "W6-I06";

/// Maximum body size eligible for automatic lazy-thunk unrolling.
pub const MAX_UNROLL_NODES: u32 = 32;

/// Classification of a lazy evaluation node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Is {
    Lazy,
    Quotient,
    Head,
    Literal,
}

/// Binding mode captured by a lazy thunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bind {
    pub slot: Reg,
    pub taken: bool,
    pub kind: Is,
}

/// Specification for emitting a lazy thunk into lowered IR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThunkSpec {
    pub node_id: u32,
    pub kind: Is,
    pub node_count: u32,
    pub binds: Vec<Bind>,
}

/// Verify whether every binding slot in `binds` is marked taken (no uninitialized capture).
#[must_use]
pub fn check_taken(binds: &[Bind]) -> bool {
    binds.iter().all(|b| b.taken)
}

/// Decide whether a thunk should be unrolled inline rather than deferred.
#[must_use]
pub fn should_unroll(spec: &ThunkSpec) -> bool {
    match spec.kind {
        Is::Literal | Is::Head => spec.node_count <= MAX_UNROLL_NODES,
        Is::Lazy => spec.node_count <= 4 && check_taken(&spec.binds),
        Is::Quotient => false,
    }
}

/// Emit a lazy thunk entry into `lowered`, returning `false` if captures are incomplete
/// or lowering fuel is exhausted.
pub fn emit_lazy(lowered: &mut Lowered, spec: &ThunkSpec) -> bool {
    if !check_taken(&spec.binds) {
        return false;
    }
    let Some(dst) = lowered.alloc_slot() else {
        return false;
    };
    if should_unroll(spec) {
        lowered.lower(
            Op::Const {
                dst,
                slot: spec.node_id,
            },
            spec.node_id,
        )
    } else {
        lowered.lower(
            Op::Tree {
                node: spec.node_id,
            },
            spec.node_id,
        )
    }
}

pub fn verify_judge_slice_06() -> bool {
    let binds_ok = [Bind {
        slot: 0,
        taken: true,
        kind: Is::Lazy,
    }];
    let binds_bad = [Bind {
        slot: 0,
        taken: false,
        kind: Is::Lazy,
    }];
    let spec_unroll = ThunkSpec {
        node_id: 7,
        kind: Is::Literal,
        node_count: 2,
        binds: binds_ok.to_vec(),
    };
    let spec_quot = ThunkSpec {
        node_id: 8,
        kind: Is::Quotient,
        node_count: 1,
        binds: binds_ok.to_vec(),
    };
    let spec_bad = ThunkSpec {
        node_id: 9,
        kind: Is::Lazy,
        node_count: 1,
        binds: binds_bad.to_vec(),
    };
    let mut lowered = Lowered::new(crate::w6_i05::Entry::Thunk);
    let ok = check_taken(&binds_ok)
        && !check_taken(&binds_bad)
        && should_unroll(&spec_unroll)
        && !should_unroll(&spec_quot)
        && emit_lazy(&mut lowered, &spec_unroll)
        && !emit_lazy(&mut lowered, &spec_bad);
    let mut h = WordsHasher::new(0x5750_364A);
    h.mix(6u64);
    h.mix(u64::from(ok));
    ok && h.finish() != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_judge_slice_06() {
        assert_eq!(JUDGE_SLICE_ID, "W6-I06");
        assert!(verify_judge_slice_06());
    }
}
