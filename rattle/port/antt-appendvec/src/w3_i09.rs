//! W3-I09: Atomic publication fence helpers.
use crate::w3_i03::Published;

pub fn publish_monotonic(pub_len: &Published, next_len: usize) -> Result<usize, usize> {
    let cur = pub_len.load_acquire();
    if next_len < cur {
        return Err(cur);
    }
    pub_len.compare_exchange_release(cur, next_len)
}
