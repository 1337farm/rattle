//! W3-I10: Acquire load helpers for publication counters.
use crate::w3_i03::Published;

#[inline]
pub fn load_published_acquire(p: &Published) -> usize {
    p.load_acquire()
}

#[inline]
pub fn load_published_relaxed(p: &Published) -> usize {
    p.load_relaxed()
}
