//! W3-I32: Unit tests — Store operations.
#[cfg(test)]
mod tests {
    use crate::w3_i03::Published;
    use crate::w3_i11::store_published_release;

    #[test]
    fn unit_published_store() {
        let p = Published::new(0);
        store_published_release(&p, 128);
        assert_eq!(p.load_acquire(), 128);
    }
}
