//! W3-I14: Compile-time thread-safety trait assertions (`Send + Sync`).
use crate::w3_i01::{AppendVec, Reader, Writer};
use crate::w3_i02::AtomicIndex;
use crate::w3_i03::Published;

pub fn assert_send<T: Send>() {}
pub fn assert_sync<T: Sync>() {}

pub fn verify_thread_safety_bounds() {
    assert_send::<AppendVec<u64>>();
    assert_sync::<AppendVec<u64>>();
    assert_send::<Writer<u64>>();
    assert_send::<Reader<u64>>();
    assert_sync::<Reader<u64>>();
    assert_send::<AtomicIndex>();
    assert_sync::<AtomicIndex>();
    assert_send::<Published>();
    assert_sync::<Published>();
}
