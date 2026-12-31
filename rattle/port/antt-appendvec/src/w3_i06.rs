//! W3-I06: Get operation helpers (wait-free fast path + locked baseline for ABBA).
use crate::w3_i01::Reader;

#[inline]
pub fn get_wait_free<T: Clone>(reader: &Reader<T>, idx: usize) -> Option<T> {
    reader.try_get(idx)
}

#[inline]
pub fn get_locked_baseline<T: Clone>(reader: &Reader<T>, idx: usize) -> Option<T> {
    reader.try_get_locked_baseline(idx)
}
