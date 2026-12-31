//! W3-I20: Snapshot/rollback marker (append-only high-water mark verification).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checkpoint {
    pub published_len: usize,
}

impl Checkpoint {
    pub const fn capture(published_len: usize) -> Self {
        Self { published_len }
    }

    pub const fn is_prefix_of(&self, current_len: usize) -> bool {
        self.published_len <= current_len
    }
}
