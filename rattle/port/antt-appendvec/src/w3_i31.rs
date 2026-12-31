//! W3-I31: Unit tests — Load operations.
#[cfg(test)]
mod tests {
    use crate::w3_i03::Published;
    use crate::w3_i10::{load_published_acquire, load_published_relaxed};

    #[test]
    fn unit_published_loads() {
        let p = Published::new(77);
        assert_eq!(load_published_acquire(&p), 77);
        assert_eq!(load_published_relaxed(&p), 77);
    }
}
