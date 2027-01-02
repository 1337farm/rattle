//! Pure-`std` direct Linux `x86_64` ELF64 machine-code emitter for `.rt` modules.
//! Emits standalone, directly executable static Linux `x86_64` ELF64 binaries
//! with zero C compiler (`cc`), zero assembler, zero linker, and zero libc.
//! Supports `const` folding, `let`/`let mut` locals, assignment, `if`/`else if`/`else`,
//! `while`, `break`, `continue`, `return`, multi-function recursive calls, and
//! direct `sys_write` stdout/stderr output via `rt_print("...")` / `rt_eprint("...")`.
//! Bit-identical to Stage 3 pure-Rant `rant/compiler/rantc.rt emit-elf`.

use crate::ast::{BinOp, Expr, Module, Stmt, UnOp};
use std::collections::HashMap;

const BASE_VADDR: u64 = 0x0040_0000;
const EHDR_SIZE: u64 = 64;
const PHDR_SIZE: u64 = 56;
const HDR_SIZE: u64 = EHDR_SIZE + PHDR_SIZE; // 120 bytes

fn push_u16_le(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn push_u32_le(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn push_i32_le(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn push_u64_le(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn patch_i32_le(buf: &mut [u8], pos: usize, v: i32) {
    let bytes = v.to_le_bytes();
    buf[pos..pos + 4].copy_from_slice(&bytes);
}

fn patch_u64_le(buf: &mut [u8], pos: usize, v: u64) {
    let bytes = v.to_le_bytes();
    buf[pos..pos + 8].copy_from_slice(&bytes);
}

fn collect_stmt_locals(stmts: &[Stmt], locals: &mut HashMap<String, usize>, next_idx: &mut usize) {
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

struct X64Ctx<'a> {
    locals: &'a HashMap<String, usize>,
    n_params: usize,
    consts: &'a HashMap<&'a str, u64>,
    fn_indices: &'a HashMap<&'a str, usize>,
    code: Vec<u8>,
    rodata: Vec<u8>,
    call_fixups: Vec<(usize, usize)>,
    str_fixups: Vec<(usize, usize)>,
}

impl<'a> X64Ctx<'a> {
    fn local_disp(&self, idx: usize) -> i32 {
        if idx < self.n_params {
            (16 + 8 * (self.n_params - 1 - idx)) as i32
        } else {
            let slot = idx - self.n_params;
            -(((slot + 1) * 8) as i32)
        }
    }

    fn emit_epilogue(&mut self) {
        // mov rsp, rbp; pop rbp; ret
        self.code.extend_from_slice(&[0x48, 0x89, 0xEC, 0x5D, 0xC3]);
    }
}

/// Emit a standalone static Linux `x86_64` ELF64 executable for `.rt` modules.
pub fn emit_elf64(module: &Module) -> Result<Vec<u8>, String> {
    let mut consts: HashMap<&str, u64> = HashMap::new();
    for c in &module.consts {
        if let Expr::IntLit(v) = c.value {
            consts.insert(c.name.as_str(), v);
        } else if let Expr::BoolLit(b) = c.value {
            consts.insert(c.name.as_str(), if b { 1 } else { 0 });
        }
    }

    let mut fn_indices: HashMap<&str, usize> = HashMap::new();
    for (idx, f) in module.functions.iter().enumerate() {
        fn_indices.insert(f.name.as_str(), idx);
    }

    let main_idx = *fn_indices
        .get("main")
        .ok_or_else(|| "x86_64 elf64 backend: module has no `main` function".to_string())?;

    let mut code: Vec<u8> = Vec::new();
    let mut rodata: Vec<u8> = Vec::new();
    let mut call_fixups: Vec<(usize, usize)> = Vec::new();
    let mut str_fixups: Vec<(usize, usize)> = Vec::new();

    // _start stub (15 bytes):
    //   e8 <rel32>            call main
    //   48 89 c7              mov rdi, rax
    //   b8 3c 00 00 00        mov eax, 60 (sys_exit)
    //   0f 05                 syscall
    code.push(0xE8);
    let start_call_pos = code.len();
    push_i32_le(&mut code, 0);
    call_fixups.push((start_call_pos, main_idx));
    code.extend_from_slice(&[0x48, 0x89, 0xC7]);
    code.push(0xB8);
    push_u32_le(&mut code, 60);
    code.extend_from_slice(&[0x0F, 0x05]);

    let mut fn_offsets: Vec<usize> = Vec::with_capacity(module.functions.len());

    for f in &module.functions {
        fn_offsets.push(code.len());

        let mut locals: HashMap<String, usize> = HashMap::new();
        for (i, p) in f.params.iter().enumerate() {
            locals.insert(p.name.clone(), i);
        }
        let n_params = f.params.len();
        let mut next_idx = n_params;
        collect_stmt_locals(&f.body, &mut locals, &mut next_idx);
        let extra_locals = next_idx - n_params;

        // Prologue: push rbp; mov rbp, rsp; [sub rsp, 8 * extra_locals]
        code.extend_from_slice(&[0x55, 0x48, 0x89, 0xE5]);
        if extra_locals > 0 {
            code.extend_from_slice(&[0x48, 0x81, 0xEC]);
            push_u32_le(&mut code, (extra_locals * 8) as u32);
        }

        let mut ctx = X64Ctx {
            locals: &locals,
            n_params,
            consts: &consts,
            fn_indices: &fn_indices,
            code,
            rodata,
            call_fixups,
            str_fixups,
        };

        emit_stmts(&f.body, &mut ctx, None)?;
        if let Some(tail) = &f.tail_expr {
            emit_expr(tail, &mut ctx)?;
        } else {
            // xor rax, rax (fallback 0)
            ctx.code.extend_from_slice(&[0x48, 0x31, 0xC0]);
        }
        ctx.emit_epilogue();

        code = ctx.code;
        rodata = ctx.rodata;
        call_fixups = ctx.call_fixups;
        str_fixups = ctx.str_fixups;
    }

    // Patch all call rel32 targets
    for (patch_pos, callee_idx) in call_fixups {
        let target = fn_offsets[callee_idx] as isize;
        let next_ip = (patch_pos + 4) as isize;
        patch_i32_le(&mut code, patch_pos, (target - next_ip) as i32);
    }

    // Patch all string literal vaddrs
    let rodata_vaddr = BASE_VADDR + HDR_SIZE + (code.len() as u64);
    for (patch_pos, str_off) in str_fixups {
        patch_u64_le(&mut code, patch_pos, rodata_vaddr + (str_off as u64));
    }

    let total_size = HDR_SIZE + (code.len() as u64) + (rodata.len() as u64);
    let entry_vaddr = BASE_VADDR + HDR_SIZE;

    let mut out = Vec::with_capacity(total_size as usize);
    // ELF64 Header (64 bytes)
    out.extend_from_slice(&[0x7F, b'E', b'L', b'F', 2, 1, 1, 0]);
    out.extend_from_slice(&[0u8; 8]);
    push_u16_le(&mut out, 2); // ET_EXEC
    push_u16_le(&mut out, 62); // EM_X86_64
    push_u32_le(&mut out, 1); // EV_CURRENT
    push_u64_le(&mut out, entry_vaddr);
    push_u64_le(&mut out, EHDR_SIZE);
    push_u64_le(&mut out, 0);
    push_u32_le(&mut out, 0);
    push_u16_le(&mut out, EHDR_SIZE as u16);
    push_u16_le(&mut out, PHDR_SIZE as u16);
    push_u16_le(&mut out, 1);
    push_u16_le(&mut out, 0);
    push_u16_le(&mut out, 0);
    push_u16_le(&mut out, 0);

    // Program Header (56 bytes): PT_LOAD, PF_R | PF_X (5)
    push_u32_le(&mut out, 1);
    push_u32_le(&mut out, 5);
    push_u64_le(&mut out, 0);
    push_u64_le(&mut out, BASE_VADDR);
    push_u64_le(&mut out, BASE_VADDR);
    push_u64_le(&mut out, total_size);
    push_u64_le(&mut out, total_size);
    push_u64_le(&mut out, 0x1000);

    out.extend_from_slice(&code);
    out.extend_from_slice(&rodata);
    Ok(out)
}

struct LoopCtx {
    start_pos: usize,
    break_patches: Vec<usize>,
}

fn emit_stmts(
    stmts: &[Stmt],
    ctx: &mut X64Ctx<'_>,
    mut loop_ctx: Option<&mut LoopCtx>,
) -> Result<(), String> {
    for st in stmts {
        match st {
            Stmt::Let { name, init, .. } => {
                emit_expr(init, ctx)?;
                let idx = *ctx
                    .locals
                    .get(name)
                    .ok_or_else(|| format!("x86_64 elf64 backend: unknown local `{name}`"))?;
                let disp = ctx.local_disp(idx);
                // mov [rbp + disp32], rax
                ctx.code.extend_from_slice(&[0x48, 0x89, 0x85]);
                push_i32_le(&mut ctx.code, disp);
            }
            Stmt::Assign { name, value, .. } => {
                emit_expr(value, ctx)?;
                let idx = *ctx
                    .locals
                    .get(name)
                    .ok_or_else(|| format!("x86_64 elf64 backend: unknown local `{name}`"))?;
                let disp = ctx.local_disp(idx);
                // mov [rbp + disp32], rax
                ctx.code.extend_from_slice(&[0x48, 0x89, 0x85]);
                push_i32_le(&mut ctx.code, disp);
            }
            Stmt::If {
                cond,
                then_body,
                else_body,
                ..
            } => {
                emit_expr(cond, ctx)?;
                // test rax, rax; jz rel32
                ctx.code.extend_from_slice(&[0x48, 0x85, 0xC0, 0x0F, 0x84]);
                let jz_pos = ctx.code.len();
                push_i32_le(&mut ctx.code, 0);

                emit_stmts(then_body, ctx, loop_ctx.as_deref_mut())?;
                if !else_body.is_empty() {
                    // jmp end
                    ctx.code.push(0xE9);
                    let jmp_end_pos = ctx.code.len();
                    push_i32_le(&mut ctx.code, 0);

                    let else_start = ctx.code.len() as isize;
                    patch_i32_le(&mut ctx.code, jz_pos, (else_start - (jz_pos as isize + 4)) as i32);

                    emit_stmts(else_body, ctx, loop_ctx.as_deref_mut())?;

                    let end_pos = ctx.code.len() as isize;
                    patch_i32_le(
                        &mut ctx.code,
                        jmp_end_pos,
                        (end_pos - (jmp_end_pos as isize + 4)) as i32,
                    );
                } else {
                    let end_pos = ctx.code.len() as isize;
                    patch_i32_le(&mut ctx.code, jz_pos, (end_pos - (jz_pos as isize + 4)) as i32);
                }
            }
            Stmt::While { cond, body, .. } => {
                let start_pos = ctx.code.len();
                emit_expr(cond, ctx)?;
                // test rax, rax; jz loop_end
                ctx.code.extend_from_slice(&[0x48, 0x85, 0xC0, 0x0F, 0x84]);
                let jz_pos = ctx.code.len();
                push_i32_le(&mut ctx.code, 0);

                let mut inner = LoopCtx {
                    start_pos,
                    break_patches: vec![jz_pos],
                };
                emit_stmts(body, ctx, Some(&mut inner))?;

                // jmp start_pos
                ctx.code.push(0xE9);
                let back_pos = ctx.code.len();
                push_i32_le(
                    &mut ctx.code,
                    (start_pos as isize - (back_pos as isize + 4)) as i32,
                );

                let end_pos = ctx.code.len() as isize;
                for bp in inner.break_patches {
                    patch_i32_le(&mut ctx.code, bp, (end_pos - (bp as isize + 4)) as i32);
                }
            }
            Stmt::Break { .. } => {
                let lc = loop_ctx
                    .as_deref_mut()
                    .ok_or_else(|| "x86_64 elf64 backend: `break` outside loop".to_string())?;
                ctx.code.push(0xE9);
                let bp = ctx.code.len();
                push_i32_le(&mut ctx.code, 0);
                lc.break_patches.push(bp);
            }
            Stmt::Continue { .. } => {
                let lc = loop_ctx
                    .as_deref_mut()
                    .ok_or_else(|| "x86_64 elf64 backend: `continue` outside loop".to_string())?;
                ctx.code.push(0xE9);
                let cp = ctx.code.len();
                push_i32_le(
                    &mut ctx.code,
                    (lc.start_pos as isize - (cp as isize + 4)) as i32,
                );
            }
            Stmt::Return { value, .. } => {
                if let Some(e) = value {
                    emit_expr(e, ctx)?;
                } else {
                    ctx.code.extend_from_slice(&[0x48, 0x31, 0xC0]);
                }
                ctx.emit_epilogue();
            }
            Stmt::Expr { expr, .. } => {
                emit_expr(expr, ctx)?;
            }
            Stmt::IndexAssign { .. } | Stmt::Match { .. } => {
                return Err("x86_64 elf64 backend: match/index assignment not supported yet".into());
            }
        }
    }
    Ok(())
}

fn emit_expr(expr: &Expr, ctx: &mut X64Ctx<'_>) -> Result<(), String> {
    match expr {
        Expr::IntLit(v) => {
            ctx.code.extend_from_slice(&[0x48, 0xB8]);
            push_u64_le(&mut ctx.code, *v);
            Ok(())
        }
        Expr::BoolLit(b) => {
            ctx.code.extend_from_slice(&[0x48, 0xB8]);
            push_u64_le(&mut ctx.code, if *b { 1 } else { 0 });
            Ok(())
        }
        Expr::Var(name) => {
            if let Some(&idx) = ctx.locals.get(name) {
                let disp = ctx.local_disp(idx);
                // mov rax, [rbp + disp32]
                ctx.code.extend_from_slice(&[0x48, 0x8B, 0x85]);
                push_i32_le(&mut ctx.code, disp);
                Ok(())
            } else if let Some(&v) = ctx.consts.get(name.as_str()) {
                ctx.code.extend_from_slice(&[0x48, 0xB8]);
                push_u64_le(&mut ctx.code, v);
                Ok(())
            } else {
                Err(format!("x86_64 elf64 backend: unknown local `{name}`"))
            }
        }
        Expr::Unary { op, expr: inner } => {
            emit_expr(inner, ctx)?;
            match op {
                UnOp::Not => {
                    // test rax, rax; sete al; movzx rax, al
                    ctx.code
                        .extend_from_slice(&[0x48, 0x85, 0xC0, 0x0F, 0x94, 0xC0, 0x48, 0x0F, 0xB6, 0xC0]);
                }
                UnOp::Neg => {
                    // neg rax
                    ctx.code.extend_from_slice(&[0x48, 0xF7, 0xD8]);
                }
                UnOp::BitNot => {
                    // not rax
                    ctx.code.extend_from_slice(&[0x48, 0xF7, 0xD0]);
                }
            }
            Ok(())
        }
        Expr::Binary { op, lhs, rhs } => {
            emit_expr(lhs, ctx)?;
            ctx.code.push(0x50); // push rax
            emit_expr(rhs, ctx)?;
            ctx.code.extend_from_slice(&[0x48, 0x89, 0xC1, 0x58]); // mov rcx, rax; pop rax
            match op {
                BinOp::Add => ctx.code.extend_from_slice(&[0x48, 0x01, 0xC8]),
                BinOp::Sub => ctx.code.extend_from_slice(&[0x48, 0x29, 0xC8]),
                BinOp::Mul => ctx.code.extend_from_slice(&[0x48, 0x0F, 0xAF, 0xC1]),
                BinOp::Div => ctx.code.extend_from_slice(&[0x31, 0xD2, 0x48, 0xF7, 0xF1]),
                BinOp::Mod => ctx
                    .code
                    .extend_from_slice(&[0x31, 0xD2, 0x48, 0xF7, 0xF1, 0x48, 0x89, 0xD0]),
                BinOp::BitAnd => ctx.code.extend_from_slice(&[0x48, 0x21, 0xC8]),
                BinOp::BitOr => ctx.code.extend_from_slice(&[0x48, 0x09, 0xC8]),
                BinOp::BitXor => ctx.code.extend_from_slice(&[0x48, 0x31, 0xC8]),
                BinOp::Shl => ctx.code.extend_from_slice(&[0x48, 0xD3, 0xE0]),
                BinOp::Shr => ctx.code.extend_from_slice(&[0x48, 0xD3, 0xE8]),
                BinOp::Eq => ctx.code.extend_from_slice(&[
                    0x48, 0x39, 0xC8, 0x0F, 0x94, 0xC0, 0x48, 0x0F, 0xB6, 0xC0,
                ]),
                BinOp::Ne => ctx.code.extend_from_slice(&[
                    0x48, 0x39, 0xC8, 0x0F, 0x95, 0xC0, 0x48, 0x0F, 0xB6, 0xC0,
                ]),
                BinOp::Lt => ctx.code.extend_from_slice(&[
                    0x48, 0x39, 0xC8, 0x0F, 0x92, 0xC0, 0x48, 0x0F, 0xB6, 0xC0,
                ]),
                BinOp::Gt => ctx.code.extend_from_slice(&[
                    0x48, 0x39, 0xC8, 0x0F, 0x97, 0xC0, 0x48, 0x0F, 0xB6, 0xC0,
                ]),
                BinOp::Le => ctx.code.extend_from_slice(&[
                    0x48, 0x39, 0xC8, 0x0F, 0x96, 0xC0, 0x48, 0x0F, 0xB6, 0xC0,
                ]),
                BinOp::Ge => ctx.code.extend_from_slice(&[
                    0x48, 0x39, 0xC8, 0x0F, 0x93, 0xC0, 0x48, 0x0F, 0xB6, 0xC0,
                ]),
                BinOp::And => {
                    // test rax, rax; setne al; test rcx, rcx; setne cl; and al, cl; movzx rax, al
                    ctx.code.extend_from_slice(&[
                        0x48, 0x85, 0xC0, 0x0F, 0x95, 0xC0, 0x48, 0x85, 0xC9, 0x0F, 0x95, 0xC1,
                        0x20, 0xC8, 0x48, 0x0F, 0xB6, 0xC0,
                    ]);
                }
                BinOp::Or => {
                    // or rax, rcx; test rax, rax; setne al; movzx rax, al
                    ctx.code.extend_from_slice(&[
                        0x48, 0x09, 0xC8, 0x48, 0x85, 0xC0, 0x0F, 0x95, 0xC0, 0x48, 0x0F, 0xB6,
                        0xC0,
                    ]);
                }
            }
            Ok(())
        }
        Expr::Call { callee: name, args } => {
            // Builtin direct Linux sys_write for `rt_print("literal")` (fd=1) and `rt_eprint("literal")` (fd=2)
            if (name == "rt_print" || name == "rt_eprint") && args.len() == 1 {
                if let Expr::StrLit(s) = &args[0] {
                    let fd: u32 = if name == "rt_print" { 1 } else { 2 };
                    let str_off = ctx.rodata.len();
                    ctx.rodata.extend_from_slice(s);
                    let str_len = s.len() as u32;
                    // mov eax, 1 (sys_write)
                    ctx.code.push(0xB8);
                    push_u32_le(&mut ctx.code, 1);
                    // mov edi, fd
                    ctx.code.push(0xBF);
                    push_u32_le(&mut ctx.code, fd);
                    // movabs rsi, <patched vaddr>
                    ctx.code.extend_from_slice(&[0x48, 0xBE]);
                    let str_patch_pos = ctx.code.len();
                    push_u64_le(&mut ctx.code, 0);
                    ctx.str_fixups.push((str_patch_pos, str_off));
                    // mov edx, str_len
                    ctx.code.push(0xBA);
                    push_u32_le(&mut ctx.code, str_len);
                    // syscall; xor rax, rax
                    ctx.code.extend_from_slice(&[0x0F, 0x05, 0x48, 0x31, 0xC0]);
                    return Ok(());
                }
            }
            for a in args {
                emit_expr(a, ctx)?;
                ctx.code.push(0x50); // push rax
            }
            let &callee_idx = ctx
                .fn_indices
                .get(name.as_str())
                .ok_or_else(|| format!("x86_64 elf64 backend: unknown function `{name}`"))?;
            ctx.code.push(0xE8);
            let call_pos = ctx.code.len();
            push_i32_le(&mut ctx.code, 0);
            ctx.call_fixups.push((call_pos, callee_idx));
            if !args.is_empty() {
                // add rsp, 8 * args.len()
                ctx.code.extend_from_slice(&[0x48, 0x81, 0xC4]);
                push_u32_le(&mut ctx.code, (args.len() * 8) as u32);
            }
            Ok(())
        }
        Expr::Cast { expr: inner, .. } => emit_expr(inner, ctx),
        _ => Err("x86_64 elf64 backend: unsupported expression".into()),
    }
}
