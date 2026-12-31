#![forbid(unsafe_code)]

use crate::w5m_i01::{EvalMode, Val};

/// Node in a persistent `Scope` chain supporting both `O(depth)` linear traversal (Candidate A)
/// and `O(log depth)` binary-skip traversal via `Kind::Link` (Candidate B).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScopeNode {
    pub val: Val,
    pub depth: u32,
    pub prev: Option<u32>,
    /// Binary-skip pointer jumping `skip_dist` nodes back (skew binary random-access list).
    pub skip: Option<u32>,
    pub skip_dist: u32,
}

/// Arena-allocated persistent `Scope` store.
#[derive(Debug, Clone, Default)]
pub struct ScopeStore {
    nodes: Vec<ScopeNode>,
}

impl ScopeStore {
    pub fn new() -> Self {
        Self {
            nodes: Vec::with_capacity(256),
        }
    }

    pub fn checkpoint(&self) -> usize {
        self.nodes.len()
    }

    pub fn rollback(&mut self, mark: usize) {
        self.nodes.truncate(mark);
    }

    /// Push a new binding onto `parent`, maintaining skew-binary skip pointers for `O(log n)` lookup.
    pub fn push(&mut self, parent: Option<u32>, val: Val) -> u32 {
        let depth = parent.map(|p| self.nodes[p as usize].depth + 1).unwrap_or(1);
        let (skip, skip_dist) = match parent {
            None => (None, 0),
            Some(p) => {
                let p_node = self.nodes[p as usize];
                if let Some(s1) = p_node.skip {
                    let s1_node = self.nodes[s1 as usize];
                    if p_node.skip_dist == s1_node.skip_dist && s1_node.skip.is_some() {
                        (s1_node.skip, p_node.skip_dist * 2 + 1)
                    } else {
                        (Some(p), 1)
                    }
                } else {
                    (Some(p), 1)
                }
            }
        };
        let id = self.nodes.len() as u32;
        self.nodes.push(ScopeNode {
            val,
            depth,
            prev: parent,
            skip,
            skip_dist,
        });
        id
    }

    /// Look up De Bruijn `index` (0 = head) in `head` using Candidate A (`O(depth)`) or Candidate B (`O(log depth)`).
    pub fn lookup(&self, head: Option<u32>, mut index: u32, mode: EvalMode) -> Option<Val> {
        let mut cur = head?;
        match mode {
            EvalMode::Naive => {
                while index > 0 {
                    cur = self.nodes[cur as usize].prev?;
                    index -= 1;
                }
                Some(self.nodes[cur as usize].val)
            }
            EvalMode::SkipMemoMask => {
                while index > 0 {
                    let node = self.nodes[cur as usize];
                    if let Some(sk) = node.skip {
                        if node.skip_dist <= index && node.skip_dist > 0 {
                            cur = sk;
                            index -= node.skip_dist;
                            continue;
                        }
                    }
                    cur = node.prev?;
                    index -= 1;
                }
                Some(self.nodes[cur as usize].val)
            }
        }
    }
}
