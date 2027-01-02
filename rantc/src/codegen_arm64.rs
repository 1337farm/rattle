//! Pure-`std` direct Apple Silicon ARM64 Mach-O 64-bit executable emitter for `.rt` modules.
//! Emits standalone ARM64 Mach-O binaries (`MH_MAGIC_64`, `__PAGEZERO`, `__TEXT`/`__text`,
//! `__DATA`/`__data`, `__LINKEDIT`, `LC_SYMTAB`, `LC_DYSYMTAB`, `LC_LOAD_DYLINKER`,
//! `LC_BUILD_VERSION`, `LC_LOAD_DYLIB` `/usr/lib/libSystem.B.dylib`, `LC_MAIN`) with
//! zero C compiler (`cc`), zero assembler, zero linker, and zero libc.
//! Supports:
//!   - `const` folding, `let`/`let mut` locals (arbitrary frame sizes), assignments
//!   - `if`/`else if`/`else`, `while`, `break`, `continue`, `return`
//!   - multi-function recursive calls, short-circuit `&&`/`||`, signed `i64` & unsigned `u64` ops
//!   - ASLR/`MH_PIE`-safe `ADRP+ADD` PC-relative addressing for `.rodata` and `__DATA`
//!   - ASLR-safe first-class `StrLit` via `rt_str_lit(ptr, len)`
//!   - full 20-helper Darwin ARM64 syscall/buffer/array runtime (`SYS_mmap=197`, `SYS_open=5`,
//!     `SYS_read=3`, `SYS_write=4`, `SYS_close=6`, `SYS_exit=1`, Carry-flag error checks)
//! Capable of compiling `rant/compiler/rantc.rt` itself zero-`cc` into an Apple Silicon Mach-O binary.

use crate::ast::{BinOp, Expr, MatchPat, Module, Stmt, Type, UnOp};
use std::collections::{HashMap, HashSet};

const VM_BASE: u64 = 0x1_0000_0000;
const CODE_OFF: usize = 4096;
const PAGE_SIZE: u64 = 16384;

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

#[inline]
fn movz(rd: u32, imm16: u16, shift: u32) -> u32 {
    0xD280_0000 | ((shift / 16) << 21) | ((imm16 as u32) << 5) | rd
}
#[inline]
fn movn(rd: u32, imm16: u16, shift: u32) -> u32 {
    0x9280_0000 | ((shift / 16) << 21) | ((imm16 as u32) << 5) | rd
}
#[inline]
fn mov_reg(rd: u32, rm: u32) -> u32 {
    0xAA00_03E0 | (rm << 16) | rd
}
#[inline]
fn add_reg(rd: u32, rn: u32, rm: u32) -> u32 {
    0x8B00_0000 | (rm << 16) | (rn << 5) | rd
}
#[inline]
fn sub_reg(rd: u32, rn: u32, rm: u32) -> u32 {
    0xCB00_0000 | (rm << 16) | (rn << 5) | rd
}
#[inline]
fn add_imm(rd: u32, rn: u32, imm12: u32) -> u32 {
    0x9100_0000 | ((imm12 & 0xFFF) << 10) | (rn << 5) | rd
}
#[inline]
fn sub_imm(rd: u32, rn: u32, imm12: u32) -> u32 {
    0xD100_0000 | ((imm12 & 0xFFF) << 10) | (rn << 5) | rd
}
#[inline]
fn cmp_reg(rn: u32, rm: u32) -> u32 {
    0xEB00_001F | (rm << 16) | (rn << 5)
}
#[inline]
fn and_align16k(rd: u32, rn: u32) -> u32 {
    0x9272_C400 | (rn << 5) | rd // & ~0x3FFF
}
#[inline]
fn lsl_imm(rd: u32, rn: u32, shift: u32) -> u32 {
    0xD340_0000 | (((64 - shift) & 63) << 16) | ((63 - shift) << 10) | (rn << 5) | rd
}
#[inline]
fn udiv(rd: u32, rn: u32, rm: u32) -> u32 {
    0x9AC0_0800 | (rm << 16) | (rn << 5) | rd
}
#[inline]
fn msub(rd: u32, rn: u32, rm: u32, ra: u32) -> u32 {
    0x9B00_8000 | (rm << 16) | (ra << 10) | (rn << 5) | rd
}
#[inline]
fn ldr_u64(rt: u32, rn: u32, off: u32) -> u32 {
    0xF940_0000 | ((off / 8) << 10) | (rn << 5) | rt
}
#[inline]
fn str_u64(rt: u32, rn: u32, off: u32) -> u32 {
    0xF900_0000 | ((off / 8) << 10) | (rn << 5) | rt
}
#[inline]
fn ldrb_u(rt: u32, rn: u32, off: u32) -> u32 {
    0x3940_0000 | (off << 10) | (rn << 5) | rt
}
#[inline]
fn strb_u(rt: u32, rn: u32, off: u32) -> u32 {
    0x3900_0000 | (off << 10) | (rn << 5) | rt
}
#[inline]
fn ldrb_r(rt: u32, rn: u32, rm: u32) -> u32 {
    0x3860_6800 | (rm << 16) | (rn << 5) | rt
}
#[inline]
fn strb_r(rt: u32, rn: u32, rm: u32) -> u32 {
    0x3820_6800 | (rm << 16) | (rn << 5) | rt
}
#[inline]
fn ldr_r64_s3(rt: u32, rn: u32, rm: u32) -> u32 {
    0xF860_7800 | (rm << 16) | (rn << 5) | rt
}
#[inline]
fn str_r64_s3(rt: u32, rn: u32, rm: u32) -> u32 {
    0xF820_7800 | (rm << 16) | (rn << 5) | rt
}
#[inline]
fn stp_pre(rt: u32, rt2: u32, rn: u32, off: i32) -> u32 {
    0xA980_0000 | ((((off / 8) & 0x7F) as u32) << 15) | (rt2 << 10) | (rn << 5) | rt
}
#[inline]
fn ldp_post(rt: u32, rt2: u32, rn: u32, off: i32) -> u32 {
    0xA8C0_0000 | ((((off / 8) & 0x7F) as u32) << 15) | (rt2 << 10) | (rn << 5) | rt
}
#[inline]
fn csel(rd: u32, rn: u32, rm: u32, cond: u32) -> u32 {
    0x9A80_0000 | (rm << 16) | (cond << 12) | (rn << 5) | rd
}
#[inline]
fn svc(imm16: u16) -> u32 {
    0xD400_0001 | ((imm16 as u32) << 5)
}
const RET: u32 = 0xD65F_03C0;

fn emit_mov_imm64(code: &mut Vec<u32>, rd: u32, imm: u64) {
    emit_insn(code, 0xD280_0000 | (((imm & 0xFFFF) as u32) << 5) | rd);
    let h1 = (imm >> 16) & 0xFFFF;
    if h1 != 0 {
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
    emit_insn(code, 0xF81F_0FE0); // str x0, [sp, #-16]!
}

fn emit_pop_reg(code: &mut Vec<u32>, rt: u32) {
    emit_insn(code, 0xF841_07E0 | rt); // ldr rt, [sp], #16
}

fn emit_sub_sp(code: &mut Vec<u32>, bytes: u64) {
    if bytes == 0 {
        return;
    }
    if bytes <= 0xFFF {
        emit_insn(code, 0xD100_03FF | ((bytes as u32) << 10));
    } else {
        emit_mov_imm64(code, 9, bytes);
        emit_insn(code, 0xCB29_63FF); // sub sp, sp, x9, uxtx #0
    }
}

fn emit_add_sp(code: &mut Vec<u32>, bytes: u64) {
    if bytes == 0 {
        return;
    }
    if bytes <= 0xFFF {
        emit_insn(code, 0x9100_03FF | ((bytes as u32) << 10));
    } else {
        emit_mov_imm64(code, 9, bytes);
        emit_insn(code, 0x8B29_63FF); // add sp, sp, x9, uxtx #0
    }
}

fn emit_store_local(code: &mut Vec<u32>, disp: i32) {
    if disp >= 0 {
        emit_mov_imm64(code, 9, disp as u64);
        emit_insn(code, 0xF829_6BA0); // str x0, [x29, x9]
    } else {
        let mag = (-(disp as i64)) as u64;
        if mag <= 0xFFF {
            emit_insn(code, 0xD100_03A9 | ((mag as u32) << 10));
        } else {
            emit_mov_imm64(code, 9, mag);
            emit_insn(code, 0xCB09_03A9); // sub x9, x29, x9
        }
        emit_insn(code, 0xF900_0120); // str x0, [x9]
    }
}

fn emit_load_local(code: &mut Vec<u32>, disp: i32) {
    if disp >= 0 {
        emit_mov_imm64(code, 9, disp as u64);
        emit_insn(code, 0xF869_6BA0); // ldr x0, [x29, x9]
    } else {
        let mag = (-(disp as i64)) as u64;
        if mag <= 0xFFF {
            emit_insn(code, 0xD100_03A9 | ((mag as u32) << 10));
        } else {
            emit_mov_imm64(code, 9, mag);
            emit_insn(code, 0xCB09_03A9);
        }
        emit_insn(code, 0xF940_0120); // ldr x0, [x9]
    }
}

fn collect_stmt_locals(
    stmts: &[Stmt],
    locals: &mut HashMap<String, usize>,
    signed_locals: &mut HashSet<String>,
    next_idx: &mut usize,
) {
    for st in stmts {
        match st {
            Stmt::Let { name, ty, .. } => {
                if !locals.contains_key(name) {
                    locals.insert(name.clone(), *next_idx);
                    *next_idx += 1;
                }
                if *ty == Type::I64 {
                    signed_locals.insert(name.clone());
                }
            }
            Stmt::If {
                then_body,
                else_body,
                ..
            } => {
                collect_stmt_locals(then_body, locals, signed_locals, next_idx);
                collect_stmt_locals(else_body, locals, signed_locals, next_idx);
            }
            Stmt::While { body, .. } => {
                collect_stmt_locals(body, locals, signed_locals, next_idx);
            }
            Stmt::Match { arms, .. } => {
                for arm in arms {
                    collect_stmt_locals(&arm.body, locals, signed_locals, next_idx);
                }
            }
            _ => {}
        }
    }
}

fn is_rt_builtin(name: &str) -> bool {
    matches!(
        name,
        "rt_argc"
            | "rt_argv"
            | "rt_exit"
            | "rt_print_buf"
            | "rt_eprint_buf"
            | "rt_buf_new"
            | "rt_buf_len"
            | "rt_buf_get"
            | "rt_buf_push"
            | "rt_buf_append"
            | "rt_buf_eq"
            | "rt_buf_push_u64"
            | "rt_buf_slice"
            | "rt_arr_new"
            | "rt_arr_len"
            | "rt_arr_push"
            | "rt_arr_get"
            | "rt_arr_set"
            | "rt_read_file"
            | "rt_write_file"
    )
}

fn expr_uses_rt(expr: &Expr) -> bool {
    match expr {
        Expr::StrLit(_) => true,
        Expr::Call { callee, args } => {
            if (callee == "rt_print" || callee == "rt_eprint")
                && args.len() == 1
                && matches!(args[0], Expr::StrLit(_))
            {
                return false;
            }
            if is_rt_builtin(callee) || callee == "rt_print" || callee == "rt_eprint" {
                return true;
            }
            args.iter().any(expr_uses_rt)
        }
        Expr::Unary { expr, .. } | Expr::Cast { expr, .. } => expr_uses_rt(expr),
        Expr::Binary { lhs, rhs, .. } => expr_uses_rt(lhs) || expr_uses_rt(rhs),
        _ => false,
    }
}

fn stmts_use_rt(stmts: &[Stmt]) -> bool {
    for st in stmts {
        match st {
            Stmt::Let { init, .. } => {
                if expr_uses_rt(init) {
                    return true;
                }
            }
            Stmt::Assign { value, .. } => {
                if expr_uses_rt(value) {
                    return true;
                }
            }
            Stmt::If {
                cond,
                then_body,
                else_body,
                ..
            } => {
                if expr_uses_rt(cond) || stmts_use_rt(then_body) || stmts_use_rt(else_body) {
                    return true;
                }
            }
            Stmt::While { cond, body, .. } => {
                if expr_uses_rt(cond) || stmts_use_rt(body) {
                    return true;
                }
            }
            Stmt::Return { value: Some(e), .. } | Stmt::Expr { expr: e, .. } => {
                if expr_uses_rt(e) {
                    return true;
                }
            }
            Stmt::IndexAssign { .. } => return true,
            Stmt::Match { scrutinee, arms, .. } => {
                if expr_uses_rt(scrutinee) || arms.iter().any(|a| stmts_use_rt(&a.body)) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn expr_is_signed(expr: &Expr, signed_locals: &HashSet<String>) -> bool {
    match expr {
        Expr::Var(name) => signed_locals.contains(name),
        Expr::Cast { ty, .. } => *ty == Type::I64,
        Expr::Unary {
            op: UnOp::Neg, ..
        } => true,
        Expr::Unary { expr, .. } => expr_is_signed(expr, signed_locals),
        Expr::Binary { lhs, .. } => expr_is_signed(lhs, signed_locals),
        _ => false,
    }
}

#[derive(Clone, Copy)]
enum AdrpTarget {
    Rodata(usize),
    Data(u64),
}

fn patch_b(code: &mut [u32], idx: usize, target: usize, is_link: bool) {
    let diff = (target as isize - idx as isize) as i32;
    let imm26 = (diff as u32) & 0x03FF_FFFF;
    code[idx] = if is_link { 0x9400_0000 } else { 0x1400_0000 } | imm26;
}

fn patch_cbz_reg(code: &mut [u32], idx: usize, rt: u32, target: usize, nz: bool) {
    let diff = (target as isize - idx as isize) as i32;
    let imm19 = (diff as u32) & 0x0007_FFFF;
    let base = if nz { 0xB500_0000 } else { 0xB400_0000 };
    code[idx] = base | (imm19 << 5) | (rt & 0x1F);
}

fn patch_bcond(code: &mut [u32], idx: usize, cond: u32, target: usize) {
    let diff = (target as isize - idx as isize) as i32;
    let imm19 = (diff as u32) & 0x0007_FFFF;
    code[idx] = 0x5400_0000 | (imm19 << 5) | (cond & 0xF);
}

fn patch_adrp_add(code: &mut [u32], pos: usize, rd: u32, pc_va: u64, target_va: u64) {
    let pc_page = pc_va & !0xFFF;
    let target_page = target_va & !0xFFF;
    let page_delta = ((target_page as i64) - (pc_page as i64)) >> 12;
    let immlo = (page_delta as u32) & 0x3;
    let immhi = ((page_delta as u32) >> 2) & 0x7_FFFF;
    let off12 = (target_va as u32) & 0xFFF;
    let r = rd & 0x1F;
    code[pos] = 0x9000_0000 | (immlo << 29) | (immhi << 5) | r;
    code[pos + 1] = 0x9100_0000 | (off12 << 10) | (r << 5) | r;
}

/// Emit all 22 Darwin ARM64 runtime helpers (indices 0..=19 public rt_*, 20 = rt_str_lit).
fn emit_rt_helpers_a64(
    code: &mut Vec<u32>,
    adrp_fixups: &mut Vec<(usize, u32, AdrpTarget)>,
) -> [usize; 21] {
    let mut offs = [0usize; 21];

    // Internal: rt_alloc(x0 = size) -> x0
    let off_alloc = code.len();
    let p_alloc_data = code.len();
    emit_insn(code, 0x9000_000A); // adrp x10, __DATA+16
    emit_insn(code, 0x9100_014A); // add  x10, x10, #16
    adrp_fixups.push((p_alloc_data, 10, AdrpTarget::Data(16)));
    emit_insn(code, ldr_u64(9, 10, 0)); // x9 = cur
    emit_insn(code, ldr_u64(11, 10, 8)); // x11 = end
    let cbz_end = code.len();
    emit_insn(code, 0xB400_000B); // cbz x11, .do_mmap
    emit_insn(code, 0xAB00_012C); // adds x12, x9, x0 (sets C on u64 wrap)
    emit_insn(code, 0x5400_0062); // b.cs +3 (.do_mmap, skip cmp+b.ls)
    emit_insn(code, cmp_reg(12, 11));
    let b_ok = code.len();
    emit_insn(code, 0x5400_0009); // b.ls .ok
    let do_mmap = code.len();
    patch_cbz_reg(code, cbz_end, 11, do_mmap, false);
    emit_insn(code, stp_pre(0, 10, 31, -16));
    emit_insn(code, movz(13, 0x3FFF, 0));
    emit_insn(code, add_reg(1, 0, 13));
    emit_insn(code, and_align16k(1, 1));
    emit_insn(code, movz(14, 0x0040, 16)); // 4 MiB
    emit_insn(code, cmp_reg(1, 14));
    emit_insn(code, csel(1, 14, 1, 3)); // lo
    emit_insn(code, stp_pre(1, 31, 31, -16));
    emit_insn(code, movz(0, 0, 0));
    emit_insn(code, movz(2, 3, 0)); // PROT_RW
    emit_insn(code, movz(3, 0x1002, 0)); // MAP_PRIVATE | MAP_ANON (Darwin)
    emit_insn(code, movn(4, 0, 0)); // -1
    emit_insn(code, movz(5, 0, 0));
    emit_insn(code, movz(16, 197, 0)); // SYS_mmap
    emit_insn(code, svc(0x80));
    emit_insn(code, 0x5400_0083); // b.cc +4 (Darwin success -> skip OOM exit)
    emit_insn(code, movz(0, 137, 0));
    emit_insn(code, movz(16, 1, 0)); // SYS_exit(137)
    emit_insn(code, svc(0x80));
    emit_insn(code, ldp_post(1, 9, 31, 16));
    emit_insn(code, mov_reg(9, 0));
    emit_insn(code, ldp_post(0, 10, 31, 16));
    emit_insn(code, add_reg(11, 9, 1));
    emit_insn(code, str_u64(11, 10, 8));
    emit_insn(code, add_reg(12, 9, 0));
    let alloc_ok = code.len();
    patch_bcond(code, b_ok, 9, alloc_ok);
    emit_insn(code, str_u64(12, 10, 0));
    emit_insn(code, mov_reg(0, 9));
    emit_insn(code, RET);

    // 20: rt_str_lit(x0 = ptr, x1 = len) -> x0 (ASLR-safe RtBuf handle)
    offs[20] = code.len();
    emit_insn(code, stp_pre(29, 30, 31, -16));
    emit_insn(code, stp_pre(0, 1, 31, -16));
    emit_insn(code, movz(0, 32, 0));
    let bl_sl = code.len();
    emit_insn(code, 0x9400_0000);
    patch_b(code, bl_sl, off_alloc, true);
    emit_insn(code, ldp_post(9, 10, 31, 16));
    emit_insn(code, str_u64(9, 0, 0));
    emit_insn(code, str_u64(10, 0, 8));
    emit_insn(code, str_u64(10, 0, 16));
    emit_insn(code, ldp_post(29, 30, 31, 16));
    emit_insn(code, RET);

    // 0: rt_argc() -> x0
    offs[0] = code.len();
    let p_argc = code.len();
    emit_insn(code, 0x9000_0009);
    emit_insn(code, 0x9100_0129);
    adrp_fixups.push((p_argc, 9, AdrpTarget::Data(0)));
    emit_insn(code, ldr_u64(0, 9, 0));
    emit_insn(code, RET);

    // 4: rt_buf_new() -> x0
    offs[4] = code.len();
    emit_insn(code, stp_pre(29, 30, 31, -16));
    emit_insn(code, movz(0, 288, 0));
    let bl_bn = code.len();
    emit_insn(code, 0x9400_0000);
    patch_b(code, bl_bn, off_alloc, true);
    emit_insn(code, add_imm(9, 0, 32));
    emit_insn(code, str_u64(9, 0, 0));
    emit_insn(code, str_u64(31, 0, 8));
    emit_insn(code, movz(9, 256, 0));
    emit_insn(code, str_u64(9, 0, 16));
    emit_insn(code, ldp_post(29, 30, 31, 16));
    emit_insn(code, RET);

    // 5: rt_buf_len(h) -> x0
    offs[5] = code.len();
    emit_insn(code, ldr_u64(0, 31, 0));
    let cbz_bl = code.len();
    emit_insn(code, 0xB400_0000);
    emit_insn(code, ldr_u64(0, 0, 8));
    let bl_done = code.len();
    patch_cbz_reg(code, cbz_bl, 0, bl_done, false);
    emit_insn(code, RET);

    // 6: rt_buf_get(h, idx) -> x0
    offs[6] = code.len();
    emit_insn(code, ldr_u64(9, 31, 16));
    let cbz_bg = code.len();
    emit_insn(code, 0xB400_0009);
    emit_insn(code, ldr_u64(10, 31, 0));
    emit_insn(code, ldr_u64(11, 9, 8));
    emit_insn(code, cmp_reg(10, 11));
    let bhs_bg = code.len();
    emit_insn(code, 0x5400_0002);
    emit_insn(code, ldr_u64(9, 9, 0));
    emit_insn(code, ldrb_r(0, 9, 10));
    emit_insn(code, RET);
    let bg_zero = code.len();
    patch_cbz_reg(code, cbz_bg, 9, bg_zero, false);
    patch_bcond(code, bhs_bg, 2, bg_zero);
    emit_insn(code, movz(0, 0, 0));
    emit_insn(code, RET);

    // 7: rt_buf_push(h, b) -> 0
    offs[7] = code.len();
    emit_insn(code, stp_pre(29, 30, 31, -16));
    emit_insn(code, ldr_u64(9, 31, 32));
    let cbz_bp = code.len();
    emit_insn(code, 0xB400_0009);
    emit_insn(code, ldr_u64(10, 9, 8));
    emit_insn(code, ldr_u64(11, 9, 16));
    emit_insn(code, cmp_reg(10, 11));
    let blo_bp = code.len();
    emit_insn(code, 0x5400_0003);
    let cbnz_bp_cap = code.len();
    emit_insn(code, 0xB500_000B);
    emit_insn(code, movz(11, 128, 0));
    let bp_dbl = code.len();
    patch_cbz_reg(code, cbnz_bp_cap, 11, bp_dbl, true);
    emit_insn(code, add_reg(11, 11, 11));
    emit_insn(code, stp_pre(9, 10, 31, -16));
    emit_insn(code, stp_pre(11, 31, 31, -16));
    emit_insn(code, mov_reg(0, 11));
    let bl_bp_alloc = code.len();
    emit_insn(code, 0x9400_0000);
    patch_b(code, bl_bp_alloc, off_alloc, true);
    emit_insn(code, ldp_post(11, 12, 31, 16));
    emit_insn(code, ldp_post(9, 10, 31, 16));
    emit_insn(code, ldr_u64(12, 9, 0));
    emit_insn(code, str_u64(0, 9, 0));
    emit_insn(code, str_u64(11, 9, 16));
    let cbz_bp_empty = code.len();
    emit_insn(code, 0xB400_000A);
    emit_insn(code, movz(13, 0, 0));
    let bp_copy = code.len();
    emit_insn(code, ldrb_r(14, 12, 13));
    emit_insn(code, strb_r(14, 0, 13));
    emit_insn(code, add_imm(13, 13, 1));
    emit_insn(code, cmp_reg(13, 10));
    let blo_bp_copy = code.len();
    emit_insn(code, 0x5400_0003);
    patch_bcond(code, blo_bp_copy, 3, bp_copy);
    let bp_has_cap = code.len();
    patch_bcond(code, blo_bp, 3, bp_has_cap);
    patch_cbz_reg(code, cbz_bp_empty, 10, bp_has_cap, false);
    emit_insn(code, ldr_u64(12, 9, 0));
    emit_insn(code, ldrb_u(13, 31, 16));
    emit_insn(code, strb_r(13, 12, 10));
    emit_insn(code, add_imm(10, 10, 1));
    emit_insn(code, str_u64(10, 9, 8));
    let bp_done = code.len();
    patch_cbz_reg(code, cbz_bp, 9, bp_done, false);
    emit_insn(code, movz(0, 0, 0));
    emit_insn(code, ldp_post(29, 30, 31, 16));
    emit_insn(code, RET);

    // 1: rt_argv(i) -> RtBuf
    offs[1] = code.len();
    emit_insn(code, stp_pre(29, 30, 31, -16));
    emit_insn(code, stp_pre(19, 20, 31, -16));
    emit_insn(code, ldr_u64(9, 31, 32));
    let p_argv = code.len();
    emit_insn(code, 0x9000_000A);
    emit_insn(code, 0x9100_014A);
    adrp_fixups.push((p_argv, 10, AdrpTarget::Data(8)));
    emit_insn(code, ldr_u64(10, 10, 0));
    emit_insn(code, ldr_r64_s3(19, 10, 9));
    let bl_av_bn = code.len();
    emit_insn(code, 0x9400_0000);
    patch_b(code, bl_av_bn, offs[4], true);
    emit_insn(code, mov_reg(20, 0));
    let av_loop = code.len();
    emit_insn(code, ldrb_u(9, 19, 0));
    let cbz_av = code.len();
    emit_insn(code, 0xB400_0009);
    emit_insn(code, stp_pre(20, 31, 31, -16));
    emit_insn(code, stp_pre(9, 31, 31, -16));
    let bl_av_bp = code.len();
    emit_insn(code, 0x9400_0000);
    patch_b(code, bl_av_bp, offs[7], true);
    emit_insn(code, add_imm(31, 31, 32));
    emit_insn(code, add_imm(19, 19, 1));
    let b_av = code.len();
    emit_insn(code, 0x1400_0000);
    patch_b(code, b_av, av_loop, false);
    let av_done = code.len();
    patch_cbz_reg(code, cbz_av, 9, av_done, false);
    emit_insn(code, mov_reg(0, 20));
    emit_insn(code, ldp_post(19, 20, 31, 16));
    emit_insn(code, ldp_post(29, 30, 31, 16));
    emit_insn(code, RET);

    // 2: rt_exit(code)
    offs[2] = code.len();
    emit_insn(code, ldr_u64(0, 31, 0));
    emit_insn(code, movz(16, 1, 0));
    emit_insn(code, svc(0x80));

    // 3: rt_print_buf(h) -> 0
    offs[3] = code.len();
    emit_insn(code, ldr_u64(9, 31, 0));
    let cbz_pb = code.len();
    emit_insn(code, 0xB400_0009);
    emit_insn(code, ldr_u64(1, 9, 0));
    emit_insn(code, ldr_u64(2, 9, 8));
    emit_insn(code, movz(0, 1, 0));
    emit_insn(code, movz(16, 4, 0));
    emit_insn(code, svc(0x80));
    let pb_done = code.len();
    patch_cbz_reg(code, cbz_pb, 9, pb_done, false);
    emit_insn(code, movz(0, 0, 0));
    emit_insn(code, RET);

    // 10: rt_eprint_buf(h) -> 0
    offs[10] = code.len();
    emit_insn(code, ldr_u64(9, 31, 0));
    let cbz_epb = code.len();
    emit_insn(code, 0xB400_0009);
    emit_insn(code, ldr_u64(1, 9, 0));
    emit_insn(code, ldr_u64(2, 9, 8));
    emit_insn(code, movz(0, 2, 0));
    emit_insn(code, movz(16, 4, 0));
    emit_insn(code, svc(0x80));
    let epb_done = code.len();
    patch_cbz_reg(code, cbz_epb, 9, epb_done, false);
    emit_insn(code, movz(0, 0, 0));
    emit_insn(code, RET);

    // 11: rt_buf_append(dst, src) -> 0
    offs[11] = code.len();
    emit_insn(code, stp_pre(29, 30, 31, -16));
    emit_insn(code, ldr_u64(9, 31, 32));
    let cbz_ba1 = code.len();
    emit_insn(code, 0xB400_0009);
    emit_insn(code, ldr_u64(10, 31, 16));
    let cbz_ba2 = code.len();
    emit_insn(code, 0xB400_000A);
    emit_insn(code, ldr_u64(11, 10, 8));
    let cbz_ba3 = code.len();
    emit_insn(code, 0xB400_000B);
    emit_insn(code, ldr_u64(12, 9, 8));
    emit_insn(code, ldr_u64(13, 9, 16));
    emit_insn(code, add_reg(14, 12, 11));
    emit_insn(code, cmp_reg(14, 13));
    let bls_ba = code.len();
    emit_insn(code, 0x5400_0009);
    let cbnz_ba_cap = code.len();
    emit_insn(code, 0xB500_000D);
    emit_insn(code, movz(13, 256, 0));
    let ba_grow = code.len();
    patch_cbz_reg(code, cbnz_ba_cap, 13, ba_grow, true);
    emit_insn(code, cmp_reg(13, 14));
    let bhs_ba_alloc = code.len();
    emit_insn(code, 0x5400_0002);
    emit_insn(code, add_reg(13, 13, 13));
    let b_ba_grow = code.len();
    emit_insn(code, 0x1400_0000);
    patch_b(code, b_ba_grow, ba_grow, false);
    let ba_alloc = code.len();
    patch_bcond(code, bhs_ba_alloc, 2, ba_alloc);
    emit_insn(code, stp_pre(9, 10, 31, -16));
    emit_insn(code, stp_pre(11, 12, 31, -16));
    emit_insn(code, stp_pre(13, 31, 31, -16));
    emit_insn(code, mov_reg(0, 13));
    let bl_ba_alloc = code.len();
    emit_insn(code, 0x9400_0000);
    patch_b(code, bl_ba_alloc, off_alloc, true);
    emit_insn(code, ldp_post(13, 15, 31, 16));
    emit_insn(code, ldp_post(11, 12, 31, 16));
    emit_insn(code, ldp_post(9, 10, 31, 16));
    emit_insn(code, ldr_u64(14, 9, 0));
    emit_insn(code, str_u64(0, 9, 0));
    emit_insn(code, str_u64(13, 9, 16));
    let cbz_ba_old = code.len();
    emit_insn(code, 0xB400_000C);
    emit_insn(code, movz(15, 0, 0));
    let ba_copy_old = code.len();
    emit_insn(code, ldrb_r(16, 14, 15));
    emit_insn(code, strb_r(16, 0, 15));
    emit_insn(code, add_imm(15, 15, 1));
    emit_insn(code, cmp_reg(15, 12));
    let blo_ba_old = code.len();
    emit_insn(code, 0x5400_0003);
    patch_bcond(code, blo_ba_old, 3, ba_copy_old);
    let ba_copy_src = code.len();
    patch_bcond(code, bls_ba, 9, ba_copy_src);
    patch_cbz_reg(code, cbz_ba_old, 12, ba_copy_src, false);
    emit_insn(code, ldr_u64(13, 9, 0));
    emit_insn(code, add_reg(13, 13, 12));
    emit_insn(code, ldr_u64(14, 10, 0));
    emit_insn(code, movz(15, 0, 0));
    let ba_copy_loop = code.len();
    emit_insn(code, ldrb_r(16, 14, 15));
    emit_insn(code, strb_r(16, 13, 15));
    emit_insn(code, add_imm(15, 15, 1));
    emit_insn(code, cmp_reg(15, 11));
    let blo_ba_src = code.len();
    emit_insn(code, 0x5400_0003);
    patch_bcond(code, blo_ba_src, 3, ba_copy_loop);
    emit_insn(code, add_reg(12, 12, 11));
    emit_insn(code, str_u64(12, 9, 8));
    let ba_done = code.len();
    patch_cbz_reg(code, cbz_ba1, 9, ba_done, false);
    patch_cbz_reg(code, cbz_ba2, 10, ba_done, false);
    patch_cbz_reg(code, cbz_ba3, 11, ba_done, false);
    emit_insn(code, movz(0, 0, 0));
    emit_insn(code, ldp_post(29, 30, 31, 16));
    emit_insn(code, RET);

    // 12: rt_buf_eq(a, b) -> 1 or 0
    offs[12] = code.len();
    emit_insn(code, ldr_u64(9, 31, 16));
    emit_insn(code, ldr_u64(10, 31, 0));
    emit_insn(code, cmp_reg(9, 10));
    let beq_true1 = code.len();
    emit_insn(code, 0x5400_0000);
    let cbz_eq1 = code.len();
    emit_insn(code, 0xB400_0009);
    let cbz_eq2 = code.len();
    emit_insn(code, 0xB400_000A);
    emit_insn(code, ldr_u64(11, 9, 8));
    emit_insn(code, ldr_u64(12, 10, 8));
    emit_insn(code, cmp_reg(11, 12));
    let bne_eq1 = code.len();
    emit_insn(code, 0x5400_0001);
    let cbz_eq3 = code.len();
    emit_insn(code, 0xB400_000B);
    emit_insn(code, ldr_u64(9, 9, 0));
    emit_insn(code, ldr_u64(10, 10, 0));
    emit_insn(code, movz(12, 0, 0));
    let eq_loop = code.len();
    emit_insn(code, ldrb_r(13, 9, 12));
    emit_insn(code, ldrb_r(14, 10, 12));
    emit_insn(code, cmp_reg(13, 14));
    let bne_eq2 = code.len();
    emit_insn(code, 0x5400_0001);
    emit_insn(code, add_imm(12, 12, 1));
    emit_insn(code, cmp_reg(12, 11));
    let blo_eq = code.len();
    emit_insn(code, 0x5400_0003);
    patch_bcond(code, blo_eq, 3, eq_loop);
    let eq_true = code.len();
    patch_bcond(code, beq_true1, 0, eq_true);
    patch_cbz_reg(code, cbz_eq3, 11, eq_true, false);
    emit_insn(code, movz(0, 1, 0));
    emit_insn(code, RET);
    let eq_false = code.len();
    patch_cbz_reg(code, cbz_eq1, 9, eq_false, false);
    patch_cbz_reg(code, cbz_eq2, 10, eq_false, false);
    patch_bcond(code, bne_eq1, 1, eq_false);
    patch_bcond(code, bne_eq2, 1, eq_false);
    emit_insn(code, movz(0, 0, 0));
    emit_insn(code, RET);

    // 13: rt_buf_push_u64(h, val) -> 0
    offs[13] = code.len();
    emit_insn(code, stp_pre(29, 30, 31, -16));
    emit_insn(code, stp_pre(19, 20, 31, -16));
    emit_insn(code, stp_pre(21, 31, 31, -16));
    emit_insn(code, sub_imm(31, 31, 32));
    emit_insn(code, ldr_u64(19, 31, 96));
    let cbz_pu = code.len();
    emit_insn(code, 0xB400_0013);
    emit_insn(code, ldr_u64(9, 31, 80));
    emit_insn(code, add_imm(20, 31, 32));
    emit_insn(code, mov_reg(21, 20));
    emit_insn(code, movz(10, 10, 0));
    let pu_div = code.len();
    emit_insn(code, udiv(11, 9, 10));
    emit_insn(code, msub(12, 11, 10, 9));
    emit_insn(code, add_imm(12, 12, 48));
    emit_insn(code, sub_imm(20, 20, 1));
    emit_insn(code, strb_u(12, 20, 0));
    emit_insn(code, mov_reg(9, 11));
    let cbnz_pu = code.len();
    emit_insn(code, 0xB500_0009);
    patch_cbz_reg(code, cbnz_pu, 9, pu_div, true);
    let pu_push = code.len();
    emit_insn(code, cmp_reg(20, 21));
    let bhs_pu = code.len();
    emit_insn(code, 0x5400_0002);
    emit_insn(code, ldrb_u(9, 20, 0));
    emit_insn(code, stp_pre(19, 31, 31, -16));
    emit_insn(code, stp_pre(9, 31, 31, -16));
    let bl_pu_bp = code.len();
    emit_insn(code, 0x9400_0000);
    patch_b(code, bl_pu_bp, offs[7], true);
    emit_insn(code, add_imm(31, 31, 32));
    emit_insn(code, add_imm(20, 20, 1));
    let b_pu = code.len();
    emit_insn(code, 0x1400_0000);
    patch_b(code, b_pu, pu_push, false);
    let pu_done = code.len();
    patch_cbz_reg(code, cbz_pu, 19, pu_done, false);
    patch_bcond(code, bhs_pu, 2, pu_done);
    emit_insn(code, add_imm(31, 31, 32));
    emit_insn(code, ldp_post(21, 9, 31, 16));
    emit_insn(code, ldp_post(19, 20, 31, 16));
    emit_insn(code, ldp_post(29, 30, 31, 16));
    emit_insn(code, movz(0, 0, 0));
    emit_insn(code, RET);

    // 14: rt_buf_slice(h, start, len) -> RtBuf or 0
    offs[14] = code.len();
    emit_insn(code, stp_pre(29, 30, 31, -16));
    emit_insn(code, stp_pre(19, 20, 31, -16));
    emit_insn(code, stp_pre(21, 22, 31, -16));
    emit_insn(code, ldr_u64(19, 31, 80));
    let cbz_sl_z = code.len();
    emit_insn(code, 0xB400_0013);
    emit_insn(code, ldr_u64(20, 31, 64));
    emit_insn(code, ldr_u64(21, 31, 48));
    let bl_sl_bn = code.len();
    emit_insn(code, 0x9400_0000);
    patch_b(code, bl_sl_bn, offs[4], true);
    emit_insn(code, mov_reg(22, 0));
    emit_insn(code, ldr_u64(9, 19, 8));
    emit_insn(code, cmp_reg(20, 9));
    let bhs_sl = code.len();
    emit_insn(code, 0x5400_0002);
    emit_insn(code, sub_reg(9, 9, 20));
    emit_insn(code, cmp_reg(21, 9));
    emit_insn(code, csel(21, 9, 21, 8));
    let cbz_sl_len = code.len();
    emit_insn(code, 0xB400_0015);
    emit_insn(code, ldr_u64(19, 19, 0));
    emit_insn(code, add_reg(19, 19, 20));
    let sl_loop = code.len();
    emit_insn(code, ldrb_u(9, 19, 0));
    emit_insn(code, stp_pre(22, 31, 31, -16));
    emit_insn(code, stp_pre(9, 31, 31, -16));
    let bl_sl_bp = code.len();
    emit_insn(code, 0x9400_0000);
    patch_b(code, bl_sl_bp, offs[7], true);
    emit_insn(code, add_imm(31, 31, 32));
    emit_insn(code, add_imm(19, 19, 1));
    emit_insn(code, sub_imm(21, 21, 1));
    let cbnz_sl = code.len();
    emit_insn(code, 0xB500_0015);
    patch_cbz_reg(code, cbnz_sl, 21, sl_loop, true);
    let sl_ret = code.len();
    patch_bcond(code, bhs_sl, 2, sl_ret);
    patch_cbz_reg(code, cbz_sl_len, 21, sl_ret, false);
    emit_insn(code, mov_reg(0, 22));
    emit_insn(code, ldp_post(21, 22, 31, 16));
    emit_insn(code, ldp_post(19, 20, 31, 16));
    emit_insn(code, ldp_post(29, 30, 31, 16));
    emit_insn(code, RET);
    let sl_zero = code.len();
    patch_cbz_reg(code, cbz_sl_z, 19, sl_zero, false);
    emit_insn(code, movz(0, 0, 0));
    emit_insn(code, ldp_post(21, 22, 31, 16));
    emit_insn(code, ldp_post(19, 20, 31, 16));
    emit_insn(code, ldp_post(29, 30, 31, 16));
    emit_insn(code, RET);

    // 15: rt_arr_new() -> x0
    offs[15] = code.len();
    emit_insn(code, stp_pre(29, 30, 31, -16));
    emit_insn(code, movz(0, 544, 0));
    let bl_an = code.len();
    emit_insn(code, 0x9400_0000);
    patch_b(code, bl_an, off_alloc, true);
    emit_insn(code, add_imm(9, 0, 32));
    emit_insn(code, str_u64(9, 0, 0));
    emit_insn(code, str_u64(31, 0, 8));
    emit_insn(code, movz(9, 64, 0));
    emit_insn(code, str_u64(9, 0, 16));
    emit_insn(code, ldp_post(29, 30, 31, 16));
    emit_insn(code, RET);

    // 16: rt_arr_len(h) -> x0
    offs[16] = code.len();
    emit_insn(code, ldr_u64(0, 31, 0));
    let cbz_al = code.len();
    emit_insn(code, 0xB400_0000);
    emit_insn(code, ldr_u64(0, 0, 8));
    let al_done = code.len();
    patch_cbz_reg(code, cbz_al, 0, al_done, false);
    emit_insn(code, RET);

    // 17: rt_arr_push(h, v) -> 0
    offs[17] = code.len();
    emit_insn(code, stp_pre(29, 30, 31, -16));
    emit_insn(code, ldr_u64(9, 31, 32));
    let cbz_ap = code.len();
    emit_insn(code, 0xB400_0009);
    emit_insn(code, ldr_u64(10, 9, 8));
    emit_insn(code, ldr_u64(11, 9, 16));
    emit_insn(code, cmp_reg(10, 11));
    let blo_ap = code.len();
    emit_insn(code, 0x5400_0003);
    let cbnz_ap_cap = code.len();
    emit_insn(code, 0xB500_000B);
    emit_insn(code, movz(11, 32, 0));
    let ap_dbl = code.len();
    patch_cbz_reg(code, cbnz_ap_cap, 11, ap_dbl, true);
    emit_insn(code, add_reg(11, 11, 11));
    emit_insn(code, stp_pre(9, 10, 31, -16));
    emit_insn(code, stp_pre(11, 31, 31, -16));
    emit_insn(code, lsl_imm(0, 11, 3));
    let bl_ap_alloc = code.len();
    emit_insn(code, 0x9400_0000);
    patch_b(code, bl_ap_alloc, off_alloc, true);
    emit_insn(code, ldp_post(11, 12, 31, 16));
    emit_insn(code, ldp_post(9, 10, 31, 16));
    emit_insn(code, ldr_u64(12, 9, 0));
    emit_insn(code, str_u64(0, 9, 0));
    emit_insn(code, str_u64(11, 9, 16));
    let cbz_ap_empty = code.len();
    emit_insn(code, 0xB400_000A);
    emit_insn(code, movz(13, 0, 0));
    let ap_copy = code.len();
    emit_insn(code, ldr_r64_s3(14, 12, 13));
    emit_insn(code, str_r64_s3(14, 0, 13));
    emit_insn(code, add_imm(13, 13, 1));
    emit_insn(code, cmp_reg(13, 10));
    let blo_ap_copy = code.len();
    emit_insn(code, 0x5400_0003);
    patch_bcond(code, blo_ap_copy, 3, ap_copy);
    let ap_has_cap = code.len();
    patch_bcond(code, blo_ap, 3, ap_has_cap);
    patch_cbz_reg(code, cbz_ap_empty, 10, ap_has_cap, false);
    emit_insn(code, ldr_u64(12, 9, 0));
    emit_insn(code, ldr_u64(13, 31, 16));
    emit_insn(code, str_r64_s3(13, 12, 10));
    emit_insn(code, add_imm(10, 10, 1));
    emit_insn(code, str_u64(10, 9, 8));
    let ap_done = code.len();
    patch_cbz_reg(code, cbz_ap, 9, ap_done, false);
    emit_insn(code, movz(0, 0, 0));
    emit_insn(code, ldp_post(29, 30, 31, 16));
    emit_insn(code, RET);

    // 18: rt_arr_get(h, idx) -> x0
    offs[18] = code.len();
    emit_insn(code, ldr_u64(9, 31, 16));
    let cbz_ag = code.len();
    emit_insn(code, 0xB400_0009);
    emit_insn(code, ldr_u64(10, 31, 0));
    emit_insn(code, ldr_u64(11, 9, 8));
    emit_insn(code, cmp_reg(10, 11));
    let bhs_ag = code.len();
    emit_insn(code, 0x5400_0002);
    emit_insn(code, ldr_u64(9, 9, 0));
    emit_insn(code, ldr_r64_s3(0, 9, 10));
    emit_insn(code, RET);
    let ag_zero = code.len();
    patch_cbz_reg(code, cbz_ag, 9, ag_zero, false);
    patch_bcond(code, bhs_ag, 2, ag_zero);
    emit_insn(code, movz(0, 0, 0));
    emit_insn(code, RET);

    // 19: rt_arr_set(h, idx, v) -> 0
    offs[19] = code.len();
    emit_insn(code, ldr_u64(9, 31, 32));
    let cbz_as = code.len();
    emit_insn(code, 0xB400_0009);
    emit_insn(code, ldr_u64(10, 31, 16));
    emit_insn(code, ldr_u64(11, 9, 8));
    emit_insn(code, cmp_reg(10, 11));
    let bhs_as = code.len();
    emit_insn(code, 0x5400_0002);
    emit_insn(code, ldr_u64(9, 9, 0));
    emit_insn(code, ldr_u64(12, 31, 0));
    emit_insn(code, str_r64_s3(12, 9, 10));
    let as_done = code.len();
    patch_cbz_reg(code, cbz_as, 9, as_done, false);
    patch_bcond(code, bhs_as, 2, as_done);
    emit_insn(code, movz(0, 0, 0));
    emit_insn(code, RET);

    // 8: rt_read_file(path_buf) -> RtBuf or 0
    offs[8] = code.len();
    emit_insn(code, stp_pre(29, 30, 31, -16));
    emit_insn(code, stp_pre(19, 20, 31, -16));
    emit_insn(code, stp_pre(21, 22, 31, -16));
    emit_insn(code, 0xD140_07FF); // sub sp, sp, #4096
    emit_insn(code, 0x9140_07E9); // add x9, sp, #4096
    emit_insn(code, ldr_u64(9, 9, 48));
    let cbz_rf = code.len();
    emit_insn(code, 0xB400_0009);
    emit_insn(code, ldr_u64(10, 9, 0));
    emit_insn(code, ldr_u64(11, 9, 8));
    emit_insn(code, movz(12, 1023, 0));
    emit_insn(code, cmp_reg(11, 12));
    let bhi_rf_long = code.len();
    emit_insn(code, 0x5400_0008); // b.hi rf_fail
    emit_insn(code, add_imm(15, 31, 0)); // x15 = sp
    emit_insn(code, movz(13, 0, 0));
    let rf_path = code.len();
    emit_insn(code, cmp_reg(13, 11));
    let bhs_rf_nul = code.len();
    emit_insn(code, 0x5400_0002);
    emit_insn(code, ldrb_r(14, 10, 13));
    emit_insn(code, strb_r(14, 15, 13));
    emit_insn(code, add_imm(13, 13, 1));
    let b_rf_path = code.len();
    emit_insn(code, 0x1400_0000);
    patch_b(code, b_rf_path, rf_path, false);
    let rf_nul = code.len();
    patch_bcond(code, bhs_rf_nul, 2, rf_nul);
    emit_insn(code, strb_r(31, 15, 11));
    emit_insn(code, add_imm(0, 31, 0));
    emit_insn(code, movz(1, 0, 0)); // O_RDONLY
    emit_insn(code, movz(2, 0, 0));
    emit_insn(code, movz(16, 5, 0)); // SYS_open
    emit_insn(code, svc(0x80));
    let bcs_rf_open = code.len();
    emit_insn(code, 0x5400_0002); // b.cs fail (Darwin carry flag)
    emit_insn(code, mov_reg(19, 0));
    let bl_rf_bn = code.len();
    emit_insn(code, 0x9400_0000);
    patch_b(code, bl_rf_bn, offs[4], true);
    emit_insn(code, mov_reg(20, 0));
    let rf_read = code.len();
    emit_insn(code, mov_reg(0, 19));
    emit_insn(code, add_imm(1, 31, 1024));
    emit_insn(code, movz(2, 3072, 0));
    emit_insn(code, movz(16, 3, 0)); // SYS_read
    emit_insn(code, svc(0x80));
    let bcs_rf_rd = code.len();
    emit_insn(code, 0x5400_0002);
    let cbz_rf_eof = code.len();
    emit_insn(code, 0xB400_0000);
    emit_insn(code, mov_reg(21, 0));
    emit_insn(code, movz(22, 0, 0));
    let rf_copy = code.len();
    emit_insn(code, cmp_reg(22, 21));
    let bhs_rf_next = code.len();
    emit_insn(code, 0x5400_0002);
    patch_bcond(code, bhs_rf_next, 2, rf_read);
    emit_insn(code, add_imm(9, 31, 1024));
    emit_insn(code, ldrb_r(10, 9, 22));
    emit_insn(code, stp_pre(20, 31, 31, -16));
    emit_insn(code, stp_pre(10, 31, 31, -16));
    let bl_rf_bp = code.len();
    emit_insn(code, 0x9400_0000);
    patch_b(code, bl_rf_bp, offs[7], true);
    emit_insn(code, add_imm(31, 31, 32));
    emit_insn(code, add_imm(22, 22, 1));
    let b_rf_copy = code.len();
    emit_insn(code, 0x1400_0000);
    patch_b(code, b_rf_copy, rf_copy, false);
    let rf_close = code.len();
    patch_bcond(code, bcs_rf_rd, 2, rf_close);
    patch_cbz_reg(code, cbz_rf_eof, 0, rf_close, false);
    emit_insn(code, mov_reg(0, 19));
    emit_insn(code, movz(16, 6, 0)); // SYS_close
    emit_insn(code, svc(0x80));
    emit_insn(code, mov_reg(0, 20));
    emit_insn(code, 0x9140_07FF); // add sp, sp, #4096
    emit_insn(code, ldp_post(21, 22, 31, 16));
    emit_insn(code, ldp_post(19, 20, 31, 16));
    emit_insn(code, ldp_post(29, 30, 31, 16));
    emit_insn(code, RET);
    let rf_fail = code.len();
    patch_cbz_reg(code, cbz_rf, 9, rf_fail, false);
    patch_bcond(code, bhi_rf_long, 8, rf_fail);
    patch_bcond(code, bcs_rf_open, 2, rf_fail);
    emit_insn(code, movz(0, 0, 0));
    emit_insn(code, 0x9140_07FF);
    emit_insn(code, ldp_post(21, 22, 31, 16));
    emit_insn(code, ldp_post(19, 20, 31, 16));
    emit_insn(code, ldp_post(29, 30, 31, 16));
    emit_insn(code, RET);

    // 9: rt_write_file(path_buf, data_buf) -> 1 or 0
    offs[9] = code.len();
    emit_insn(code, stp_pre(29, 30, 31, -16));
    emit_insn(code, stp_pre(19, 20, 31, -16));
    emit_insn(code, sub_imm(31, 31, 1024));
    emit_insn(code, ldr_u64(9, 31, 1072));
    let cbz_wf = code.len();
    emit_insn(code, 0xB400_0009);
    emit_insn(code, ldr_u64(10, 9, 0));
    emit_insn(code, ldr_u64(11, 9, 8));
    emit_insn(code, movz(12, 1023, 0));
    emit_insn(code, cmp_reg(11, 12));
    let bhi_wf_long = code.len();
    emit_insn(code, 0x5400_0008); // b.hi wf_fail
    emit_insn(code, add_imm(15, 31, 0));
    emit_insn(code, movz(13, 0, 0));
    let wf_path = code.len();
    emit_insn(code, cmp_reg(13, 11));
    let bhs_wf_nul = code.len();
    emit_insn(code, 0x5400_0002);
    emit_insn(code, ldrb_r(14, 10, 13));
    emit_insn(code, strb_r(14, 15, 13));
    emit_insn(code, add_imm(13, 13, 1));
    let b_wf_path = code.len();
    emit_insn(code, 0x1400_0000);
    patch_b(code, b_wf_path, wf_path, false);
    let wf_nul = code.len();
    patch_bcond(code, bhs_wf_nul, 2, wf_nul);
    emit_insn(code, strb_r(31, 15, 11));
    emit_insn(code, add_imm(0, 31, 0));
    emit_insn(code, movz(1, 0x0601, 0)); // Darwin O_WRONLY|O_CREAT|O_TRUNC
    emit_insn(code, movz(2, 0x01A4, 0)); // 0644
    emit_insn(code, movz(16, 5, 0)); // SYS_open
    emit_insn(code, svc(0x80));
    let bcs_wf_open = code.len();
    emit_insn(code, 0x5400_0002);
    emit_insn(code, mov_reg(19, 0));
    emit_insn(code, ldr_u64(9, 31, 1056));
    let cbz_wf_data = code.len();
    emit_insn(code, 0xB400_0009);
    emit_insn(code, ldr_u64(1, 9, 0));
    emit_insn(code, ldr_u64(2, 9, 8));
    emit_insn(code, mov_reg(0, 19));
    emit_insn(code, movz(16, 4, 0)); // SYS_write
    emit_insn(code, svc(0x80));
    let wf_close = code.len();
    patch_cbz_reg(code, cbz_wf_data, 9, wf_close, false);
    emit_insn(code, mov_reg(0, 19));
    emit_insn(code, movz(16, 6, 0)); // SYS_close
    emit_insn(code, svc(0x80));
    emit_insn(code, movz(0, 1, 0));
    emit_insn(code, add_imm(31, 31, 1024));
    emit_insn(code, ldp_post(19, 20, 31, 16));
    emit_insn(code, ldp_post(29, 30, 31, 16));
    emit_insn(code, RET);
    let wf_fail = code.len();
    patch_cbz_reg(code, cbz_wf, 9, wf_fail, false);
    patch_bcond(code, bhi_wf_long, 8, wf_fail);
    patch_bcond(code, bcs_wf_open, 2, wf_fail);
    emit_insn(code, movz(0, 0, 0));
    emit_insn(code, add_imm(31, 31, 1024));
    emit_insn(code, ldp_post(19, 20, 31, 16));
    emit_insn(code, ldp_post(29, 30, 31, 16));
    emit_insn(code, RET);

    offs
}

struct A64Ctx<'a> {
    locals: &'a HashMap<String, usize>,
    signed_locals: &'a HashSet<String>,
    n_params: usize,
    consts: &'a HashMap<&'a str, u64>,
    fn_indices: &'a HashMap<&'a str, usize>,
    code: Vec<u32>,
    rodata: Vec<u8>,
    bl_fixups: Vec<(usize, usize)>,
    rt_bl_fixups: Vec<(usize, usize)>,
    adrp_fixups: Vec<(usize, u32, AdrpTarget)>,
}

impl<'a> A64Ctx<'a> {
    fn local_disp(&self, idx: usize) -> i32 {
        if idx < self.n_params {
            (16 + 16 * (self.n_params - 1 - idx)) as i32
        } else {
            let slot = idx - self.n_params;
            -(((slot + 1) * 16) as i32)
        }
    }

    fn emit_epilogue(&mut self) {
        emit_insn(&mut self.code, 0x9100_03BF); // mov sp, x29
        emit_insn(&mut self.code, 0xA8C1_7BFD); // ldp x29, x30, [sp], #16
        emit_insn(&mut self.code, RET);
    }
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
                emit_insn(&mut ctx.code, 0xB400_0000);
                emit_stmts(then_body, ctx, loop_ctx.as_deref_mut())?;
                if !else_body.is_empty() {
                    let b_end_idx = ctx.code.len();
                    emit_insn(&mut ctx.code, 0x1400_0000);
                    let else_start = ctx.code.len();
                    patch_cbz_reg(&mut ctx.code, cbz_idx, 0, else_start, false);
                    emit_stmts(else_body, ctx, loop_ctx.as_deref_mut())?;
                    let end_idx = ctx.code.len();
                    patch_b(&mut ctx.code, b_end_idx, end_idx, false);
                } else {
                    let end_idx = ctx.code.len();
                    patch_cbz_reg(&mut ctx.code, cbz_idx, 0, end_idx, false);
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
                        patch_cbz_reg(&mut ctx.code, bp, 0, end_idx, false);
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
            Stmt::IndexAssign { base, index, value } => {
                emit_expr(base, ctx)?;
                emit_push_x0(&mut ctx.code);
                emit_expr(index, ctx)?;
                emit_push_x0(&mut ctx.code);
                emit_expr(value, ctx)?;
                emit_push_x0(&mut ctx.code);
                let bl_idx = ctx.code.len();
                emit_insn(&mut ctx.code, 0x9400_0000);
                ctx.rt_bl_fixups.push((bl_idx, 19));
                emit_add_sp(&mut ctx.code, 48);
            }
            Stmt::Match {
                scrutinee,
                enum_name,
                arms,
                ..
            } => {
                if enum_name.is_some() {
                    return Err("arm64 macho backend: enum match not supported yet".into());
                }
                emit_expr(scrutinee, ctx)?;
                emit_push_x0(&mut ctx.code);
                let mut end_patches: Vec<usize> = Vec::new();
                for arm in arms {
                    match &arm.pat {
                        MatchPat::Wildcard => {
                            emit_stmts(&arm.body, ctx, loop_ctx.as_deref_mut())?;
                            let b_end = ctx.code.len();
                            emit_insn(&mut ctx.code, 0x1400_0000);
                            end_patches.push(b_end);
                        }
                        MatchPat::Int(v) => {
                            emit_mov_imm64(&mut ctx.code, 0, *v);
                            emit_insn(&mut ctx.code, ldr_u64(1, 31, 0));
                            emit_insn(&mut ctx.code, cmp_reg(0, 1));
                            let bne_pos = ctx.code.len();
                            emit_insn(&mut ctx.code, 0x5400_0001);
                            emit_stmts(&arm.body, ctx, loop_ctx.as_deref_mut())?;
                            let b_end = ctx.code.len();
                            emit_insn(&mut ctx.code, 0x1400_0000);
                            end_patches.push(b_end);
                            let next_idx = ctx.code.len();
                            patch_bcond(&mut ctx.code, bne_pos, 1, next_idx);
                        }
                        MatchPat::ConstIdent(id) => {
                            let val = *ctx.consts.get(id.as_str()).ok_or_else(|| {
                                format!("arm64 macho backend: unknown const `{id}` in match")
                            })?;
                            emit_mov_imm64(&mut ctx.code, 0, val);
                            emit_insn(&mut ctx.code, ldr_u64(1, 31, 0));
                            emit_insn(&mut ctx.code, cmp_reg(0, 1));
                            let bne_pos = ctx.code.len();
                            emit_insn(&mut ctx.code, 0x5400_0001);
                            emit_stmts(&arm.body, ctx, loop_ctx.as_deref_mut())?;
                            let b_end = ctx.code.len();
                            emit_insn(&mut ctx.code, 0x1400_0000);
                            end_patches.push(b_end);
                            let next_idx = ctx.code.len();
                            patch_bcond(&mut ctx.code, bne_pos, 1, next_idx);
                        }
                        MatchPat::EnumVariant { .. } => {
                            return Err(
                                "arm64 macho backend: enum match not supported yet".into(),
                            );
                        }
                    }
                }
                let end_idx = ctx.code.len();
                for bp in end_patches {
                    patch_b(&mut ctx.code, bp, end_idx, false);
                }
                emit_add_sp(&mut ctx.code, 16);
            }
        }
    }
    Ok(())
}

fn emit_setcc(code: &mut Vec<u32>, cond: u32) {
    emit_insn(code, 0xEB01_001F); // cmp x0, x1
    emit_insn(code, 0x9A9F_07E0 | ((cond ^ 1) << 12)); // cset x0, cond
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
        Expr::StrLit(s) => {
            let str_off = ctx.rodata.len();
            ctx.rodata.extend_from_slice(s);
            let pos = ctx.code.len();
            emit_insn(&mut ctx.code, 0x9000_0000); // adrp x0, str
            emit_insn(&mut ctx.code, 0x9100_0000); // add  x0, x0, #off12
            ctx.adrp_fixups.push((pos, 0, AdrpTarget::Rodata(str_off)));
            emit_mov_imm64(&mut ctx.code, 1, s.len() as u64);
            let bl_idx = ctx.code.len();
            emit_insn(&mut ctx.code, 0x9400_0000); // bl rt_str_lit (id 20)
            ctx.rt_bl_fixups.push((bl_idx, 20));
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
                UnOp::Neg => emit_insn(&mut ctx.code, 0xCB00_03E0),
                UnOp::BitNot => emit_insn(&mut ctx.code, 0xAA20_03E0),
            }
            Ok(())
        }
        Expr::Binary {
            op: BinOp::And,
            lhs,
            rhs,
        } => {
            emit_expr(lhs, ctx)?;
            let cbz_false = ctx.code.len();
            emit_insn(&mut ctx.code, 0xB400_0000); // cbz x0, .end
            emit_expr(rhs, ctx)?;
            emit_insn(&mut ctx.code, 0xF100_001F); // cmp x0, #0
            emit_insn(&mut ctx.code, 0x9A9F_07E0); // cset x0, ne
            let end = ctx.code.len();
            patch_cbz_reg(&mut ctx.code, cbz_false, 0, end, false);
            Ok(())
        }
        Expr::Binary {
            op: BinOp::Or,
            lhs,
            rhs,
        } => {
            emit_expr(lhs, ctx)?;
            let cbnz_true = ctx.code.len();
            emit_insn(&mut ctx.code, 0xB500_0000); // cbnz x0, .true
            emit_expr(rhs, ctx)?;
            let true_lbl = ctx.code.len();
            patch_cbz_reg(&mut ctx.code, cbnz_true, 0, true_lbl, true);
            emit_insn(&mut ctx.code, 0xF100_001F); // cmp x0, #0
            emit_insn(&mut ctx.code, 0x9A9F_07E0); // cset x0, ne
            Ok(())
        }
        Expr::Binary { op, lhs, rhs } => {
            let signed = expr_is_signed(lhs, ctx.signed_locals)
                || expr_is_signed(rhs, ctx.signed_locals);
            emit_expr(lhs, ctx)?;
            emit_push_x0(&mut ctx.code);
            emit_expr(rhs, ctx)?;
            emit_insn(&mut ctx.code, 0xAA00_03E1); // mov x1, x0
            emit_pop_reg(&mut ctx.code, 0);
            match op {
                BinOp::Add => emit_insn(&mut ctx.code, 0x8B01_0000),
                BinOp::Sub => emit_insn(&mut ctx.code, 0xCB01_0000),
                BinOp::Mul => emit_insn(&mut ctx.code, 0x9B01_7C00),
                BinOp::Div => {
                    if signed {
                        emit_insn(&mut ctx.code, 0x9AC1_0C00); // sdiv x0, x0, x1
                    } else {
                        emit_insn(&mut ctx.code, 0x9AC1_0800); // udiv x0, x0, x1
                    }
                }
                BinOp::Mod => {
                    if signed {
                        emit_insn(&mut ctx.code, 0x9AC1_0C02); // sdiv x2, x0, x1
                    } else {
                        emit_insn(&mut ctx.code, 0x9AC1_0802); // udiv x2, x0, x1
                    }
                    emit_insn(&mut ctx.code, 0x9B01_8040); // msub x0, x2, x1, x0
                }
                BinOp::BitAnd => emit_insn(&mut ctx.code, 0x8A01_0000),
                BinOp::BitOr => emit_insn(&mut ctx.code, 0xAA01_0000),
                BinOp::BitXor => emit_insn(&mut ctx.code, 0xCA01_0000),
                BinOp::Shl => emit_insn(&mut ctx.code, 0x9AC1_2000), // lslv
                BinOp::Shr => {
                    if expr_is_signed(lhs, ctx.signed_locals) {
                        emit_insn(&mut ctx.code, 0x9AC1_2800); // asrv
                    } else {
                        emit_insn(&mut ctx.code, 0x9AC1_2400); // lsrv
                    }
                }
                BinOp::Eq => emit_setcc(&mut ctx.code, 0),
                BinOp::Ne => emit_setcc(&mut ctx.code, 1),
                BinOp::Lt => emit_setcc(&mut ctx.code, if signed { 11 } else { 3 }),
                BinOp::Ge => emit_setcc(&mut ctx.code, if signed { 10 } else { 2 }),
                BinOp::Gt => emit_setcc(&mut ctx.code, if signed { 12 } else { 8 }),
                BinOp::Le => emit_setcc(&mut ctx.code, if signed { 13 } else { 9 }),
                BinOp::And | BinOp::Or => unreachable!(),
            }
            Ok(())
        }
        Expr::Call { callee: name, args } => {
            if name == "rt_buf_free" {
                for a in args {
                    emit_expr(a, ctx)?;
                }
                emit_mov_imm64(&mut ctx.code, 0, 0);
                return Ok(());
            }
            if (name == "rt_print" || name == "rt_eprint") && args.len() == 1 {
                if let Expr::StrLit(s) = &args[0] {
                    let fd: u64 = if name == "rt_print" { 1 } else { 2 };
                    let str_off = ctx.rodata.len();
                    ctx.rodata.extend_from_slice(s);
                    emit_mov_imm64(&mut ctx.code, 0, fd);
                    let pos = ctx.code.len();
                    emit_insn(&mut ctx.code, 0x9000_0001); // adrp x1, str
                    emit_insn(&mut ctx.code, 0x9100_0021); // add  x1, x1, #off12
                    ctx.adrp_fixups.push((pos, 1, AdrpTarget::Rodata(str_off)));
                    emit_mov_imm64(&mut ctx.code, 2, s.len() as u64);
                    emit_mov_imm64(&mut ctx.code, 16, 4); // SYS_write
                    emit_insn(&mut ctx.code, svc(0x80));
                    emit_mov_imm64(&mut ctx.code, 0, 0);
                    return Ok(());
                }
            }
            let rt_id = match name.as_str() {
                "rt_argc" => Some(0),
                "rt_argv" => Some(1),
                "rt_exit" => Some(2),
                "rt_print_buf" | "rt_print" => Some(3),
                "rt_buf_new" => Some(4),
                "rt_buf_len" => Some(5),
                "rt_buf_get" => Some(6),
                "rt_buf_push" => Some(7),
                "rt_read_file" => Some(8),
                "rt_write_file" => Some(9),
                "rt_eprint_buf" | "rt_eprint" => Some(10),
                "rt_buf_append" => Some(11),
                "rt_buf_eq" => Some(12),
                "rt_buf_push_u64" => Some(13),
                "rt_buf_slice" => Some(14),
                "rt_arr_new" => Some(15),
                "rt_arr_len" => Some(16),
                "rt_arr_push" => Some(17),
                "rt_arr_get" => Some(18),
                "rt_arr_set" => Some(19),
                _ => None,
            };
            for a in args {
                emit_expr(a, ctx)?;
                emit_push_x0(&mut ctx.code);
            }
            if let Some(id) = rt_id {
                let bl_idx = ctx.code.len();
                emit_insn(&mut ctx.code, 0x9400_0000);
                ctx.rt_bl_fixups.push((bl_idx, id));
            } else {
                let &callee_idx = ctx
                    .fn_indices
                    .get(name.as_str())
                    .ok_or_else(|| format!("arm64 macho backend: unknown function `{name}`"))?;
                let bl_idx = ctx.code.len();
                emit_insn(&mut ctx.code, 0x9400_0000);
                ctx.bl_fixups.push((bl_idx, callee_idx));
            }
            if !args.is_empty() {
                emit_add_sp(&mut ctx.code, (args.len() * 16) as u64);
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

    let needs_rt = module.functions.iter().any(|f| {
        stmts_use_rt(&f.body) || f.tail_expr.as_ref().is_some_and(expr_uses_rt)
    });

    let mut code: Vec<u32> = Vec::new();
    let mut rodata: Vec<u8> = Vec::new();
    let mut bl_fixups: Vec<(usize, usize)> = Vec::new();
    let mut rt_bl_fixups: Vec<(usize, usize)> = Vec::new();
    let mut adrp_fixups: Vec<(usize, u32, AdrpTarget)> = Vec::new();

    // _start: save x0 (argc), x1 (argv) into __DATA+0..+16, bl main, SYS_exit
    let start_adrp = code.len();
    emit_insn(&mut code, 0x9000_0009); // adrp x9, __DATA
    emit_insn(&mut code, 0x9100_0129); // add  x9, x9, #0
    adrp_fixups.push((start_adrp, 9, AdrpTarget::Data(0)));
    emit_insn(&mut code, 0xA900_0520); // stp x0, x1, [x9, #0]
    let start_bl = code.len();
    emit_insn(&mut code, 0x9400_0000);
    bl_fixups.push((start_bl, main_idx));
    emit_mov_imm64(&mut code, 16, 1);
    emit_insn(&mut code, svc(0x80));

    let rt_offs = if needs_rt {
        Some(emit_rt_helpers_a64(&mut code, &mut adrp_fixups))
    } else {
        None
    };

    let mut fn_offsets: Vec<usize> = Vec::with_capacity(module.functions.len());
    for f in &module.functions {
        fn_offsets.push(code.len());

        let mut locals: HashMap<String, usize> = HashMap::new();
        let mut signed_locals: HashSet<String> = HashSet::new();
        for (i, p) in f.params.iter().enumerate() {
            locals.insert(p.name.clone(), i);
            if p.ty == Type::I64 {
                signed_locals.insert(p.name.clone());
            }
        }
        let n_params = f.params.len();
        let mut next_idx = n_params;
        collect_stmt_locals(&f.body, &mut locals, &mut signed_locals, &mut next_idx);
        let extra_locals = next_idx - n_params;

        // stp x29, x30, [sp, #-16]!; mov x29, sp
        emit_insn(&mut code, 0xA9BF_7BFD);
        emit_insn(&mut code, 0x9100_03FD);
        if extra_locals > 0 {
            emit_sub_sp(&mut code, (extra_locals * 16) as u64);
        }

        let mut ctx = A64Ctx {
            locals: &locals,
            signed_locals: &signed_locals,
            n_params,
            consts: &consts,
            fn_indices: &fn_indices,
            code,
            rodata,
            bl_fixups,
            rt_bl_fixups,
            adrp_fixups,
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
        rt_bl_fixups = ctx.rt_bl_fixups;
        adrp_fixups = ctx.adrp_fixups;
    }

    for (pos, callee_idx) in bl_fixups {
        patch_b(&mut code, pos, fn_offsets[callee_idx], true);
    }
    if let Some(offs) = rt_offs {
        for (pos, rt_id) in rt_bl_fixups {
            patch_b(&mut code, pos, offs[rt_id], true);
        }
    }

    let code_bytes = code.len() * 4;
    let payload_size = code_bytes + rodata.len();
    let text_vmsize = (((CODE_OFF + payload_size) + 0x3FFF) & !0x3FFF) as u64;
    let data_vmaddr = VM_BASE + text_vmsize;
    let data_fileoff = text_vmsize;
    let data_filesize = PAGE_SIZE;
    let data_vmsize = PAGE_SIZE;
    let linkedit_vmaddr = data_vmaddr + data_vmsize;
    let linkedit_fileoff = data_fileoff + data_filesize;
    let linkedit_filesize: u64 = 16;
    let linkedit_vmsize = PAGE_SIZE;

    let code_base_va = VM_BASE + CODE_OFF as u64;
    let rodata_base_va = code_base_va + code_bytes as u64;
    for (pos, rd, target) in adrp_fixups {
        let pc_va = code_base_va + (pos as u64) * 4;
        let target_va = match target {
            AdrpTarget::Rodata(off) => rodata_base_va + off as u64,
            AdrpTarget::Data(off) => data_vmaddr + off,
        };
        patch_adrp_add(&mut code, pos, rd, pc_va, target_va);
    }

    let total_file_size = (linkedit_fileoff + linkedit_filesize) as usize;
    let mut out = Vec::with_capacity(total_file_size);

    // mach_header_64 (32 bytes)
    // ncmds = 10, sizeofcmds = 72 + 152 + 152 + 72 + 24 + 80 + 32 + 24 + 56 + 24 = 688
    push_u32(&mut out, 0xFEED_FACF);
    push_u32(&mut out, 0x0100_000C); // CPU_TYPE_ARM64
    push_u32(&mut out, 0);
    push_u32(&mut out, 2); // MH_EXECUTE
    push_u32(&mut out, 10); // ncmds
    push_u32(&mut out, 688); // sizeofcmds
    push_u32(&mut out, 0x0020_0085); // MH_NOUNDEFS | MH_DYLDLINK | MH_TWOLEVEL | MH_PIE
    push_u32(&mut out, 0);

    // 1. __PAGEZERO (72 bytes)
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

    // 2. __TEXT + __text (152 bytes)
    push_u32(&mut out, 0x19);
    push_u32(&mut out, 152);
    push_padded16(&mut out, "__TEXT");
    push_u64(&mut out, VM_BASE);
    push_u64(&mut out, text_vmsize);
    push_u64(&mut out, 0);
    push_u64(&mut out, text_vmsize);
    push_u32(&mut out, 5);
    push_u32(&mut out, 5);
    push_u32(&mut out, 1);
    push_u32(&mut out, 0);

    push_padded16(&mut out, "__text");
    push_padded16(&mut out, "__TEXT");
    push_u64(&mut out, code_base_va);
    push_u64(&mut out, code_bytes as u64);
    push_u32(&mut out, CODE_OFF as u32);
    push_u32(&mut out, 2);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0x8000_0400);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);

    // 3. __DATA + __data (152 bytes)
    push_u32(&mut out, 0x19);
    push_u32(&mut out, 152);
    push_padded16(&mut out, "__DATA");
    push_u64(&mut out, data_vmaddr);
    push_u64(&mut out, data_vmsize);
    push_u64(&mut out, data_fileoff);
    push_u64(&mut out, data_filesize);
    push_u32(&mut out, 3);
    push_u32(&mut out, 3);
    push_u32(&mut out, 1);
    push_u32(&mut out, 0);

    push_padded16(&mut out, "__data");
    push_padded16(&mut out, "__DATA");
    push_u64(&mut out, data_vmaddr);
    push_u64(&mut out, 32);
    push_u32(&mut out, data_fileoff as u32);
    push_u32(&mut out, 3);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);

    // 4. __LINKEDIT (72 bytes)
    push_u32(&mut out, 0x19);
    push_u32(&mut out, 72);
    push_padded16(&mut out, "__LINKEDIT");
    push_u64(&mut out, linkedit_vmaddr);
    push_u64(&mut out, linkedit_vmsize);
    push_u64(&mut out, linkedit_fileoff);
    push_u64(&mut out, linkedit_filesize);
    push_u32(&mut out, 1);
    push_u32(&mut out, 1);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);

    // 5. LC_SYMTAB (24 bytes)
    push_u32(&mut out, 0x02);
    push_u32(&mut out, 24);
    push_u32(&mut out, linkedit_fileoff as u32); // symoff
    push_u32(&mut out, 0); // nsyms
    push_u32(&mut out, linkedit_fileoff as u32); // stroff
    push_u32(&mut out, 4); // strsize (4-byte minimal empty string table in __LINKEDIT)

    // 6. LC_DYSYMTAB (80 bytes)
    push_u32(&mut out, 0x0B);
    push_u32(&mut out, 80);
    for _ in 0..18 {
        push_u32(&mut out, 0);
    }

    // 7. LC_LOAD_DYLINKER (32 bytes)
    push_u32(&mut out, 0x0E);
    push_u32(&mut out, 32);
    push_u32(&mut out, 12);
    let dyld = b"/usr/lib/dyld\0";
    out.extend_from_slice(dyld);
    for _ in 0..(20 - dyld.len()) {
        out.push(0);
    }

    // 8. LC_BUILD_VERSION (24 bytes)
    push_u32(&mut out, 0x32);
    push_u32(&mut out, 24);
    push_u32(&mut out, 1); // PLATFORM_MACOS
    push_u32(&mut out, 0x000D_0000); // macOS 13.0
    push_u32(&mut out, 0x000D_0000); // SDK 13.0
    push_u32(&mut out, 0); // ntools

    // 9. LC_LOAD_DYLIB (56 bytes): "/usr/lib/libSystem.B.dylib\0"
    push_u32(&mut out, 0x0C);
    push_u32(&mut out, 56);
    push_u32(&mut out, 24); // name offset
    push_u32(&mut out, 2); // timestamp
    push_u32(&mut out, 0x0527_0000); // current_version
    push_u32(&mut out, 0x0001_0000); // compatibility_version
    let dylib = b"/usr/lib/libSystem.B.dylib\0";
    out.extend_from_slice(dylib);
    for _ in 0..(32 - dylib.len()) {
        out.push(0);
    }

    // 10. LC_MAIN (24 bytes)
    push_u32(&mut out, 0x8000_0028);
    push_u32(&mut out, 24);
    push_u64(&mut out, CODE_OFF as u64);
    push_u64(&mut out, 0);

    // Pad header region to CODE_OFF (4096) so codesign has room for LC_CODE_SIGNATURE
    while out.len() < CODE_OFF {
        out.push(0);
    }
    for insn in code {
        push_u32(&mut out, insn);
    }
    out.extend_from_slice(&rodata);
    while (out.len() as u64) < text_vmsize {
        out.push(0);
    }
    // __DATA (16KB zero-initialized globals page)
    out.resize((data_fileoff + data_filesize) as usize, 0);
    // __LINKEDIT (16B minimal string table)
    out.resize(total_file_size, 0);

    Ok(out)
}
