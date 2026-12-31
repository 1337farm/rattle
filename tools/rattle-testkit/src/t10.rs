use crate::t02::{InvariantId, PropertySuite, PropertyTest};

pub const MAX_IPC_FRAME_BYTES: usize = 16 * 1024 * 1024;

pub fn is_valid_ipc_frame_len(len: usize) -> bool {
    (1..=MAX_IPC_FRAME_BYTES).contains(&len)
}

pub fn advance_epoch(epoch: u64) -> Option<u64> {
    epoch.checked_add(1)
}

pub fn run_property_validation_suite() -> PropertySuite {
    let mut suite = PropertySuite::new();
    let p_frame = PropertyTest {
        name: "I_5_ipc_frame_bounds",
        iterations: 64,
        generator: |i| i + 1,
        check: |len| is_valid_ipc_frame_len(*len),
    };
    suite.record(InvariantId("I_5"), p_frame.run());

    let p_epoch = PropertyTest {
        name: "I_6_epoch_monotonic",
        iterations: 64,
        generator: |i| i as u64,
        check: |e| advance_epoch(*e) == Some(*e + 1),
    };
    suite.record(InvariantId("I_6"), p_epoch.run());
    suite
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn property_validation_suite_all_pass() {
        let suite = run_property_validation_suite();
        assert_eq!(suite.counts(), (2, 2));
        assert!(!is_valid_ipc_frame_len(0));
        assert!(is_valid_ipc_frame_len(MAX_IPC_FRAME_BYTES));
        assert!(!is_valid_ipc_frame_len(MAX_IPC_FRAME_BYTES + 1));
        assert_eq!(advance_epoch(u64::MAX), None);
    }
}
