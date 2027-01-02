//! `WP-5i` refiner slice `w5i_i32`: KernelYes.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice32 { pub index: u32 }
impl RefinerSlice32 { pub const fn new() -> Self { Self { index: 32 } } }
impl Default for RefinerSlice32 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_kernel_yes(a: crate::w5i_i02::KernelAnswer) -> bool {
    a == crate::w5i_i02::KernelAnswer::Yes
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i32() {
        assert_eq!(RefinerSlice32::new().index, 32);
        assert!(is_kernel_yes(crate::w5i_i02::KernelAnswer::Yes));
    }
}
