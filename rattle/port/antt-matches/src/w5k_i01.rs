#![forbid(unsafe_code)]

/// Slot identifier in the pattern matrix scrutinee vector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Slot(pub u32);

/// Constructor identifier within a data type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConId(pub u32);

/// Source location metadata for a pattern node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PatPlace {
    pub clause: u32,
    pub offset: u32,
}

/// Core pattern representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pat {
    Wild,
    Var(u32),
    Con {
        con: ConId,
        args: Vec<Pat>,
    },
    Tuple {
        labeled: bool,
        fields: Vec<Pat>,
    },
    Absurd,
    Forced(u32),
}

impl Pat {
    /// Returns true if this pattern has no observable scrutinee part (unlabeled empty tuple `()`).
    /// Labeled empty records `{}` are explicitly NOT `has_no_part` (Verifier Invariant 2).
    pub fn has_no_part(&self) -> bool {
        matches!(
            self,
            Pat::Tuple {
                labeled: false,
                fields
            } if fields.is_empty()
        )
    }

    pub fn is_labeled(&self) -> bool {
        matches!(self, Pat::Tuple { labeled: true, .. })
    }

    pub fn is_irrefutable(&self) -> bool {
        match self {
            Pat::Wild | Pat::Var(_) | Pat::Forced(_) => true,
            Pat::Tuple { fields, .. } => fields.iter().all(Pat::is_irrefutable),
            Pat::Con { .. } | Pat::Absurd => false,
        }
    }
}

/// Openness state for dependent-index injectivity and no-confusion guards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Open {
    Open,
    Closed,
}

/// Type metadata for a scrutinee column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeInfo {
    pub con_count: u32,
    pub is_record: bool,
    pub labeled: bool,
    pub has_path_constructors: bool,
    pub no_confusion: Open,
    pub below: Open,
    pub is_mutual: bool,
    pub direct: bool,
    pub arities: Vec<u32>,
}

impl TypeInfo {
    pub fn adt(arities: Vec<u32>) -> Self {
        Self {
            con_count: arities.len() as u32,
            is_record: false,
            labeled: false,
            has_path_constructors: false,
            no_confusion: Open::Open,
            below: Open::Open,
            is_mutual: false,
            direct: true,
            arities,
        }
    }

    pub fn empty_adt(direct: bool) -> Self {
        Self {
            con_count: 0,
            is_record: false,
            labeled: false,
            has_path_constructors: false,
            no_confusion: Open::Open,
            below: Open::Open,
            is_mutual: false,
            direct,
            arities: Vec::new(),
        }
    }

    pub fn tuple(arity: u32, labeled: bool) -> Self {
        Self {
            con_count: 1,
            is_record: true,
            labeled,
            has_path_constructors: false,
            no_confusion: Open::Open,
            below: Open::Open,
            is_mutual: false,
            direct: true,
            arities: vec![arity],
        }
    }

    pub fn con_arity(&self, con: ConId) -> u32 {
        self.arities.get(con.0 as usize).copied().unwrap_or(0)
    }
}

/// Execution mode for ABBA benchmarking (`WP5K-ABBA-01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EngineMode {
    /// Candidate A: linear scans of unsorted `Alive::open` + `HashSet<Slot>` in `covers`.
    Linear,
    /// Candidate B: slot-sorted `Alive::open` + inline `u64` `SlotMask` bitsets + `Vec<bool>` in `covers`.
    SlotBitset,
}

/// Semantic diagnostic / refusal reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Why {
    Overlap(u32),
    Unreachable(u32),
    CoversNothing(u32),
    MissingCase(u32),
    NonDirectAbsurd(u32),
    NotInvertible(u32),
    BudgetExceeded,
    DepthExceeded,
}

/// Sticky compilation stop state (Verifier Invariant 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stop {
    Go,
    FaceCheckOnly,
    Halted(Why),
}

impl Stop {
    pub fn is_halted(&self) -> bool {
        matches!(self, Stop::Halted(_))
    }

    /// Sticky propagation: once halted, never clears back to `Go` or `FaceCheckOnly`.
    pub fn merge(&mut self, next: Stop) {
        if self.is_halted() {
            return;
        }
        match next {
            Stop::Halted(w) => *self = Stop::Halted(w),
            Stop::FaceCheckOnly => {
                if matches!(*self, Stop::Go) {
                    *self = Stop::FaceCheckOnly;
                }
            }
            Stop::Go => {}
        }
    }
}

/// Query token for matrix splitting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ask {
    Split(Slot),
    Absurd(Slot),
    Leaf(u32),
}

/// Decision tree emitted by the pattern matrix compiler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecisionTree {
    Leaf {
        clause: u32,
        kept_at: Option<u32>,
    },
    Absurd {
        slot: Slot,
    },
    Switch {
        slot: Slot,
        branches: Vec<(ConId, DecisionTree)>,
        default: Option<Box<DecisionTree>>,
    },
    Fail(Why),
}

/// Hard resource and recursion depth meter (Verifier Invariant 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meter {
    pub steps: u32,
    pub max_steps: u32,
    pub depth: u32,
    pub max_depth: u32,
}

impl Meter {
    pub fn new(max_steps: u32, max_depth: u32) -> Self {
        Self {
            steps: 0,
            max_steps,
            depth: 0,
            max_depth,
        }
    }

    pub fn tick(&mut self) -> Result<(), Why> {
        self.steps = self.steps.saturating_add(1);
        if self.steps > self.max_steps {
            Err(Why::BudgetExceeded)
        } else {
            Ok(())
        }
    }

    pub fn enter(&mut self) -> Result<(), Why> {
        self.depth = self.depth.saturating_add(1);
        if self.depth > self.max_depth {
            Err(Why::DepthExceeded)
        } else {
            Ok(())
        }
    }

    pub fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }
}
