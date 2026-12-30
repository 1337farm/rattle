//! Formal debugging & invariant-checking trace engine for `BuildOp` (atomic step)
//! and `SuperOp` (composite pipeline/DAG operation) execution.

use crate::error::{Error, Result};
use crate::json_codec::{parse_json, Json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpKind {
    BuildOp,
    SuperOp,
}

impl OpKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BuildOp => "buildop",
            Self::SuperOp => "superop",
        }
    }

    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "buildop" => Ok(Self::BuildOp),
            "superop" => Ok(Self::SuperOp),
            other => Err(Error::Config(format!("unknown OpKind `{other}`"))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpPhase {
    Start,
    CacheHit,
    CacheMiss,
    Ok,
    Err,
    Timeout,
}

impl OpPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::CacheHit => "cache_hit",
            Self::CacheMiss => "cache_miss",
            Self::Ok => "ok",
            Self::Err => "err",
            Self::Timeout => "timeout",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Ok | Self::Err | Self::Timeout)
    }

    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "start" => Ok(Self::Start),
            "cache_hit" => Ok(Self::CacheHit),
            "cache_miss" => Ok(Self::CacheMiss),
            "ok" => Ok(Self::Ok),
            "err" => Ok(Self::Err),
            "timeout" => Ok(Self::Timeout),
            other => Err(Error::Config(format!("unknown OpPhase `{other}`"))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpEvent {
    pub seq: u64,
    pub op_id: String,
    pub parent_op_id: Option<String>,
    pub kind: OpKind,
    pub step: String,
    pub phase: OpPhase,
    pub elapsed_us: u64,
    pub action_key: Option<String>,
    pub detail: String,
}

impl OpEvent {
    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert("seq".to_string(), Json::Uint(self.seq));
        m.insert("op_id".to_string(), Json::Str(self.op_id.clone()));
        m.insert(
            "parent_op_id".to_string(),
            match &self.parent_op_id {
                Some(p) => Json::Str(p.clone()),
                None => Json::Null,
            },
        );
        m.insert("kind".to_string(), Json::Str(self.kind.as_str().to_string()));
        m.insert("step".to_string(), Json::Str(self.step.clone()));
        m.insert("phase".to_string(), Json::Str(self.phase.as_str().to_string()));
        m.insert("elapsed_us".to_string(), Json::Uint(self.elapsed_us));
        m.insert(
            "action_key".to_string(),
            match &self.action_key {
                Some(k) => Json::Str(k.clone()),
                None => Json::Null,
            },
        );
        m.insert("detail".to_string(), Json::Str(self.detail.clone()));
        Json::Obj(m)
    }

    pub fn from_json_line(line: &str) -> Result<Self> {
        let v = parse_json(line)?;
        let seq = v
            .get("seq")
            .and_then(Json::as_u64)
            .ok_or_else(|| Error::Config("OpEvent missing integer `seq`".to_string()))?;
        let op_id = v
            .get("op_id")
            .and_then(Json::as_str)
            .ok_or_else(|| Error::Config("OpEvent missing string `op_id`".to_string()))?
            .to_string();
        let parent_op_id = match v.get("parent_op_id") {
            Some(Json::Str(s)) => Some(s.clone()),
            Some(Json::Null) | None => None,
            _ => {
                return Err(Error::Config(
                    "OpEvent `parent_op_id` must be string or null".to_string(),
                ));
            }
        };
        let kind_s = v
            .get("kind")
            .and_then(Json::as_str)
            .ok_or_else(|| Error::Config("OpEvent missing string `kind`".to_string()))?;
        let step = v
            .get("step")
            .and_then(Json::as_str)
            .ok_or_else(|| Error::Config("OpEvent missing string `step`".to_string()))?
            .to_string();
        let phase_s = v
            .get("phase")
            .and_then(Json::as_str)
            .ok_or_else(|| Error::Config("OpEvent missing string `phase`".to_string()))?;
        let elapsed_us = match v.get("elapsed_us") {
            Some(Json::Uint(n)) => *n,
            None => 0,
            _ => {
                return Err(Error::Config(
                    "OpEvent `elapsed_us` must be an unsigned integer".to_string(),
                ));
            }
        };
        let action_key = match v.get("action_key") {
            Some(Json::Str(s)) => Some(s.clone()),
            Some(Json::Null) | None => None,
            _ => {
                return Err(Error::Config(
                    "OpEvent `action_key` must be string or null".to_string(),
                ));
            }
        };
        let detail = match v.get("detail") {
            Some(Json::Str(s)) => s.clone(),
            Some(Json::Null) | None => String::new(),
            _ => {
                return Err(Error::Config(
                    "OpEvent `detail` must be a string or null".to_string(),
                ));
            }
        };
        Ok(Self {
            seq,
            op_id,
            parent_op_id,
            kind: OpKind::parse(kind_s)?,
            step,
            phase: OpPhase::parse(phase_s)?,
            elapsed_us,
            action_key,
            detail,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvariantViolation {
    pub code: &'static str,
    pub op_id: String,
    pub seq: u64,
    pub message: String,
}

#[derive(Debug, Default, Clone)]
pub struct OpTrace {
    pub events: Vec<OpEvent>,
    next_seq: u64,
}

impl OpTrace {
    pub fn new() -> Self {
        Self {
            events: Vec::new(),
            next_seq: 1,
        }
    }

    pub fn record(
        &mut self,
        op_id: impl Into<String>,
        parent_op_id: Option<String>,
        kind: OpKind,
        step: impl Into<String>,
        phase: OpPhase,
        elapsed_us: u64,
        action_key: Option<String>,
        detail: impl Into<String>,
    ) -> u64 {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.events.push(OpEvent {
            seq,
            op_id: op_id.into(),
            parent_op_id,
            kind,
            step: step.into(),
            phase,
            elapsed_us,
            action_key,
            detail: detail.into(),
        });
        seq
    }

    pub fn to_jsonl(&self) -> String {
        let mut out = String::new();
        for ev in &self.events {
            out.push_str(&ev.to_json().to_json_string());
            out.push('\n');
        }
        out
    }

    pub fn from_jsonl(text: &str) -> Result<Self> {
        let mut events = Vec::new();
        let mut max_seq = 0u64;
        for line in text.lines() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            let ev = OpEvent::from_json_line(t)?;
            if ev.seq > max_seq {
                max_seq = ev.seq;
            }
            events.push(ev);
        }
        Ok(Self {
            events,
            next_seq: max_seq.saturating_add(1),
        })
    }

    /// Formally validate all `BuildOp` / `SuperOp` trace invariants.
    pub fn validate_invariants(&self) -> Vec<InvariantViolation> {
        let mut violations = Vec::new();
        let mut prev_seq: Option<u64> = None;
        let mut started_seq: BTreeMap<String, u64> = BTreeMap::new();
        let mut op_parent: BTreeMap<String, Option<String>> = BTreeMap::new();
        let mut terminated: BTreeSet<String> = BTreeSet::new();
        let mut failed_keys: BTreeSet<String> = BTreeSet::new();

        for ev in &self.events {
            if let Some(p) = prev_seq {
                if ev.seq <= p {
                    violations.push(InvariantViolation {
                        code: "SEQ_NOT_MONOTONIC",
                        op_id: ev.op_id.clone(),
                        seq: ev.seq,
                        message: format!("seq {} is not strictly greater than {}", ev.seq, p),
                    });
                }
            }
            prev_seq = Some(ev.seq);

            if let Some(ref parent) = ev.parent_op_id {
                if parent == &ev.op_id {
                    violations.push(InvariantViolation {
                        code: "SELF_PARENT",
                        op_id: ev.op_id.clone(),
                        seq: ev.seq,
                        message: format!("op_id `{}` cannot be its own parent", ev.op_id),
                    });
                } else if !started_seq.contains_key(parent) {
                    violations.push(InvariantViolation {
                        code: "DANGLING_PARENT",
                        op_id: ev.op_id.clone(),
                        seq: ev.seq,
                        message: format!("parent_op_id `{parent}` was never started earlier"),
                    });
                } else if terminated.contains(parent) {
                    violations.push(InvariantViolation {
                        code: "CHILD_AFTER_PARENT_TERMINAL",
                        op_id: ev.op_id.clone(),
                        seq: ev.seq,
                        message: format!(
                            "op_id `{}` emitted event after parent `{parent}` terminated",
                            ev.op_id
                        ),
                    });
                }
            }

            if ev.phase == OpPhase::Start {
                if started_seq.contains_key(&ev.op_id) {
                    violations.push(InvariantViolation {
                        code: "DUPLICATE_START",
                        op_id: ev.op_id.clone(),
                        seq: ev.seq,
                        message: format!("op_id `{}` started more than once", ev.op_id),
                    });
                } else {
                    started_seq.insert(ev.op_id.clone(), ev.seq);
                    op_parent.insert(ev.op_id.clone(), ev.parent_op_id.clone());
                }
            } else if !started_seq.contains_key(&ev.op_id) {
                violations.push(InvariantViolation {
                    code: "EVENT_WITHOUT_START",
                    op_id: ev.op_id.clone(),
                    seq: ev.seq,
                    message: format!("phase `{}` observed before start", ev.phase.as_str()),
                });
            } else if terminated.contains(&ev.op_id) {
                let code = if ev.phase.is_terminal() {
                    "DUPLICATE_TERMINAL"
                } else {
                    "EVENT_AFTER_TERMINAL"
                };
                violations.push(InvariantViolation {
                    code,
                    op_id: ev.op_id.clone(),
                    seq: ev.seq,
                    message: format!(
                        "op_id `{}` emitted `{}` after termination",
                        ev.op_id,
                        ev.phase.as_str()
                    ),
                });
            } else if let Some(expected_parent) = op_parent.get(&ev.op_id) {
                if ev.parent_op_id.is_some() && &ev.parent_op_id != expected_parent {
                    violations.push(InvariantViolation {
                        code: "REPARENTED_OP",
                        op_id: ev.op_id.clone(),
                        seq: ev.seq,
                        message: format!("op_id `{}` changed parent_op_id mid-flight", ev.op_id),
                    });
                }
            }

            if ev.phase.is_terminal() {
                terminated.insert(ev.op_id.clone());
            }

            if matches!(ev.phase, OpPhase::Err | OpPhase::Timeout) {
                if let Some(ref k) = ev.action_key {
                    failed_keys.insert(k.clone());
                }
            }
            if ev.phase == OpPhase::CacheHit {
                if let Some(ref k) = ev.action_key {
                    if failed_keys.contains(k) {
                        violations.push(InvariantViolation {
                            code: "POISONED_CACHE_HIT",
                            op_id: ev.op_id.clone(),
                            seq: ev.seq,
                            message: format!(
                                "cache_hit for action_key `{k}` after an earlier failure"
                            ),
                        });
                    }
                }
            }
        }

        for (id, start_seq) in started_seq {
            if !terminated.contains(&id) {
                violations.push(InvariantViolation {
                    code: "ORPHAN_OPEN_OP",
                    op_id: id.clone(),
                    seq: start_seq,
                    message: format!("op_id `{id}` started without a terminal phase"),
                });
            }
        }
        violations
    }

    pub fn render_tree(&self) -> String {
        let violations = self.validate_invariants();
        let mut s = String::new();
        s.push_str(&format!(
            "OpTrace Report: {} events, {} invariant violation(s)\n",
            self.events.len(),
            violations.len()
        ));
        for ev in &self.events {
            let indent = if ev.parent_op_id.is_some() { "  " } else { "" };
            s.push_str(&format!(
                "{indent}[#{seq}] {kind}:{step} ({op}) -> {phase} ({us}us){detail}\n",
                seq = ev.seq,
                kind = ev.kind.as_str(),
                step = ev.step,
                op = ev.op_id,
                phase = ev.phase.as_str(),
                us = ev.elapsed_us,
                detail = if ev.detail.is_empty() {
                    String::new()
                } else {
                    format!(" :: {}", ev.detail)
                }
            ));
        }
        for v in &violations {
            s.push_str(&format!(
                "  [VIOLATION {}] op={} seq={}: {}\n",
                v.code, v.op_id, v.seq, v.message
            ));
        }
        s
    }

    pub fn to_summary_json(&self) -> Json {
        let violations = self.validate_invariants();
        let mut m = BTreeMap::new();
        m.insert("event_count".to_string(), Json::Uint(self.events.len() as u64));
        m.insert(
            "invariant_ok".to_string(),
            Json::Bool(violations.is_empty()),
        );
        m.insert(
            "violation_count".to_string(),
            Json::Uint(violations.len() as u64),
        );
        m.insert(
            "violations".to_string(),
            Json::Arr(
                violations
                    .iter()
                    .map(|v| {
                        let mut vm = BTreeMap::new();
                        vm.insert("code".to_string(), Json::Str(v.code.to_string()));
                        vm.insert("op_id".to_string(), Json::Str(v.op_id.clone()));
                        vm.insert("seq".to_string(), Json::Uint(v.seq));
                        vm.insert("message".to_string(), Json::Str(v.message.clone()));
                        Json::Obj(vm)
                    })
                    .collect(),
            ),
        );
        Json::Obj(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_nested_superop_and_buildop_trace_roundtrips() {
        let mut t = OpTrace::new();
        t.record("s1", None, OpKind::SuperOp, "crate-pipeline", OpPhase::Start, 0, None, "");
        t.record(
            "b1",
            Some("s1".to_string()),
            OpKind::BuildOp,
            "contracts",
            OpPhase::Start,
            10,
            Some("k1".to_string()),
            "",
        );
        t.record(
            "b1",
            Some("s1".to_string()),
            OpKind::BuildOp,
            "contracts",
            OpPhase::Ok,
            500,
            Some("k1".to_string()),
            "cached=false",
        );
        t.record("s1", None, OpKind::SuperOp, "crate-pipeline", OpPhase::Ok, 600, None, "");
        assert!(t.validate_invariants().is_empty());

        let jsonl = t.to_jsonl();
        let reparsed = OpTrace::from_jsonl(&jsonl).unwrap_or_default();
        assert_eq!(reparsed.events.len(), 4);
        assert!(reparsed.validate_invariants().is_empty());
    }

    #[test]
    fn detects_orphan_dangling_parent_duplicate_terminal_and_poisoned_cache() {
        let mut t = OpTrace::new();
        t.record(
            "b1",
            Some("missing_parent".to_string()),
            OpKind::BuildOp,
            "theorem",
            OpPhase::Start,
            0,
            Some("bad_k".to_string()),
            "",
        );
        t.record(
            "b1",
            None,
            OpKind::BuildOp,
            "theorem",
            OpPhase::Err,
            10,
            Some("bad_k".to_string()),
            "",
        );
        t.record(
            "b1",
            None,
            OpKind::BuildOp,
            "theorem",
            OpPhase::Ok,
            20,
            Some("bad_k".to_string()),
            "",
        );
        t.record(
            "b2",
            None,
            OpKind::BuildOp,
            "theorem",
            OpPhase::Start,
            30,
            Some("bad_k".to_string()),
            "",
        );
        t.record(
            "b2",
            None,
            OpKind::BuildOp,
            "theorem",
            OpPhase::CacheHit,
            35,
            Some("bad_k".to_string()),
            "",
        );
        let codes: Vec<&str> = t.validate_invariants().iter().map(|v| v.code).collect();
        assert!(codes.contains(&"DANGLING_PARENT"));
        assert!(codes.contains(&"DUPLICATE_TERMINAL"));
        assert!(codes.contains(&"POISONED_CACHE_HIT"));
        assert!(codes.contains(&"ORPHAN_OPEN_OP"));
    }
}
