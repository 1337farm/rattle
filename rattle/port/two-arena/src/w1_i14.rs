use crate::w1_i13::ArenaError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArenaStats {
    pub published_entries: usize,
    pub total_bytes: usize,
    pub chunk_count: usize,
    pub dedup_hits: u64,
    pub promotions: u64,
    pub table_capacity: usize,
}

/// Formats structured key-value diagnostics for failure paths only (never emitted on success).
pub fn format_failure_diagnostic(error: &ArenaError, stats: Option<&ArenaStats>) -> String {
    match stats {
        Some(s) => format!(
            "error={} published={} bytes={} chunks={} dedup_hits={} promotions={}",
            error, s.published_entries, s.total_bytes, s.chunk_count, s.dedup_hits, s.promotions
        ),
        None => format!("error={error}"),
    }
}
