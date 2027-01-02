//! Pure-`std` direct Linux `x86_64` ELF64 machine-code emitter for `.rt` modules.
//! Emits standalone, directly executable static Linux `x86_64` ELF64 binaries
//! with zero C compiler (`cc`), zero assembler, zero linker, and zero libc.
//! Supports:
//!   - `const` folding, `let`/`let mut` locals, assignments
//!   - `if`/`else if`/`else`, `while`, `break`, `continue`, `return`
//!   - multi-function recursive calls & all arithmetic/bitwise/comparison/short-circuit logical ops
//!   - signed `i64` right-shift (`sar`) and signed `i64` comparisons/div/mod
//!   - first-class `StrLit` as static 24-byte `RtBuf` headers in `.rodata`
//!   - direct `sys_write` stdout/stderr via `rt_print` / `rt_eprint` (both literal and `RtBuf`)
//!   - full Wave 89–92 syscall/buffer/array runtime (emitted automatically when referenced):
//!     `rt_argc`, `rt_argv`, `rt_exit`, `rt_print_buf`, `rt_eprint_buf`,
//!     `rt_buf_new`, `rt_buf_len`, `rt_buf_get`, `rt_buf_push`, `rt_buf_append`,
//!     `rt_buf_eq`, `rt_buf_push_u64`, `rt_buf_slice`,
//!     `rt_arr_new`, `rt_arr_len`, `rt_arr_push`, `rt_arr_get`, `rt_arr_set`,
//!     `rt_read_file`, `rt_write_file`
//!     backed by a direct Linux `sys_mmap` (syscall 9) bump arena.
//! Capable of compiling `rant/compiler/rantc.rt` itself zero-`cc` into a self-hosting ELF64 binary.

use crate::ast::{BinOp, Expr, MatchPat, Module, Stmt, Type, UnOp};
use std::collections::{HashMap, HashSet};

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
        Expr::Call { callee, args } => {
            if is_rt_builtin(callee) {
                return true;
            }
            if (callee == "rt_print" || callee == "rt_eprint")
                && args.len() == 1
                && !matches!(args[0], Expr::StrLit(_))
            {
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

struct X64Ctx<'a> {
    locals: &'a HashMap<String, usize>,
    signed_locals: &'a HashSet<String>,
    n_params: usize,
    consts: &'a HashMap<&'a str, u64>,
    fn_indices: &'a HashMap<&'a str, usize>,
    code: Vec<u8>,
    rodata: Vec<u8>,
    call_fixups: Vec<(usize, usize)>,
    str_fixups: Vec<(usize, usize)>,
    rodata_ptr_fixups: Vec<(usize, usize)>,
    rt_fixups: Vec<(usize, usize)>,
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

/// Emit `rt_alloc(size)` and all 20 Linux syscall/buffer/array runtime helpers.
/// Global slots at `data_vaddr`:
///   +0: g_argc
///   +8: g_argv
///  +16: g_heap_cur
///  +24: g_heap_end
fn emit_rt_helpers(
    code: &mut Vec<u8>,
    data_fixups: &mut Vec<(usize, u64)>,
) -> [usize; 20] {
    let mut offsets = [0usize; 20];
    // Helper index mapping:
    //  0: rt_argc
    //  1: rt_argv(i)
    //  2: rt_exit(code)
    //  3: rt_print_buf(h)
    //  4: rt_buf_new()
    //  5: rt_buf_len(h)
    //  6: rt_buf_get(h, idx)
    //  7: rt_buf_push(h, b)
    //  8: rt_read_file(path_buf)
    //  9: rt_write_file(path_buf, data_buf)
    // 10: rt_eprint_buf(h)
    // 11: rt_buf_append(dst, src)
    // 12: rt_buf_eq(a, b)
    // 13: rt_buf_push_u64(h, val)
    // 14: rt_buf_slice(h, start, len)
    // 15: rt_arr_new()
    // 16: rt_arr_len(h)
    // 17: rt_arr_push(h, v)
    // 18: rt_arr_get(h, idx)
    // 19: rt_arr_set(h, idx, v)

    // Internal helper: rt_alloc(size in rdi) -> rax
    // Handles arbitrary sizes > 4 MiB via rsi = max(0x400000, (rdi + 4095) & !4095).
    let rt_alloc_off = code.len();
    code.extend_from_slice(&[0x49, 0xBA]); // movabs r10, g_heap_cur
    data_fixups.push((code.len(), 16));
    push_u64_le(code, 0);
    code.extend_from_slice(&[0x49, 0x8B, 0x02]); // mov rax, [r10]
    code.extend_from_slice(&[0x4D, 0x8B, 0x5A, 0x08]); // mov r11, [r10 + 8]
    code.extend_from_slice(&[0x48, 0x89, 0xC2]); // mov rdx, rax
    code.extend_from_slice(&[0x48, 0x01, 0xFA]); // add rdx, rdi
    code.extend_from_slice(&[0x72, 0x05]); // jc .do_mmap (skip cmp+jae on wrap)
    code.extend_from_slice(&[0x49, 0x39, 0xD3]); // cmp r11, rdx
    code.push(0x73); // jae .ok (skip mmap)
    let j_ok = code.len();
    code.push(0);
    // Save rdi, r10
    code.extend_from_slice(&[0x57, 0x41, 0x52]);
    // rsi = max(0x400000, (rdi + 4095) & !4095)
    code.extend_from_slice(&[0x48, 0x8D, 0xB7, 0xFF, 0x0F, 0x00, 0x00]); // lea rsi, [rdi + 0xfff]
    code.extend_from_slice(&[0x48, 0x81, 0xE6, 0x00, 0xF0, 0xFF, 0xFF]); // and rsi, -0x1000
    code.extend_from_slice(&[0xB8, 0x00, 0x00, 0x40, 0x00]); // mov eax, 0x400000
    code.extend_from_slice(&[0x48, 0x39, 0xC6]); // cmp rsi, rax
    code.extend_from_slice(&[0x48, 0x0F, 0x42, 0xF0]); // cmovb rsi, rax
    // sys_mmap(NULL, rsi, PROT_RW=3, MAP_PRIV|MAP_ANON=0x22, -1, 0)
    code.extend_from_slice(&[0xB8, 0x09, 0x00, 0x00, 0x00]); // mov eax, 9
    code.extend_from_slice(&[0x31, 0xFF]); // xor edi, edi
    code.extend_from_slice(&[0xBA, 0x03, 0x00, 0x00, 0x00]); // mov edx, 3
    code.extend_from_slice(&[0x41, 0xBA, 0x22, 0x00, 0x00, 0x00]); // mov r10d, 0x22
    code.extend_from_slice(&[0x49, 0xC7, 0xC0, 0xFF, 0xFF, 0xFF, 0xFF]); // mov r8, -1
    code.extend_from_slice(&[0x45, 0x31, 0xC9]); // xor r9d, r9d
    code.extend_from_slice(&[0x0F, 0x05]); // syscall
    // Fail-closed OOM check: if rax >= -4095 (errno), sys_exit(137)
    code.extend_from_slice(&[0x48, 0x3D, 0x01, 0xF0, 0xFF, 0xFF]); // cmp rax, -4095
    code.extend_from_slice(&[0x72, 0x0C]); // jb +12 (.mmap_ok)
    code.extend_from_slice(&[0xB8, 0x3C, 0x00, 0x00, 0x00]); // mov eax, 60 (sys_exit)
    code.extend_from_slice(&[0xBF, 0x89, 0x00, 0x00, 0x00]); // mov edi, 137
    code.extend_from_slice(&[0x0F, 0x05]); // syscall
    code.extend_from_slice(&[0x41, 0x5A, 0x5F]); // pop r10; pop rdi
    code.extend_from_slice(&[0x49, 0x89, 0x02]); // mov [r10], rax
    code.extend_from_slice(&[0x48, 0x8D, 0x14, 0x30]); // lea rdx, [rax + rsi]
    code.extend_from_slice(&[0x49, 0x89, 0x52, 0x08]); // mov [r10 + 8], rdx
    code.extend_from_slice(&[0x48, 0x8D, 0x14, 0x38]); // lea rdx, [rax + rdi]
    // .ok:
    let ok_pos = code.len();
    patch_jcc8(code, j_ok, ok_pos);
    code.extend_from_slice(&[0x49, 0x89, 0x12]); // mov [r10], rdx
    code.push(0xC3); // ret

    // 0: rt_argc() -> rax
    offsets[0] = code.len();
    code.extend_from_slice(&[0x48, 0xB8]); // movabs rax, g_argc
    data_fixups.push((code.len(), 0));
    push_u64_le(code, 0);
    code.extend_from_slice(&[0x48, 0x8B, 0x00]); // mov rax, [rax]
    code.push(0xC3);

    // 2: rt_exit(code)
    offsets[2] = code.len();
    code.extend_from_slice(&[0x48, 0x8B, 0x7C, 0x24, 0x08]); // mov rdi, [rsp + 8]
    code.extend_from_slice(&[0xB8, 0x3C, 0x00, 0x00, 0x00]); // mov eax, 60
    code.extend_from_slice(&[0x0F, 0x05]); // syscall

    // 3: rt_print_buf(h) -> 0 (null-safe sys_write fd=1)
    offsets[3] = code.len();
    code.extend_from_slice(&[
        0x48, 0x8B, 0x4C, 0x24, 0x08, // mov rcx, [rsp+0x8]
        0x48, 0x85, 0xC9,             // test rcx, rcx
        0x74, 0x13,                   // je .done
        0x48, 0x8B, 0x31,             // mov rsi, [rcx]
        0x48, 0x8B, 0x51, 0x08,       // mov rdx, [rcx+0x8]
        0xB8, 0x01, 0x00, 0x00, 0x00, // mov eax, 1 (sys_write)
        0xBF, 0x01, 0x00, 0x00, 0x00, // mov edi, 1 (stdout)
        0x0F, 0x05,                   // syscall
        0x31, 0xC0,                   // xor eax, eax
        0xC3,                         // ret
    ]);

    // 4: rt_buf_new() -> rax (header: { ptr, len=0, cap=256 })
    offsets[4] = code.len();
    code.extend_from_slice(&[0xBF, 0x20, 0x01, 0x00, 0x00]); // mov edi, 288 (32 header + 256 data)
    code.push(0xE8);
    let c_alloc = code.len();
    push_i32_le(code, (rt_alloc_off as isize - (c_alloc as isize + 4)) as i32);
    code.extend_from_slice(&[0x48, 0x8D, 0x48, 0x20]); // lea rcx, [rax + 32]
    code.extend_from_slice(&[0x48, 0x89, 0x08]); // mov [rax], rcx (ptr)
    code.extend_from_slice(&[0x48, 0xC7, 0x40, 0x08, 0x00, 0x00, 0x00, 0x00]); // len = 0
    code.extend_from_slice(&[0x48, 0xC7, 0x40, 0x10, 0x00, 0x01, 0x00, 0x00]); // cap = 256
    code.push(0xC3);

    // 5: rt_buf_len(h) -> rax (null-safe)
    offsets[5] = code.len();
    code.extend_from_slice(&[
        0x48, 0x8B, 0x44, 0x24, 0x08, // mov rax, [rsp+0x8]
        0x48, 0x85, 0xC0,             // test rax, rax
        0x74, 0x04,                   // je .done
        0x48, 0x8B, 0x40, 0x08,       // mov rax, [rax+0x8]
        0xC3,                         // ret
    ]);

    // 6: rt_buf_get(h, idx) -> rax (null-safe & OOB-safe)
    offsets[6] = code.len();
    code.extend_from_slice(&[
        0x48, 0x8B, 0x44, 0x24, 0x10, // mov rax, [rsp+0x10] (h)
        0x48, 0x85, 0xC0,             // test rax, rax
        0x74, 0x13,                   // je .zero
        0x48, 0x8B, 0x4C, 0x24, 0x08, // mov rcx, [rsp+0x8] (idx)
        0x48, 0x3B, 0x48, 0x08,       // cmp rcx, [rax+0x8] (len)
        0x73, 0x08,                   // jae .zero
        0x48, 0x8B, 0x00,             // mov rax, [rax] (ptr)
        0x0F, 0xB6, 0x04, 0x08,       // movzx eax, byte [rax+rcx]
        0xC3,                         // ret
        0x31, 0xC0,                   // xor eax, eax
        0xC3,                         // ret
    ]);

    // 7: rt_buf_push(h, b) -> 0 (null-safe, cap==0 safe)
    offsets[7] = code.len();
    code.extend_from_slice(&[0x48, 0x8B, 0x44, 0x24, 0x10]); // mov rax, [rsp + 16] (h)
    code.extend_from_slice(&[0x48, 0x85, 0xC0]); // test rax, rax
    code.push(0x74); // jz .bp_done
    let j_bp_null = code.len();
    code.push(0);
    code.extend_from_slice(&[0x48, 0x8B, 0x48, 0x08]); // mov rcx, [rax + 8] (len)
    code.extend_from_slice(&[0x48, 0x8B, 0x50, 0x10]); // mov rdx, [rax + 16] (cap)
    code.extend_from_slice(&[0x48, 0x39, 0xD1]); // cmp rcx, rdx
    code.push(0x72); // jb .has_cap
    let j_cap = code.len();
    code.push(0);
    // If cap == 0, set rdx = 128 so doubling gives 256
    code.extend_from_slice(&[0x48, 0x85, 0xD2]); // test rdx, rdx
    code.extend_from_slice(&[0x75, 0x05]); // jne +5
    code.extend_from_slice(&[0xBA, 0x80, 0x00, 0x00, 0x00]); // mov edx, 128
    // Grow: new_cap = cap * 2; alloc(new_cap)
    code.extend_from_slice(&[0x50, 0x51, 0x52]); // push rax, rcx, rdx
    code.extend_from_slice(&[0x48, 0x8D, 0x3C, 0x12]); // lea rdi, [rdx + rdx]
    code.push(0xE8);
    let c_grow = code.len();
    push_i32_le(code, (rt_alloc_off as isize - (c_grow as isize + 4)) as i32);
    code.extend_from_slice(&[0x49, 0x89, 0xC0]); // mov r8, rax (new_ptr)
    code.extend_from_slice(&[0x5A, 0x59, 0x58]); // pop rdx, rcx, rax
    code.extend_from_slice(&[0x48, 0x8B, 0x30]); // mov rsi, [rax] (old_ptr)
    code.extend_from_slice(&[0x48, 0x01, 0xD2]); // add rdx, rdx (new_cap)
    code.extend_from_slice(&[0x4C, 0x89, 0x00]); // mov [rax], r8
    code.extend_from_slice(&[0x48, 0x89, 0x50, 0x10]); // mov [rax + 16], rdx
    // Copy rcx bytes from rsi to r8
    code.extend_from_slice(&[0x48, 0x85, 0xC9]); // test rcx, rcx
    code.push(0x74); // jz .has_cap
    let j_empty = code.len();
    code.push(0);
    code.extend_from_slice(&[0x4C, 0x89, 0xC7]); // mov rdi, r8
    code.extend_from_slice(&[0x51]); // push rcx
    code.extend_from_slice(&[0xF3, 0xA4]); // rep movsb
    code.extend_from_slice(&[0x59]); // pop rcx
    let has_cap_pos = code.len();
    patch_jcc8(code, j_cap, has_cap_pos);
    patch_jcc8(code, j_empty, has_cap_pos);
    code.extend_from_slice(&[0x48, 0x8B, 0x10]); // mov rdx, [rax] (ptr)
    code.extend_from_slice(&[0x44, 0x8A, 0x4C, 0x24, 0x08]); // mov r9b, [rsp + 8] (b)
    code.extend_from_slice(&[0x44, 0x88, 0x0C, 0x0A]); // mov [rdx + rcx], r9b
    code.extend_from_slice(&[0x48, 0xFF, 0xC1]); // inc rcx
    code.extend_from_slice(&[0x48, 0x89, 0x48, 0x08]); // mov [rax + 8], rcx
    let bp_done = code.len();
    patch_jcc8(code, j_bp_null, bp_done);
    code.extend_from_slice(&[0x48, 0x31, 0xC0, 0xC3]);

    // 1: rt_argv(i) -> RtBuf copy of argv[i] (preserves rbx, r12)
    offsets[1] = code.len();
    code.extend_from_slice(&[0x48, 0x8B, 0x4C, 0x24, 0x08]); // mov rcx, [rsp + 8] (i)
    code.extend_from_slice(&[0x53, 0x41, 0x54]); // push rbx; push r12
    code.extend_from_slice(&[0x48, 0xB8]); // movabs rax, g_argv
    data_fixups.push((code.len(), 8));
    push_u64_le(code, 0);
    code.extend_from_slice(&[0x48, 0x8B, 0x00]); // mov rax, [rax]
    code.extend_from_slice(&[0x48, 0x8B, 0x1C, 0xC8]); // mov rbx, [rax + rcx*8] (cstr)
    code.push(0xE8);
    let c_bn1 = code.len();
    push_i32_le(code, (offsets[4] as isize - (c_bn1 as isize + 4)) as i32);
    code.extend_from_slice(&[0x49, 0x89, 0xC4]); // mov r12, rax (buf)
    let argv_loop = code.len();
    code.extend_from_slice(&[0x0F, 0xB6, 0x03]); // movzx eax, byte [rbx]
    code.extend_from_slice(&[0x84, 0xC0]); // test al, al
    code.push(0x74); // jz .done
    let j_argv_done = code.len();
    code.push(0);
    code.extend_from_slice(&[0x41, 0x54, 0x50]); // push r12; push rax
    code.push(0xE8);
    let c_bp1 = code.len();
    push_i32_le(code, (offsets[7] as isize - (c_bp1 as isize + 4)) as i32);
    code.extend_from_slice(&[0x48, 0x83, 0xC4, 0x10]); // add rsp, 16
    code.extend_from_slice(&[0x48, 0xFF, 0xC3]); // inc rbx
    code.push(0xEB); // jmp loop
    code.push((argv_loop as isize - (code.len() as isize + 1)) as u8);
    let argv_done = code.len();
    patch_jcc8(code, j_argv_done, argv_done);
    code.extend_from_slice(&[0x4C, 0x89, 0xE0, 0x41, 0x5C, 0x5B, 0xC3]); // mov rax, r12; pop r12; pop rbx; ret

    // 8: rt_read_file(path_buf) -> RtBuf (or 0 on open failure)
    // Preserves r12–r15 below stack buffers; clamps path len <= 1023.
    offsets[8] = code.len();
    code.extend_from_slice(&[0x55, 0x48, 0x89, 0xE5]); // push rbp; mov rbp, rsp
    code.extend_from_slice(&[0x48, 0x81, 0xEC, 0x10, 0x10, 0x00, 0x00]); // sub rsp, 4112 (0x1010)
    code.extend_from_slice(&[0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57]); // push r12..r15 (rsp = rbp - 0x1030)
    // Copy path_buf to [rbp - 1024] + NUL (reject NULL or len > 1023)
    code.extend_from_slice(&[0x48, 0x8B, 0x45, 0x10]); // mov rax, [rbp + 16] (path_buf)
    code.extend_from_slice(&[0x48, 0x85, 0xC0]); // test rax, rax
    code.push(0x74); // jz .rf_fail
    let j_rf_null = code.len();
    code.push(0);
    code.extend_from_slice(&[0x48, 0x8B, 0x30]); // mov rsi, [rax] (ptr)
    code.extend_from_slice(&[0x48, 0x8B, 0x48, 0x08]); // mov rcx, [rax + 8] (len)
    code.extend_from_slice(&[0x48, 0x81, 0xF9, 0xFF, 0x03, 0x00, 0x00]); // cmp rcx, 1023
    code.push(0x77); // ja .rf_fail
    let j_rf_long = code.len();
    code.push(0);
    code.extend_from_slice(&[0x48, 0x8D, 0xBD, 0x00, 0xFC, 0xFF, 0xFF]); // lea rdi, [rbp - 1024]
    code.extend_from_slice(&[0xF3, 0xA4]); // rep movsb
    code.extend_from_slice(&[0xC6, 0x07, 0x00]); // mov byte [rdi], 0
    // sys_open([rbp-1024], O_RDONLY=0, 0)
    code.extend_from_slice(&[0xB8, 0x02, 0x00, 0x00, 0x00]); // eax = 2
    code.extend_from_slice(&[0x48, 0x8D, 0xBD, 0x00, 0xFC, 0xFF, 0xFF]); // rdi = path
    code.extend_from_slice(&[0x31, 0xF6, 0x31, 0xD2]); // esi = 0, edx = 0
    code.extend_from_slice(&[0x0F, 0x05]); // syscall
    code.extend_from_slice(&[0x48, 0x85, 0xC0]); // test rax, rax
    code.push(0x79); // jns .opened
    let j_rd_opened = code.len();
    code.push(0);
    let rf_fail_pos = code.len();
    patch_jcc8(code, j_rf_null, rf_fail_pos);
    patch_jcc8(code, j_rf_long, rf_fail_pos);
    // Open/path failed: return 0 with callee-saved restore
    code.extend_from_slice(&[
        0x48, 0x31, 0xC0,                         // xor rax, rax
        0x48, 0x8D, 0xA5, 0xD0, 0xEF, 0xFF, 0xFF, // lea rsp, [rbp - 0x1030]
        0x41, 0x5F, 0x41, 0x5E, 0x41, 0x5D, 0x41, 0x5C, // pop r15..r12
        0x48, 0x89, 0xEC, 0x5D, 0xC3,             // mov rsp, rbp; pop rbp; ret
    ]);
    let rd_opened_pos = code.len();
    patch_jcc8(code, j_rd_opened, rd_opened_pos);
    // .opened: save fd in r13
    code.extend_from_slice(&[0x49, 0x89, 0xC5]); // mov r13, rax
    code.push(0xE8);
    let c_bn2 = code.len();
    push_i32_le(code, (offsets[4] as isize - (c_bn2 as isize + 4)) as i32);
    code.extend_from_slice(&[0x49, 0x89, 0xC4]); // mov r12, rax (out_buf)
    // Read loop using [rbp - 4096], chunk 3072
    let rd_loop = code.len();
    code.extend_from_slice(&[0x31, 0xC0]); // eax = 0 (sys_read)
    code.extend_from_slice(&[0x4C, 0x89, 0xEF]); // rdi = fd
    code.extend_from_slice(&[0x48, 0x8D, 0xB5, 0x00, 0xF0, 0xFF, 0xFF]); // rsi = [rbp-4096]
    code.extend_from_slice(&[0xBA, 0x00, 0x0C, 0x00, 0x00]); // edx = 3072
    code.extend_from_slice(&[0x0F, 0x05]); // syscall
    code.extend_from_slice(&[0x48, 0x85, 0xC0]); // test rax, rax
    code.push(0x7E); // jle .rd_done
    let j_rd_done = code.len();
    code.push(0);
    code.extend_from_slice(&[0x49, 0x89, 0xC6]); // mov r14, rax (n)
    code.extend_from_slice(&[0x45, 0x31, 0xFF]); // xor r15d, r15d (k)
    let rd_copy = code.len();
    code.extend_from_slice(&[0x4D, 0x39, 0xF7]); // cmp r15, r14
    code.push(0x73); // jae .rd_loop
    let j_rd_next = code.len();
    code.push(0);
    code.extend_from_slice(&[0x42, 0x0F, 0xB6, 0x84, 0x3D, 0x00, 0xF0, 0xFF, 0xFF]); // movzx eax, [rbp+r15-4096]
    code.extend_from_slice(&[0x41, 0x54, 0x50]); // push r12; push rax
    code.push(0xE8);
    let c_bp2 = code.len();
    push_i32_le(code, (offsets[7] as isize - (c_bp2 as isize + 4)) as i32);
    code.extend_from_slice(&[0x48, 0x83, 0xC4, 0x10]); // add rsp, 16
    code.extend_from_slice(&[0x49, 0xFF, 0xC7]); // inc r15
    code.push(0xEB);
    code.push((rd_copy as isize - (code.len() as isize + 1)) as u8);
    let rd_next_pos = code.len();
    patch_jcc8(code, j_rd_next, rd_next_pos);
    code.push(0xEB);
    code.push((rd_loop as isize - (code.len() as isize + 1)) as u8);
    let rd_done = code.len();
    patch_jcc8(code, j_rd_done, rd_done);
    // sys_close(fd)
    code.extend_from_slice(&[0xB8, 0x03, 0x00, 0x00, 0x00]); // eax = 3
    code.extend_from_slice(&[0x4C, 0x89, 0xEF]); // rdi = fd
    code.extend_from_slice(&[0x0F, 0x05]);
    code.extend_from_slice(&[
        0x4C, 0x89, 0xE0,                         // mov rax, r12
        0x48, 0x8D, 0xA5, 0xD0, 0xEF, 0xFF, 0xFF, // lea rsp, [rbp - 0x1030]
        0x41, 0x5F, 0x41, 0x5E, 0x41, 0x5D, 0x41, 0x5C, // pop r15..r12
        0x48, 0x89, 0xEC, 0x5D, 0xC3,             // mov rsp, rbp; pop rbp; ret
    ]);

    // 9: rt_write_file(path_buf, data_buf) -> 1 or 0
    // Preserves r12–r15 below path buffer; clamps path len <= 1023.
    offsets[9] = code.len();
    code.extend_from_slice(&[0x55, 0x48, 0x89, 0xE5]);
    code.extend_from_slice(&[0x48, 0x81, 0xEC, 0x00, 0x04, 0x00, 0x00]); // sub rsp, 1024 (0x400)
    code.extend_from_slice(&[0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57]); // push r12..r15 (rsp = rbp - 0x420)
    // path_buf at [rbp + 24], data_buf at [rbp + 16] (reject NULL or len > 1023 before open)
    code.extend_from_slice(&[0x48, 0x8B, 0x45, 0x10]); // data_buf
    code.extend_from_slice(&[0x48, 0x85, 0xC0]); // test rax, rax
    code.push(0x74); // jz .wf_fail
    let j_wf_dnull = code.len();
    code.push(0);
    code.extend_from_slice(&[0x48, 0x8B, 0x45, 0x18]); // path_buf
    code.extend_from_slice(&[0x48, 0x85, 0xC0]); // test rax, rax
    code.push(0x74); // jz .wf_fail
    let j_wf_pnull = code.len();
    code.push(0);
    code.extend_from_slice(&[0x48, 0x8B, 0x30]); // ptr
    code.extend_from_slice(&[0x48, 0x8B, 0x48, 0x08]); // len
    code.extend_from_slice(&[0x48, 0x81, 0xF9, 0xFF, 0x03, 0x00, 0x00]); // cmp rcx, 1023
    code.push(0x77); // ja .wf_fail
    let j_wf_long = code.len();
    code.push(0);
    code.extend_from_slice(&[0x48, 0x8D, 0xBD, 0x00, 0xFC, 0xFF, 0xFF]); // [rbp-1024]
    code.extend_from_slice(&[0xF3, 0xA4]);
    code.extend_from_slice(&[0xC6, 0x07, 0x00]);
    // sys_open(path, O_WRONLY|O_CREAT|O_TRUNC=0x241, 0644=0x1A4)
    code.extend_from_slice(&[0xB8, 0x02, 0x00, 0x00, 0x00]);
    code.extend_from_slice(&[0x48, 0x8D, 0xBD, 0x00, 0xFC, 0xFF, 0xFF]);
    code.extend_from_slice(&[0xBE, 0x41, 0x02, 0x00, 0x00]);
    code.extend_from_slice(&[0xBA, 0xA4, 0x01, 0x00, 0x00]);
    code.extend_from_slice(&[0x0F, 0x05]);
    code.extend_from_slice(&[0x48, 0x85, 0xC0]);
    code.push(0x79); // jns .w_open
    let j_wr_open = code.len();
    code.push(0);
    let wf_fail_pos = code.len();
    patch_jcc8(code, j_wf_dnull, wf_fail_pos);
    patch_jcc8(code, j_wf_pnull, wf_fail_pos);
    patch_jcc8(code, j_wf_long, wf_fail_pos);
    code.extend_from_slice(&[
        0x48, 0x31, 0xC0,                         // xor rax, rax
        0x48, 0x8D, 0xA5, 0xE0, 0xFB, 0xFF, 0xFF, // lea rsp, [rbp - 0x420]
        0x41, 0x5F, 0x41, 0x5E, 0x41, 0x5D, 0x41, 0x5C, // pop r15..r12
        0x48, 0x89, 0xEC, 0x5D, 0xC3,             // mov rsp, rbp; pop rbp; ret
    ]);
    let wr_open_pos = code.len();
    patch_jcc8(code, j_wr_open, wr_open_pos);
    // .w_open:
    code.extend_from_slice(&[0x49, 0x89, 0xC5]); // r13 = fd
    code.extend_from_slice(&[0x48, 0x8B, 0x45, 0x10]); // data_buf
    code.extend_from_slice(&[0x48, 0x8B, 0x30]); // rsi = ptr
    code.extend_from_slice(&[0x48, 0x8B, 0x50, 0x08]); // rdx = len
    code.extend_from_slice(&[0xB8, 0x01, 0x00, 0x00, 0x00]); // sys_write
    code.extend_from_slice(&[0x4C, 0x89, 0xEF]); // rdi = fd
    code.extend_from_slice(&[0x0F, 0x05]);
    code.extend_from_slice(&[0xB8, 0x03, 0x00, 0x00, 0x00]); // sys_close
    code.extend_from_slice(&[0x4C, 0x89, 0xEF]);
    code.extend_from_slice(&[0x0F, 0x05]);
    code.extend_from_slice(&[
        0xB8, 0x01, 0x00, 0x00, 0x00,             // mov eax, 1
        0x48, 0x8D, 0xA5, 0xE0, 0xFB, 0xFF, 0xFF, // lea rsp, [rbp - 0x420]
        0x41, 0x5F, 0x41, 0x5E, 0x41, 0x5D, 0x41, 0x5C, // pop r15..r12
        0x48, 0x89, 0xEC, 0x5D, 0xC3,             // mov rsp, rbp; pop rbp; ret
    ]);

    // 10: rt_eprint_buf(h) -> 0 (null-safe sys_write fd=2)
    offsets[10] = code.len();
    code.extend_from_slice(&[
        0x48, 0x8B, 0x4C, 0x24, 0x08, // mov rcx, [rsp+0x8]
        0x48, 0x85, 0xC9,             // test rcx, rcx
        0x74, 0x13,                   // je .done
        0x48, 0x8B, 0x31,             // mov rsi, [rcx]
        0x48, 0x8B, 0x51, 0x08,       // mov rdx, [rcx+0x8]
        0xB8, 0x01, 0x00, 0x00, 0x00, // mov eax, 1 (sys_write)
        0xBF, 0x02, 0x00, 0x00, 0x00, // mov edi, 2 (stderr)
        0x0F, 0x05,                   // syscall
        0x31, 0xC0,                   // xor eax, eax
        0xC3,                         // ret
    ]);

    // 11: rt_buf_append(dst, src) -> 0
    offsets[11] = code.len();
    code.extend_from_slice(&[
        0x48, 0x8B, 0x44, 0x24, 0x10, // mov rax, [rsp+0x10]    (dst)
        0x4C, 0x8B, 0x4C, 0x24, 0x08, // mov r9,  [rsp+0x8]     (src)
        0x48, 0x85, 0xC0,             // test rax, rax
        0x74, 0x76,                   // je .done
        0x4D, 0x85, 0xC9,             // test r9, r9
        0x74, 0x71,                   // je .done
        0x49, 0x8B, 0x49, 0x08,       // mov rcx, [r9+0x8]      (src_len)
        0x48, 0x85, 0xC9,             // test rcx, rcx
        0x74, 0x68,                   // je .done
        0x4C, 0x8B, 0x40, 0x08,       // mov r8,  [rax+0x8]     (dst_len)
        0x48, 0x8B, 0x50, 0x10,       // mov rdx, [rax+0x10]    (dst_cap)
        0x4D, 0x8D, 0x14, 0x08,       // lea r10, [r8+rcx]      (needed)
        0x49, 0x39, 0xD2,             // cmp r10, rdx
        0x76, 0x45,                   // jbe .copy
        0x48, 0x85, 0xD2,             // test rdx, rdx
        0x75, 0x05,                   // jne .grow_loop
        0xBA, 0x00, 0x01, 0x00, 0x00, // mov edx, 0x100
        // .grow_loop:
        0x4C, 0x39, 0xD2,             // cmp rdx, r10
        0x73, 0x05,                   // jae .do_alloc
        0x48, 0x01, 0xD2,             // add rdx, rdx
        0xEB, 0xF6,                   // jmp .grow_loop
        // .do_alloc:
        0x50, 0x41, 0x51, 0x51, 0x41, 0x50, 0x52, // push rax, r9, rcx, r8, rdx
        0x48, 0x89, 0xD7,             // mov rdi, rdx
        0xE8,                         // call rt_alloc
    ]);
    let c_append_alloc = code.len();
    push_i32_le(code, (rt_alloc_off as isize - (c_append_alloc as isize + 4)) as i32);
    code.extend_from_slice(&[
        0x49, 0x89, 0xC3,             // mov r11, rax           (new_ptr)
        0x5A, 0x41, 0x58, 0x59, 0x41, 0x59, 0x58, // pop rdx, r8, rcx, r9, rax
        0x49, 0x89, 0xCA,             // mov r10, rcx           (save src_len)
        0x48, 0x8B, 0x30,             // mov rsi, [rax]         (old_ptr)
        0x4C, 0x89, 0xDF,             // mov rdi, r11           (new_ptr)
        0x4C, 0x89, 0xC1,             // mov rcx, r8            (dst_len)
        0xF3, 0xA4,                   // rep movsb
        0x4C, 0x89, 0x18,             // mov [rax], r11         (dst.ptr = new_ptr)
        0x48, 0x89, 0x50, 0x10,       // mov [rax+0x10], rdx    (dst.cap = new_cap)
        0x4C, 0x89, 0xD1,             // mov rcx, r10           (restore src_len)
        // .copy:
        0x48, 0x8B, 0x38,             // mov rdi, [rax]         (dst.ptr)
        0x4C, 0x01, 0xC7,             // add rdi, r8            (dst.ptr + dst_len)
        0x49, 0x8B, 0x31,             // mov rsi, [r9]          (src.ptr)
        0x49, 0x01, 0xC8,             // add r8, rcx            (new_len)
        0xF3, 0xA4,                   // rep movsb              (src_len bytes)
        0x4C, 0x89, 0x40, 0x08,       // mov [rax+0x8], r8      (dst.len = new_len)
        // .done:
        0x31, 0xC0,                   // xor eax, eax
        0xC3,                         // ret
    ]);

    // 12: rt_buf_eq(a, b) -> 1 or 0
    offsets[12] = code.len();
    code.extend_from_slice(&[
        0x48, 0x8B, 0x44, 0x24, 0x10, // mov rax, [rsp+0x10]
        0x48, 0x8B, 0x4C, 0x24, 0x08, // mov rcx, [rsp+0x8]
        0x48, 0x39, 0xC8,             // cmp rax, rcx
        0x74, 0x26,                   // je .eq
        0x48, 0x85, 0xC0,             // test rax, rax
        0x74, 0x27,                   // je .ne
        0x48, 0x85, 0xC9,             // test rcx, rcx
        0x74, 0x22,                   // je .ne
        0x48, 0x8B, 0x50, 0x08,       // mov rdx, [rax+0x8]
        0x48, 0x3B, 0x51, 0x08,       // cmp rdx, [rcx+0x8]
        0x75, 0x18,                   // jne .ne
        0x48, 0x85, 0xD2,             // test rdx, rdx
        0x74, 0x0D,                   // je .eq
        0x48, 0x8B, 0x30,             // mov rsi, [rax]
        0x48, 0x8B, 0x39,             // mov rdi, [rcx]
        0x48, 0x89, 0xD1,             // mov rcx, rdx
        0xF3, 0xA6,                   // repe cmpsb
        0x75, 0x06,                   // jne .ne
        0xB8, 0x01, 0x00, 0x00, 0x00, // mov eax, 1
        0xC3,                         // ret
        0x31, 0xC0,                   // xor eax, eax
        0xC3,                         // ret
    ]);

    // 13: rt_buf_push_u64(h, val) -> 0
    offsets[13] = code.len();
    code.extend_from_slice(&[
        0x53, 0x41, 0x54, 0x41, 0x55, // push rbx; push r12; push r13
        0x48, 0x83, 0xEC, 0x20,       // sub rsp, 0x20
        0x4C, 0x8B, 0x64, 0x24, 0x48, // mov r12, [rsp+0x48]    (h)
        0x4D, 0x85, 0xE4,             // test r12, r12
        0x74, 0x3D,                   // je .done
        0x48, 0x8B, 0x44, 0x24, 0x40, // mov rax, [rsp+0x40]    (val)
        0x48, 0x8D, 0x5C, 0x24, 0x20, // lea rbx, [rsp+0x20]
        0x49, 0x89, 0xDD,             // mov r13, rbx
        0xB9, 0x0A, 0x00, 0x00, 0x00, // mov ecx, 10
        0x31, 0xD2,                   // xor edx, edx
        0x48, 0xF7, 0xF1,             // div rcx
        0x80, 0xC2, 0x30,             // add dl, '0'
        0x48, 0xFF, 0xCB,             // dec rbx
        0x88, 0x13,                   // mov [rbx], dl
        0x48, 0x85, 0xC0,             // test rax, rax
        0x75, 0xEE,                   // jne .div_loop
        0x4C, 0x39, 0xEB,             // cmp rbx, r13
        0x73, 0x14,                   // jae .done
        0x0F, 0xB6, 0x03,             // movzx eax, byte [rbx]
        0x41, 0x54, 0x50,             // push r12; push rax
        0xE8,                         // call rt_buf_push
    ]);
    let c_pu64_bp = code.len();
    push_i32_le(code, (offsets[7] as isize - (c_pu64_bp as isize + 4)) as i32);
    code.extend_from_slice(&[
        0x48, 0x83, 0xC4, 0x10,       // add rsp, 0x10
        0x48, 0xFF, 0xC3,             // inc rbx
        0xEB, 0xE7,                   // jmp .push_loop
        0x48, 0x83, 0xC4, 0x20,       // add rsp, 0x20
        0x41, 0x5D, 0x41, 0x5C, 0x5B, // pop r13; pop r12; pop rbx
        0x31, 0xC0,                   // xor eax, eax
        0xC3,                         // ret
    ]);

    // 14: rt_buf_slice(h, start, len) -> RtBuf or 0
    offsets[14] = code.len();
    code.extend_from_slice(&[
        0x53, 0x41, 0x54, 0x41, 0x55, // push rbx; push r12; push r13
        0x4C, 0x8B, 0x64, 0x24, 0x30, // mov r12, [rsp+0x30]    (h)
        0x4D, 0x85, 0xE4,             // test r12, r12
        0x74, 0x54,                   // je .ret_zero
        0x48, 0x8B, 0x5C, 0x24, 0x28, // mov rbx, [rsp+0x28]    (start)
        0x4C, 0x8B, 0x6C, 0x24, 0x20, // mov r13, [rsp+0x20]    (len)
        0xE8,                         // call rt_buf_new
    ]);
    let c_slice_bn = code.len();
    push_i32_le(code, (offsets[4] as isize - (c_slice_bn as isize + 4)) as i32);
    code.extend_from_slice(&[
        0x4D, 0x8B, 0x44, 0x24, 0x08, // mov r8, [r12+0x8]
        0x4C, 0x39, 0xC3,             // cmp rbx, r8
        0x73, 0x35,                   // jae .done
        0x49, 0x29, 0xD8,             // sub r8, rbx
        0x4D, 0x39, 0xC5,             // cmp r13, r8
        0x76, 0x03,                   // jbe .len_ok
        0x4D, 0x89, 0xC5,             // mov r13, r8
        0x4D, 0x85, 0xED,             // test r13, r13
        0x74, 0x25,                   // je .done
        0x4D, 0x8B, 0x24, 0x24,       // mov r12, [r12]
        0x49, 0x01, 0xDC,             // add r12, rbx
        0x48, 0x89, 0xC3,             // mov rbx, rax
        0x41, 0x0F, 0xB6, 0x04, 0x24, // movzx eax, byte [r12]
        0x53, 0x50,                   // push rbx; push rax
        0xE8,                         // call rt_buf_push
    ]);
    let c_slice_bp = code.len();
    push_i32_le(code, (offsets[7] as isize - (c_slice_bp as isize + 4)) as i32);
    code.extend_from_slice(&[
        0x48, 0x83, 0xC4, 0x10,       // add rsp, 0x10
        0x49, 0xFF, 0xC4,             // inc r12
        0x49, 0xFF, 0xCD,             // dec r13
        0x75, 0xE8,                   // jne .copy_loop
        0x48, 0x89, 0xD8,             // mov rax, rbx
        0x41, 0x5D, 0x41, 0x5C, 0x5B, // pop r13; pop r12; pop rbx
        0xC3,                         // ret
        0x31, 0xC0,                   // xor eax, eax
        0x41, 0x5D, 0x41, 0x5C, 0x5B, // pop r13; pop r12; pop rbx
        0xC3,                         // ret
    ]);

    // 15: rt_arr_new() -> rax ({ ptr=base+32, len=0, cap=64 })
    offsets[15] = code.len();
    code.extend_from_slice(&[
        0xBF, 0x20, 0x02, 0x00, 0x00, // mov edi, 544 (32 + 64*8)
        0xE8,                         // call rt_alloc
    ]);
    let c_arr_alloc = code.len();
    push_i32_le(code, (rt_alloc_off as isize - (c_arr_alloc as isize + 4)) as i32);
    code.extend_from_slice(&[
        0x48, 0x8D, 0x48, 0x20,                         // lea rcx, [rax+0x20]
        0x48, 0x89, 0x08,                               // mov [rax], rcx
        0x48, 0xC7, 0x40, 0x08, 0x00, 0x00, 0x00, 0x00, // len = 0
        0x48, 0xC7, 0x40, 0x10, 0x40, 0x00, 0x00, 0x00, // cap = 64
        0xC3,                                           // ret
    ]);

    // 16: rt_arr_len(h) -> rax
    offsets[16] = code.len();
    code.extend_from_slice(&[
        0x48, 0x8B, 0x44, 0x24, 0x08, // mov rax, [rsp+0x8]
        0x48, 0x85, 0xC0,             // test rax, rax
        0x74, 0x04,                   // je .done
        0x48, 0x8B, 0x40, 0x08,       // mov rax, [rax+0x8]
        0xC3,                         // ret
    ]);

    // 17: rt_arr_push(h, v) -> 0
    offsets[17] = code.len();
    code.extend_from_slice(&[
        0x48, 0x8B, 0x44, 0x24, 0x10, // mov rax, [rsp+0x10]
        0x48, 0x85, 0xC0,             // test rax, rax
        0x74, 0x5D,                   // je .done
        0x48, 0x8B, 0x48, 0x08,       // mov rcx, [rax+0x8]
        0x48, 0x8B, 0x50, 0x10,       // mov rdx, [rax+0x10]
        0x48, 0x39, 0xD1,             // cmp rcx, rdx
        0x72, 0x3D,                   // jb .has_cap
        0x48, 0x85, 0xD2,             // test rdx, rdx
        0x75, 0x05,                   // jne .do_dbl
        0xBA, 0x20, 0x00, 0x00, 0x00, // mov edx, 32
        0x48, 0x01, 0xD2,             // add rdx, rdx
        0x50, 0x51, 0x52,             // push rax; push rcx; push rdx
        0x48, 0x8D, 0x3C, 0xD5, 0x00, 0x00, 0x00, 0x00, // lea rdi, [rdx*8]
        0xE8,                         // call rt_alloc
    ]);
    let c_arr_grow = code.len();
    push_i32_le(code, (rt_alloc_off as isize - (c_arr_grow as isize + 4)) as i32);
    code.extend_from_slice(&[
        0x49, 0x89, 0xC0,             // mov r8, rax
        0x5A, 0x59, 0x58,             // pop rdx; pop rcx; pop rax
        0x48, 0x8B, 0x30,             // mov rsi, [rax]
        0x4C, 0x89, 0x00,             // mov [rax], r8
        0x48, 0x89, 0x50, 0x10,       // mov [rax+0x10], rdx
        0x48, 0x85, 0xC9,             // test rcx, rcx
        0x74, 0x0B,                   // je .has_cap
        0x4C, 0x89, 0xC7,             // mov rdi, r8
        0x51,                         // push rcx
        0x48, 0xC1, 0xE1, 0x03,       // shl rcx, 3
        0xF3, 0xA4,                   // rep movsb
        0x59,                         // pop rcx
        0x48, 0x8B, 0x10,             // mov rdx, [rax]
        0x4C, 0x8B, 0x4C, 0x24, 0x08, // mov r9, [rsp+0x8]
        0x4C, 0x89, 0x0C, 0xCA,       // mov [rdx+rcx*8], r9
        0x48, 0xFF, 0xC1,             // inc rcx
        0x48, 0x89, 0x48, 0x08,       // mov [rax+0x8], rcx
        0x31, 0xC0,                   // xor eax, eax
        0xC3,                         // ret
    ]);

    // 18: rt_arr_get(h, idx) -> rax
    offsets[18] = code.len();
    code.extend_from_slice(&[
        0x48, 0x8B, 0x44, 0x24, 0x10, // mov rax, [rsp+0x10]
        0x48, 0x85, 0xC0,             // test rax, rax
        0x74, 0x13,                   // je .zero
        0x48, 0x8B, 0x4C, 0x24, 0x08, // mov rcx, [rsp+0x8]
        0x48, 0x3B, 0x48, 0x08,       // cmp rcx, [rax+0x8]
        0x73, 0x08,                   // jae .zero
        0x48, 0x8B, 0x00,             // mov rax, [rax]
        0x48, 0x8B, 0x04, 0xC8,       // mov rax, [rax+rcx*8]
        0xC3,                         // ret
        0x31, 0xC0,                   // xor eax, eax
        0xC3,                         // ret
    ]);

    // 19: rt_arr_set(h, idx, v) -> 0
    offsets[19] = code.len();
    code.extend_from_slice(&[
        0x48, 0x8B, 0x44, 0x24, 0x18, // mov rax, [rsp+0x18]
        0x48, 0x85, 0xC0,             // test rax, rax
        0x74, 0x17,                   // je .done
        0x48, 0x8B, 0x4C, 0x24, 0x10, // mov rcx, [rsp+0x10]
        0x48, 0x3B, 0x48, 0x08,       // cmp rcx, [rax+0x8]
        0x73, 0x0C,                   // jae .done
        0x48, 0x8B, 0x10,             // mov rdx, [rax]
        0x4C, 0x8B, 0x44, 0x24, 0x08, // mov r8,  [rsp+0x8]
        0x4C, 0x89, 0x04, 0xCA,       // mov [rdx+rcx*8], r8
        0x31, 0xC0,                   // xor eax, eax
        0xC3,                         // ret
    ]);

    offsets
}

fn patch_jcc8(code: &mut [u8], imm_pos: usize, target: usize) {
    let rel = target as isize - (imm_pos as isize + 1);
    code[imm_pos] = rel as i8 as u8;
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

    let needs_rt = module.functions.iter().any(|f| {
        stmts_use_rt(&f.body) || f.tail_expr.as_ref().is_some_and(expr_uses_rt)
    });

    let mut code: Vec<u8> = Vec::new();
    let mut rodata: Vec<u8> = Vec::new();
    let mut call_fixups: Vec<(usize, usize)> = Vec::new();
    let mut str_fixups: Vec<(usize, usize)> = Vec::new();
    let mut rodata_ptr_fixups: Vec<(usize, usize)> = Vec::new();
    let mut rt_fixups: Vec<(usize, usize)> = Vec::new();
    let mut data_fixups: Vec<(usize, u64)> = Vec::new();

    // _start stub:
    if needs_rt {
        // Save argc = [rsp], argv = rsp + 8
        code.extend_from_slice(&[0x48, 0x8B, 0x04, 0x24]); // mov rax, [rsp]
        code.extend_from_slice(&[0x48, 0xB9]); // movabs rcx, g_argc
        data_fixups.push((code.len(), 0));
        push_u64_le(&mut code, 0);
        code.extend_from_slice(&[0x48, 0x89, 0x01]); // mov [rcx], rax
        code.extend_from_slice(&[0x48, 0x8D, 0x44, 0x24, 0x08]); // lea rax, [rsp + 8]
        code.extend_from_slice(&[0x48, 0x89, 0x41, 0x08]); // mov [rcx + 8], rax
    }
    code.push(0xE8);
    let start_call_pos = code.len();
    push_i32_le(&mut code, 0);
    call_fixups.push((start_call_pos, main_idx));
    code.extend_from_slice(&[0x48, 0x89, 0xC7]);
    code.push(0xB8);
    push_u32_le(&mut code, 60);
    code.extend_from_slice(&[0x0F, 0x05]);

    let rt_offsets = if needs_rt {
        Some(emit_rt_helpers(&mut code, &mut data_fixups))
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

        // Prologue: push rbp; mov rbp, rsp; [sub rsp, 8 * extra_locals]
        code.extend_from_slice(&[0x55, 0x48, 0x89, 0xE5]);
        if extra_locals > 0 {
            code.extend_from_slice(&[0x48, 0x81, 0xEC]);
            push_u32_le(&mut code, (extra_locals * 8) as u32);
        }

        let mut ctx = X64Ctx {
            locals: &locals,
            signed_locals: &signed_locals,
            n_params,
            consts: &consts,
            fn_indices: &fn_indices,
            code,
            rodata,
            call_fixups,
            str_fixups,
            rodata_ptr_fixups,
            rt_fixups,
        };

        emit_stmts(&f.body, &mut ctx, None)?;
        if let Some(tail) = &f.tail_expr {
            emit_expr(tail, &mut ctx)?;
        } else {
            ctx.code.extend_from_slice(&[0x48, 0x31, 0xC0]);
        }
        ctx.emit_epilogue();

        code = ctx.code;
        rodata = ctx.rodata;
        call_fixups = ctx.call_fixups;
        str_fixups = ctx.str_fixups;
        rodata_ptr_fixups = ctx.rodata_ptr_fixups;
        rt_fixups = ctx.rt_fixups;
    }

    // Patch all call rel32 targets
    for (patch_pos, callee_idx) in call_fixups {
        let target = fn_offsets[callee_idx] as isize;
        let next_ip = (patch_pos + 4) as isize;
        patch_i32_le(&mut code, patch_pos, (target - next_ip) as i32);
    }

    // Patch all rt helper call targets
    if let Some(offs) = rt_offsets {
        for (patch_pos, rt_id) in rt_fixups {
            let target = offs[rt_id] as isize;
            let next_ip = (patch_pos + 4) as isize;
            patch_i32_le(&mut code, patch_pos, (target - next_ip) as i32);
        }
    }

    // Patch all string literal vaddrs and static RtBuf header ptr fields
    let rodata_vaddr = BASE_VADDR + HDR_SIZE + (code.len() as u64);
    for (patch_pos, str_off) in str_fixups {
        patch_u64_le(&mut code, patch_pos, rodata_vaddr + (str_off as u64));
    }
    for (hdr_ptr_off, bytes_off) in rodata_ptr_fixups {
        patch_u64_le(&mut rodata, hdr_ptr_off, rodata_vaddr + (bytes_off as u64));
    }

    // Reserve 32 bytes for writable runtime globals right after rodata if needs_rt
    let globals_size: u64 = if needs_rt { 32 } else { 0 };
    let data_vaddr = rodata_vaddr + (rodata.len() as u64);
    for (patch_pos, off) in data_fixups {
        patch_u64_le(&mut code, patch_pos, data_vaddr + off);
    }

    let total_size = HDR_SIZE + (code.len() as u64) + (rodata.len() as u64) + globals_size;
    let entry_vaddr = BASE_VADDR + HDR_SIZE;
    let p_flags: u32 = if needs_rt { 7 } else { 5 }; // RWX when globals present, RX otherwise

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

    // Program Header (56 bytes): PT_LOAD
    push_u32_le(&mut out, 1);
    push_u32_le(&mut out, p_flags);
    push_u64_le(&mut out, 0);
    push_u64_le(&mut out, BASE_VADDR);
    push_u64_le(&mut out, BASE_VADDR);
    push_u64_le(&mut out, total_size);
    push_u64_le(&mut out, total_size);
    push_u64_le(&mut out, 0x1000);

    out.extend_from_slice(&code);
    out.extend_from_slice(&rodata);
    if needs_rt {
        out.extend_from_slice(&[0u8; 32]);
    }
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
                ctx.code.extend_from_slice(&[0x48, 0x85, 0xC0, 0x0F, 0x84]);
                let jz_pos = ctx.code.len();
                push_i32_le(&mut ctx.code, 0);

                emit_stmts(then_body, ctx, loop_ctx.as_deref_mut())?;
                if !else_body.is_empty() {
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
                ctx.code.extend_from_slice(&[0x48, 0x85, 0xC0, 0x0F, 0x84]);
                let jz_pos = ctx.code.len();
                push_i32_le(&mut ctx.code, 0);

                let mut inner = LoopCtx {
                    start_pos,
                    break_patches: vec![jz_pos],
                };
                emit_stmts(body, ctx, Some(&mut inner))?;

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
            Stmt::IndexAssign { base, index, value } => {
                emit_expr(base, ctx)?;
                ctx.code.push(0x50);
                emit_expr(index, ctx)?;
                ctx.code.push(0x50);
                emit_expr(value, ctx)?;
                ctx.code.push(0x50);
                ctx.code.push(0xE8);
                let cp = ctx.code.len();
                push_i32_le(&mut ctx.code, 0);
                ctx.rt_fixups.push((cp, 19));
                ctx.code.extend_from_slice(&[0x48, 0x81, 0xC4]);
                push_u32_le(&mut ctx.code, 24);
            }
            Stmt::Match {
                scrutinee,
                enum_name,
                arms,
                ..
            } => {
                if enum_name.is_some() {
                    return Err("x86_64 elf64 backend: enum match not supported yet".into());
                }
                emit_expr(scrutinee, ctx)?;
                ctx.code.push(0x50); // push rax (scrutinee at [rsp])
                let mut end_patches: Vec<usize> = Vec::new();
                for arm in arms {
                    match &arm.pat {
                        MatchPat::Wildcard => {
                            emit_stmts(&arm.body, ctx, loop_ctx.as_deref_mut())?;
                            ctx.code.push(0xE9);
                            let jmp_end = ctx.code.len();
                            push_i32_le(&mut ctx.code, 0);
                            end_patches.push(jmp_end);
                        }
                        MatchPat::Int(v) => {
                            ctx.code.extend_from_slice(&[0x48, 0xB8]);
                            push_u64_le(&mut ctx.code, *v);
                            ctx.code.extend_from_slice(&[0x48, 0x3B, 0x04, 0x24]);
                            ctx.code.extend_from_slice(&[0x0F, 0x85]);
                            let jne_pos = ctx.code.len();
                            push_i32_le(&mut ctx.code, 0);
                            emit_stmts(&arm.body, ctx, loop_ctx.as_deref_mut())?;
                            ctx.code.push(0xE9);
                            let jmp_end = ctx.code.len();
                            push_i32_le(&mut ctx.code, 0);
                            end_patches.push(jmp_end);
                            let next_pos = ctx.code.len() as isize;
                            patch_i32_le(
                                &mut ctx.code,
                                jne_pos,
                                (next_pos - (jne_pos as isize + 4)) as i32,
                            );
                        }
                        MatchPat::ConstIdent(id) => {
                            let val = *ctx.consts.get(id.as_str()).ok_or_else(|| {
                                format!("x86_64 elf64 backend: unknown const `{id}` in match")
                            })?;
                            ctx.code.extend_from_slice(&[0x48, 0xB8]);
                            push_u64_le(&mut ctx.code, val);
                            ctx.code.extend_from_slice(&[0x48, 0x3B, 0x04, 0x24]);
                            ctx.code.extend_from_slice(&[0x0F, 0x85]);
                            let jne_pos = ctx.code.len();
                            push_i32_le(&mut ctx.code, 0);
                            emit_stmts(&arm.body, ctx, loop_ctx.as_deref_mut())?;
                            ctx.code.push(0xE9);
                            let jmp_end = ctx.code.len();
                            push_i32_le(&mut ctx.code, 0);
                            end_patches.push(jmp_end);
                            let next_pos = ctx.code.len() as isize;
                            patch_i32_le(
                                &mut ctx.code,
                                jne_pos,
                                (next_pos - (jne_pos as isize + 4)) as i32,
                            );
                        }
                        MatchPat::EnumVariant { .. } => {
                            return Err(
                                "x86_64 elf64 backend: enum match not supported yet".into(),
                            );
                        }
                    }
                }
                let end_pos = ctx.code.len() as isize;
                for ep in end_patches {
                    patch_i32_le(&mut ctx.code, ep, (end_pos - (ep as isize + 4)) as i32);
                }
                ctx.code.extend_from_slice(&[0x48, 0x83, 0xC4, 0x08]);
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
        Expr::StrLit(s) => {
            // Static 24-byte RtBuf header { ptr, len, cap } in .rodata
            while ctx.rodata.len() % 8 != 0 {
                ctx.rodata.push(0);
            }
            let hdr_off = ctx.rodata.len();
            push_u64_le(&mut ctx.rodata, 0);
            push_u64_le(&mut ctx.rodata, s.len() as u64);
            push_u64_le(&mut ctx.rodata, s.len() as u64);
            let bytes_off = ctx.rodata.len();
            ctx.rodata.extend_from_slice(s);
            ctx.rodata_ptr_fixups.push((hdr_off, bytes_off));

            ctx.code.extend_from_slice(&[0x48, 0xB8]); // movabs rax, hdr_vaddr
            let patch_pos = ctx.code.len();
            push_u64_le(&mut ctx.code, 0);
            ctx.str_fixups.push((patch_pos, hdr_off));
            Ok(())
        }
        Expr::Var(name) => {
            if let Some(&idx) = ctx.locals.get(name) {
                let disp = ctx.local_disp(idx);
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
                    ctx.code
                        .extend_from_slice(&[0x48, 0x85, 0xC0, 0x0F, 0x94, 0xC0, 0x48, 0x0F, 0xB6, 0xC0]);
                }
                UnOp::Neg => {
                    ctx.code.extend_from_slice(&[0x48, 0xF7, 0xD8]);
                }
                UnOp::BitNot => {
                    ctx.code.extend_from_slice(&[0x48, 0xF7, 0xD0]);
                }
            }
            Ok(())
        }
        Expr::Binary {
            op: BinOp::And,
            lhs,
            rhs,
        } => {
            emit_expr(lhs, ctx)?;
            ctx.code.extend_from_slice(&[0x48, 0x85, 0xC0, 0x0F, 0x84]); // test rax, rax; jz .end
            let jz_pos = ctx.code.len();
            push_i32_le(&mut ctx.code, 0);
            emit_expr(rhs, ctx)?;
            ctx.code
                .extend_from_slice(&[0x48, 0x85, 0xC0, 0x0F, 0x95, 0xC0, 0x48, 0x0F, 0xB6, 0xC0]);
            let end_pos = ctx.code.len() as isize;
            patch_i32_le(&mut ctx.code, jz_pos, (end_pos - (jz_pos as isize + 4)) as i32);
            Ok(())
        }
        Expr::Binary {
            op: BinOp::Or,
            lhs,
            rhs,
        } => {
            emit_expr(lhs, ctx)?;
            ctx.code.extend_from_slice(&[0x48, 0x85, 0xC0, 0x0F, 0x85]); // test rax, rax; jnz .true
            let jnz_pos = ctx.code.len();
            push_i32_le(&mut ctx.code, 0);
            emit_expr(rhs, ctx)?;
            ctx.code.extend_from_slice(&[
                0x48, 0x85, 0xC0, 0x0F, 0x95, 0xC0, 0x48, 0x0F, 0xB6, 0xC0, 0xE9,
            ]);
            let jmp_pos = ctx.code.len();
            push_i32_le(&mut ctx.code, 0);
            let true_pos = ctx.code.len() as isize;
            patch_i32_le(&mut ctx.code, jnz_pos, (true_pos - (jnz_pos as isize + 4)) as i32);
            ctx.code.extend_from_slice(&[0xB8, 0x01, 0x00, 0x00, 0x00]); // mov eax, 1
            let end_pos = ctx.code.len() as isize;
            patch_i32_le(&mut ctx.code, jmp_pos, (end_pos - (jmp_pos as isize + 4)) as i32);
            Ok(())
        }
        Expr::Binary { op, lhs, rhs } => {
            let signed = expr_is_signed(lhs, ctx.signed_locals)
                || expr_is_signed(rhs, ctx.signed_locals);
            emit_expr(lhs, ctx)?;
            ctx.code.push(0x50);
            emit_expr(rhs, ctx)?;
            ctx.code.extend_from_slice(&[0x48, 0x89, 0xC1, 0x58]);
            match op {
                BinOp::Add => ctx.code.extend_from_slice(&[0x48, 0x01, 0xC8]),
                BinOp::Sub => ctx.code.extend_from_slice(&[0x48, 0x29, 0xC8]),
                BinOp::Mul => ctx.code.extend_from_slice(&[0x48, 0x0F, 0xAF, 0xC1]),
                BinOp::Div => {
                    if signed {
                        ctx.code.extend_from_slice(&[0x48, 0x99, 0x48, 0xF7, 0xF9]); // cqo; idiv rcx
                    } else {
                        ctx.code.extend_from_slice(&[0x31, 0xD2, 0x48, 0xF7, 0xF1]); // xor edx, edx; div rcx
                    }
                }
                BinOp::Mod => {
                    if signed {
                        ctx.code
                            .extend_from_slice(&[0x48, 0x99, 0x48, 0xF7, 0xF9, 0x48, 0x89, 0xD0]);
                    } else {
                        ctx.code
                            .extend_from_slice(&[0x31, 0xD2, 0x48, 0xF7, 0xF1, 0x48, 0x89, 0xD0]);
                    }
                }
                BinOp::BitAnd => ctx.code.extend_from_slice(&[0x48, 0x21, 0xC8]),
                BinOp::BitOr => ctx.code.extend_from_slice(&[0x48, 0x09, 0xC8]),
                BinOp::BitXor => ctx.code.extend_from_slice(&[0x48, 0x31, 0xC8]),
                BinOp::Shl => ctx.code.extend_from_slice(&[0x48, 0xD3, 0xE0]),
                BinOp::Shr => {
                    if expr_is_signed(lhs, ctx.signed_locals) {
                        ctx.code.extend_from_slice(&[0x48, 0xD3, 0xF8]); // sar rax, cl
                    } else {
                        ctx.code.extend_from_slice(&[0x48, 0xD3, 0xE8]); // shr rax, cl
                    }
                }
                BinOp::Eq => ctx.code.extend_from_slice(&[
                    0x48, 0x39, 0xC8, 0x0F, 0x94, 0xC0, 0x48, 0x0F, 0xB6, 0xC0,
                ]),
                BinOp::Ne => ctx.code.extend_from_slice(&[
                    0x48, 0x39, 0xC8, 0x0F, 0x95, 0xC0, 0x48, 0x0F, 0xB6, 0xC0,
                ]),
                BinOp::Lt => {
                    let setcc = if signed { 0x9C } else { 0x92 };
                    ctx.code.extend_from_slice(&[
                        0x48, 0x39, 0xC8, 0x0F, setcc, 0xC0, 0x48, 0x0F, 0xB6, 0xC0,
                    ]);
                }
                BinOp::Gt => {
                    let setcc = if signed { 0x9F } else { 0x97 };
                    ctx.code.extend_from_slice(&[
                        0x48, 0x39, 0xC8, 0x0F, setcc, 0xC0, 0x48, 0x0F, 0xB6, 0xC0,
                    ]);
                }
                BinOp::Le => {
                    let setcc = if signed { 0x9E } else { 0x96 };
                    ctx.code.extend_from_slice(&[
                        0x48, 0x39, 0xC8, 0x0F, setcc, 0xC0, 0x48, 0x0F, 0xB6, 0xC0,
                    ]);
                }
                BinOp::Ge => {
                    let setcc = if signed { 0x9D } else { 0x93 };
                    ctx.code.extend_from_slice(&[
                        0x48, 0x39, 0xC8, 0x0F, setcc, 0xC0, 0x48, 0x0F, 0xB6, 0xC0,
                    ]);
                }
                BinOp::And | BinOp::Or => unreachable!(),
            }
            Ok(())
        }
        Expr::Call { callee: name, args } => {
            if name == "rt_buf_free" {
                for a in args {
                    emit_expr(a, ctx)?;
                }
                ctx.code.extend_from_slice(&[0x48, 0x31, 0xC0]); // xor rax, rax
                return Ok(());
            }
            if (name == "rt_print" || name == "rt_eprint") && args.len() == 1 {
                if let Expr::StrLit(s) = &args[0] {
                    let fd: u32 = if name == "rt_print" { 1 } else { 2 };
                    let str_off = ctx.rodata.len();
                    ctx.rodata.extend_from_slice(s);
                    let str_len = s.len() as u32;
                    ctx.code.push(0xB8);
                    push_u32_le(&mut ctx.code, 1);
                    ctx.code.push(0xBF);
                    push_u32_le(&mut ctx.code, fd);
                    ctx.code.extend_from_slice(&[0x48, 0xBE]);
                    let str_patch_pos = ctx.code.len();
                    push_u64_le(&mut ctx.code, 0);
                    ctx.str_fixups.push((str_patch_pos, str_off));
                    ctx.code.push(0xBA);
                    push_u32_le(&mut ctx.code, str_len);
                    ctx.code.extend_from_slice(&[0x0F, 0x05, 0x48, 0x31, 0xC0]);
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
                ctx.code.push(0x50);
            }
            if let Some(id) = rt_id {
                ctx.code.push(0xE8);
                let call_pos = ctx.code.len();
                push_i32_le(&mut ctx.code, 0);
                ctx.rt_fixups.push((call_pos, id));
            } else {
                let &callee_idx = ctx
                    .fn_indices
                    .get(name.as_str())
                    .ok_or_else(|| format!("x86_64 elf64 backend: unknown function `{name}`"))?;
                ctx.code.push(0xE8);
                let call_pos = ctx.code.len();
                push_i32_le(&mut ctx.code, 0);
                ctx.call_fixups.push((call_pos, callee_idx));
            }
            if !args.is_empty() {
                ctx.code.extend_from_slice(&[0x48, 0x81, 0xC4]);
                push_u32_le(&mut ctx.code, (args.len() * 8) as u32);
            }
            Ok(())
        }
        Expr::Cast { expr: inner, .. } => emit_expr(inner, ctx),
        _ => Err("x86_64 elf64 backend: unsupported expression".into()),
    }
}
