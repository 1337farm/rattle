use std::collections::VecDeque;

use crate::w2_i04::Verdict;
use crate::w2_i06::ErrorCode;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub request_id: String,
    pub verdict: Verdict,
    pub error_code: Option<ErrorCode>,
}

/// Bounded in-memory audit ring (zero stdout/stderr output on exit `0`).
#[derive(Debug)]
pub struct AuditTrail {
    entries: VecDeque<AuditEntry>,
    capacity: usize,
}

impl AuditTrail {
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(capacity.min(1024)),
            capacity,
        }
    }

    pub fn record(&mut self, entry: AuditEntry) {
        if self.capacity == 0 {
            return;
        }
        if self.entries.len() >= self.capacity {
            let _ = self.entries.pop_front();
        }
        self.entries.push_back(entry);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn last(&self) -> Option<&AuditEntry> {
        self.entries.back()
    }
}
