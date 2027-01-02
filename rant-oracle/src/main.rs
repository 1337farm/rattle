#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

use std::env;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use rant_oracle::w2_i04::{encode_response_json, Verdict};
use rant_oracle::w2_i05::decode_request_json;
use rant_oracle::w2_i12::DosLimits;
use rant_oracle::w2_i15::build_fail_closed_response;
use rant_oracle::w2_i16::MonotonicClock;
use rant_oracle::w2_i17::build_verify_request;
use rant_oracle::{open_default_oracle_server, OracleConfig};
use rattle_judge_kernel::load_rjt2_file;

fn default_config(replay_cap: usize, max_ms: u64) -> OracleConfig {
    OracleConfig {
        oracle_binary_sha256: "0".repeat(64),
        expected_peer_uid: None,
        replay_capacity: replay_cap,
        replay_ttl: Duration::from_secs(300),
        harness_cap_ms: max_ms,
        audit_capacity: 256,
        hash_seed: 0x5241_4E54_4F52_4143,
    }
}

fn run_verify_file(path: &str) -> ExitCode {
    let payload = match load_rjt2_file(Path::new(path)) {
        Ok(b) => b,
        Err(err) => {
            eprintln!("rant-oracle: failed to read '{}': {}", path, err);
            return ExitCode::from(2);
        }
    };
    let mut server = match open_default_oracle_server(default_config(16, 5_000)) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("rant-oracle: server init failed: {:?}", err);
            return ExitCode::from(2);
        }
    };
    let req = match build_verify_request(
        "00000000-0000-4000-8000-000000000001".to_string(),
        "01".repeat(32),
        5_000,
        &payload,
    ) {
        Ok(r) => r,
        Err(err) => {
            println!("{{\"verdict\":\"rejected\",\"reason\":\"{:?}\"}}", err);
            return ExitCode::from(1);
        }
    };
    let resp = server.process_request(&req, &MonotonicClock);
    match resp.verdict {
        Verdict::Admitted => {
            println!(
                "{{\"verdict\":\"accepted\",\"receipt\":\"{}\"}}",
                resp.proof_receipt_sha256
            );
            ExitCode::SUCCESS
        }
        Verdict::Rejected | Verdict::Error => {
            let reason = resp.reason.as_deref().unwrap_or("rejected");
            println!("{{\"verdict\":\"rejected\",\"reason\":\"{}\"}}", reason);
            ExitCode::from(1)
        }
    }
}

fn read_bounded_line<R: BufRead>(reader: &mut R, max_bytes: usize) -> io::Result<Option<Vec<u8>>> {
    let mut buf = Vec::new();
    let mut limited = reader.take((max_bytes as u64).saturating_add(1));
    let n = limited.read_until(b'\n', &mut buf)?;
    if n == 0 {
        return Ok(None);
    }
    if buf.len() > max_bytes {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "stdio line exceeds max_frame_bytes",
        ));
    }
    while matches!(buf.last(), Some(b'\n' | b'\r')) {
        buf.pop();
    }
    Ok(Some(buf))
}

fn run_serve_stdio(replay_cap: usize, max_ms: u64) -> ExitCode {
    let cfg = default_config(replay_cap, max_ms);
    let bin_sha = cfg.oracle_binary_sha256.clone();
    let mut server = match open_default_oracle_server(cfg) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("rant-oracle: invalid config: {:?}", err);
            return ExitCode::from(2);
        }
    };
    let limits = DosLimits::default();
    let stdin = io::stdin();
    let mut reader = BufReader::new(stdin.lock());
    let stdout = io::stdout();
    let mut writer = stdout.lock();

    loop {
        let line = match read_bounded_line(&mut reader, limits.max_frame_bytes) {
            Ok(Some(b)) => b,
            Ok(None) => break,
            Err(err) => {
                eprintln!("rant-oracle: stdio read error: {}", err);
                return ExitCode::from(2);
            }
        };
        if line.is_empty() {
            continue;
        }
        let resp = match decode_request_json(&line, limits.max_json_depth) {
            Ok(req) => server.process_request(&req, &MonotonicClock),
            Err(err) => build_fail_closed_response(
                "00000000-0000-4000-8000-000000000000",
                &"0".repeat(64),
                None,
                err.error_code(),
                "request_parse_failed",
                &bin_sha,
            ),
        };
        if writeln!(writer, "{}", encode_response_json(&resp)).is_err() || writer.flush().is_err() {
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let Some(first) = args.next() else {
        eprintln!("usage: rant-oracle --verify-file <path> | --serve-stdio [--replay-cap <n>] [--max-ms <n>]");
        return ExitCode::from(2);
    };

    match first.as_str() {
        "--verify-file" => {
            let Some(path) = args.next() else {
                eprintln!("rant-oracle: missing value for --verify-file");
                return ExitCode::from(2);
            };
            if args.next().is_some() {
                eprintln!("rant-oracle: unexpected extra arguments after --verify-file");
                return ExitCode::from(2);
            }
            run_verify_file(&path)
        }
        "--serve-stdio" => {
            let mut replay_cap = 1024usize;
            let mut max_ms = 5_000u64;
            while let Some(flag) = args.next() {
                match flag.as_str() {
                    "--replay-cap" => {
                        let Some(v) = args.next().and_then(|s| s.parse::<usize>().ok()) else {
                            eprintln!("rant-oracle: invalid --replay-cap");
                            return ExitCode::from(2);
                        };
                        replay_cap = v;
                    }
                    "--max-ms" => {
                        let Some(v) = args.next().and_then(|s| s.parse::<u64>().ok()) else {
                            eprintln!("rant-oracle: invalid --max-ms");
                            return ExitCode::from(2);
                        };
                        max_ms = v;
                    }
                    other => {
                        eprintln!("rant-oracle: unknown flag '{}'", other);
                        return ExitCode::from(2);
                    }
                }
            }
            run_serve_stdio(replay_cap, max_ms)
        }
        other => {
            eprintln!("rant-oracle: unknown mode '{}'", other);
            ExitCode::from(2)
        }
    }
}
