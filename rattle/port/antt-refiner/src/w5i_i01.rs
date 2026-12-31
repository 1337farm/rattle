//! Acyclic metavariable solutions & scope-safe pattern inversion (`WP-5i`, Verifier Invariants 1 & 2).

use std::collections::{BTreeMap, BTreeSet};

/// Term expression for elaboration/unification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Term {
    Var(u32),
    Meta(u32),
    App(Box<Term>, Box<Term>),
    Face(u32, Box<Term>),
    Guard(u32, Box<Term>),
}

/// Refusal / blocking reasons for unification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SolveError {
    Occurs(u32),
    TermWaits(u32),
    OutOfScope(u32),
}

/// Metavariable store with guard dependencies and cubical face dependencies.
#[derive(Debug, Default, Clone)]
pub struct MetaStore {
    pub solutions: BTreeMap<u32, Term>,
    pub guard_waits: BTreeMap<u32, Vec<u32>>,
    pub face_mentions: BTreeMap<u32, Vec<u32>>,
    pub scope_depth: BTreeMap<u32, u32>,
}

impl MetaStore {
    /// Collect all metas reachable through direct terms, guards (`in_the_way`), and cubical faces (`named_on_its_faces`).
    pub fn occurs_in(&self, target: u32, term: &Term, visited_guards: &mut BTreeSet<u32>) -> Result<(), SolveError> {
        match term {
            Term::Var(_) => Ok(()),
            Term::Meta(m) => {
                if *m == target {
                    return Err(SolveError::Occurs(target));
                }
                if let Some(faces) = self.face_mentions.get(m) {
                    if faces.contains(&target) {
                        return Err(SolveError::Occurs(target));
                    }
                }
                if let Some(sol) = self.solutions.get(m) {
                    self.occurs_in(target, sol, visited_guards)?;
                }
                Ok(())
            }
            Term::App(a, b) => {
                self.occurs_in(target, a, visited_guards)?;
                self.occurs_in(target, b, visited_guards)
            }
            Term::Face(face_meta, body) => {
                if *face_meta == target {
                    return Err(SolveError::Occurs(target));
                }
                self.occurs_in(target, body, visited_guards)
            }
            Term::Guard(gid, body) => {
                if visited_guards.insert(*gid) {
                    if let Some(deps) = self.guard_waits.get(gid) {
                        for &dep in deps {
                            if dep == target {
                                return Err(SolveError::TermWaits(target));
                            }
                            if let Some(sol) = self.solutions.get(&dep) {
                                self.occurs_in(target, sol, visited_guards)?;
                            }
                        }
                    }
                }
                self.occurs_in(target, body, visited_guards)
            }
        }
    }

    /// Invert a spine dropping any repeated variable (`without`) so no variable is double-bound (Verifier Invariant 2).
    pub fn invert_spine(spine: &[u32]) -> BTreeMap<u32, u32> {
        let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
        for &v in spine {
            *counts.entry(v).or_insert(0) += 1;
        }
        let mut ren = BTreeMap::new();
        for (pos, &v) in spine.iter().enumerate() {
            if counts.get(&v).copied().unwrap_or(0) == 1 {
                ren.insert(v, pos as u32);
            }
        }
        ren
    }

    /// Verify scope closure under `own` prefix plus inverted spine `ren` (Verifier Invariant 2).
    pub fn check_scope(term: &Term, own: u32, ren: &BTreeMap<u32, u32>) -> Result<(), SolveError> {
        match term {
            Term::Var(v) => {
                if *v < own || ren.contains_key(v) {
                    Ok(())
                } else {
                    Err(SolveError::OutOfScope(*v))
                }
            }
            Term::Meta(_) => Ok(()),
            Term::App(a, b) => {
                Self::check_scope(a, own, ren)?;
                Self::check_scope(b, own, ren)
            }
            Term::Face(_, body) | Term::Guard(_, body) => Self::check_scope(body, own, ren),
        }
    }

    /// Attempt to solve metavariable `id` with `rhs` under `spine`, enforcing Invariants 1 & 2.
    pub fn solve(&mut self, id: u32, spine: &[u32], rhs: Term) -> Result<(), SolveError> {
        let mut visited_guards = BTreeSet::new();
        self.occurs_in(id, &rhs, &mut visited_guards)?;
        let own = self.scope_depth.get(&id).copied().unwrap_or(0);
        let ren = Self::invert_spine(spine);
        Self::check_scope(&rhs, own, &ren)?;
        self.solutions.insert(id, rhs);
        Ok(())
    }
}
