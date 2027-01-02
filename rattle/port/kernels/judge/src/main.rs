#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

use std::env;
use std::path::Path;
use std::process::ExitCode;

use rattle_judge_kernel::{load_rjt2_file, verify_wire_bytes_detailed};

fn escape_json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: rant-judge <path.rjt2>");
        return ExitCode::from(2);
    };
    if args.next().is_some() {
        eprintln!("rant-judge: expected exactly 1 argument (<path.rjt2>)");
        return ExitCode::from(2);
    }

    let bytes = match load_rjt2_file(Path::new(&path)) {
        Ok(b) => b,
        Err(err) => {
            eprintln!("rant-judge: failed to read '{}': {}", path, err);
            return ExitCode::from(2);
        }
    };

    match verify_wire_bytes_detailed(&bytes) {
        Ok(receipt) if receipt.accepted && receipt.audit_leaks_detected == 0 => {
            println!(
                "{{\"verdict\":\"accepted\",\"steps_spent\":{},\"audit_nodes\":{},\"audit_leaks\":0}}",
                receipt.steps_spent, receipt.audit_nodes_checked
            );
            ExitCode::SUCCESS
        }
        Ok(receipt) => {
            println!(
                "{{\"verdict\":\"rejected\",\"reason\":\"not_equal_or_audit_leak\",\"steps_spent\":{},\"audit_leaks\":{}}}",
                receipt.steps_spent, receipt.audit_leaks_detected
            );
            ExitCode::from(1)
        }
        Err(err) => {
            let reason = escape_json_str(&format!("{:?}", err));
            println!("{{\"verdict\":\"rejected\",\"reason\":\"{}\"}}", reason);
            ExitCode::from(1)
        }
    }
}
