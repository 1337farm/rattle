//! W5o-I09: Pure-std slice verification & AnTT obligation discharge for `antt-proved-store`.

use crate::w5o_i03::successor;

pub const SLICE_ID: &str = "W5o-I09";

pub fn verify_slice_09() -> bool {
    successor(254) == Some(255) && successor(255).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_slice_09() {
        assert_eq!(SLICE_ID, "W5o-I09");
        assert!(verify_slice_09());
    }
}
