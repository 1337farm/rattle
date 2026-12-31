use std::sync::{Arc, Barrier};
use std::thread;

use crate::w1_i01::{PersistentConfig, PersistentId, PersistentSessionArena};
use crate::w1_i02::ObligationScratchArena;
use crate::w1_i05::promote;
use crate::w1_i09::ReaderSnapshot;
use crate::w1_i13::ArenaError;

/// Thundering-herd deduplication: 8 threads simultaneously promote identical terms;
/// every thread MUST receive the exact same canonical PersistentId and total published == 16.
pub fn run_property_thread_safety() -> Result<usize, ArenaError> {
    let arena = Arc::new(PersistentSessionArena::new(PersistentConfig {
        max_bytes: 1024 * 1024,
        max_entries: 1024,
        initial_hash_cap: 16,
        chunk_bytes: 512,
        hash_seed: 0x55AA_33CC,
    })?);
    let threads = 8usize;
    let terms_per_thread = 16usize;
    let barrier = Arc::new(Barrier::new(threads));

    let mut handles = Vec::with_capacity(threads);
    for _ in 0..threads {
        let a = Arc::clone(&arena);
        let b = Arc::clone(&barrier);
        handles.push(thread::spawn(move || -> Result<Vec<PersistentId>, ArenaError> {
            let mut scratch = ObligationScratchArena::with_capacity(512)?;
            let mut out = Vec::with_capacity(terms_per_thread);
            b.wait();
            for t in 0..terms_per_thread {
                let s = format!("shared_canonical_term_{t}");
                let h = scratch.alloc(s.as_bytes())?;
                let id = promote(&scratch, h, &a)?;
                let snap = ReaderSnapshot::capture(Arc::clone(&a));
                if snap.get(id)? != s.as_bytes() {
                    return Err(ArenaError::InvalidConfig);
                }
                out.push(id);
                scratch.reset()?;
            }
            Ok(out)
        }));
    }

    let mut first: Option<Vec<PersistentId>> = None;
    for jh in handles {
        let res = jh.join().map_err(|_| ArenaError::LockPoisoned)??;
        match &first {
            None => first = Some(res),
            Some(ref f) => {
                if f != &res {
                    return Err(ArenaError::InvalidConfig);
                }
            }
        }
    }
    if arena.published_len() != terms_per_thread {
        return Err(ArenaError::InvalidConfig);
    }
    Ok(threads * terms_per_thread)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn property_thread_safety_thundering_herd() {
        assert_eq!(run_property_thread_safety().unwrap(), 128);
    }
}
