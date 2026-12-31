use std::time::{Duration, Instant};

use crate::w2_i06::OracleError;
use crate::w2_i10::{BaselineBTreeReplayTable, FastReplayTable};

/// Chaos replay attack + strict reject-on-full + Round-2 backward-shift parity verification.
pub fn run_chaos_replay() -> Result<usize, OracleError> {
    let cap = 8usize;
    let ttl = Duration::from_secs(10);
    let t0 = Instant::now();
    let mut fast = FastReplayTable::new(cap, ttl, 0x1337)?;
    let mut base = BaselineBTreeReplayTable::new(cap, ttl)?;

    // Fill to capacity
    for i in 0..cap {
        let mut n = [0u8; 32];
        n[0] = i as u8;
        fast.check_and_insert(n, t0)?;
        base.check_and_insert(n, t0)?;
    }

    // Strict reject-on-full (nonce cap+1 rejected)
    let mut overflow = [0u8; 32];
    overflow[0] = 99;
    if fast.check_and_insert(overflow, t0) != Err(OracleError::ReplayNonce)
        || base.check_and_insert(overflow, t0) != Err(OracleError::ReplayNonce)
    {
        return Err(OracleError::InvalidConfig);
    }

    // Active nonce 0 MUST still be rejected (proves zero eviction of active nonces)
    let zero = [0u8; 32];
    if fast.check_and_insert(zero, t0) != Err(OracleError::ReplayNonce)
        || base.check_and_insert(zero, t0) != Err(OracleError::ReplayNonce)
    {
        return Err(OracleError::InvalidConfig);
    }

    // Advance past TTL: expired entries reclaimed and new nonce succeeds
    let t1 = t0 + Duration::from_secs(11);
    fast.check_and_insert(overflow, t1)?;
    base.check_and_insert(overflow, t1)?;
    Ok(cap + 3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaos_replay_and_strict_reject_on_full() {
        assert_eq!(run_chaos_replay().unwrap(), 11);
    }
}
