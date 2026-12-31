//! W3-I11: Release store helpers for publication counters.
use crate::w3_i03::Published;

#[inline]
pub fn store_published_release(p: &Published, value: usize) {
    p.store_release(value);
}
