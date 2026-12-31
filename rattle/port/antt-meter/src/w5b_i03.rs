use crate::w5b_i01::{A_WHILE, LOOK, kib_after, rest};

/// Property & deterministic fuzz tests: monotonicity of `rest` and overflow safety of `kib_after`.
pub fn run_property_suite() -> usize {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    for _ in 0..200 {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
        let lim = x;
        let h1 = x >> 1;
        let h2 = h1.saturating_add(1 << 28);
        let r1 = rest(h1, lim);
        let r2 = rest(h2, lim);
        assert!(r1 >= LOOK && r1 <= A_WHILE);
        assert!(r2 >= LOOK && r2 <= A_WHILE);
        assert!(r1 >= r2);
    }
    let fuzz_inputs: [&[u8]; 4] = [
        b"",
        b"VmRSS: notanumber\n",
        b"VmRSS: 18446744073709551615 kB\n",
        b"VmRSS: 0 kB\n",
    ];
    for inp in fuzz_inputs {
        let _ = kib_after(inp, b"VmRSS:");
    }
    204
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn property_and_fuzz_antt_meter() {
        assert_eq!(run_property_suite(), 204);
    }
}
