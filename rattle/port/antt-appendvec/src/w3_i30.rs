//! W3-I30: Unit tests — Atomic publication monotonicity.
#[cfg(test)]
mod tests {
    use crate::w3_i03::Published;
    use crate::w3_i09::publish_monotonic;

    #[test]
    fn unit_publish_monotonic_rejects_regression() {
        let p = Published::new(5);
        assert_eq!(publish_monotonic(&p, 6), Ok(5));
        assert_eq!(publish_monotonic(&p, 4), Err(6));
    }
}
