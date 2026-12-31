//! Part index sentinel bounds, sorted-table verification, and commutative cluster join (`WP-5g`, Verifier Invariants 3 & 4).

use std::collections::BTreeMap;

/// Part index validation error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartIndexError {
    EmptyBegins,
    SentinelMismatch,
    NonMonotonicBegins,
    UnsortedNames,
    UnsortedList,
    ConflictingCluster(String),
}

/// Validated part index with sentinel `begins[clusters] == end`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartIndex {
    pub begins: Vec<u32>,
    pub end: u32,
    pub names: Vec<String>,
    pub list: Vec<u32>,
}

impl PartIndex {
    /// Construct and validate sentinel bounds, monotonicity, and strict sortedness (Verifier Invariant 3).
    pub fn validate(begins: Vec<u32>, end: u32, names: Vec<String>, list: Vec<u32>) -> Result<Self, PartIndexError> {
        if begins.is_empty() {
            return Err(PartIndexError::EmptyBegins);
        }
        if *begins.last().unwrap_or(&u32::MAX) != end {
            return Err(PartIndexError::SentinelMismatch);
        }
        for w in begins.windows(2) {
            if w[0] > w[1] {
                return Err(PartIndexError::NonMonotonicBegins);
            }
        }
        for w in names.windows(2) {
            if w[0] >= w[1] {
                return Err(PartIndexError::UnsortedNames);
            }
        }
        for w in list.windows(2) {
            if w[0] >= w[1] {
                return Err(PartIndexError::UnsortedList);
            }
        }
        Ok(Self { begins, end, names, list })
    }
}

/// Cluster record for commutative part joins (Verifier Invariant 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cluster {
    pub key: String,
    pub left_out: bool,
    pub needs: Vec<u32>,
    pub outside: Vec<u32>,
    pub items: Vec<u32>,
    pub rows: Vec<u32>,
    pub rests: Vec<u32>,
}

impl Cluster {
    fn body_eq(&self, other: &Self) -> bool {
        self.needs == other.needs
            && self.outside == other.outside
            && self.items == other.items
            && self.rows == other.rows
            && self.rests == other.rests
    }
}

/// Commutatively join two cluster tables (Verifier Invariant 4).
/// Identical keys with differing fields are rejected unless strictly one is `left_out == true`
/// and the other is `left_out == false` (in which case the non-`left_out` copy wins regardless of argument order).
/// Two `left_out == true` copies with differing fields are rejected (never order-dependent).
pub fn join_clusters(
    lhs: &[Cluster],
    rhs: &[Cluster],
) -> Result<BTreeMap<String, Cluster>, PartIndexError> {
    let mut merged: BTreeMap<String, Cluster> = BTreeMap::new();
    for c in lhs.iter().chain(rhs.iter()) {
        if let Some(existing) = merged.get_mut(&c.key) {
            if existing.body_eq(c) {
                existing.left_out = existing.left_out && c.left_out;
            } else if existing.left_out && !c.left_out {
                *existing = c.clone();
            } else if !existing.left_out && c.left_out {
                // Keep existing complete cluster.
            } else {
                return Err(PartIndexError::ConflictingCluster(c.key.clone()));
            }
        } else {
            merged.insert(c.key.clone(), c.clone());
        }
    }
    Ok(merged)
}
