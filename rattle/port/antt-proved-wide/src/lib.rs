#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

pub mod w5p_i01;
pub mod w5p_i02;
pub mod w5p_i03;
pub mod w5p_i04;
pub mod w5p_i05;
pub mod w5p_i06;
pub mod w5p_i07;
pub mod w5p_i08;
pub mod w5p_i09;

pub use w5p_i01::{WideError, arith, bit_len, successor, trim_limbs, trim_slice};
pub use w5p_i06::{arith_baseline, div_rem, shl_bits, shr_bits};
