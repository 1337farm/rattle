//! Pure-Rust FIPS 180-4 SHA-256 implementation (zero external dependencies, zero `unsafe`).

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

macro_rules! sha_round {
    ($a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $f:ident, $g:ident, $h:ident, $k:expr, $w:expr) => {{
        let s1 = $e.rotate_right(6) ^ $e.rotate_right(11) ^ $e.rotate_right(25);
        let ch = $g ^ ($e & ($f ^ $g));
        let t1 = $h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add($k)
            .wrapping_add($w);
        let s0 = $a.rotate_right(2) ^ $a.rotate_right(13) ^ $a.rotate_right(22);
        let maj = ($a & ($b | $c)) | ($b & $c);
        $d = $d.wrapping_add(t1);
        $h = t1.wrapping_add(s0.wrapping_add(maj));
    }};
}

macro_rules! sched_calc {
    ($w:ident, $idx:expr) => {{
        let w15 = $w[($idx + 1) & 15];
        let w2 = $w[($idx + 14) & 15];
        let s0 = w15.rotate_right(7) ^ w15.rotate_right(18) ^ (w15 >> 3);
        let s1 = w2.rotate_right(17) ^ w2.rotate_right(19) ^ (w2 >> 10);
        $w[$idx & 15]
            .wrapping_add(s0)
            .wrapping_add($w[($idx + 9) & 15])
            .wrapping_add(s1)
    }};
}

macro_rules! sched_word {
    ($w:ident, $idx:expr) => {{
        let next = sched_calc!($w, $idx);
        $w[$idx & 15] = next;
        next
    }};
}

macro_rules! rounds8_init {
    ($a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $f:ident, $g:ident, $h:ident, $w:ident, $base:expr) => {
        sha_round!($a, $b, $c, $d, $e, $f, $g, $h, K[$base], $w[$base]);
        sha_round!($h, $a, $b, $c, $d, $e, $f, $g, K[$base + 1], $w[$base + 1]);
        sha_round!($g, $h, $a, $b, $c, $d, $e, $f, K[$base + 2], $w[$base + 2]);
        sha_round!($f, $g, $h, $a, $b, $c, $d, $e, K[$base + 3], $w[$base + 3]);
        sha_round!($e, $f, $g, $h, $a, $b, $c, $d, K[$base + 4], $w[$base + 4]);
        sha_round!($d, $e, $f, $g, $h, $a, $b, $c, K[$base + 5], $w[$base + 5]);
        sha_round!($c, $d, $e, $f, $g, $h, $a, $b, K[$base + 6], $w[$base + 6]);
        sha_round!($b, $c, $d, $e, $f, $g, $h, $a, K[$base + 7], $w[$base + 7]);
    };
}

macro_rules! rounds8_sched {
    ($a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $f:ident, $g:ident, $h:ident, $w:ident, $base:expr) => {
        let w0 = sched_word!($w, $base);
        sha_round!($a, $b, $c, $d, $e, $f, $g, $h, K[$base], w0);
        let w1 = sched_word!($w, $base + 1);
        sha_round!($h, $a, $b, $c, $d, $e, $f, $g, K[$base + 1], w1);
        let w2 = sched_word!($w, $base + 2);
        sha_round!($g, $h, $a, $b, $c, $d, $e, $f, K[$base + 2], w2);
        let w3 = sched_word!($w, $base + 3);
        sha_round!($f, $g, $h, $a, $b, $c, $d, $e, K[$base + 3], w3);
        let w4 = sched_word!($w, $base + 4);
        sha_round!($e, $f, $g, $h, $a, $b, $c, $d, K[$base + 4], w4);
        let w5 = sched_word!($w, $base + 5);
        sha_round!($d, $e, $f, $g, $h, $a, $b, $c, K[$base + 5], w5);
        let w6 = sched_word!($w, $base + 6);
        sha_round!($c, $d, $e, $f, $g, $h, $a, $b, K[$base + 6], w6);
        let w7 = sched_word!($w, $base + 7);
        sha_round!($b, $c, $d, $e, $f, $g, $h, $a, K[$base + 7], w7);
    };
}

macro_rules! rounds8_final {
    ($a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $f:ident, $g:ident, $h:ident, $w:ident, $base:expr) => {
        let w0 = sched_word!($w, $base);
        sha_round!($a, $b, $c, $d, $e, $f, $g, $h, K[$base], w0);
        let w1 = sched_word!($w, $base + 1);
        sha_round!($h, $a, $b, $c, $d, $e, $f, $g, K[$base + 1], w1);
        let w2 = sched_word!($w, $base + 2);
        sha_round!($g, $h, $a, $b, $c, $d, $e, $f, K[$base + 2], w2);
        let w3 = sched_word!($w, $base + 3);
        sha_round!($f, $g, $h, $a, $b, $c, $d, $e, K[$base + 3], w3);
        let w4 = sched_word!($w, $base + 4);
        sha_round!($e, $f, $g, $h, $a, $b, $c, $d, K[$base + 4], w4);
        let w5 = sched_word!($w, $base + 5);
        sha_round!($d, $e, $f, $g, $h, $a, $b, $c, K[$base + 5], w5);
        let w6 = sched_calc!($w, $base + 6);
        sha_round!($c, $d, $e, $f, $g, $h, $a, $b, K[$base + 6], w6);
        let w7 = sched_calc!($w, $base + 7);
        sha_round!($b, $c, $d, $e, $f, $g, $h, $a, K[$base + 7], w7);
    };
}

#[derive(Debug, Clone)]
pub struct Sha256 {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
                0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            if data.len() < need {
                self.buf[self.buf_len..self.buf_len + data.len()].copy_from_slice(data);
                self.buf_len += data.len();
                return;
            }
            self.buf[self.buf_len..64].copy_from_slice(&data[..need]);
            compress_block(&mut self.state, &self.buf);
            self.buf_len = 0;
            data = &data[need..];
        }
        let full_len = data.len() & !63;
        if full_len > 0 {
            compress_blocks(&mut self.state, &data[..full_len]);
        }
        let rem = &data[full_len..];
        if !rem.is_empty() {
            self.buf[..rem.len()].copy_from_slice(rem);
            self.buf_len = rem.len();
        }
    }

    pub fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.total_len.wrapping_mul(8);
        self.update(&[0x80]);
        if self.buf_len > 56 {
            let zeros = [0u8; 64];
            let rem = 64 - self.buf_len;
            self.update(&zeros[..rem]);
        }
        if self.buf_len < 56 {
            let zeros = [0u8; 56];
            let rem = 56 - self.buf_len;
            self.update(&zeros[..rem]);
        }
        let len_bytes = bit_len.to_be_bytes();
        self.buf[56..64].copy_from_slice(&len_bytes);
        compress_block(&mut self.state, &self.buf);

        let mut out = [0u8; 32];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..(i + 1) * 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    pub fn finalize_hex(self) -> String {
        to_hex(&self.finalize())
    }
}

#[inline]
fn compress_block(state: &mut [u32; 8], b: &[u8; 64]) {
    compress_blocks(state, b);
}

#[inline(never)]
fn compress_blocks(state: &mut [u32; 8], data: &[u8]) {
    let mut s = *state;
    for chunk in data.chunks_exact(64) {
        let Ok(b) = <&[u8; 64]>::try_from(chunk) else {
            continue;
        };
        let mut w = [
            u32::from_be_bytes([b[0], b[1], b[2], b[3]]),
            u32::from_be_bytes([b[4], b[5], b[6], b[7]]),
            u32::from_be_bytes([b[8], b[9], b[10], b[11]]),
            u32::from_be_bytes([b[12], b[13], b[14], b[15]]),
            u32::from_be_bytes([b[16], b[17], b[18], b[19]]),
            u32::from_be_bytes([b[20], b[21], b[22], b[23]]),
            u32::from_be_bytes([b[24], b[25], b[26], b[27]]),
            u32::from_be_bytes([b[28], b[29], b[30], b[31]]),
            u32::from_be_bytes([b[32], b[33], b[34], b[35]]),
            u32::from_be_bytes([b[36], b[37], b[38], b[39]]),
            u32::from_be_bytes([b[40], b[41], b[42], b[43]]),
            u32::from_be_bytes([b[44], b[45], b[46], b[47]]),
            u32::from_be_bytes([b[48], b[49], b[50], b[51]]),
            u32::from_be_bytes([b[52], b[53], b[54], b[55]]),
            u32::from_be_bytes([b[56], b[57], b[58], b[59]]),
            u32::from_be_bytes([b[60], b[61], b[62], b[63]]),
        ];

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = s;

        rounds8_init!(a, b, c, d, e, f, g, h, w, 0);
        rounds8_init!(a, b, c, d, e, f, g, h, w, 8);
        rounds8_sched!(a, b, c, d, e, f, g, h, w, 16);
        rounds8_sched!(a, b, c, d, e, f, g, h, w, 24);
        rounds8_sched!(a, b, c, d, e, f, g, h, w, 32);
        rounds8_sched!(a, b, c, d, e, f, g, h, w, 40);
        rounds8_sched!(a, b, c, d, e, f, g, h, w, 48);
        rounds8_final!(a, b, c, d, e, f, g, h, w, 56);

        s[0] = s[0].wrapping_add(a);
        s[1] = s[1].wrapping_add(b);
        s[2] = s[2].wrapping_add(c);
        s[3] = s[3].wrapping_add(d);
        s[4] = s[4].wrapping_add(e);
        s[5] = s[5].wrapping_add(f);
        s[6] = s[6].wrapping_add(g);
        s[7] = s[7].wrapping_add(h);
    }
    *state = s;
}

pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize()
}

pub fn sha256_hex(data: &[u8]) -> String {
    to_hex(&sha256_bytes(data))
}

pub fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

pub fn is_valid_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fips_180_4_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        let mut h = Sha256::new();
        for _ in 0..1_000_000 {
            h.update(b"a");
        }
        assert_eq!(
            h.finalize_hex(),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }
}
