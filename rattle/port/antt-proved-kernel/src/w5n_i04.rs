#![forbid(unsafe_code)]

use crate::w5n_i01::{encode_uint, Advice, KernelMode, Level};
use crate::w5n_i02::{ends_on, unpack_bytecode, Cof};
use crate::w5n_i03::{KernelSession, ATOMS_MARK};

/// Deterministic workload for `WP5N-ABBA-01`:
/// Exercises `level::normal`/`succ`/`max`/`at_most`, `packed::unpack`, `advice::check::ends_on`,
/// and `admit`+`conv` round-trips, returning exact 64-bit FNV-1a parity checksum.
#[derive(Debug, Clone)]
pub struct KernelWorkload {
    pub bytecode_streams: Vec<Vec<u8>>,
    pub cofs: Vec<Cof>,
}

impl KernelWorkload {
    pub fn generate() -> Self {
        let mut bytecode_streams = Vec::with_capacity(64);
        for s in 0..64u64 {
            let mut code = Vec::with_capacity(128);
            // Push leaf 0, leaf 1, then build 40 binary/unary nodes + back-refs
            encode_uint(&mut code, (s + 1) << 2); // op 0 (leaf)
            encode_uint(&mut code, (s + 2) << 2); // op 0 (leaf)
            for k in 0..32u64 {
                encode_uint(&mut code, ((k + 3) << 2) | 3); // op 3 (binary pop 2, push 1)
                encode_uint(&mut code, (k << 2) | 1); // op 1 (ref made[k], push 1)
            }
            encode_uint(&mut code, (99u64 << 2) | 3); // final binary pop 2 -> leaves 1 root!
            bytecode_streams.push(code);
        }

        let mut cofs = Vec::with_capacity(32);
        for i in 0..32u8 {
            let v0 = 2 + (i % 4);
            let v1 = 2 + ((i + 1) % 4);
            let v2 = 2 + ((i + 2) % 4);
            let c = Cof::Or(
                Box::new(Cof::And(
                    Box::new(Cof::Eq(v0, 0)),
                    Box::new(Cof::Eq(v0, 1)), // contradictory left branch forces backtrack!
                )),
                Box::new(Cof::And(
                    Box::new(Cof::Eq(v0, v1)),
                    Box::new(Cof::Or(
                        Box::new(Cof::Eq(v1, 1)),
                        Box::new(Cof::Eq(v2, 0)),
                    )),
                )),
            );
            cofs.push(c);
        }

        Self {
            bytecode_streams,
            cofs,
        }
    }

    pub fn run(&self, mode: KernelMode, reps: usize) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        let mix = |acc: &mut u64, v: u64| {
            *acc ^= v;
            *acc = acc.wrapping_mul(0x100000001b3);
        };

        let mut adv = Advice::new(100_000_000);
        let mut session = KernelSession::new(false);
        let _ = session.admit_item(0, 1, &[], false, false);
        let _ = session.admit_item(1, 2, &[0], false, false);

        for r in 0..reps {
            // 1. Level normal/succ/max/at_most (0..8 params)
            for i in 0..128u32 {
                let raw = [
                    (i % 5, (i % 7) as u64),
                    ((i + 2) % 5, ((i + 1) % 7) as u64),
                    ((i + 4) % 5, ((i + 3) % 7) as u64),
                    ((i + 1) % 5, ((i + 2) % 7) as u64),
                ];
                let l1 = Level::normal((i % 4) as u64, &raw, mode, &mut adv).unwrap();
                let l2 = l1.succ(mode, &mut adv).unwrap();
                let l3 = Level::max(&l1, &l2, mode, &mut adv).unwrap();
                mix(&mut h, l3.word());
                mix(&mut h, u64::from(Level::at_most(&l1, &l3)));
                mix(&mut h, u64::from(Level::at_most(&l2, &l1)));
            }

            // 2. packed::unpack
            for code in &self.bytecode_streams {
                let root = unpack_bytecode(code, mode, &mut adv).unwrap();
                mix(&mut h, root);
            }

            // 3. advice::check::ends_on
            for cof in &self.cofs {
                if let Some(ends) = ends_on(cof, 4, mode, &mut adv).unwrap() {
                    for b in ends {
                        mix(&mut h, u64::from(b));
                    }
                }
            }

            // 4. conv check
            let eq = session
                .check_equal(0x3, ATOMS_MARK, (r as u64) + 10, (r as u64) + 10, &mut adv)
                .unwrap();
            mix(&mut h, u64::from(eq));
        }

        mix(&mut h, adv.spent);
        h
    }
}
