//! W3-I15: Unified error taxonomy mapping for `AppendVec` and `AtomicIndex`.
use std::fmt;

use crate::w3_i01::AppendVecError;
use crate::w3_i02::IndexError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageError {
    AppendVec(AppendVecError),
    Index(IndexError),
}

impl From<AppendVecError> for StorageError {
    fn from(e: AppendVecError) -> Self {
        Self::AppendVec(e)
    }
}

impl From<IndexError> for StorageError {
    fn from(e: IndexError) -> Self {
        Self::Index(e)
    }
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AppendVec(e) => write!(f, "appendvec error: {e}"),
            Self::Index(e) => write!(f, "index error: {e}"),
        }
    }
}

impl std::error::Error for StorageError {}
