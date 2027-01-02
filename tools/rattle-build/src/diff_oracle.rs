// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0

//! Differential oracle harness comparing a candidate `rant-judge` / `rant-oracle` / `rantc`
//! binary against a reference oracle over a corpus of positive and negative test files.
//! Pure `std`-only, zero external dependencies.

use crate::error::{Error, Result};
use crate::json_codec::Json;
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

/// Normalized verdict extracted from a checker/oracle invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Accepted,
    Rejected,
    Error,
}

impl Verdict {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
            Self::Error => "error",
        }
    }
}

/// One corpus entry to check differentially.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpusCase {
    pub name: String,
    pub path: PathBuf,
    pub expect_accept: bool,
}

/// Outcome observed from invoking a single binary on a single case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutcome {
    pub exit_code: i32,
    pub verdict: Verdict,
    pub stdout: String,
    pub stderr: String,
}

/// Comparison result for one corpus entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseDiff {
    pub name: String,
    pub expect_accept: bool,
    pub oracle: RunOutcome,
    pub candidate: RunOutcome,
    pub passed: bool,
    pub reason: String,
}

/// Summary report across an entire differential corpus run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffReport {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub cases: Vec<CaseDiff>,
}

impl DiffReport {
    /// Fail-closed gate check: requires at least one case and zero failures.
    pub fn is_ok(&self) -> bool {
        self.total > 0 && self.failed == 0
    }
}

/// Extract a normalized verdict strictly gated on `exit_code`:
/// - `exit_code == 0`: `Error` if JSON explicitly says `"rejected"`, else `Accepted`.
/// - `exit_code == 1`: `Error` if JSON explicitly says `"accepted"`, else `Rejected`.
/// - Any other `exit_code` (e.g. `2`, `-1`): always `Error`.
pub fn classify_verdict(exit_code: i32, stdout: &str, stderr: &str) -> Verdict {
    let combined = format!("{}\n{}", stdout, stderr);
    let says_accepted = combined.contains("\"verdict\":\"accepted\"")
        || combined.contains("\"verdict\": \"accepted\"");
    let says_rejected = combined.contains("\"verdict\":\"rejected\"")
        || combined.contains("\"verdict\": \"rejected\"");

    match exit_code {
        0 => {
            if says_rejected {
                Verdict::Error
            } else {
                Verdict::Accepted
            }
        }
        1 => {
            if says_accepted {
                Verdict::Error
            } else {
                Verdict::Rejected
            }
        }
        _ => Verdict::Error,
    }
}

/// Loads a tab-separated differential corpus manifest (`<accept|reject>\t<name>\t<rel_path>`).
/// Blank lines and `#` comments are skipped. Rejects `..`, absolute paths, and empty manifests.
pub fn load_corpus_manifest(manifest_path: &Path) -> Result<Vec<CorpusCase>> {
    let raw = std::fs::read_to_string(manifest_path).map_err(|e| {
        Error::Config(format!(
            "failed to read corpus manifest '{}': {}",
            manifest_path.display(),
            e
        ))
    })?;
    let base_dir = manifest_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    let mut cases = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = trimmed.split('\t').collect();
        if parts.len() != 3 {
            return Err(Error::Config(format!(
                "manifest {}:{} expected 3 tab-separated columns (<accept|reject>\\t<name>\\t<rel_path>)",
                manifest_path.display(),
                idx + 1
            )));
        }
        let expect_accept = match parts[0].trim() {
            "accept" => true,
            "reject" => false,
            other => {
                return Err(Error::Config(format!(
                    "manifest {}:{} invalid expectation '{}' (expected 'accept' or 'reject')",
                    manifest_path.display(),
                    idx + 1,
                    other
                )));
            }
        };
        let name = parts[1].trim();
        let rel = Path::new(parts[2].trim());
        if name.is_empty() || rel.as_os_str().is_empty() {
            return Err(Error::Config(format!(
                "manifest {}:{} empty case name or relative path",
                manifest_path.display(),
                idx + 1
            )));
        }
        if rel.is_absolute()
            || rel
                .components()
                .any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
        {
            return Err(Error::Config(format!(
                "manifest {}:{} forbids absolute or parent-traversal path '{}'",
                manifest_path.display(),
                idx + 1,
                rel.display()
            )));
        }
        cases.push(CorpusCase {
            name: name.to_string(),
            path: base_dir.join(rel),
            expect_accept,
        });
    }

    if cases.is_empty() {
        return Err(Error::Config(format!(
            "manifest '{}' contains zero corpus cases (fail-closed)",
            manifest_path.display()
        )));
    }
    Ok(cases)
}

/// Compare an oracle outcome and candidate outcome against the expected result.
pub fn evaluate_case(case: &CorpusCase, oracle: RunOutcome, candidate: RunOutcome) -> CaseDiff {
    let expected_verdict = if case.expect_accept {
        Verdict::Accepted
    } else {
        Verdict::Rejected
    };

    let (passed, reason) = if oracle.verdict != expected_verdict {
        (
            false,
            format!(
                "oracle_expectation_mismatch: expected {:?}, got {:?} (rc={})",
                expected_verdict, oracle.verdict, oracle.exit_code
            ),
        )
    } else if candidate.verdict != oracle.verdict || candidate.exit_code != oracle.exit_code {
        (
            false,
            format!(
                "differential_mismatch: oracle=({:?}, rc={}) candidate=({:?}, rc={})",
                oracle.verdict, oracle.exit_code, candidate.verdict, candidate.exit_code
            ),
        )
    } else if !case.expect_accept && candidate.exit_code == 0 {
        (
            false,
            "negative_case_accepted_with_zero_exit".to_string(),
        )
    } else {
        (true, "ok".to_string())
    };

    CaseDiff {
        name: case.name.clone(),
        expect_accept: case.expect_accept,
        oracle,
        candidate,
        passed,
        reason,
    }
}

/// Invoke `<bin> <base_args...> <case.path>` and capture its normalized outcome.
pub fn run_binary(bin: &str, base_args: &[&str], case_path: &Path) -> RunOutcome {
    let mut cmd = Command::new(bin);
    for arg in base_args {
        cmd.arg(arg);
    }
    cmd.arg(case_path);
    match cmd.output() {
        Ok(out) => {
            let exit_code = out.status.code().unwrap_or(-1);
            let stdout = String::from_utf8_lossy(&out.stdout).to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).to_string();
            let verdict = classify_verdict(exit_code, &stdout, &stderr);
            RunOutcome {
                exit_code,
                verdict,
                stdout,
                stderr,
            }
        }
        Err(e) => RunOutcome {
            exit_code: -1,
            verdict: Verdict::Error,
            stdout: String::new(),
            stderr: format!("spawn_failed: {}", e),
        },
    }
}

/// Run a full differential corpus between an oracle binary and a candidate binary.
pub fn run_diff_corpus(
    oracle_bin: &str,
    oracle_args: &[&str],
    candidate_bin: &str,
    candidate_args: &[&str],
    cases: &[CorpusCase],
) -> DiffReport {
    let mut results = Vec::with_capacity(cases.len());
    let mut passed = 0usize;
    let mut failed = 0usize;
    for case in cases {
        let oracle = run_binary(oracle_bin, oracle_args, &case.path);
        let candidate = run_binary(candidate_bin, candidate_args, &case.path);
        let diff = evaluate_case(case, oracle, candidate);
        if diff.passed {
            passed += 1;
        } else {
            failed += 1;
        }
        results.push(diff);
    }
    DiffReport {
        total: cases.len(),
        passed,
        failed,
        cases: results,
    }
}

/// Fail-closed wrapper around `run_diff_corpus`: returns `Err(Error::Config)` if `cases` is empty.
pub fn run_diff_corpus_checked(
    oracle_bin: &str,
    oracle_args: &[&str],
    candidate_bin: &str,
    candidate_args: &[&str],
    cases: &[CorpusCase],
) -> Result<DiffReport> {
    if cases.is_empty() {
        return Err(Error::Config(
            "empty differential corpus (fail-closed)".to_string(),
        ));
    }
    Ok(run_diff_corpus(
        oracle_bin,
        oracle_args,
        candidate_bin,
        candidate_args,
        cases,
    ))
}


/// CLI entry point for `rattle-build diff-oracle`.
pub fn run_diff_oracle_cmd(mut args: impl Iterator<Item = String>) -> Result<()> {
    let mut oracle_bin: Option<String> = None;
    let mut candidate_bin: Option<String> = None;
    let mut corpus_path: Option<PathBuf> = None;
    let mut oracle_args: Vec<String> = Vec::new();
    let mut candidate_args: Vec<String> = Vec::new();
    let mut json_mode = false;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--oracle" => {
                oracle_bin = Some(
                    args.next()
                        .ok_or_else(|| Error::Config("missing value for `--oracle`".to_string()))?,
                );
            }
            "--candidate" => {
                candidate_bin = Some(
                    args.next()
                        .ok_or_else(|| Error::Config("missing value for `--candidate`".to_string()))?,
                );
            }
            "--corpus" => {
                let p = args
                    .next()
                    .ok_or_else(|| Error::Config("missing value for `--corpus`".to_string()))?;
                corpus_path = Some(PathBuf::from(p));
            }
            "--oracle-arg" => {
                oracle_args.push(
                    args.next()
                        .ok_or_else(|| Error::Config("missing value for `--oracle-arg`".to_string()))?,
                );
            }
            "--candidate-arg" => {
                candidate_args.push(
                    args.next()
                        .ok_or_else(|| Error::Config("missing value for `--candidate-arg`".to_string()))?,
                );
            }
            "--json" => json_mode = true,
            other => return Err(Error::Config(format!("unknown `diff-oracle` flag: {other}"))),
        }
    }

    let oracle = oracle_bin
        .ok_or_else(|| Error::Config("`diff-oracle` requires `--oracle <bin>`".to_string()))?;
    let candidate = candidate_bin
        .ok_or_else(|| Error::Config("`diff-oracle` requires `--candidate <bin>`".to_string()))?;
    let corpus = corpus_path
        .ok_or_else(|| Error::Config("`diff-oracle` requires `--corpus <manifest.tsv>`".to_string()))?;

    let cases = load_corpus_manifest(&corpus)?;
    let o_refs: Vec<&str> = oracle_args.iter().map(String::as_str).collect();
    let c_refs: Vec<&str> = candidate_args.iter().map(String::as_str).collect();
    let report = run_diff_corpus_checked(&oracle, &o_refs, &candidate, &c_refs, &cases)?;

    if json_mode {
        let mut case_vals = Vec::with_capacity(report.cases.len());
        for c in &report.cases {
            let mut cm = BTreeMap::new();
            cm.insert("name".to_string(), Json::Str(c.name.clone()));
            cm.insert("expect_accept".to_string(), Json::Bool(c.expect_accept));
            cm.insert("passed".to_string(), Json::Bool(c.passed));
            cm.insert("reason".to_string(), Json::Str(c.reason.clone()));
            cm.insert("oracle_rc".to_string(), Json::Int(i64::from(c.oracle.exit_code)));
            cm.insert(
                "oracle_verdict".to_string(),
                Json::Str(c.oracle.verdict.as_str().to_string()),
            );
            cm.insert(
                "candidate_rc".to_string(),
                Json::Int(i64::from(c.candidate.exit_code)),
            );
            cm.insert(
                "candidate_verdict".to_string(),
                Json::Str(c.candidate.verdict.as_str().to_string()),
            );
            case_vals.push(Json::Obj(cm));
        }
        let mut root = BTreeMap::new();
        root.insert("total".to_string(), Json::Int(report.total as i64));
        root.insert("passed".to_string(), Json::Int(report.passed as i64));
        root.insert("failed".to_string(), Json::Int(report.failed as i64));
        root.insert("cases".to_string(), Json::Arr(case_vals));
        println!("{}", Json::Obj(root).to_json_string());
    } else {
        println!(
            "diff-oracle: {}/{} passed ({} failed)",
            report.passed, report.total, report.failed
        );
        for c in &report.cases {
            println!(
                "  [{}] {} (oracle={:?}/rc={}, candidate={:?}/rc={}) {}",
                if c.passed { "PASS" } else { "FAIL" },
                c.name,
                c.oracle.verdict,
                c.oracle.exit_code,
                c.candidate.verdict,
                c.candidate.exit_code,
                c.reason
            );
        }
    }

    if !report.is_ok() {
        std::process::exit(1);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_outcome(exit_code: i32, stdout: &str, stderr: &str) -> RunOutcome {
        RunOutcome {
            exit_code,
            verdict: classify_verdict(exit_code, stdout, stderr),
            stdout: stdout.to_string(),
            stderr: stderr.to_string(),
        }
    }

    #[test]
    fn classify_verdict_gates_strictly_on_exit_code() {
        assert_eq!(
            classify_verdict(0, r#"{"verdict":"accepted"}"#, ""),
            Verdict::Accepted
        );
        // Benign log containing REJECTED on rc=0 must NOT flip Accepted -> Rejected.
        assert_eq!(
            classify_verdict(0, "log: REJECTED old token", ""),
            Verdict::Accepted
        );
        // Explicit JSON contradiction on rc=0 must return Error.
        assert_eq!(
            classify_verdict(0, r#"{"verdict":"rejected"}"#, ""),
            Verdict::Error
        );
        assert_eq!(
            classify_verdict(1, r#"{"verdict": "rejected"}"#, ""),
            Verdict::Rejected
        );
        assert_eq!(
            classify_verdict(1, "", "TacticRefused: omega failed"),
            Verdict::Rejected
        );
        assert_eq!(
            classify_verdict(1, r#"{"verdict":"accepted"}"#, ""),
            Verdict::Error
        );
        // Crash (rc=2) with REJECTED text must be Error, never Rejected.
        assert_eq!(classify_verdict(2, "REJECTED", "panic"), Verdict::Error);
    }

    #[test]
    fn evaluate_case_enforces_parity_and_fail_closed() {
        let pos = CorpusCase {
            name: "pos".to_string(),
            path: PathBuf::from("pos.antt"),
            expect_accept: true,
        };
        let ok = mk_outcome(0, r#"{"verdict":"accepted"}"#, "");
        let bad = mk_outcome(1, r#"{"verdict":"rejected"}"#, "");
        assert!(evaluate_case(&pos, ok.clone(), ok.clone()).passed);
        let diff = evaluate_case(&pos, ok.clone(), bad.clone());
        assert!(!diff.passed);
        assert!(diff.reason.contains("differential_mismatch"));

        let neg = CorpusCase {
            name: "neg".to_string(),
            path: PathBuf::from("neg.antt"),
            expect_accept: false,
        };
        assert!(evaluate_case(&neg, bad.clone(), bad.clone()).passed);
        assert!(!evaluate_case(&neg, bad, ok.clone()).passed);
        assert!(!evaluate_case(&neg, ok.clone(), ok).passed);
    }

    #[test]
    fn run_diff_corpus_checked_fails_closed_on_empty() {
        let err = run_diff_corpus_checked("true", &[], "true", &[], &[]);
        assert!(err.is_err());
        let empty = run_diff_corpus("true", &[], "true", &[], &[]);
        assert!(!empty.is_ok());
    }

    #[test]
    fn load_corpus_manifest_rejects_empty_and_traversal() {
        let dir = std::env::temp_dir().join(format!("rattle_diff_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);

        let empty_p = dir.join("empty.tsv");
        std::fs::write(&empty_p, "# only comments\n\n").expect("write empty");
        assert!(load_corpus_manifest(&empty_p).is_err());

        let trav_p = dir.join("trav.tsv");
        std::fs::write(&trav_p, "accept\tbad\t../escape.rjt2.hex\n").expect("write trav");
        assert!(load_corpus_manifest(&trav_p).is_err());

        let ok_p = dir.join("ok.tsv");
        std::fs::write(&ok_p, "accept\tnat_eq\tnat_eq.rjt2.hex\nreject\tneq\tneq.rjt2.hex\n")
            .expect("write ok");
        let loaded = load_corpus_manifest(&ok_p).expect("load ok");
        assert_eq!(loaded.len(), 2);
        assert!(loaded[0].expect_accept);
        assert!(!loaded[1].expect_accept);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_diff_corpus_executes_matching_and_mismatching_binaries() {
        let cases = vec![CorpusCase {
            name: "true_ok".to_string(),
            path: PathBuf::from("ignored.antt"),
            expect_accept: true,
        }];
        let match_rep = run_diff_corpus_checked("true", &[], "true", &[], &cases).expect("match");
        assert!(match_rep.is_ok());
        assert_eq!(match_rep.total, 1);
        assert_eq!(match_rep.passed, 1);
        assert_eq!(match_rep.failed, 0);

        let mismatch_rep =
            run_diff_corpus_checked("true", &[], "false", &[], &cases).expect("mismatch");
        assert!(!mismatch_rep.is_ok());
        assert_eq!(mismatch_rep.total, 1);
        assert_eq!(mismatch_rep.passed, 0);
        assert_eq!(mismatch_rep.failed, 1);
    }
}
