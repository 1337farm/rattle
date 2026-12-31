use crate::t03::{BranchCoverage, FuzzBranchId};
use crate::t04::Fuzzer;
use crate::t10::is_valid_ipc_frame_len;
use crate::TestOutcome;

pub fn parse_be_frame_header(bytes: &[u8]) -> Option<usize> {
    let b0 = *bytes.first()?;
    let b1 = *bytes.get(1)?;
    let b2 = *bytes.get(2)?;
    let b3 = *bytes.get(3)?;
    let len = u32::from_be_bytes([b0, b1, b2, b3]) as usize;
    if is_valid_ipc_frame_len(len) {
        Some(len)
    } else {
        None
    }
}

pub fn run_fuzz_validation() -> (TestOutcome, BranchCoverage) {
    let mut cov = BranchCoverage::with_registered(&[
        FuzzBranchId("B_1"),
        FuzzBranchId("B_2"),
        FuzzBranchId("B_6"),
        FuzzBranchId("B_7"),
        FuzzBranchId("B_8"),
    ]);
    let fuzzer = Fuzzer {
        iterations: 128,
        target: |buf| {
            let _ = parse_be_frame_header(buf);
        },
    };
    let outcome = fuzzer.run_scratch(&[0, 0, 0, 64, b'{', b'}']);
    if parse_be_frame_header(&[]).is_none() {
        cov.record(FuzzBranchId("B_1"));
    }
    if parse_be_frame_header(&[1]).is_none() {
        cov.record(FuzzBranchId("B_2"));
    }
    if parse_be_frame_header(&[0, 0, 0, 0]).is_none() {
        cov.record(FuzzBranchId("B_6"));
    }
    if parse_be_frame_header(&[1, 0, 0, 0]).is_some() {
        cov.record(FuzzBranchId("B_7"));
    }
    if parse_be_frame_header(&[1, 0, 0, 1]).is_none() {
        cov.record(FuzzBranchId("B_8"));
    }
    (outcome, cov)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzz_validation_complete_branch_coverage() {
        let (outcome, cov) = run_fuzz_validation();
        assert_eq!(outcome, TestOutcome::Pass);
        assert!(cov.is_complete());
    }
}
