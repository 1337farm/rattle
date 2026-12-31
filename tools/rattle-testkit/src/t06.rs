use std::collections::BTreeMap;
use std::fmt;

use crate::t05::FaultKind;

#[derive(Debug, Default)]
pub struct FaultRegistry {
    active: BTreeMap<FaultKind, bool>,
    counts: BTreeMap<FaultKind, usize>,
}

impl FaultRegistry {
    pub fn inject(&mut self, fault: FaultKind) {
        self.active.insert(fault, true);
        let c = self.counts.entry(fault).or_insert(0);
        *c = c.saturating_add(1);
    }

    pub fn clear(&mut self, fault: FaultKind) {
        self.active.insert(fault, false);
    }

    pub fn is_active(&self, fault: FaultKind) -> bool {
        self.active.get(&fault).copied().unwrap_or(false)
    }

    pub fn inject_count(&self, fault: FaultKind) -> usize {
        self.counts.get(&fault).copied().unwrap_or(0)
    }

    pub fn active_count(&self) -> usize {
        self.active.values().filter(|&&v| v).count()
    }

    pub fn reset_all(&mut self) {
        self.active.clear();
    }
}

pub struct ChaosScenario {
    pub fault: FaultKind,
    pub expected_exit: u8,
    pub probe: fn(&FaultRegistry) -> u8,
}

impl fmt::Debug for ChaosScenario {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChaosScenario")
            .field("fault", &self.fault)
            .field("expected_exit", &self.expected_exit)
            .finish()
    }
}

impl ChaosScenario {
    pub fn verify(&self, reg: &mut FaultRegistry) -> bool {
        reg.inject(self.fault);
        let got = (self.probe)(reg);
        reg.clear(self.fault);
        got == self.expected_exit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probe_timeout(reg: &FaultRegistry) -> u8 {
        if reg.is_active(FaultKind::TimeoutExpired) { 5 } else { 0 }
    }

    #[test]
    fn fault_registry_lifecycle_and_scenario() {
        let mut reg = FaultRegistry::default();
        assert!(!reg.is_active(FaultKind::BadDigest));
        assert_eq!(reg.active_count(), 0);

        reg.inject(FaultKind::BadDigest);
        reg.inject(FaultKind::BadDigest);
        assert!(reg.is_active(FaultKind::BadDigest));
        assert_eq!(reg.inject_count(FaultKind::BadDigest), 2);
        assert_eq!(reg.active_count(), 1);

        reg.reset_all();
        assert_eq!(reg.active_count(), 0);

        let sc = ChaosScenario {
            fault: FaultKind::TimeoutExpired,
            expected_exit: 5,
            probe: probe_timeout,
        };
        assert!(sc.verify(&mut reg));
        assert!(!reg.is_active(FaultKind::TimeoutExpired));
        assert!(format!("{:?}", sc).contains("TimeoutExpired"));
    }
}
