use crate::w5b_i01::{Hold, run};

/// Stress-tests immediate worker completion (`Wake` drop-before-park) and Hold contention.
pub fn run_concurrency_stress() -> usize {
    let mut completed = 0usize;
    for i in 0..8usize {
        let res = run(std::thread::Builder::new(), u64::MAX, |_| {}, move |h: Hold| {
            h.during(|| i + 1)
        });
        if matches!(res, Ok(Ok(v)) if v == i + 1) {
            completed += 1;
        }
    }
    completed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaos_wake_drop_before_park() {
        assert_eq!(run_concurrency_stress(), 8);
    }
}
