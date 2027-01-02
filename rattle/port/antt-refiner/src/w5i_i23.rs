//! `WP-5i` refiner slice `w5i_i23`: ZonkStep.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice23 { pub index: u32 }
impl RefinerSlice23 { pub const fn new() -> Self { Self { index: 23 } } }
impl Default for RefinerSlice23 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn zonk_once(store: &crate::w5i_i01::MetaStore, t: &crate::w5i_i01::Term) -> crate::w5i_i01::Term {
    if let crate::w5i_i01::Term::Meta(m) = t { store.solutions.get(m).cloned().unwrap_or_else(|| t.clone()) } else { t.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i23() {
        assert_eq!(RefinerSlice23::new().index, 23);
        assert_eq!(zonk_once(&crate::w5i_i01::MetaStore::default(), &crate::w5i_i01::Term::Meta(1)), crate::w5i_i01::Term::Meta(1));
    }
}
