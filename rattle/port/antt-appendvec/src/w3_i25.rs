//! W3-I25: Unit tests — ReservationModel & FIPS 180-4 SHA-256 (5 NIST vectors).
#[cfg(test)]
mod tests {
    use crate::w3_i04::{sha256_digest, ReservationModel, DEFAULT_CHUNK_BUDGET_BYTES};

    fn to_hex(bytes: &[u8; 32]) -> String {
        let mut s = String::with_capacity(64);
        for b in bytes {
            use std::fmt::Write;
            let _ = write!(&mut s, "{b:02x}");
        }
        s
    }

    #[test]
    fn unit_reservation_and_sha256_nist_vectors() {
        let mut rm = ReservationModel::new(DEFAULT_CHUNK_BUDGET_BYTES, 4);
        assert_eq!(rm.committed_chunks(), 0);
        assert_eq!(rm.reserved_bytes(), 4 * DEFAULT_CHUNK_BUDGET_BYTES);
        assert!(rm.commit_chunk_if_needed(0));
        assert!(!rm.commit_chunk_if_needed(0));
        assert_eq!(rm.committed_bytes(), DEFAULT_CHUNK_BUDGET_BYTES);
        assert_eq!(rm.remaining_bytes(), 3 * DEFAULT_CHUNK_BUDGET_BYTES);

        // 5 FIPS 180-4 NIST SHA-256 test vectors
        assert_eq!(
            to_hex(&sha256_digest(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            to_hex(&sha256_digest(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            to_hex(&sha256_digest(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            to_hex(&sha256_digest(
                b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu"
            )),
            "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1"
        );
        let million_a = vec![b'a'; 1_000_000];
        assert_eq!(
            to_hex(&sha256_digest(&million_a)),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }
}
