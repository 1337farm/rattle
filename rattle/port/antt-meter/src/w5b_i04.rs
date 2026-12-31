use crate::w5b_i01::{A_WHILE, LOOK, kib_after, rest};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterProofReceipt {
    pub rest_clamped_ok: bool,
    pub kib_overflow_safe: bool,
}

pub fn discharge_meter_obligations() -> MeterProofReceipt {
    let r0 = rest(0, u64::MAX);
    let r1 = rest(u64::MAX, 0);
    let rest_clamped_ok = r0 >= LOOK && r0 <= A_WHILE && r1 >= LOOK && r1 <= A_WHILE;
    let huge = b"VmRSS:\t999999999999999999999999999 kB\n";
    let kib_overflow_safe = kib_after(huge, b"VmRSS:").is_none();
    MeterProofReceipt {
        rest_clamped_ok,
        kib_overflow_safe,
    }
}
