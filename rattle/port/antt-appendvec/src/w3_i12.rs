//! W3-I12: Lazy-commit accounting helpers.
use crate::w3_i04::ReservationModel;

pub fn lazy_commit_through(model: &mut ReservationModel, chunk_idx: usize) -> usize {
    let _ = model.commit_chunk_if_needed(chunk_idx);
    model.committed_bytes()
}
