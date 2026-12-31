//! W5o-I03: Lifecycle helpers (`successor` overflow sentinel + `Heap` lifecycle wrappers).

use crate::w5o_i02::{Heap, Memo};
use crate::w5o_i06::StoreError;

pub fn successor(n: u8) -> Option<u8> {
    n.checked_add(1)
}

pub fn make_room(h: &mut Heap, extra_bytes: usize) {
    h.arena.limit_bytes = h.arena.limit_bytes.saturating_add(extra_bytes);
}

pub fn reset_task_heap(h: &mut Heap, m: &mut Memo, limit_bytes: usize) -> Result<(), StoreError> {
    h.reset(m, limit_bytes)
}
