//! Exhaustive read, table, and ordering validity on cache reuse (`WP-5a`, Verifier Invariant 2).

/// Whether a cached artifact's read section is complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadsSection {
    Complete,
    Truncated,
}

/// Definition body visibility for stale-read checking (`Withheld` is treated as missing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefBody {
    Present(u64),
    Withheld,
}

/// Kind of read recorded during elaboration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReadKind {
    Scope,
    Iface,
    Body,
    Named,
    RestsOn,
    Standing,
}

/// Single recorded read entry.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RecordedRead {
    pub name: String,
    pub kind: ReadKind,
    pub digest: u64,
}

/// Cached module artifact header validated before reuse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactHeader {
    pub kernel_id: String,
    pub source_hash: u64,
    pub tables_hold: bool,
    pub reads_section: ReadsSection,
    pub order_holds: bool,
    pub reads: Vec<RecordedRead>,
}

/// Result of header reuse validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReuseInvalidation {
    KernelMismatch,
    SourceMismatch,
    TablesBroken,
    IncompleteReads,
    OrderBroken,
    StaleRead(String),
}

impl ArtifactHeader {
    /// Return the first stale read name, treating `DefBody::Withheld` as missing (`None`)
    /// and delegating `Named`/`RestsOn` checks to the caller predicate.
    pub fn first_stale_read<F>(&self, mut lookup: F) -> Option<&str>
    where
        F: FnMut(&str, ReadKind) -> DefBody,
    {
        for read in &self.reads {
            match lookup(&read.name, read.kind) {
                DefBody::Withheld => return Some(read.name.as_str()),
                DefBody::Present(cur) if cur != read.digest => return Some(read.name.as_str()),
                DefBody::Present(_) => {}
            }
        }
        None
    }

    /// Exhaustive `Header::valid_for` reuse check.
    pub fn valid_for<F>(
        &self,
        expected_kernel: &str,
        expected_source_hash: u64,
        lookup: F,
    ) -> Result<(), ReuseInvalidation>
    where
        F: FnMut(&str, ReadKind) -> DefBody,
    {
        if self.kernel_id != expected_kernel {
            return Err(ReuseInvalidation::KernelMismatch);
        }
        if self.source_hash != expected_source_hash {
            return Err(ReuseInvalidation::SourceMismatch);
        }
        if !self.tables_hold {
            return Err(ReuseInvalidation::TablesBroken);
        }
        if self.reads_section != ReadsSection::Complete {
            return Err(ReuseInvalidation::IncompleteReads);
        }
        if !self.order_holds {
            return Err(ReuseInvalidation::OrderBroken);
        }
        if let Some(stale) = self.first_stale_read(lookup) {
            return Err(ReuseInvalidation::StaleRead(stale.to_string()));
        }
        Ok(())
    }
}
