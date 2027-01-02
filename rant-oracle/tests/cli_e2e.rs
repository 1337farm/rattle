use std::io::Write;
use std::process::{Command, Stdio};

use rant_oracle::w2_i04::encode_request_json;
use rant_oracle::w2_i17::build_verify_request;
use rattle_judge_kernel::{encode_rjt2, TermNode, Tm};

fn rant_oracle_bin() -> &'static str {
    env!("CARGO_BIN_EXE_rant-oracle")
}

#[test]
fn cli_verify_file_handles_positive_negative_and_io_errors() {
    let dir = std::env::temp_dir().join(format!("rant_oracle_cli_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);

    let ok_path = dir.join("ok.rjt2");
    let ok_bytes = encode_rjt2(
        1_000,
        &[TermNode::NatTy, TermNode::NatLit(42), TermNode::NatLit(42)],
        0,
        1,
        2,
    )
    .expect("encode ok");
    std::fs::write(&ok_path, ok_bytes).expect("write ok");

    let ill_path = dir.join("ill.rjt2");
    let ill_bytes = encode_rjt2(
        10_000,
        &[
            TermNode::NatTy,
            TermNode::NatLit(1),
            TermNode::NatLit(2),
            TermNode::App(Tm(1), Tm(2)),
        ],
        0,
        3,
        3,
    )
    .expect("encode ill");
    std::fs::write(&ill_path, ill_bytes).expect("write ill");

    let out_ok = Command::new(rant_oracle_bin())
        .args(["--verify-file", ok_path.to_str().expect("utf8")])
        .output()
        .expect("run ok");
    assert_eq!(out_ok.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out_ok.stdout).contains("\"verdict\":\"accepted\""));

    let out_ill = Command::new(rant_oracle_bin())
        .args(["--verify-file", ill_path.to_str().expect("utf8")])
        .output()
        .expect("run ill");
    assert_eq!(out_ill.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out_ill.stdout).contains("\"verdict\":\"rejected\""));

    let out_miss = Command::new(rant_oracle_bin())
        .args(["--verify-file", dir.join("missing.rjt2").to_str().expect("utf8")])
        .output()
        .expect("run miss");
    assert_eq!(out_miss.status.code(), Some(2));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_serve_stdio_enforces_cross_process_replay_protection() {
    let payload = encode_rjt2(
        1_000,
        &[TermNode::NatTy, TermNode::NatLit(7), TermNode::NatLit(7)],
        0,
        1,
        2,
    )
    .expect("encode");
    let req = build_verify_request(
        "00000000-0000-4000-8000-000000000099".to_string(),
        "ab".repeat(32),
        1_000,
        &payload,
    )
    .expect("req");
    let line = encode_request_json(&req);

    let mut child = Command::new(rant_oracle_bin())
        .arg("--serve-stdio")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn serve-stdio");

    {
        let stdin = child.stdin.as_mut().expect("stdin");
        writeln!(stdin, "{}", line).expect("write 1");
        writeln!(stdin, "{}", line).expect("write 2 (replay)");
    }

    let out = child.wait_with_output().expect("wait");
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    let resp_lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(resp_lines.len(), 2, "expected 2 response lines: {}", stdout);
    assert!(
        resp_lines[0].contains("\"ADMITTED\""),
        "first request should be admitted: {}",
        resp_lines[0]
    );
    assert!(
        resp_lines[1].contains("\"REJECTED\"") || resp_lines[1].contains("\"ERROR\""),
        "duplicate nonce must be rejected: {}",
        resp_lines[1]
    );
}
