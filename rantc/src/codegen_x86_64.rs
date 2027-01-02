//! Pure-`std` direct Linux `x86_64` ELF64 machine-code emitter for `.rt` modules.
//! Emits standalone, directly executable static Linux `x86_64` ELF64 binaries
//! with zero C compiler (`cc`), zero assembler, zero linker, and zero libc.
//! Supports:
//!   - `const` folding, `let`/`let mut` locals, assignments
//!   - `if`/`else if`/`else`, `while`, `break`, `continue`, `return`
//!   - multi-function recursive calls & all arithmetic/bitwise/comparison/logical ops
//!   - direct `sys_write` stdout/stderr via `rt_print("...")` / `rt_eprint("...")`
//!   - Wave 89 syscall/buffer runtime (emitted automatically when referenced):
//!     `rt_argc`, `rt_argv`, `rt_exit`, `rt_print_buf`, `rt_buf_new`, `rt_buf_len`,
//!     `rt_buf_get`, `rt_buf_push`, `rt_read_file`, `rt_write_file`
//!     backed by a direct Linux `sys_mmap` (syscall 9) bump arena.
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

fn is_rt_builtin(name: &str) -> bool {
    matches!(
        name,
        "rt_argc"
            | "rt_argv"
            | "rt_exit"
            | "rt_print_buf"
            | "rt_buf_new"
            | "rt_buf_len"
            | "rt_buf_get"
            | "rt_buf_push"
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
            _ => {}
        }
    }
    false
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

/// Emit `rt_alloc(size)` using a 4 MiB Linux `sys_mmap` bump arena.
/// Global slots at `data_vaddr`:
///   +0: g_argc
///   +8: g_argv
///  +16: g_heap_cur
///  +24: g_heap_end
fn emit_rt_helpers(
    code: &mut Vec<u8>,
    data_fixups: &mut Vec<(usize, u64)>,
) -> [usize; 10] {
    let mut offsets = [0usize; 10];
    // Helper index mapping:
    // 0: rt_argc
    // 1: rt_argv(i)
    // 2: rt_exit(code)
    // 3: rt_print_buf(h)
    // 4: rt_buf_new()
    // 5: rt_buf_len(h)
    // 6: rt_buf_get(h, idx)
    // 7: rt_buf_push(h, b)
    // 8: rt_read_file(path_buf)
    // 9: rt_write_file(path_buf, data_buf)

    // Internal helper: rt_alloc(size in rdi) -> rax
    let rt_alloc_off = code.len();
    code.extend_from_slice(&[0x49, 0xBA]); // movabs r10, g_heap_cur
    data_fixups.push((code.len(), 16));
    push_u64_le(code, 0);
    code.extend_from_slice(&[0x49, 0x8B, 0x02]); // mov rax, [r10]
    code.extend_from_slice(&[0x4D, 0x8B, 0x5A, 0x08]); // mov r11, [r10 + 8]
    code.extend_from_slice(&[0x48, 0x8D, 0x14, 0x38]); // lea rdx, [rax + rdi]
    code.extend_from_slice(&[0x49, 0x39, 0xD3]); // cmp r11, rdx
    code.push(0x73); // jae .ok (skip mmap)
    let j_ok = code.len();
    code.push(0);
    // Save rdi, r10
    code.extend_from_slice(&[0x57, 0x41, 0x52]);
    // sys_mmap(NULL, 4*1024*1024, PROT_RW=3, MAP_PRIV|MAP_ANON=0x22, -1, 0)
    code.extend_from_slice(&[0xB8, 0x09, 0x00, 0x00, 0x00]); // mov eax, 9
    code.extend_from_slice(&[0x31, 0xFF]); // xor edi, edi
    code.extend_from_slice(&[0xBE, 0x00, 0x00, 0x40, 0x00]); // mov esi, 0x400000 (4 MiB)
    code.extend_from_slice(&[0xBA, 0x03, 0x00, 0x00, 0x00]); // mov edx, 3
    code.extend_from_slice(&[0x41, 0xBA, 0x22, 0x00, 0x00, 0x00]); // mov r10d, 0x22
    code.extend_from_slice(&[0x49, 0xC7, 0xC0, 0xFF, 0xFF, 0xFF, 0xFF]); // mov r8, -1
    code.extend_from_slice(&[0x45, 0x31, 0xC9]); // xor r9d, r9d
    code.extend_from_slice(&[0x0F, 0x05]); // syscall
    code.extend_from_slice(&[0x41, 0x5A, 0x5F]); // pop r10; pop rdi
    code.extend_from_slice(&[0x49, 0x89, 0x02]); // mov [r10], rax
    code.extend_from_slice(&[0x48, 0x8D, 0x90, 0x00, 0x00, 0x40, 0x00]); // lea rdx, [rax + 0x400000]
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

    // 3: rt_print_buf(h) -> 0
    offsets[3] = code.len();
    code.extend_from_slice(&[0x48, 0x8B, 0x4C, 0x24, 0x08]); // mov rcx, [rsp + 8]
    code.extend_from_slice(&[0x48, 0x8B, 0x31]); // mov rsi, [rcx] (ptr)
    code.extend_from_slice(&[0x48, 0x8B, 0x51, 0x08]); // mov rdx, [rcx + 8] (len)
    code.extend_from_slice(&[0xB8, 0x01, 0x00, 0x00, 0x00]); // mov eax, 1 (sys_write)
    code.extend_from_slice(&[0xBF, 0x01, 0x00, 0x00, 0x00]); // mov edi, 1 (stdout)
    code.extend_from_slice(&[0x0F, 0x05]); // syscall
    code.extend_from_slice(&[0x48, 0x31, 0xC0, 0xC3]); // xor rax, rax; ret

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

    // 5: rt_buf_len(h) -> rax
    offsets[5] = code.len();
    code.extend_from_slice(&[0x48, 0x8B, 0x44, 0x24, 0x08]); // mov rax, [rsp + 8]
    code.extend_from_slice(&[0x48, 0x8B, 0x40, 0x08]); // mov rax, [rax + 8]
    code.push(0xC3);

    // 6: rt_buf_get(h, idx) -> rax (push h; push idx -> h at [rsp+16], idx at [rsp+8])
    offsets[6] = code.len();
    code.extend_from_slice(&[0x48, 0x8B, 0x44, 0x24, 0x10]); // mov rax, [rsp + 16] (h)
    code.extend_from_slice(&[0x48, 0x8B, 0x4C, 0x24, 0x08]); // mov rcx, [rsp + 8] (idx)
    code.extend_from_slice(&[0x48, 0x8B, 0x00]); // mov rax, [rax] (ptr)
    code.extend_from_slice(&[0x0F, 0xB6, 0x04, 0x08]); // movzx eax, byte [rax + rcx]
    code.push(0xC3);

    // 7: rt_buf_push(h, b) -> 0 (h at [rsp+16], b at [rsp+8])
    offsets[7] = code.len();
    code.extend_from_slice(&[0x48, 0x8B, 0x44, 0x24, 0x10]); // mov rax, [rsp + 16] (h)
    code.extend_from_slice(&[0x48, 0x8B, 0x48, 0x08]); // mov rcx, [rax + 8] (len)
    code.extend_from_slice(&[0x48, 0x8B, 0x50, 0x10]); // mov rdx, [rax + 16] (cap)
    code.extend_from_slice(&[0x48, 0x39, 0xD1]); // cmp rcx, rdx
    code.push(0x72); // jb .has_cap
    let j_cap = code.len();
    code.push(0);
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
    code.extend_from_slice(&[0x48, 0x31, 0xC0, 0xC3]);

    // 1: rt_argv(i) -> RtBuf copy of argv[i]
    offsets[1] = code.len();
    code.extend_from_slice(&[0x48, 0x8B, 0x4C, 0x24, 0x08]); // mov rcx, [rsp + 8] (i)
    code.extend_from_slice(&[0x53]); // push rbx
    code.extend_from_slice(&[0x48, 0xB8]); // movabs rax, g_argv
    data_fixups.push((code.len(), 8));
    push_u64_le(code, 0);
    code.extend_from_slice(&[0x48, 0x8B, 0x00]); // mov rax, [rax]
    code.extend_from_slice(&[0x48, 0x8B, 0x1C, 0xC8]); // mov rbx, [rax + rcx*8] (cstr)
    code.push(0xE8);
    let c_bn1 = code.len();
    push_i32_le(code, (offsets[4] as isize - (c_bn1 as isize + 4)) as i32);
    code.extend_from_slice(&[0x49, 0x89, 0xC4]); // mov r12, rax (buf)
    // loop:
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
    code.extend_from_slice(&[0x4C, 0x89, 0xE0, 0x5B, 0xC3]); // mov rax, r12; pop rbx; ret

    // 8: rt_read_file(path_buf) -> RtBuf (or 0 on open failure)
    offsets[8] = code.len();
    code.extend_from_slice(&[0x55, 0x48, 0x89, 0xE5]); // push rbp; mov rbp, rsp
    code.extend_from_slice(&[0x48, 0x81, 0xEC, 0x10, 0x10, 0x00, 0x00]); // sub rsp, 4112 (path 1024 + tmp)
    // Copy path_buf to [rbp - 1024] + NUL
    code.extend_from_slice(&[0x48, 0x8B, 0x45, 0x10]); // mov rax, [rbp + 16] (path_buf)
    code.extend_from_slice(&[0x48, 0x8B, 0x30]); // mov rsi, [rax] (ptr)
    code.extend_from_slice(&[0x48, 0x8B, 0x48, 0x08]); // mov rcx, [rax + 8] (len)
    code.extend_from_slice(&[0x48, 0x8D, 0xBD, 0x00, 0xFC, 0xFF, 0xFF]); // lea rdi, [rbp - 1024]
    code.extend_from_slice(&[0xF3, 0xA4]); // rep movsb
    code.extend_from_slice(&[0xC6, 0x07, 0x00]); // mov byte [rdi], 0
    // sys_open([rbp-1024], O_RDONLY=0, 0)
    code.extend_from_slice(&[0xB8, 0x02, 0x00, 0x00, 0x00]); // eax = 2
    code.extend_from_slice(&[0x48, 0x8D, 0xBD, 0x00, 0xFC, 0xFF, 0xFF]); // rdi = path
    code.extend_from_slice(&[0x31, 0xF6, 0x31, 0xD2]); // esi = 0, edx = 0
    code.extend_from_slice(&[0x0F, 0x05]); // syscall
    code.extend_from_slice(&[0x48, 0x85, 0xC0]); // test rax, rax
    code.extend_from_slice(&[0x79, 0x08]); // jns .opened
    code.extend_from_slice(&[0x48, 0x31, 0xC0, 0x48, 0x89, 0xEC, 0x5D, 0xC3]); // return 0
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
    code.extend_from_slice(&[0x4C, 0x89, 0xE0, 0x48, 0x89, 0xEC, 0x5D, 0xC3]);

    // 9: rt_write_file(path_buf, data_buf) -> 1 or 0
    offsets[9] = code.len();
    code.extend_from_slice(&[0x55, 0x48, 0x89, 0xE5]);
    code.extend_from_slice(&[0x48, 0x81, 0xEC, 0x00, 0x04, 0x00, 0x00]); // sub rsp, 1024
    // path_buf at [rbp + 24], data_buf at [rbp + 16]
    code.extend_from_slice(&[0x48, 0x8B, 0x45, 0x18]); // path_buf
    code.extend_from_slice(&[0x48, 0x8B, 0x30]); // ptr
    code.extend_from_slice(&[0x48, 0x8B, 0x48, 0x08]); // len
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
    code.extend_from_slice(&[0x79, 0x08]); // jns .w_open
    code.extend_from_slice(&[0x48, 0x31, 0xC0, 0x48, 0x89, 0xEC, 0x5D, 0xC3]);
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
    code.extend_from_slice(&[0xB8, 0x01, 0x00, 0x00, 0x00]); // return 1
    code.extend_from_slice(&[0x48, 0x89, 0xEC, 0x5D, 0xC3]);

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

    // Patch all string literal vaddrs
    let rodata_vaddr = BASE_VADDR + HDR_SIZE + (code.len() as u64);
    for (patch_pos, str_off) in str_fixups {
        patch_u64_le(&mut code, patch_pos, rodata_vaddr + (str_off as u64));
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
        Expr::Binary { op, lhs, rhs } => {
            emit_expr(lhs, ctx)?;
            ctx.code.push(0x50);
            emit_expr(rhs, ctx)?;
            ctx.code.extend_from_slice(&[0x48, 0x89, 0xC1, 0x58]);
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
                    ctx.code.extend_from_slice(&[
                        0x48, 0x85, 0xC0, 0x0F, 0x95, 0xC0, 0x48, 0x85, 0xC9, 0x0F, 0x95, 0xC1,
                        0x20, 0xC8, 0x48, 0x0F, 0xB6, 0xC0,
                    ]);
                }
                BinOp::Or => {
                    ctx.code.extend_from_slice(&[
                        0x48, 0x09, 0xC8, 0x48, 0x85, 0xC0, 0x0F, 0x95, 0xC0, 0x48, 0x0F, 0xB6,
                        0xC0,
                    ]);
                }
            }
            Ok(())
        }
        Expr::Call { callee: name, args } => {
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
                "rt_print_buf" => Some(3),
                "rt_buf_new" => Some(4),
                "rt_buf_len" => Some(5),
                "rt_buf_get" => Some(6),
                "rt_buf_push" => Some(7),
                "rt_read_file" => Some(8),
                "rt_write_file" => Some(9),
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
