use std::fmt::Debug;

use crate::w5p_i01::WideError;
use crate::w5p_i04::WideProofWitness;

fn assert_bounds<T: Debug + Send + Sync>() {}

pub fn verify_static_hygiene() -> bool {
    assert_bounds::<WideError>();
    assert_bounds::<WideProofWitness>();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_wide_static_hygiene() {
        assert!(verify_static_hygiene());
    }
}
