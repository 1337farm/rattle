use std::fmt::Debug;

use crate::w5b_i01::Hold;
use crate::w5b_i04::MeterProofReceipt;
use crate::w5b_i06::NullProbe;

fn assert_bounds<T: Debug + Send + Sync>() {}

pub fn verify_static_hygiene() -> bool {
    assert_bounds::<Hold>();
    assert_bounds::<MeterProofReceipt>();
    assert_bounds::<NullProbe>();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_static_hygiene() {
        assert!(verify_static_hygiene());
    }
}
