use crate::w1_i13::ArenaError;
use crate::w1_i20::verify_review_gate;
use crate::w1_i33::check_soundness_obligation;
use crate::w1_i34::check_invariant_obligation;
use crate::w1_i35::check_trap_obligation;

pub fn verify_all_proofs() -> Result<(), ArenaError> {
    verify_review_gate()?;
    check_soundness_obligation()?;
    check_invariant_obligation()?;
    check_trap_obligation()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_antt_proof_obligations_pass() {
        assert!(verify_all_proofs().is_ok());
    }
}
