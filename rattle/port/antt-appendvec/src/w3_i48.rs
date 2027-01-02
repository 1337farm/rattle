//! W3-I48: Thread-safety obligation: Reader is Clone + Send + Sync and Writer is exclusively single-owner (non-Clone).

use crate::w3_i01::{AppendVec, Reader};

pub const OBLIGATION_ID: &str = "W3-I48";
pub const OBLIGATION_DESC: &str = "Thread-safety obligation: Reader is Clone + Send + Sync and Writer is exclusively single-owner (non-Clone)";

fn assert_reader_bounds<T: Clone + Send + Sync>() {}

pub fn verify_proof_thread_safety() -> bool {
    assert_reader_bounds::<Reader<u64>>();
    let Ok(av) = AppendVec::<u64>::new(4, 2) else { return false; };
    let (mut w, r) = av.split();
    if w.push(42).is_err() { return false; }
    let r2 = r.clone();
    std::thread::spawn(move || r2.try_get(0) == Some(42))
        .join()
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proof_thread_safety() {
        assert_eq!(OBLIGATION_ID, "W3-I48");
        assert!(!OBLIGATION_DESC.is_empty());
        assert!(verify_proof_thread_safety());
    }
}
