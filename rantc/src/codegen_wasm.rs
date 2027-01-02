//! Pure-`std` WebAssembly (WASM32) binary module emitter for pure `.rt` modules.

use crate::ast::{BinOp, Expr, Function, Module, Type, UnOp};
use std::collections::HashMap;

fn push_uleb(out: &mut Vec<u8>, mut val: u64) {
    loop {
        let mut byte = (val & 0x7F) as u8;
        val >>= 7;
        if val != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if val == 0 {
            break;
        }
    }
}

fn push_sleb(out: &mut Vec<u8>, mut val: i64) {
    loop {
        let byte = (val & 0x7F) as u8;
        val >>= 7;
        let done = (val == 0 && (byte & 0x40) == 0) || (val == -1 && (byte & 0x40) != 0);
        if done {
            out.push(byte);
            break;
        }
        out.push(byte | 0x80);
    }
}

fn push_section(wasm: &mut Vec<u8>, id: u8, payload: &[u8]) {
    wasm.push(id);
    push_uleb(wasm, payload.len() as u64);
    wasm.extend_from_slice(payload);
}

fn wasm_valtype(ty: &Type) -> Option<u8> {
    match ty {
        Type::U64 | Type::I64 | Type::U8 | Type::Bool | Type::Named(_) => Some(0x7E), // i64
        Type::Void => None,
    }
}

/// Emit a valid WASM32 binary module for pure arithmetic/control-free `.rt` modules
/// (such as `examples/rant/de_26.rt..de_50.rt`).
pub fn emit_wasm(module: &Module) -> Result<Vec<u8>, String> {
    let mut wasm = Vec::new();
    wasm.extend_from_slice(b"\0asm");
    wasm.extend_from_slice(&1u32.to_le_bytes());

    let mut fn_indices: HashMap<&str, u32> = HashMap::new();
    for (idx, f) in module.functions.iter().enumerate() {
        fn_indices.insert(f.name.as_str(), idx as u32);
    }

    // Section 1: Type section (one type entry per function)
    let mut type_sec = Vec::new();
    push_uleb(&mut type_sec, module.functions.len() as u64);
    for f in &module.functions {
        type_sec.push(0x60); // func type
        push_uleb(&mut type_sec, f.params.len() as u64);
        for p in &f.params {
            type_sec.push(wasm_valtype(&p.ty).unwrap_or(0x7E));
        }
        if let Some(rt) = wasm_valtype(&f.ret_ty) {
            push_uleb(&mut type_sec, 1);
            type_sec.push(rt);
        } else {
            push_uleb(&mut type_sec, 0);
        }
    }
    push_section(&mut wasm, 1, &type_sec);

    // Section 3: Function section
    let mut fn_sec = Vec::new();
    push_uleb(&mut fn_sec, module.functions.len() as u64);
    for idx in 0..module.functions.len() {
        push_uleb(&mut fn_sec, idx as u64);
    }
    push_section(&mut wasm, 3, &fn_sec);

    // Section 7: Export section (all `pub fn`)
    let exports: Vec<(u32, &Function)> = module
        .functions
        .iter()
        .enumerate()
        .filter(|(_, f)| f.is_pub)
        .map(|(i, f)| (i as u32, f))
        .collect();
    if !exports.is_empty() {
        let mut exp_sec = Vec::new();
        push_uleb(&mut exp_sec, exports.len() as u64);
        for (idx, f) in exports {
            push_uleb(&mut exp_sec, f.name.len() as u64);
            exp_sec.extend_from_slice(f.name.as_bytes());
            exp_sec.push(0x00); // func export
            push_uleb(&mut exp_sec, idx as u64);
        }
        push_section(&mut wasm, 7, &exp_sec);
    }

    // Section 10: Code section
    let mut code_sec = Vec::new();
    push_uleb(&mut code_sec, module.functions.len() as u64);
    for f in &module.functions {
        let mut body = Vec::new();
        push_uleb(&mut body, 0); // 0 extra local groups
        let mut locals: HashMap<&str, u32> = HashMap::new();
        for (i, p) in f.params.iter().enumerate() {
            locals.insert(p.name.as_str(), i as u32);
        }
        if let Some(tail) = &f.tail_expr {
            emit_wasm_expr(tail, &locals, &fn_indices, &mut body)?;
        }
        body.push(0x0B); // end
        push_uleb(&mut code_sec, body.len() as u64);
        code_sec.extend_from_slice(&body);
    }
    push_section(&mut wasm, 10, &code_sec);

    Ok(wasm)
}

fn emit_wasm_expr(
    expr: &Expr,
    locals: &HashMap<&str, u32>,
    fn_indices: &HashMap<&str, u32>,
    out: &mut Vec<u8>,
) -> Result<(), String> {
    match expr {
        Expr::IntLit(v) => {
            out.push(0x42); // i64.const
            push_sleb(out, *v as i64);
            Ok(())
        }
        Expr::BoolLit(b) => {
            out.push(0x42);
            push_sleb(out, if *b { 1 } else { 0 });
            Ok(())
        }
        Expr::Var(name) => {
            let Some(&idx) = locals.get(name.as_str()) else {
                return Err(format!("wasm backend: unknown local `{}`", name));
            };
            out.push(0x20); // local.get
            push_uleb(out, idx as u64);
            Ok(())
        }
        Expr::Cast { expr, .. } => emit_wasm_expr(expr, locals, fn_indices, out),
        Expr::Unary { op, expr } => {
            match op {
                UnOp::Not => {
                    emit_wasm_expr(expr, locals, fn_indices, out)?;
                    out.push(0x50); // i64.eqz -> i32
                    out.push(0xAD); // i64.extend_i32_u
                }
                UnOp::Neg => {
                    out.push(0x42);
                    push_sleb(out, 0);
                    emit_wasm_expr(expr, locals, fn_indices, out)?;
                    out.push(0x7D); // i64.sub
                }
                UnOp::BitNot => {
                    emit_wasm_expr(expr, locals, fn_indices, out)?;
                    out.push(0x42);
                    push_sleb(out, -1);
                    out.push(0x85); // i64.xor
                }
            }
            Ok(())
        }
        Expr::Binary { op, lhs, rhs } => {
            emit_wasm_expr(lhs, locals, fn_indices, out)?;
            emit_wasm_expr(rhs, locals, fn_indices, out)?;
            match op {
                BinOp::Add => out.push(0x7C),
                BinOp::Sub => out.push(0x7D),
                BinOp::Mul => out.push(0x7E),
                BinOp::Div => out.push(0x80), // i64.div_u
                BinOp::Mod => out.push(0x82), // i64.rem_u
                BinOp::BitAnd => out.push(0x83),
                BinOp::BitOr => out.push(0x84),
                BinOp::BitXor => out.push(0x85),
                BinOp::Shl => out.push(0x86),
                BinOp::Shr => out.push(0x88), // i64.shr_u
                BinOp::Eq => {
                    out.push(0x51);
                    out.push(0xAD);
                }
                BinOp::Ne => {
                    out.push(0x52);
                    out.push(0xAD);
                }
                BinOp::Lt => {
                    out.push(0x54);
                    out.push(0xAD);
                }
                BinOp::Gt => {
                    out.push(0x56);
                    out.push(0xAD);
                }
                BinOp::Le => {
                    out.push(0x58);
                    out.push(0xAD);
                }
                BinOp::Ge => {
                    out.push(0x5A);
                    out.push(0xAD);
                }
                BinOp::And => out.push(0x83),
                BinOp::Or => out.push(0x84),
            }
            Ok(())
        }
        Expr::Call { callee, args } => {
            let Some(&idx) = fn_indices.get(callee.as_str()) else {
                return Err(format!("wasm backend: unknown function `{}`", callee));
            };
            for a in args {
                emit_wasm_expr(a, locals, fn_indices, out)?;
            }
            out.push(0x10); // call
            push_uleb(out, idx as u64);
            Ok(())
        }
        Expr::StrLit(_)
        | Expr::StructLit { .. }
        | Expr::EnumLit { .. }
        | Expr::FieldAccess { .. }
        | Expr::Index { .. } => {
            Err("wasm backend: aggregate/string expressions require native target".to_string())
        }
    }
}
