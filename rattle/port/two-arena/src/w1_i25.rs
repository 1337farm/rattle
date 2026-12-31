use crate::w1_i01::{PersistentConfig, PersistentSessionArena};
use crate::w1_i02::ObligationScratchArena;
use crate::w1_i05::{promote, promote_batch};
use crate::w1_i11::promote_reusing_buf;
use crate::w1_i13::ArenaError;
use crate::w1_i16::TwoArenaSession;
use crate::w1_i17::migrate_legacy_terms;
use crate::w1_i18::RollbackCheckpoint;

pub fn run_unit_promotion() -> Result<usize, ArenaError> {
    let persistent = PersistentSessionArena::new(PersistentConfig::default())?;
    let mut scratch = ObligationScratchArena::with_capacity(512)?;

    let h1 = scratch.alloc(b"theorem_goal_1")?;
    let h2 = scratch.alloc(b"theorem_goal_2")?;
    let ids = promote_batch(&scratch, &[h1, h2], &persistent)?;
    let mut reusable = Vec::new();
    let id1_again = promote_reusing_buf(&scratch, h1, &persistent, &mut reusable)?;
    if ids.first().copied() != Some(id1_again) {
        return Err(ArenaError::InvalidConfig);
    }

    let cp = RollbackCheckpoint::capture(&persistent, &scratch);
    let _ep2 = cp.rollback_scratch(&persistent, &mut scratch)?;
    // Stale handle promotion must fail closed
    if promote(&scratch, h1, &persistent).is_ok() {
        return Err(ArenaError::InvalidConfig);
    }
    // Promoted bytes remain intact after scratch reset
    if persistent.get(id1_again)? != b"theorem_goal_1" {
        return Err(ArenaError::InvalidConfig);
    }

    let mut session = TwoArenaSession::new(PersistentConfig::default(), 256)?;
    let sh = session.alloc_scratch(b"session_term")?;
    let pid = session.promote_handle(sh)?;
    let _ = session.end_obligation()?;
    if session.persistent.get(pid)? != b"session_term" {
        return Err(ArenaError::InvalidConfig);
    }

    let migrated = migrate_legacy_terms(&[b"m1", b"m2", b"m1"], &mut scratch, &persistent)?;
    if migrated.len() != 3 || migrated.first() != migrated.get(2) {
        return Err(ArenaError::InvalidConfig);
    }
    Ok(5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_promotion_protocol() {
        assert_eq!(run_unit_promotion().unwrap(), 5);
    }
}
