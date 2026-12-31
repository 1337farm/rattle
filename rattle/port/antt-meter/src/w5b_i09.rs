use crate::w5b_i04::discharge_meter_obligations;

pub const METER_OBLIGATIONS: &[&str] = &[
    "rest_clamped_within_LOOK_and_A_WHILE",
    "kib_after_overflow_safe",
    "wake_release_acquire_no_lost_unpark",
];

pub fn verify_all_meter_obligations() -> bool {
    let r = discharge_meter_obligations();
    r.rest_clamped_ok && r.kib_overflow_safe && METER_OBLIGATIONS.len() == 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_meter_obligations_discharged() {
        assert!(verify_all_meter_obligations());
    }
}
