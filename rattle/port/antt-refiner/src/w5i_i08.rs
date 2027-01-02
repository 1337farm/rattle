//! `WP-5i` refiner slice `w5i_i08`: HeadMeta.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice08 { pub index: u32 }
impl RefinerSlice08 { pub const fn new() -> Self { Self { index: 8 } } }
impl Default for RefinerSlice08 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn head_meta_id(t: &crate::w5i_i01::Term) -> Option<u32> {
    match t { crate::w5i_i01::Term::Meta(m) => Some(*m), crate::w5i_i01::Term::App(f, _) => head_meta_id(f), _ => None }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i08() {
        assert_eq!(RefinerSlice08::new().index, 8);
        assert_eq!(head_meta_id(&crate::w5i_i01::Term::Meta(9)), Some(9));
    }
}
