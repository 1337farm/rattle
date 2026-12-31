//! W3-I24: Unit tests — Published atomic counter & alignment.
#[cfg(test)]
mod tests {
    use crate::w3_i03::Published;

    #[test]
    fn unit_published_alignment_and_ops() {
        assert_eq!(std::mem::align_of::<Published>(), 128);
        let p = Published::new(0);
        assert_eq!(p.load_acquire(), 0);
        p.store_release(42);
        assert_eq!(p.load_acquire(), 42);
        assert_eq!(p.load_relaxed(), 42);
        assert_eq!(p.compare_exchange_release(42, 43), Ok(42));
        assert_eq!(p.compare_exchange_release(42, 99), Err(43));
    }
}
