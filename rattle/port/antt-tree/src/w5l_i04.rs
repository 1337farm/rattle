#![forbid(unsafe_code)]

use crate::w5l_i01::{Item, Keyed, Name, Place, TmId, TreeMode};
use crate::w5l_i02::{TmNode, Tree};
use crate::w5l_i03::{ContextEntry, Origin, Task, WrittenVar};

/// Deterministic workload for `WP5L-ABBA-01`:
/// 8,192 mixed CST terms, 256 external Item refs, and 64 Task::in_reach calls.
#[derive(Debug, Clone)]
pub struct TreeWorkload {
    pub tree: Tree,
    pub tasks: Vec<Task>,
}

impl TreeWorkload {
    pub fn generate() -> Self {
        let mut tree = Tree::new();
        for i in 0..8_192u32 {
            let place = Place {
                start: i * 4,
                end: i * 4 + 3,
            };
            let node = if i < 64 {
                if i % 2 == 0 {
                    TmNode::Var(i)
                } else {
                    TmNode::ItemRef(Item(1000 + (i % 256)))
                }
            } else {
                match i % 5 {
                    0 => TmNode::App(TmId(i - 1), TmId(i / 2)),
                    1 => TmNode::Lam(TmId(i - 1)),
                    2 => TmNode::Pi(TmId(i - 2), TmId(i - 1)),
                    3 => TmNode::Let(TmId(i - 3), TmId(i - 2), TmId(i - 1)),
                    _ => TmNode::ItemRef(Item(1000 + (i % 256))),
                }
            };
            tree.push_tm(node, place, (i & 7) as u8);
        }
        for i in 0..128u32 {
            tree.push_name(&format!("sym_{}", i));
            tree.opened_ahead.push(i % 2 == 0);
            tree.field_stars.push(i % 3 == 0);
        }

        let mut tasks = Vec::with_capacity(64);
        for t in 0..64u32 {
            let entries: Vec<ContextEntry> = (0..64u32)
                .map(|i| ContextEntry {
                    instance: (i + t) % 7 == 0,
                })
                .collect();
            let written: Vec<WrittenVar> = (0..28u32)
                .map(|i| WrittenVar {
                    entry_idx: (i * 2) % 64,
                    slot: i * 3 + t,
                    name: Name(i % 12),
                    origin: match i % 5 {
                        0 => Origin::Written,
                        1 => Origin::Given,
                        2 => Origin::Blank,
                        3 => Origin::Generated,
                        _ => Origin::Inserted,
                    },
                })
                .collect();
            let barred = vec![t % 64, (t + 17) % 64, 999];
            tasks.push(Task {
                entries,
                written,
                barred,
            });
        }
        Self { tree, tasks }
    }

    pub fn run(&self, mode: TreeMode) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        let mix = |acc: &mut u64, v: u64| {
            *acc ^= v;
            *acc = acc.wrapping_mul(0x100000001b3);
        };

        self.tree.parts_first(mode, |id| mix(&mut h, id.0 as u64));
        let root = TmId(self.tree.tms.len() as u32 - 1);
        self.tree.walk(root, |id| {
            mix(&mut h, id.0 as u64);
            true
        });

        let mut buf = Vec::with_capacity(32768);
        self.tree.put(&mut buf, mode);
        for &b in &buf {
            mix(&mut h, b as u64);
        }

        let mut keyed = Keyed::new(Some(0), mode);
        self.tree.key(&mut keyed, mode);
        for &b in &keyed.bytes {
            mix(&mut h, b as u64);
        }
        for it in &keyed.cited {
            mix(&mut h, it.0 as u64);
        }

        for task in &self.tasks {
            for idx in task.in_reach(mode) {
                mix(&mut h, idx as u64);
            }
        }
        h
    }
}
