#![forbid(unsafe_code)]

#[cfg(test)]
mod tests {
    use crate::w5l_i01::{take_bool, take_u32_vec, take_u64, Item, Keyed, Name, Place, TreeMode};
    use crate::w5l_i02::{TmNode, Tree};
    use crate::w5l_i03::{ContextEntry, Origin, Task, WrittenVar};
    use crate::w5l_i04::TreeWorkload;

    #[test]
    fn inv1_canonical_bytes_and_bounded_alloc() {
        assert_eq!(take_u64(&mut [0x80, 0x00].as_slice()), None);
        assert_eq!(
            take_u64(&mut [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x02].as_slice()),
            None
        );
        assert_eq!(take_bool(&mut [2u8].as_slice()), None);
        assert_eq!(take_bool(&mut [1u8].as_slice()), Some(true));
        // Huge length prefix rejected without OOM
        assert_eq!(take_u32_vec(&mut [0xff, 0xff, 0xff, 0x0f].as_slice()), None);
    }

    #[test]
    fn inv2_tree_structural_integrity_and_utf8_boundaries() {
        let mut t = Tree::new();
        t.push_tm(TmNode::Var(0), Place { start: 0, end: 1 }, 0);
        t.push_name("αβ");
        assert!(t.validate());
        assert_eq!(t.name(0), Some("αβ"));

        // Corrupt name_ends to split multi-byte UTF-8 char -> validate() rejects
        t.name_ends[0] = 1;
        assert!(!t.validate());
        assert_eq!(t.name(0), None);
    }

    #[test]
    fn inv3_deterministic_key_alpha_renumbering_and_place_shift() {
        let mut t1 = Tree::new();
        t1.push_tm(TmNode::ItemRef(Item(100)), Place { start: 10, end: 15 }, 1);
        t1.push_tm(TmNode::ItemRef(Item(200)), Place { start: 20, end: 25 }, 2);

        let mut t2 = Tree::new();
        t2.push_tm(TmNode::ItemRef(Item(500)), Place { start: 110, end: 115 }, 1);
        t2.push_tm(TmNode::ItemRef(Item(900)), Place { start: 120, end: 125 }, 2);

        let mut k1 = Keyed::new(Some(10), TreeMode::HoistedBitset);
        let mut k2 = Keyed::new(Some(110), TreeMode::HoistedBitset);
        t1.key(&mut k1, TreeMode::HoistedBitset);
        t2.key(&mut k2, TreeMode::HoistedBitset);
        assert_eq!(k1.bytes, k2.bytes);
        assert_eq!(k1.cited, vec![Item(100), Item(200)]);
        assert_eq!(k2.cited, vec![Item(500), Item(900)]);
    }

    #[test]
    fn inv4_deep_chain_and_cycle_safe_traversal() {
        let mut t = Tree::new();
        let mut prev = t.push_tm(TmNode::Var(0), Place::default(), 0);
        for _ in 0..10_000 {
            prev = t.push_tm(TmNode::Lam(prev), Place::default(), 0);
        }
        // Introduce explicit cycle to prove walk & parts_first terminate
        t.tms[0] = TmNode::Lam(prev);
        let mut count_pf = 0usize;
        t.parts_first(TreeMode::HoistedBitset, |_| count_pf += 1);
        assert_eq!(count_pf, t.tms.len());

        let mut count_walk = 0usize;
        t.walk(prev, |_| {
            count_walk += 1;
            true
        });
        assert_eq!(count_walk, t.tms.len());
    }

    #[test]
    fn inv5_task_in_reach_bounds_shadowing_and_instances() {
        let task = Task {
            entries: vec![
                ContextEntry { instance: false },
                ContextEntry { instance: true },
                ContextEntry { instance: false },
                ContextEntry { instance: false },
            ],
            written: vec![
                WrittenVar { entry_idx: 0, slot: 1, name: Name(1), origin: Origin::Written },
                WrittenVar { entry_idx: 2, slot: 2, name: Name(1), origin: Origin::Written },
                WrittenVar { entry_idx: 3, slot: 3, name: Name(1), origin: Origin::Blank },
            ],
            barred: vec![999], // Out-of-bounds barred must not panic
        };
        assert_eq!(task.in_reach(TreeMode::Baseline), vec![1, 2]);
        assert_eq!(task.in_reach(TreeMode::HoistedBitset), vec![1, 2]);
    }

    #[test]
    fn abba_roundtrip_and_workload_exact_parity() {
        let w = TreeWorkload::generate();
        let mut buf = Vec::new();
        w.tree.put(&mut buf, TreeMode::HoistedBitset);
        let decoded = Tree::take(&mut buf.as_slice()).unwrap();
        assert_eq!(decoded, w.tree);

        let sum_a = w.run(TreeMode::Baseline);
        let sum_b = w.run(TreeMode::HoistedBitset);
        assert_eq!(sum_a, sum_b);
    }
}
