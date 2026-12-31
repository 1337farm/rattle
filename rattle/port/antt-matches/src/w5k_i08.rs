#![forbid(unsafe_code)]

use crate::w5k_i01::{ConId, EngineMode, Pat, PatPlace, Slot, TypeInfo};
use crate::w5k_i02::Alive;
use crate::w5k_i07::{compile_matrix, outcome_checksum};

/// A deterministic pattern-match compilation problem.
#[derive(Debug, Clone)]
pub struct MatchProblem {
    pub id: u32,
    pub slots: Vec<Slot>,
    pub types: Vec<TypeInfo>,
    pub clauses: Vec<(u32, bool, Vec<(Slot, Pat, PatPlace)>)>,
}

/// Generate 64 deterministic pattern-match problems covering wide matrices, deep ADTs,
/// partial/overlapping matrices, and record-heavy matrices (`WP5K-ABBA-01`).
pub fn generate_benchmark_corpus() -> Vec<MatchProblem> {
    let mut problems = Vec::with_capacity(64);
    for id in 0..64u32 {
        let ncols = 16 + (id % 24);
        let slots: Vec<Slot> = (0..ncols).map(Slot).collect();
        let types: Vec<TypeInfo> = (0..ncols)
            .map(|c| {
                if (c + id) % 5 == 0 {
                    TypeInfo::tuple(2, c % 2 == 0)
                } else {
                    TypeInfo::adt(vec![0, 0, 1])
                }
            })
            .collect();

        let nrows = 24 + (id % 20);
        let mut clauses = Vec::with_capacity(nrows as usize);
        let mut state: u64 = 0x9e3779b97f4a7c15u64.wrapping_mul((id as u64) + 1);
        let mut next_u32 = || -> u32 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 32) as u32
        };

        for r in 0..nrows {
            let copied = (r % 4) == 3;
            let mut perm: Vec<u32> = (0..ncols).collect();
            for i in (1..perm.len()).rev() {
                let j = (next_u32() as usize) % (i + 1);
                perm.swap(i, j);
            }
            let mut open = Vec::with_capacity(ncols as usize);
            for col in perm {
                let slot = Slot(col);
                let place = PatPlace {
                    clause: r,
                    offset: col,
                };
                let pat = if r + 1 == nrows {
                    Pat::Wild
                } else {
                    let pick = next_u32() % 10;
                    if pick < 6 {
                        Pat::Wild
                    } else if types[col as usize].is_record {
                        Pat::Tuple {
                            labeled: types[col as usize].labeled,
                            fields: vec![
                                Pat::Con {
                                    con: ConId(pick % 2),
                                    args: Vec::new(),
                                },
                                Pat::Wild,
                            ],
                        }
                    } else {
                        let c = pick % 3;
                        if c == 2 {
                            Pat::Con {
                                con: ConId(2),
                                args: vec![Pat::Con {
                                    con: ConId(next_u32() % 2),
                                    args: Vec::new(),
                                }],
                            }
                        } else {
                            Pat::Con {
                                con: ConId(c),
                                args: Vec::new(),
                            }
                        }
                    }
                };
                open.push((slot, pat, place));
            }
            clauses.push((r, copied, open));
        }
        problems.push(MatchProblem {
            id,
            slots,
            types,
            clauses,
        });
    }
    problems
}

/// Run the entire 64-problem corpus in `mode` and return the combined FNV-1a parity checksum.
pub fn run_corpus_checksum(corpus: &[MatchProblem], mode: EngineMode) -> u64 {
    let mut combined: u64 = 0xcbf29ce484222325;
    for prob in corpus {
        let rows: Vec<Alive> = prob
            .clauses
            .iter()
            .map(|(cid, copied, open)| Alive::new(*cid, *copied, open.clone(), mode))
            .collect();
        let outcome = compile_matrix(
            rows,
            prob.slots.clone(),
            prob.types.clone(),
            mode,
            200_000,
            64,
        );
        let c = outcome_checksum(&outcome);
        combined ^= c;
        combined = combined.wrapping_mul(0x100000001b3);
    }
    combined
}
