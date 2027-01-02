//! Hardened proof-certificate emission & live verification through
//! `rattle-judge-kernel` (`RJT2`) and `rattle-proved-kernel`.

use crate::ast::Module;
use rattle_judge_kernel::bigint::BigUint;
use rattle_judge_kernel::native_nat::NatOp;
use rattle_judge_kernel::wire::{encode_rjt2, verify_wire_bytes_detailed};
use rattle_judge_kernel::{TermNode, Tm};
use rattle_proved_kernel::w6_i27::proof_digest64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofReceipt {
    pub rjt2_bytes: Vec<u8>,
    pub fn_count: usize,
    pub const_count: usize,
    pub fnv1a_digest: u64,
}

/// Emit a deterministic, typed `RJT2` proof certificate anchoring the module's
/// item counts (`fn_count + const_count == total_items : Nat`) and verify it live
/// through `rattle-judge-kernel::wire::verify_wire_bytes_detailed`, then seal
/// with `rattle-proved-kernel::w6_i27::proof_digest64`.
pub fn emit_and_verify_module_proof(module: &Module) -> Result<ProofReceipt, String> {
    let fn_count = module.functions.len() as u64;
    let const_count = module.consts.len() as u64;
    let total_items = fn_count.saturating_add(const_count);

    let nodes = vec![
        TermNode::NatTy,
        TermNode::BigNatLit(BigUint::from_u64(fn_count).to_le_bytes()),
        TermNode::BigNatLit(BigUint::from_u64(const_count).to_le_bytes()),
        TermNode::NatBin(NatOp::Add, Tm(1), Tm(2)),
        TermNode::BigNatLit(BigUint::from_u64(total_items).to_le_bytes()),
    ];

    let rjt2_bytes = encode_rjt2(4096, &nodes, 0, 3, 4)
        .map_err(|e| format!("encode_rjt2 failed: {e:?}"))?;

    let _receipt = verify_wire_bytes_detailed(&rjt2_bytes)
        .map_err(|e| format!("rattle-judge-kernel rejected RJT2 proof certificate: {e:?}"))?;

    let mut payload = Vec::new();
    if let Some(name) = &module.name {
        payload.extend_from_slice(name.as_bytes());
    }
    payload.extend_from_slice(&total_items.to_le_bytes());
    for f in &module.functions {
        payload.extend_from_slice(f.name.as_bytes());
        payload.extend_from_slice(&(f.params.len() as u64).to_le_bytes());
    }
    payload.extend_from_slice(&rjt2_bytes);

    let digest = proof_digest64(b"rantc.module.rjt2.v1", &payload);

    Ok(ProofReceipt {
        rjt2_bytes,
        fn_count: module.functions.len(),
        const_count: module.consts.len(),
        fnv1a_digest: digest,
    })
}
