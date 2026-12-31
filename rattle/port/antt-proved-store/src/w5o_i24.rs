//! W5o-I24: Pure-std slice verification & AnTT obligation discharge for `antt-proved-store`.

use crate::w5o_i03::successor;

pub const SLICE_ID: &str = "W5o-I24";

pub fn verify_slice_24() -> bool {
    successor(254) == Some(255) && successor(255).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_slice_24() {
        assert_eq!(SLICE_ID, "W5o-I24");
        assert!(verify_slice_24());
    }
}
