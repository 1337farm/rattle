#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FaultKind {
    IpcDisconnect,
    TimeoutExpired,
    OutOfMemory,
    TruncatedFrame,
    BadDigest,
    EpochMismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaultSpec {
    pub kind: FaultKind,
    pub id: &'static str,
    pub expected_exit_code: u8,
    pub max_retries: u8,
}

pub const ALL_FAULTS: [FaultKind; 6] = [
    FaultKind::IpcDisconnect,
    FaultKind::TimeoutExpired,
    FaultKind::OutOfMemory,
    FaultKind::TruncatedFrame,
    FaultKind::BadDigest,
    FaultKind::EpochMismatch,
];

pub const FAULT_CATALOG: [FaultSpec; 6] = [
    FaultSpec { kind: FaultKind::IpcDisconnect, id: "F_1", expected_exit_code: 6, max_retries: 0 },
    FaultSpec { kind: FaultKind::TimeoutExpired, id: "F_2", expected_exit_code: 5, max_retries: 0 },
    FaultSpec { kind: FaultKind::OutOfMemory, id: "F_3", expected_exit_code: 6, max_retries: 0 },
    FaultSpec { kind: FaultKind::TruncatedFrame, id: "F_4", expected_exit_code: 2, max_retries: 0 },
    FaultSpec { kind: FaultKind::BadDigest, id: "F_5", expected_exit_code: 4, max_retries: 0 },
    FaultSpec { kind: FaultKind::EpochMismatch, id: "F_6", expected_exit_code: 1, max_retries: 0 },
];

pub fn lookup_fault_spec(kind: FaultKind) -> Option<&'static FaultSpec> {
    FAULT_CATALOG.iter().find(|s| s.kind == kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fault_catalog_covers_all_six_kinds() {
        for kind in ALL_FAULTS {
            let spec = lookup_fault_spec(kind);
            assert!(spec.is_some());
            if let Some(s) = spec {
                assert!(s.expected_exit_code >= 1 && s.expected_exit_code <= 6);
                assert_eq!(s.max_retries, 0);
            }
        }
    }
}
