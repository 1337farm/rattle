//! W3-I07: Len operation helpers.
use crate::w3_i01::{AppendVec, Reader, Writer};

#[inline]
pub fn vec_len<T>(v: &AppendVec<T>) -> usize {
    v.len()
}

#[inline]
pub fn writer_len<T>(w: &Writer<T>) -> usize {
    w.len()
}

#[inline]
pub fn reader_len<T: Clone>(r: &Reader<T>) -> usize {
    r.len()
}
