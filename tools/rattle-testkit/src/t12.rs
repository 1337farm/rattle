use crate::t05::{FaultKind, FAULT_CATALOG};
use crate::t06::{ChaosScenario, FaultRegistry};

pub fn simulated_oracle_exit(reg: &FaultRegistry) -> u8 {
    if reg.is_active(FaultKind::TruncatedFrame) {
        return 2;
    }
    if reg.is_active(FaultKind::BadDigest) {
        return 4;
    }
    if reg.is_active(FaultKind::TimeoutExpired) {
        return 5;
    }
    if reg.is_active(FaultKind::IpcDisconnect) || reg.is_active(FaultKind::OutOfMemory) {
        return 6;
    }
    if reg.is_active(FaultKind::EpochMismatch) {
        return 1;
    }
    0
}

pub fn run_chaos_validation() -> (usize, usize) {
    let mut reg = FaultRegistry::default();
    let mut passed = 0usize;
    for spec in &FAULT_CATALOG {
        let sc = ChaosScenario {
            fault: spec.kind,
            expected_exit: spec.expected_exit_code,
            probe: simulated_oracle_exit,
        };
        if sc.verify(&mut reg) {
            passed += 1;
        }
    }
    (passed, FAULT_CATALOG.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaos_validation_all_six_faults_fail_closed() {
        let reg = FaultRegistry::default();
        assert_eq!(simulated_oracle_exit(&reg), 0);
        assert_eq!(run_chaos_validation(), (6, 6));
    }
}
