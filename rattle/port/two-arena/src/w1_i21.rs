use crate::w1_i01::{PersistentConfig, PersistentSessionArena};
use crate::w1_i12::AppendVecCompat;
use crate::w1_i13::ArenaError;

pub fn run_unit_persistent() -> Result<usize, ArenaError> {
    let arena = PersistentSessionArena::new(PersistentConfig {
        max_bytes: 4096,
        max_entries: 64,
        initial_hash_cap: 16,
        chunk_bytes: 64,
        hash_seed: 0x1234_5678,
    })?;
    let id_a = arena.intern(b"term_alpha")?;
    let id_a2 = arena.intern(b"term_alpha")?;
    if id_a != id_a2 || arena.published_len() != 1 {
        return Err(ArenaError::InvalidConfig);
    }
    let id_b = arena.push_bytes(b"term_beta")?;
    if id_b == id_a || arena.get_bytes(id_b)? != b"term_beta" {
        return Err(ArenaError::InvalidConfig);
    }
    let batch = arena.intern_batch(&[b"term_alpha", b"term_gamma", b"term_beta"])?;
    if batch.len() != 3 || batch.first().copied() != Some(id_a) {
        return Err(ArenaError::InvalidConfig);
    }
    let stats = arena.stats()?;
    if stats.published_entries != 3 || stats.dedup_hits < 3 {
        return Err(ArenaError::InvalidConfig);
    }
    Ok(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_persistent_session_arena() {
        assert_eq!(run_unit_persistent().unwrap(), 4);
    }
}
