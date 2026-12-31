use std::sync::Arc;
use std::thread;

use crate::w1_i01::{PersistentConfig, PersistentSessionArena};
use crate::w1_i02::ObligationScratchArena;
use crate::w1_i05::promote;
use crate::w1_i13::ArenaError;

/// Chaos race stress: concurrent writers promoting unique + overlapping terms while
/// concurrent readers continuously scan all published IDs via Acquire loads.
pub fn run_chaos_races() -> Result<usize, ArenaError> {
    let arena = Arc::new(PersistentSessionArena::new(PersistentConfig {
        max_bytes: 2 * 1024 * 1024,
        max_entries: 4096,
        initial_hash_cap: 16,
        chunk_bytes: 256,
        hash_seed: 0xFACE_B00C,
    })?);

    let mut writers = Vec::new();
    for tid in 0u32..4 {
        let a = Arc::clone(&arena);
        writers.push(thread::spawn(move || -> Result<usize, ArenaError> {
            let mut scratch = ObligationScratchArena::with_capacity(256)?;
            for i in 0u32..50 {
                let s = format!("race_{}_{}", tid, i % 25);
                let h = scratch.alloc(s.as_bytes())?;
                let id = promote(&scratch, h, &a)?;
                if !a.is_published(id) {
                    return Err(ArenaError::InvalidConfig);
                }
                scratch.reset()?;
            }
            Ok(50)
        }));
    }

    let mut readers = Vec::new();
    for _ in 0..2 {
        let a = Arc::clone(&arena);
        readers.push(thread::spawn(move || -> Result<usize, ArenaError> {
            let mut reads = 0usize;
            for _ in 0..200 {
                let n = a.published_len();
                if n > 0 {
                    let id = crate::w1_i01::PersistentId((n - 1) as u32);
                    let bytes = a.get(id)?;
                    if bytes.is_empty() {
                        return Err(ArenaError::InvalidConfig);
                    }
                    reads += 1;
                }
                thread::yield_now();
            }
            Ok(reads)
        }));
    }

    let mut total_writes = 0usize;
    for w in writers {
        total_writes += w.join().map_err(|_| ArenaError::LockPoisoned)??;
    }
    for r in readers {
        let _ = r.join().map_err(|_| ArenaError::LockPoisoned)??;
    }
    if arena.published_len() != 100 {
        return Err(ArenaError::InvalidConfig);
    }
    Ok(total_writes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaos_concurrent_races() {
        assert_eq!(run_chaos_races().unwrap(), 200);
    }
}
