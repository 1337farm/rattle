#![forbid(unsafe_code)]

use crate::w4_i01::{Ix, Name, TermsMode, TmId};
use crate::w4_i02::{Level, LevelParam};
use crate::w4_i03::{Terms, Tm};

/// Execute the `WP4-ABBA-01` workload (`N = 65_536` node build + intern + walk + `4_096` `is_placed` checks)
/// and return the exact 64-bit FNV-1a parity checksum.
pub fn run_wp4_workload(mode: TermsMode) -> u64 {
    let mut terms = Terms::new(mode);
    let mut ids = Vec::with_capacity(65_536);

    for i in 0..65_536u32 {
        let lvl = if i % 8 < 6 {
            Level::constant((i % 32) as u64).unwrap()
        } else {
            Level::from_summands((i % 16) as u64, &[(LevelParam(i % 4), (i % 8) as u64)]).unwrap()
        };
        let lid = terms.intern_level(lvl).unwrap();
        let tm = if i < 16 {
            if i % 2 == 0 {
                Tm::Var(Ix(i))
            } else {
                Tm::Type(lid)
            }
        } else {
            match i % 5 {
                0 => Tm::Type(lid),
                1 => Tm::App(TmId(i - 1), TmId(i / 2)),
                2 => Tm::Lam(Name(i % 8), TmId(i - 1)),
                3 => Tm::Pi(Name(i % 8), TmId(i - 2), TmId(i - 1)),
                _ => Tm::Let(Name(i % 8), TmId(i - 3), TmId(i - 1)),
            }
        };
        ids.push(terms.add(tm).unwrap());
    }

    let mut h: u64 = 0xcbf29ce484222325;
    let mix = |acc: &mut u64, v: u64| {
        *acc ^= v;
        *acc = acc.wrapping_mul(0x100000001b3);
    };

    mix(&mut h, terms.len() as u64);
    mix(&mut h, terms.levels.len() as u64);

    for &id in &ids {
        if let Some(tm) = terms.get(id) {
            match tm {
                Tm::Var(Ix(v)) => {
                    mix(&mut h, 1);
                    mix(&mut h, v as u64);
                }
                Tm::Type(l) => {
                    mix(&mut h, 2);
                    mix(&mut h, l.0 as u64);
                }
                Tm::App(a, b) => {
                    mix(&mut h, 3);
                    mix(&mut h, a.0 as u64);
                    mix(&mut h, b.0 as u64);
                }
                Tm::Lam(n, b) => {
                    mix(&mut h, 4);
                    mix(&mut h, n.0 as u64);
                    mix(&mut h, b.0 as u64);
                }
                Tm::Pi(n, a, b) => {
                    mix(&mut h, 5);
                    mix(&mut h, n.0 as u64);
                    mix(&mut h, a.0 as u64);
                    mix(&mut h, b.0 as u64);
                }
                Tm::Let(n, a, b) => {
                    mix(&mut h, 6);
                    mix(&mut h, n.0 as u64);
                    mix(&mut h, a.0 as u64);
                    mix(&mut h, b.0 as u64);
                }
                _ => mix(&mut h, 7),
            }
        }
    }

    let mut placed_matches = 0u64;
    let mut total_steps = 0u64;
    for k in 0..4_096usize {
        let a = ids[k * 15];
        let b = ids[(k * 15 + (k % 3)) % ids.len()];
        let (eq, steps) = terms.is_placed(a, b);
        if eq {
            placed_matches += 1;
        }
        total_steps += steps;
    }
    mix(&mut h, placed_matches);
    mix(&mut h, total_steps);
    h
}
