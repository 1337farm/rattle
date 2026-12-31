//! W3-I16: Structured failure diagnostics (zero output on success; deterministic codes on failure).
use crate::w3_i01::AppendVecError;
use crate::w3_i02::IndexError;
use crate::w3_i15::StorageError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailureDiagnostic {
    pub code: &'static str,
    pub detail: String,
}

pub fn diagnose_storage_error(err: &StorageError) -> FailureDiagnostic {
    match err {
        StorageError::AppendVec(AppendVecError::ZeroChunkLen) => FailureDiagnostic {
            code: "AV-E001",
            detail: err.to_string(),
        },
        StorageError::AppendVec(AppendVecError::ZeroSpineLen) => FailureDiagnostic {
            code: "AV-E002",
            detail: err.to_string(),
        },
        StorageError::AppendVec(AppendVecError::CapacityOverflow) => FailureDiagnostic {
            code: "AV-E003",
            detail: err.to_string(),
        },
        StorageError::AppendVec(AppendVecError::CapacityExhausted { .. }) => FailureDiagnostic {
            code: "AV-E004",
            detail: err.to_string(),
        },
        StorageError::AppendVec(AppendVecError::LockPoisoned) => FailureDiagnostic {
            code: "AV-E005",
            detail: err.to_string(),
        },
        StorageError::AppendVec(AppendVecError::ChunkAlreadySealed { .. }) => FailureDiagnostic {
            code: "AV-E006",
            detail: err.to_string(),
        },
        StorageError::Index(IndexError::ZeroCapacity) => FailureDiagnostic {
            code: "IX-E001",
            detail: err.to_string(),
        },
        StorageError::Index(IndexError::IdOutOfRange { .. }) => FailureDiagnostic {
            code: "IX-E002",
            detail: err.to_string(),
        },
        StorageError::Index(IndexError::TableFull { .. }) => FailureDiagnostic {
            code: "IX-E003",
            detail: err.to_string(),
        },
    }
}
