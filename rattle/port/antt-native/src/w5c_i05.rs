//! Pure-`std` `List` primitives and native dispatch registry (`WP-5c`).

/// Native operation tags matching `antt-native`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NativeOp {
    NatAdd,
    NatMonus,
    NatMul,
    NatDiv,
    NatMod,
    NatPow,
    NatShl,
    NatShr,
    CharDecode,
    CharEncode,
    StrLen,
    StrCount,
    StrCharAt,
    StrSlice,
    StrFind,
    ListLen,
    ListAppend,
    ListReverse,
}

/// Total `List` length.
pub fn list_len<T>(xs: &[T]) -> usize {
    xs.len()
}

/// Pure `List` append returning a new owned vector.
pub fn list_append<T: Clone>(a: &[T], b: &[T]) -> Vec<T> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    out.extend_from_slice(a);
    out.extend_from_slice(b);
    out
}

/// Pure `List` reverse returning a new owned vector.
pub fn list_reverse<T: Clone>(xs: &[T]) -> Vec<T> {
    let mut out = xs.to_vec();
    out.reverse();
    out
}

/// Deterministic FNV-1a-64 checksum helper for parity tests.
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
