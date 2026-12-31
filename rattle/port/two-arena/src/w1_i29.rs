use crate::w1_i01::{PersistentConfig, PersistentSessionArena};
use crate::w1_i02::ObligationScratchArena;
use crate::w1_i05::promote;
use crate::w1_i13::ArenaError;
use crate::w1_i14::format_failure_diagnostic;
use crate::w1_i15::inject_canary_corruption;

/// Chaos fault injection: flips single bits at offsets 0, 31, and 63 in both head & tail canaries.
pub fn run_chaos_fault_injection() -> Result<usize, ArenaError> {
    let persistent = PersistentSessionArena::new(PersistentConfig::default())?;
    let mut detected = 0usize;
    for &tail in &[false, true] {
        for &offset in &[0usize, 31usize, 63usize] {
            let mut scratch = ObligationScratchArena::with_capacity(128)?;
            let h = scratch.alloc(b"payload")?;
            inject_canary_corruption(&mut scratch, tail, offset, 0x00)?;
            match promote(&scratch, h, &persistent) {
                Err(err @ ArenaError::CanaryCorrupted { .. }) => {
                    let diag = format_failure_diagnostic(&err, None);
                    if !diag.contains("canary_corrupted") {
                        return Err(ArenaError::InvalidConfig);
                    }
                    detected += 1;
                }
                _ => return Err(ArenaError::InvalidConfig),
            }
            if scratch.reset().is_ok() {
                return Err(ArenaError::InvalidConfig);
            }
        }
    }
    Ok(detected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaos_canary_fault_injection() {
        assert_eq!(run_chaos_fault_injection().unwrap(), 6);
    }
}
