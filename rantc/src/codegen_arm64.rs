//! Pure-`std` direct Apple Silicon ARM64 Mach-O 64-bit executable emitter for `.rt` modules.
//! Emits standalone ARM64 Mach-O binaries (`MH_MAGIC_64`, `__PAGEZERO`, `__TEXT`/`__text`,
//! `LC_MAIN`) with zero C compiler (`cc`), zero assembler, zero linker, and zero libc.
//! Supports `const` folding, `let`/`let mut` locals, assignments, `if`/`else if`/`else`,
//! `while`, `break`, `continue`, `return`, recursive calls, arithmetic/bitwise/cmp/logic,
//! and direct Darwin ARM64 `SYS_write` (`x16=4`) / `SYS_exit` (`x16=1`) via `svc #0x80`.

use crate::ast::{BinOp, Expr, Module, Stmt, UnOp};
use std::collections::HashMap;

const VM_BASE: u64 = 0x1_0000_0000;
const CODE_OFF: usize = 512;

fn push_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn push_u64(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn push_padded16(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    for i in 0..16 {
        out.push(if i < bytes.len() { bytes[i] } else { 0 });
    }
}

fn emit_insn(code: &mut Vec<u32>, insn: u32) {
    code.push(insn);
}

fn emit_mov_imm64(code: &mut Vec<u32>, rd: u32, imm: u64) {
    // movz rd, imm[15:0]
    emit_insn(code, 0xD280_0000 | (((imm & 0xFFFF) as u32) << 5) | rd);
    let h1 = (imm >> 16) & 0xFFFF;
    if h1 != 0 {
        // movk rd, h1, lsl #16
        emit_insn(code, 0xF2A0_0000 | ((h1 as u32) << 5) | rd);
    }
    let h2 = (imm >> 32) & 0xFFFF;
    if h2 != 0 {
        emit_insn(code, 0xF2C0_0000 | ((h2 as u32) << 5) | rd);
    }
    let h3 = (imm >> 48) & 0xFFFF;
    if h3 != 0 {
        emit_insn(code, 0xF2E0_0000 | ((h3 as u32) << 5) | rd);
    }
}

fn emit_push_x0(code: &mut Vec<u32>) {
    // str x0, [sp, #-16]!
    emit_insn(code, 0xF81F_0FE0);
}

fn emit_pop_reg(code: &mut Vec<u32>, rt: u32) {
    // ldr rt, [sp], #16
    emit_insn(code, 0xF841_07E0 | rt);
}

fn emit_store_local(code: &mut Vec<u32>, disp: i32) {
    // mov x9, #disp (signed via movz/movn); str x0, [x29, x9]
    let d = disp as i64 as u64;
    if disp >= 0 && disp < 65536 {
        emit_mov_imm64(code, 9, d);
    } else {
        // sub x9, x29, #(-disp) -> just use movn for small negatives
        let mag = (-disp) as u32;
        emit_insn(code, 0xD100_03A9 | ((mag & 0xFFF) << 10)); // sub x9, x29, #mag
        emit_insn(code, 0xF900_0120); // str x0, [x9]
        return;
    }
    emit_insn(code, 0xF829_6BA0); // str x0, [x29, x9]
}

fn emit_load_local(code: &mut Vec<u32>, disp: i32) {
    if disp >= 0 && disp < 65536 {
        emit_mov_imm64(code, 9, disp as u64);
        emit_insn(code, 0xF869_6BA0); // ldr x0, [x29, x9]
    } else {
        let mag = (-disp) as u32;
        emit_insn(code, 0xD100_03A9 | ((mag & 0xFFF) << 10));
        emit_insn(code, 0xF940_0120); // ldr x0, [x9]
    }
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

struct A64Ctx<'a> {
    locals: &'a HashMap<String, usize>,
    n_params: usize,
    consts: &'a HashMap<&'a str, u64>,
    fn_indices: &'a HashMap<&'a str, usize>,
    code: Vec<u32>,
    rodata: Vec<u8>,
    bl_fixups: Vec<(usize, usize)>,
    adr_fixups: Vec<(usize, usize)>,
}

impl<'a> A64Ctx<'a> {
    fn local_disp(&self, idx: usize) -> i32 {
        if idx < self.n_params {
            // Caller pushed each arg in 16B stack slots above saved x29/x30
            (16 + 16 * (self.n_params - 1 - idx)) as i32
        } else {
            let slot = idx - self.n_params;
            -(((slot + 1) * 16) as i32)
        }
    }

    fn emit_epilogue(&mut self) {
        // mov sp, x29; ldp x29, x30, [sp], #16; ret
        emit_insn(&mut self.code, 0x9100_03BF);
        emit_insn(&mut self.code, 0xA8C1_7BFD);
        emit_insn(&mut self.code, 0xD65F_03C0);
    }
}

fn patch_b(code: &mut [u32], idx: usize, target: usize, is_link: bool) {
    let diff = (target as isize - idx as isize) as i32;
    let imm26 = (diff as u32) & 0x03FF_FFFF;
    code[idx] = if is_link { 0x9400_0000 } else { 0x1400_0000 } | imm26;
}

fn patch_cbz(code: &mut [u32], idx: usize, target: usize) {
    let diff = (target as isize - idx as isize) as i32;
    let imm19 = (diff as u32) & 0x0007_FFFF;
    code[idx] = 0xB400_0000 | (imm19 << 5); // cbz x0, target
}

struct LoopCtx {
    start_idx: usize,
    break_patches: Vec<usize>,
}

fn emit_stmts(
    stmts: &[Stmt],
    ctx: &mut A64Ctx<'_>,
    mut loop_ctx: Option<&mut LoopCtx>,
) -> Result<(), String> {
    for st in stmts {
        match st {
            Stmt::Let { name, init, .. } => {
                emit_expr(init, ctx)?;
                let idx = *ctx
                    .locals
                    .get(name)
                    .ok_or_else(|| format!("arm64 macho backend: unknown local `{name}`"))?;
                let disp = ctx.local_disp(idx);
                emit_store_local(&mut ctx.code, disp);
            }
            Stmt::Assign { name, value, .. } => {
                emit_expr(value, ctx)?;
                let idx = *ctx
                    .locals
                    .get(name)
                    .ok_or_else(|| format!("arm64 macho backend: unknown local `{name}`"))?;
                let disp = ctx.local_disp(idx);
                emit_store_local(&mut ctx.code, disp);
            }
            Stmt::If {
                cond,
                then_body,
                else_body,
                ..
            } => {
                emit_expr(cond, ctx)?;
                let cbz_idx = ctx.code.len();
                emit_insn(&mut ctx.code, 0xB400_0000); // cbz x0, else/end
                emit_stmts(then_body, ctx, loop_ctx.as_deref_mut())?;
                if !else_body.is_empty() {
                    let b_end_idx = ctx.code.len();
                    emit_insn(&mut ctx.code, 0x1400_0000); // b end
                    let else_start = ctx.code.len();
                    patch_cbz(&mut ctx.code, cbz_idx, else_start);
                    emit_stmts(else_body, ctx, loop_ctx.as_deref_mut())?;
                    let end_idx = ctx.code.len();
                    patch_b(&mut ctx.code, b_end_idx, end_idx, false);
                } else {
                    let end_idx = ctx.code.len();
                    patch_cbz(&mut ctx.code, cbz_idx, end_idx);
                }
            }
            Stmt::While { cond, body, .. } => {
                let start_idx = ctx.code.len();
                emit_expr(cond, ctx)?;
                let cbz_idx = ctx.code.len();
                emit_insn(&mut ctx.code, 0xB400_0000);
                let mut inner = LoopCtx {
                    start_idx,
                    break_patches: vec![cbz_idx],
                };
                emit_stmts(body, ctx, Some(&mut inner))?;
                let back_idx = ctx.code.len();
                emit_insn(&mut ctx.code, 0x1400_0000);
                patch_b(&mut ctx.code, back_idx, start_idx, false);
                let end_idx = ctx.code.len();
                for bp in inner.break_patches {
                    if bp == cbz_idx {
                        patch_cbz(&mut ctx.code, bp, end_idx);
                    } else {
                        patch_b(&mut ctx.code, bp, end_idx, false);
                    }
                }
            }
            Stmt::Break { .. } => {
                let lc = loop_ctx
                    .as_deref_mut()
                    .ok_or_else(|| "arm64 macho backend: `break` outside loop".to_string())?;
                let bp = ctx.code.len();
                emit_insn(&mut ctx.code, 0x1400_0000);
                lc.break_patches.push(bp);
            }
            Stmt::Continue { .. } => {
                let lc = loop_ctx
                    .as_deref_mut()
                    .ok_or_else(|| "arm64 macho backend: `continue` outside loop".to_string())?;
                let cp = ctx.code.len();
                emit_insn(&mut ctx.code, 0x1400_0000);
                patch_b(&mut ctx.code, cp, lc.start_idx, false);
            }
            Stmt::Return { value, .. } => {
                if let Some(e) = value {
                    emit_expr(e, ctx)?;
                } else {
                    emit_mov_imm64(&mut ctx.code, 0, 0);
                }
                ctx.emit_epilogue();
            }
            Stmt::Expr { expr, .. } => {
                emit_expr(expr, ctx)?;
            }
            Stmt::IndexAssign { .. } | Stmt::Match { .. } => {
                return Err("arm64 macho backend: match/index assignment not supported yet".into());
            }
        }
    }
    Ok(())
}

fn emit_setcc(code: &mut Vec<u32>, cond: u32) {
    // cmp x0, x1; cset x0, cond (csinc x0, xzr, xzr, cond^1)
    emit_insn(code, 0xEB01_001F);
    emit_insn(code, 0x9A9F_07E0 | ((cond ^ 1) << 12));
}

fn emit_expr(expr: &Expr, ctx: &mut A64Ctx<'_>) -> Result<(), String> {
    match expr {
        Expr::IntLit(v) => {
            emit_mov_imm64(&mut ctx.code, 0, *v);
            Ok(())
        }
        Expr::BoolLit(b) => {
            emit_mov_imm64(&mut ctx.code, 0, if *b { 1 } else { 0 });
            Ok(())
        }
        Expr::Var(name) => {
            if let Some(&idx) = ctx.locals.get(name) {
                let disp = ctx.local_disp(idx);
                emit_load_local(&mut ctx.code, disp);
                Ok(())
            } else if let Some(&v) = ctx.consts.get(name.as_str()) {
                emit_mov_imm64(&mut ctx.code, 0, v);
                Ok(())
            } else {
                Err(format!("arm64 macho backend: unknown local `{name}`"))
            }
        }
        Expr::Unary { op, expr: inner } => {
            emit_expr(inner, ctx)?;
            match op {
                UnOp::Not => {
                    emit_insn(&mut ctx.code, 0xF100_001F); // cmp x0, #0
                    emit_insn(&mut ctx.code, 0x9A9F_17E0); // cset x0, eq
                }
                UnOp::Neg => emit_insn(&mut ctx.code, 0xCB00_03E0), // neg x0, x0
                UnOp::BitNot => emit_insn(&mut ctx.code, 0xAA20_03E0), // mvn x0, x0
            }
            Ok(())
        }
        Expr::Binary { op, lhs, rhs } => {
            emit_expr(lhs, ctx)?;
            emit_push_x0(&mut ctx.code);
            emit_expr(rhs, ctx)?;
            // x1 = rhs, x0 = lhs
            emit_insn(&mut ctx.code, 0xAA00_03E1); // mov x1, x0
            emit_pop_reg(&mut ctx.code, 0);
            match op {
                BinOp::Add => emit_insn(&mut ctx.code, 0x8B01_0000),
                BinOp::Sub => emit_insn(&mut ctx.code, 0xCB01_0000),
                BinOp::Mul => emit_insn(&mut ctx.code, 0x9B01_7C00),
                BinOp::Div => emit_insn(&mut ctx.code, 0x9AC1_0800), // udiv x0, x0, x1
                BinOp::Mod => {
                    emit_insn(&mut ctx.code, 0x9AC1_0802); // udiv x2, x0, x1
                    emit_insn(&mut ctx.code, 0x9B01_8040); // msub x0, x2, x1, x0
                }
                BinOp::BitAnd => emit_insn(&mut ctx.code, 0x8A01_0000),
                BinOp::BitOr => emit_insn(&mut ctx.code, 0xAA01_0000),
                BinOp::BitXor => emit_insn(&mut ctx.code, 0xCA01_0000),
                BinOp::Shl => emit_insn(&mut ctx.code, 0x9AC1_2000), // lslv
                BinOp::Shr => emit_insn(&mut ctx.code, 0x9AC1_2400), // lsrv
                BinOp::Eq => emit_setcc(&mut ctx.code, 0),
                BinOp::Ne => emit_setcc(&mut ctx.code, 1),
                BinOp::Lt => emit_setcc(&mut ctx.code, 3), // LO (unsigned <)
                BinOp::Ge => emit_setcc(&mut ctx.code, 2), // HS (unsigned >=)
                BinOp::Gt => emit_setcc(&mut ctx.code, 8), // HI (unsigned >)
                BinOp::Le => emit_setcc(&mut ctx.code, 9), // LS (unsigned <=)
                BinOp::And => {
                    emit_insn(&mut ctx.code, 0xF100_001F);
                    emit_insn(&mut ctx.code, 0x9A9F_07E0); // cset x0, ne
                    emit_insn(&mut ctx.code, 0xF100_003F);
                    emit_insn(&mut ctx.code, 0x9A9F_07E1); // cset x1, ne
                    emit_insn(&mut ctx.code, 0x8A01_0000);
                }
                BinOp::Or => {
                    emit_insn(&mut ctx.code, 0xAA01_0000);
                    emit_insn(&mut ctx.code, 0xF100_001F);
                    emit_insn(&mut ctx.code, 0x9A9F_07E0);
                }
            }
            Ok(())
        }
        Expr::Call { callee: name, args } => {
            if (name == "rt_print" || name == "rt_eprint") && args.len() == 1 {
                if let Expr::StrLit(s) = &args[0] {
                    let fd: u64 = if name == "rt_print" { 1 } else { 2 };
                    let str_off = ctx.rodata.len();
                    ctx.rodata.extend_from_slice(s);
                    emit_mov_imm64(&mut ctx.code, 0, fd);
                    // PC-relative ADR x1, #delta (ASLR/MH_PIE safe!)
                    let adr_pos = ctx.code.len();
                    emit_insn(&mut ctx.code, 0x1000_0001);
                    ctx.adr_fixups.push((adr_pos, str_off));
                    emit_mov_imm64(&mut ctx.code, 2, s.len() as u64);
                    emit_mov_imm64(&mut ctx.code, 16, 4); // SYS_write on Darwin ARM64
                    emit_insn(&mut ctx.code, 0xD400_1001); // svc #0x80
                    emit_mov_imm64(&mut ctx.code, 0, 0);
                    return Ok(());
                }
            }
            for a in args {
                emit_expr(a, ctx)?;
                emit_push_x0(&mut ctx.code);
            }
            let &callee_idx = ctx
                .fn_indices
                .get(name.as_str())
                .ok_or_else(|| format!("arm64 macho backend: unknown function `{name}`"))?;
            let bl_idx = ctx.code.len();
            emit_insn(&mut ctx.code, 0x9400_0000);
            ctx.bl_fixups.push((bl_idx, callee_idx));
            if !args.is_empty() {
                let bytes = (args.len() * 16) as u32;
                emit_insn(&mut ctx.code, 0x9100_03FF | ((bytes & 0xFFF) << 10)); // add sp, sp, #bytes
            }
            Ok(())
        }
        Expr::Cast { expr: inner, .. } => emit_expr(inner, ctx),
        _ => Err("arm64 macho backend: unsupported expression".into()),
    }
}

/// Emit a standalone Apple Silicon ARM64 Mach-O 64-bit executable for `.rt` modules.
pub fn emit_macho_arm64(module: &Module) -> Result<Vec<u8>, String> {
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
        .ok_or_else(|| "arm64 macho backend: module has no `main` function".to_string())?;

    let mut code: Vec<u32> = Vec::new();
    let mut rodata: Vec<u8> = Vec::new();
    let mut bl_fixups: Vec<(usize, usize)> = Vec::new();
    let mut adr_fixups: Vec<(usize, usize)> = Vec::new();

    // _start: bl main; movz x16, #1 (SYS_exit); svc #0x80
    let start_bl = code.len();
    emit_insn(&mut code, 0x9400_0000);
    bl_fixups.push((start_bl, main_idx));
    emit_mov_imm64(&mut code, 16, 1);
    emit_insn(&mut code, 0xD400_1001);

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

        // stp x29, x30, [sp, #-16]!; mov x29, sp
        emit_insn(&mut code, 0xA9BF_7BFD);
        emit_insn(&mut code, 0x9100_03FD);
        if extra_locals > 0 {
            let bytes = (extra_locals * 16) as u32;
            emit_insn(&mut code, 0xD100_03FF | ((bytes & 0xFFF) << 10)); // sub sp, sp, #bytes
        }

        let mut ctx = A64Ctx {
            locals: &locals,
            n_params,
            consts: &consts,
            fn_indices: &fn_indices,
            code,
            rodata,
            bl_fixups,
            adr_fixups,
        };
        emit_stmts(&f.body, &mut ctx, None)?;
        if let Some(tail) = &f.tail_expr {
            emit_expr(tail, &mut ctx)?;
        } else {
            emit_mov_imm64(&mut ctx.code, 0, 0);
        }
        ctx.emit_epilogue();

        code = ctx.code;
        rodata = ctx.rodata;
        bl_fixups = ctx.bl_fixups;
        adr_fixups = ctx.adr_fixups;
    }

    for (pos, callee_idx) in bl_fixups {
        patch_b(&mut code, pos, fn_offsets[callee_idx], true);
    }

    let code_bytes = code.len() * 4;
    for (pos, off) in adr_fixups {
        let target_byte = (code_bytes + off) as isize;
        let insn_byte = (pos * 4) as isize;
        let delta = (target_byte - insn_byte) as i32;
        let immlo = (delta as u32) & 0x3;
        let immhi = ((delta as u32) >> 2) & 0x7_FFFF;
        code[pos] = 0x1000_0001 | (immlo << 29) | (immhi << 5);
    }

    let payload_size = code_bytes + rodata.len();
    let vmsize = (((CODE_OFF + payload_size) + 0x3FFF) & !0x3FFF) as u64;

    let mut out = Vec::with_capacity(CODE_OFF + payload_size);
    // mach_header_64 (32 bytes)
    push_u32(&mut out, 0xFEED_FACF);
    push_u32(&mut out, 0x0100_000C);
    push_u32(&mut out, 0);
    push_u32(&mut out, 2); // MH_EXECUTE
    push_u32(&mut out, 4); // ncmds: __PAGEZERO, __TEXT, LC_LOAD_DYLINKER, LC_MAIN
    push_u32(&mut out, 72 + 152 + 32 + 24);
    push_u32(&mut out, 0x0020_0085);
    push_u32(&mut out, 0);

    // __PAGEZERO (72 bytes)
    push_u32(&mut out, 0x19);
    push_u32(&mut out, 72);
    push_padded16(&mut out, "__PAGEZERO");
    push_u64(&mut out, 0);
    push_u64(&mut out, VM_BASE);
    push_u64(&mut out, 0);
    push_u64(&mut out, 0);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);

    // __TEXT + __text (152 bytes)
    push_u32(&mut out, 0x19);
    push_u32(&mut out, 152);
    push_padded16(&mut out, "__TEXT");
    push_u64(&mut out, VM_BASE);
    push_u64(&mut out, vmsize);
    push_u64(&mut out, 0);
    push_u64(&mut out, vmsize);
    push_u32(&mut out, 5);
    push_u32(&mut out, 5);
    push_u32(&mut out, 1);
    push_u32(&mut out, 0);

    push_padded16(&mut out, "__text");
    push_padded16(&mut out, "__TEXT");
    push_u64(&mut out, VM_BASE + CODE_OFF as u64);
    push_u64(&mut out, code_bytes as u64);
    push_u32(&mut out, CODE_OFF as u32);
    push_u32(&mut out, 2);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0x8000_0400);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);

    // LC_LOAD_DYLINKER (32 bytes): "/usr/lib/dyld\0"
    push_u32(&mut out, 0x0E); // LC_LOAD_DYLINKER
    push_u32(&mut out, 32);
    push_u32(&mut out, 12);   // name offset
    let dyld = b"/usr/lib/dyld\0";
    out.extend_from_slice(dyld);
    for _ in 0..(20 - dyld.len()) {
        out.push(0);
    }

    // LC_MAIN (24 bytes)
    push_u32(&mut out, 0x8000_0028);
    push_u32(&mut out, 24);
    push_u64(&mut out, CODE_OFF as u64);
    push_u64(&mut out, 0);

    while out.len() < CODE_OFF {
        out.push(0);
    }
    for insn in code {
        push_u32(&mut out, insn);
    }
    out.extend_from_slice(&rodata);
    while (out.len() as u64) < vmsize {
        out.push(0);
    }
    Ok(out)
}
