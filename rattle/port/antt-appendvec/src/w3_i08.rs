//! W3-I08: IsEmpty operation helpers.
use crate::w3_i01::{AppendVec, Reader, Writer};

#[inline]
pub fn vec_is_empty<T>(v: &AppendVec<T>) -> bool {
    v.is_empty()
}

#[inline]
pub fn writer_is_empty<T>(w: &Writer<T>) -> bool {
    w.is_empty()
}

#[inline]
pub fn reader_is_empty<T: Clone>(r: &Reader<T>) -> bool {
    r.is_empty()
}
