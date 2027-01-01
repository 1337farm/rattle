#![forbid(unsafe_code)]

use crate::w5n_i01::{wire_uint, Advice, KernelErr, KernelMode};

/// Packed proof-term bytecode stack machine with strict validation (Verifier Invariant 4):
/// - rejects empty `kids`, `kids.len() != 1` at EOF, out-of-bounds `made` index, or `aux` overflow.
/// - Candidate A decodes all varints into an intermediate `Vec<u64>`.
/// - Candidate B streams `wire_uint` directly into `step()`.
pub fn unpack_bytecode(
    code: &[u8],
    mode: KernelMode,
    adv: &mut Advice,
) -> Result<u64, KernelErr> {
    let mut made: Vec<u64> = Vec::with_capacity(64);
    let mut kids: Vec<u64> = Vec::with_capacity(32);

    match mode {
        KernelMode::Baseline => {
            let mut at = 0usize;
            let mut nums = Vec::with_capacity(code.len());
            while at < code.len() {
                nums.push(wire_uint(code, &mut at)?);
            }
            for n in nums {
                step_op(n, &mut made, &mut kids, adv)?;
            }
        }
        KernelMode::ZeroAllocHot => {
            let mut at = 0usize;
            while at < code.len() {
                let n = wire_uint(code, &mut at)?;
                step_op(n, &mut made, &mut kids, adv)?;
            }
        }
    }

    if kids.len() != 1 {
        return Err(KernelErr::MalformedBytecode);
    }
    Ok(kids[0])
}

#[inline]
fn step_op(
    n: u64,
    made: &mut Vec<u64>,
    kids: &mut Vec<u64>,
    adv: &mut Advice,
) -> Result<(), KernelErr> {
    adv.tick(1)?;
    match n & 3 {
        0 => {
            // Push leaf literal
            let val = n >> 2;
            let node = mix_node(0, val, 0);
            made.push(node);
            kids.push(node);
        }
        1 => {
            // Reference previously made node (bounds-checked)
            let idx = usize::try_from(n >> 2).map_err(|_| KernelErr::MalformedBytecode)?;
            let &node = made.get(idx).ok_or(KernelErr::MalformedBytecode)?;
            kids.push(node);
        }
        2 => {
            // Unary constructor popping 1 kid
            let k0 = kids.pop().ok_or(KernelErr::MalformedBytecode)?;
            let tag = n >> 2;
            let node = mix_node(tag, k0, 0);
            made.push(node);
            kids.push(node);
        }
        _ => {
            // Binary constructor popping 2 kids
            let k1 = kids.pop().ok_or(KernelErr::MalformedBytecode)?;
            let k0 = kids.pop().ok_or(KernelErr::MalformedBytecode)?;
            let tag = n >> 2;
            let node = mix_node(tag, k0, k1);
            made.push(node);
            kids.push(node);
        }
    }
    Ok(())
}

#[inline]
fn mix_node(tag: u64, a: u64, b: u64) -> u64 {
    let mut h = 0xcbf29ce484222325u64 ^ tag;
    h = h.wrapping_mul(0x100000001b3) ^ a;
    h = h.wrapping_mul(0x100000001b3) ^ b;
    h.wrapping_mul(0x100000001b3)
}

/// Cofibration formula for `advice::check::satisfy` (Candidate A cloning vs Candidate B undo-trail).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cof {
    Top,
    Bot,
    Eq(u8, u8),
    And(Box<Cof>, Box<Cof>),
    Or(Box<Cof>, Box<Cof>),
}

/// Solve a cofibration over `n_vars` variables (0 = endpoint 0, 1 = endpoint 1, 2..n+2 = vars).
/// Returns a satisfying assignment `Vec<bool>` if satisfiable.
pub fn ends_on(
    cof: &Cof,
    n_vars: usize,
    mode: KernelMode,
    adv: &mut Advice,
) -> Result<Option<Vec<bool>>, KernelErr> {
    let total = n_vars + 2;
    match mode {
        KernelMode::Baseline => {
            let mut parent: Vec<u8> = (0..total as u8).collect();
            let todo = vec![cof];
            if satisfy_baseline(&todo, &mut parent, adv)? {
                Ok(Some(extract_assignment(&parent, n_vars)))
            } else {
                Ok(None)
            }
        }
        KernelMode::ZeroAllocHot => {
            let mut parent: Vec<u8> = (0..total as u8).collect();
            let mut todo: Vec<&Cof> = vec![cof];
            let mut undo: Vec<(usize, u8)> = Vec::with_capacity(32);
            if satisfy_undo(&mut todo, &mut parent, &mut undo, adv)? {
                Ok(Some(extract_assignment(&parent, n_vars)))
            } else {
                Ok(None)
            }
        }
    }
}

fn find(parent: &[u8], mut x: u8) -> u8 {
    while parent[x as usize] != x {
        x = parent[x as usize];
    }
    x
}

fn extract_assignment(parent: &[u8], n_vars: usize) -> Vec<bool> {
    let r1 = find(parent, 1);
    (0..n_vars).map(|i| find(parent, (i + 2) as u8) == r1).collect()
}

fn satisfy_baseline(
    todo: &[&Cof],
    parent: &mut Vec<u8>,
    adv: &mut Advice,
) -> Result<bool, KernelErr> {
    adv.tick(1)?;
    let (&head, rest) = match todo.split_first() {
        Some(pair) => pair,
        None => return Ok(true),
    };
    match head {
        Cof::Top => satisfy_baseline(rest, parent, adv),
        Cof::Bot => Ok(false),
        Cof::Eq(a, b) => {
            let ra = find(parent, *a);
            let rb = find(parent, *b);
            let r0 = find(parent, 0);
            let r1 = find(parent, 1);
            if (ra == r0 && rb == r1) || (ra == r1 && rb == r0) {
                return Ok(false);
            }
            if ra != rb {
                let mut next_p = parent.clone();
                next_p[rb as usize] = ra;
                if satisfy_baseline(rest, &mut next_p, adv)? {
                    *parent = next_p;
                    return Ok(true);
                }
                Ok(false)
            } else {
                satisfy_baseline(rest, parent, adv)
            }
        }
        Cof::And(a, b) => {
            let mut next = Vec::with_capacity(rest.len() + 2);
            next.push(a.as_ref());
            next.push(b.as_ref());
            next.extend_from_slice(rest);
            satisfy_baseline(&next, parent, adv)
        }
        Cof::Or(a, b) => {
            let mut left = Vec::with_capacity(rest.len() + 1);
            left.push(a.as_ref());
            left.extend_from_slice(rest);
            let mut p_left = parent.clone();
            if satisfy_baseline(&left, &mut p_left, adv)? {
                *parent = p_left;
                return Ok(true);
            }
            let mut right = Vec::with_capacity(rest.len() + 1);
            right.push(b.as_ref());
            right.extend_from_slice(rest);
            satisfy_baseline(&right, parent, adv)
        }
    }
}

fn satisfy_undo<'a>(
    todo: &mut Vec<&'a Cof>,
    parent: &mut [u8],
    undo: &mut Vec<(usize, u8)>,
    adv: &mut Advice,
) -> Result<bool, KernelErr> {
    adv.tick(1)?;
    let head = match todo.pop() {
        Some(c) => c,
        None => return Ok(true),
    };
    let undo_mark = undo.len();
    let res = match head {
        Cof::Top => satisfy_undo(todo, parent, undo, adv),
        Cof::Bot => Ok(false),
        Cof::Eq(a, b) => {
            let ra = find(parent, *a);
            let rb = find(parent, *b);
            let r0 = find(parent, 0);
            let r1 = find(parent, 1);
            if (ra == r0 && rb == r1) || (ra == r1 && rb == r0) {
                Ok(false)
            } else {
                if ra != rb {
                    undo.push((rb as usize, parent[rb as usize]));
                    parent[rb as usize] = ra;
                }
                satisfy_undo(todo, parent, undo, adv)
            }
        }
        Cof::And(a, b) => {
            todo.push(b.as_ref());
            todo.push(a.as_ref());
            let ok = satisfy_undo(todo, parent, undo, adv)?;
            if !ok {
                todo.pop();
                todo.pop();
            }
            Ok(ok)
        }
        Cof::Or(a, b) => {
            let todo_mark = todo.len();
            todo.push(a.as_ref());
            if satisfy_undo(todo, parent, undo, adv)? {
                Ok(true)
            } else {
                todo.truncate(todo_mark);
                while undo.len() > undo_mark {
                    if let Some((idx, old)) = undo.pop() {
                        parent[idx] = old;
                    }
                }
                todo.push(b.as_ref());
                let ok = satisfy_undo(todo, parent, undo, adv)?;
                if !ok {
                    todo.truncate(todo_mark);
                }
                Ok(ok)
            }
        }
    };

    if matches!(res, Ok(false)) {
        while undo.len() > undo_mark {
            if let Some((idx, old)) = undo.pop() {
                parent[idx] = old;
            }
        }
        todo.push(head);
    }
    res
}

/// Kernel re-verification of `ends_on` assignment against `cof` (Verifier Invariant 5).
pub fn holds_at(cof: &Cof, ends: &[bool]) -> bool {
    let eval = |x: u8| -> bool {
        match x {
            0 => false,
            1 => true,
            v => ends.get((v - 2) as usize).copied().unwrap_or(false),
        }
    };
    match cof {
        Cof::Top => true,
        Cof::Bot => false,
        Cof::Eq(a, b) => eval(*a) == eval(*b),
        Cof::And(a, b) => holds_at(a, ends) && holds_at(b, ends),
        Cof::Or(a, b) => holds_at(a, ends) || holds_at(b, ends),
    }
}
