//! `WP-5i` refiner slice `w5i_i31`: VerdictAdmitted.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice31 { pub index: u32 }
impl RefinerSlice31 { pub const fn new() -> Self { Self { index: 31 } } }
impl Default for RefinerSlice31 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_admitted(v: crate::w5i_i02::AuditVerdict) -> bool {
    matches!(v, crate::w5i_i02::AuditVerdict::Ok(_))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i31() {
        assert_eq!(RefinerSlice31::new().index, 31);
        assert!(is_admitted(crate::w5i_i02::AuditVerdict::Ok(Some(true))));
    }
}
