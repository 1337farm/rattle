use crate::w5b_i01::{A_WHILE, Hold, LOOK, kib_after, rest, run};

pub fn run_unit_suite() -> bool {
    let sample = b"Name:\ttest\nVmRSS:\t   16384 kB\n";
    if kib_after(sample, b"VmRSS:") != Some(16384 * 1024) {
        return false;
    }
    if kib_after(sample, b"Missing:").is_some() || kib_after(sample, b"").is_some() {
        return false;
    }
    if rest(0, 0) != LOOK || rest(0, u64::MAX) != A_WHILE {
        return false;
    }
    let hold = Hold::new();
    let v = hold.during(|| 42u32);
    if v != 42 {
        return false;
    }
    let res = run(std::thread::Builder::new(), u64::MAX, |_| {}, |h| h.during(|| 7u32));
    matches!(res, Ok(Ok(7)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_antt_meter_core() {
        assert!(run_unit_suite());
    }
}
