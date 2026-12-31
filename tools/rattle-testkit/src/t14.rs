use crate::t09::{VariantCase, VariantSuite};
use crate::t10::{advance_epoch, is_valid_ipc_frame_len, MAX_IPC_FRAME_BYTES};
use crate::t12::run_chaos_validation;
use crate::t13::run_mutation_validation;

pub fn build_foundation_variant_suite() -> VariantSuite {
    VariantSuite {
        cases: vec![
            VariantCase {
                id: "V_1_exit_codes_0_to_6",
                run: || run_chaos_validation() == (6, 6),
            },
            VariantCase {
                id: "V_5_epoch_overflow_checked",
                run: || advance_epoch(0) == Some(1) && advance_epoch(u64::MAX).is_none(),
            },
            VariantCase {
                id: "V_6_framing_bounds",
                run: || {
                    !is_valid_ipc_frame_len(0)
                        && is_valid_ipc_frame_len(1)
                        && is_valid_ipc_frame_len(MAX_IPC_FRAME_BYTES)
                        && !is_valid_ipc_frame_len(MAX_IPC_FRAME_BYTES + 1)
                },
            },
            VariantCase {
                id: "V_8_mutation_100pct",
                run: || run_mutation_validation().kill_rate_percent() == 100,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foundation_variant_suite_all_pass() {
        let suite = build_foundation_variant_suite();
        assert_eq!(suite.run_all(), (4, 4));
    }
}
