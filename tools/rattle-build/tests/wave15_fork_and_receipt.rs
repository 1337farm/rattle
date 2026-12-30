//! Wave 15A tests: Strict token-based `probe_fork_hooks` and forward-compatible
//! refinement SHA-256 fields on `PluginReceipt` (keeping refinement theorem gated fail-closed).

use rattle_build::plugin::PluginReceipt;
use rattle_build::sha256::sha256_hex;
use rattle_build::target::{TargetTriple, VerificationTier};
use rattle_build::toolchain::parse_fork_hooks_help;

#[test]
fn probe_fork_hooks_rejects_prose_false_positives_and_accepts_exact_tokens() {
    let prose_only = r#"
usage: rattle <step>
  build        Note: does not support no-contract-list-mode or --recipe-legacy
  verdict      Generates proof verdict (see recipe.json docs for future format)
"#;
    let caps = parse_fork_hooks_help(prose_only);
    assert!(!caps.supports_contract_list, "must not match substring in prose");
    assert!(!caps.supports_prove_recipe, "must not match prose mention of recipe.json or --recipe-legacy");

    let valid_help = r#"
usage: rattle <step>
  contract-list   Emit crate contract list
  prove           Run proof steps (--recipe <path>)
"#;
    let caps_ok = parse_fork_hooks_help(valid_help);
    assert!(caps_ok.supports_contract_list);
    assert!(caps_ok.supports_prove_recipe);
}

#[test]
fn plugin_receipt_parses_optional_refinement_hashes_and_rejects_bad_hex() {
    let hf = TargetTriple::Wasm32UnknownUnknown
        .default_host_facts()
        .canonical_sha256();
    let mir = sha256_hex(b"mir");
    let out = sha256_hex(b"out");
    let plug = sha256_hex(b"plug");
    let thm = sha256_hex(b"thm");
    let chk = sha256_hex(b"chk");
    let lgc = sha256_hex(b"lgc");
    let sem = sha256_hex(b"sem");

    let good_json = format!(
        r#"{{
  "schema_version": 1,
  "target_triple": "wasm32-unknown-unknown",
  "host_facts_sha256": "{hf}",
  "axioms": [],
  "input_mir_sha256": "{mir}",
  "output_wasm_sha256": "{out}",
  "plugin_bin_sha256": "{plug}",
  "verification_tier": "verified-mir-only",
  "proof_holes": 0,
  "refinement_theorem_sha256": "{thm}",
  "refinement_checker_bin_sha256": "{chk}",
  "refinement_checked_logic_sha256": "{lgc}",
  "wasm_semantics_spec_sha256": "{sem}"
}}"#
    );
    let receipt = PluginReceipt::parse_and_validate(
        &good_json,
        TargetTriple::Wasm32UnknownUnknown,
        &hf,
        &mir,
        &out,
        &plug,
        false,
    )
    .expect("valid optional refinement fields must parse");
    assert_eq!(receipt.verification_tier, VerificationTier::VerifiedMirOnly);
    assert_eq!(receipt.refinement_theorem_sha256.as_deref(), Some(thm.as_str()));
    assert_eq!(receipt.refinement_checker_bin_sha256.as_deref(), Some(chk.as_str()));
    assert_eq!(receipt.refinement_checked_logic_sha256.as_deref(), Some(lgc.as_str()));
    assert_eq!(receipt.wasm_semantics_spec_sha256.as_deref(), Some(sem.as_str()));

    // Bad hex in refinement_theorem_sha256 must fail closed.
    let bad_hex = good_json.replace(&thm, "not-a-sha256");
    assert!(PluginReceipt::parse_and_validate(
        &bad_hex,
        TargetTriple::Wasm32UnknownUnknown,
        &hf,
        &mir,
        &out,
        &plug,
        false,
    )
    .is_err());

    // Even when all 4 refinement SHA-256 fields are populated, verified-wasm-refinement
    // MUST still be rejected when has_checked_wasm_refinement_theorem == false!
    let spoof = good_json.replace("verified-mir-only", "verified-wasm-refinement");
    assert!(PluginReceipt::parse_and_validate(
        &spoof,
        TargetTriple::Wasm32UnknownUnknown,
        &hf,
        &mir,
        &out,
        &plug,
        false,
    )
    .is_err());
}
