//! W5o-I16: Pure-std slice verification & AnTT obligation discharge for `antt-proved-store`.

use crate::w5o_i03::successor;

pub const SLICE_ID: &str = "W5o-I16";

pub fn verify_slice_16() -> bool {
    successor(254) == Some(255) && successor(255).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_slice_16() {
        assert_eq!(SLICE_ID, "W5o-I16");
        assert!(verify_slice_16());
    }
}
