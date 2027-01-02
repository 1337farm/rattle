//! Pure-`std` WebAssembly (WASM32) binary module emitter for `.rt` modules.
//! Supports pure expressions, `const` folding, `let`/`let mut` locals, assignment,
//! `if`/`else if`/`else`, `while`, `break`, `continue`, `return`, and multi-function calls.
//! Bit-identical to Stage 3 pure-Rant `rant/compiler/rantc.rt emit-wasm`.

use crate::ast::{BinOp, Expr, Function, Module, Stmt, Type, UnOp};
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

fn collect_stmt_locals(stmts: &[Stmt], locals: &mut HashMap<String, u32>, next_idx: &mut u32) {
    for st in stmts {
        match st {
            Stmt::Let { name, .. } => {
                if !locals.contains_key(name) {
                    locals.insert(name.clone(), *next_idx);
                    *next_idx += 1;
                }
            }
            Stmt::If {
                then_body,
                else_body,
                ..
            } => {
                collect_stmt_locals(then_body, locals, next_idx);
                collect_stmt_locals(else_body, locals, next_idx);
            }
            Stmt::While { body, .. } => {
                collect_stmt_locals(body, locals, next_idx);
            }
            _ => {}
        }
    }
}

/// Emit a valid WASM32 binary module for `.rt` modules (expressions + full control flow).
pub fn emit_wasm(module: &Module) -> Result<Vec<u8>, String> {
    let mut wasm = Vec::new();
    wasm.extend_from_slice(b"\0asm");
    wasm.extend_from_slice(&1u32.to_le_bytes());

    let mut consts: HashMap<&str, u64> = HashMap::new();
    for c in &module.consts {
        if let Expr::IntLit(v) = c.value {
            consts.insert(c.name.as_str(), v);
        } else if let Expr::BoolLit(b) = c.value {
            consts.insert(c.name.as_str(), if b { 1 } else { 0 });
        }
    }

    let mut fn_indices: HashMap<&str, u32> = HashMap::new();
    let mut fn_is_void: HashMap<&str, bool> = HashMap::new();
    for (idx, f) in module.functions.iter().enumerate() {
        fn_indices.insert(f.name.as_str(), idx as u32);
        fn_is_void.insert(f.name.as_str(), wasm_valtype(&f.ret_ty).is_none());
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
        let mut locals: HashMap<String, u32> = HashMap::new();
        for (i, p) in f.params.iter().enumerate() {
            locals.insert(p.name.clone(), i as u32);
        }
        let param_count = f.params.len() as u32;
        let mut next_idx = param_count;
        collect_stmt_locals(&f.body, &mut locals, &mut next_idx);
        let extra_locals = next_idx - param_count;
        if extra_locals == 0 {
            push_uleb(&mut body, 0);
        } else {
            push_uleb(&mut body, 1);
            push_uleb(&mut body, extra_locals as u64);
            body.push(0x7E); // i64
        }

        let ctx = WasmCtx {
            locals: &locals,
            consts: &consts,
            fn_indices: &fn_indices,
            fn_is_void: &fn_is_void,
        };
        emit_wasm_stmts(&f.body, &ctx, None, &mut body)?;
        if let Some(tail) = &f.tail_expr {
            emit_wasm_expr(tail, &ctx, &mut body)?;
        } else if wasm_valtype(&f.ret_ty).is_some() {
            body.push(0x42); // i64.const 0 fallback
            push_sleb(&mut body, 0);
        }
        body.push(0x0B); // end
        push_uleb(&mut code_sec, body.len() as u64);
        code_sec.extend_from_slice(&body);
    }
    push_section(&mut wasm, 10, &code_sec);

    Ok(wasm)
}

struct WasmCtx<'a> {
    locals: &'a HashMap<String, u32>,
    consts: &'a HashMap<&'a str, u64>,
    fn_indices: &'a HashMap<&'a str, u32>,
    fn_is_void: &'a HashMap<&'a str, bool>,
}

fn emit_wasm_stmts(
    stmts: &[Stmt],
    ctx: &WasmCtx<'_>,
    loop_depth: Option<u32>,
    out: &mut Vec<u8>,
) -> Result<(), String> {
    for st in stmts {
        match st {
            Stmt::Let { name, init, .. } => {
                emit_wasm_expr(init, ctx, out)?;
                let idx = *ctx
                    .locals
                    .get(name.as_str())
                    .ok_or_else(|| format!("wasm backend: unknown local `{name}`"))?;
                out.push(0x21); // local.set
                push_uleb(out, idx as u64);
            }
            Stmt::Assign {
                name,
                fields,
                value,
                ..
            } => {
                if !fields.is_empty() {
                    return Err("wasm backend: struct field mutation requires native target".to_string());
                }
                emit_wasm_expr(value, ctx, out)?;
                let idx = *ctx
                    .locals
                    .get(name.as_str())
                    .ok_or_else(|| format!("wasm backend: unknown local `{name}`"))?;
                out.push(0x21); // local.set
                push_uleb(out, idx as u64);
            }
            Stmt::If {
                cond,
                then_body,
                else_body,
                ..
            } => {
                emit_wasm_expr(cond, ctx, out)?;
                out.push(0x42); // i64.const 0
                push_sleb(out, 0);
                out.push(0x52); // i64.ne -> i32
                out.push(0x04); // if
                out.push(0x40); // void blocktype
                let next_ld = loop_depth.map(|d| d + 1);
                emit_wasm_stmts(then_body, ctx, next_ld, out)?;
                if !else_body.is_empty() {
                    out.push(0x05); // else
                    emit_wasm_stmts(else_body, ctx, next_ld, out)?;
                }
                out.push(0x0B); // end
            }
            Stmt::While { cond, body, .. } => {
                out.push(0x02); // block $break
                out.push(0x40);
                out.push(0x03); // loop $cont
                out.push(0x40);
                emit_wasm_expr(cond, ctx, out)?;
                out.push(0x50); // i64.eqz -> i32
                out.push(0x0D); // br_if 1 (break)
                push_uleb(out, 1);
                emit_wasm_stmts(body, ctx, Some(0), out)?;
                out.push(0x0C); // br 0 (continue)
                push_uleb(out, 0);
                out.push(0x0B); // end loop
                out.push(0x0B); // end block
            }
            Stmt::Break { .. } => {
                let d = loop_depth.ok_or_else(|| "wasm backend: `break` outside loop".to_string())?;
                out.push(0x0C); // br (d + 1)
                push_uleb(out, (d + 1) as u64);
            }
            Stmt::Continue { .. } => {
                let d = loop_depth.ok_or_else(|| "wasm backend: `continue` outside loop".to_string())?;
                out.push(0x0C); // br d
                push_uleb(out, d as u64);
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    emit_wasm_expr(v, ctx, out)?;
                }
                out.push(0x0F); // return
            }
            Stmt::Expr { expr, .. } => {
                emit_wasm_expr(expr, ctx, out)?;
                let is_void_call = matches!(
                    expr,
                    Expr::Call { callee, .. } if ctx.fn_is_void.get(callee.as_str()).copied().unwrap_or(false)
                );
                if !is_void_call {
                    out.push(0x1A); // drop
                }
            }
            Stmt::IndexAssign { .. } | Stmt::Match { .. } => {
                return Err("wasm backend: match/index mutation requires native target".to_string());
            }
        }
    }
    Ok(())
}

fn emit_wasm_expr(expr: &Expr, ctx: &WasmCtx<'_>, out: &mut Vec<u8>) -> Result<(), String> {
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
            if let Some(&idx) = ctx.locals.get(name.as_str()) {
                out.push(0x20); // local.get
                push_uleb(out, idx as u64);
                return Ok(());
            }
            if let Some(&cv) = ctx.consts.get(name.as_str()) {
                out.push(0x42); // i64.const
                push_sleb(out, cv as i64);
                return Ok(());
            }
            Err(format!("wasm backend: unknown local `{}`", name))
        }
        Expr::Cast { expr, .. } => emit_wasm_expr(expr, ctx, out),
        Expr::Unary { op, expr } => {
            match op {
                UnOp::Not => {
                    emit_wasm_expr(expr, ctx, out)?;
                    out.push(0x50); // i64.eqz -> i32
                    out.push(0xAD); // i64.extend_i32_u
                }
                UnOp::Neg => {
                    out.push(0x42);
                    push_sleb(out, 0);
                    emit_wasm_expr(expr, ctx, out)?;
                    out.push(0x7D); // i64.sub
                }
                UnOp::BitNot => {
                    emit_wasm_expr(expr, ctx, out)?;
                    out.push(0x42);
                    push_sleb(out, -1);
                    out.push(0x85); // i64.xor
                }
            }
            Ok(())
        }
        Expr::Binary { op, lhs, rhs } => {
            if matches!(op, BinOp::And) {
                emit_wasm_expr(lhs, ctx, out)?;
                out.push(0x42);
                push_sleb(out, 0);
                out.push(0x52); // i64.ne
                out.push(0x04); // if (result i64)
                out.push(0x7E);
                emit_wasm_expr(rhs, ctx, out)?;
                out.push(0x42);
                push_sleb(out, 0);
                out.push(0x52); // i64.ne
                out.push(0xAD); // i64.extend_i32_u
                out.push(0x05); // else
                out.push(0x42);
                push_sleb(out, 0);
                out.push(0x0B); // end
                return Ok(());
            }
            if matches!(op, BinOp::Or) {
                emit_wasm_expr(lhs, ctx, out)?;
                out.push(0x42);
                push_sleb(out, 0);
                out.push(0x52); // i64.ne
                out.push(0x04); // if (result i64)
                out.push(0x7E);
                out.push(0x42);
                push_sleb(out, 1);
                out.push(0x05); // else
                emit_wasm_expr(rhs, ctx, out)?;
                out.push(0x42);
                push_sleb(out, 0);
                out.push(0x52); // i64.ne
                out.push(0xAD); // i64.extend_i32_u
                out.push(0x0B); // end
                return Ok(());
            }
            emit_wasm_expr(lhs, ctx, out)?;
            emit_wasm_expr(rhs, ctx, out)?;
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
            let Some(&idx) = ctx.fn_indices.get(callee.as_str()) else {
                return Err(format!("wasm backend: unknown function `{}`", callee));
            };
            for a in args {
                emit_wasm_expr(a, ctx, out)?;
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
