use crate::w1_i01::{PersistentId, PersistentSessionArena};
use crate::w1_i02::ObligationScratchArena;
use crate::w1_i05::promote;
use crate::w1_i13::ArenaError;

/// Migrates a sequence of legacy single-arena byte blobs through scratch validation
/// and promotion into `PersistentSessionArena`, resetting scratch between obligations.
pub fn migrate_legacy_terms(
    terms: &[&[u8]],
    scratch: &mut ObligationScratchArena,
    persistent: &PersistentSessionArena,
) -> Result<Vec<PersistentId>, ArenaError> {
    let mut ids = Vec::with_capacity(terms.len());
    for term in terms {
        let handle = scratch.alloc(term)?;
        let id = promote(scratch, handle, persistent)?;
        ids.push(id);
        scratch.reset()?;
    }
    Ok(ids)
}
