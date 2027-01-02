//! Static type and scope checker for Rant (`.rt`) modules.

use crate::ast::{BinOp, Expr, Function, Module, Stmt, Type, UnOp};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct FnSig {
    pub params: Vec<Type>,
    pub ret: Type,
}

#[derive(Debug, Clone)]
pub struct CheckedModule {
    pub fn_count: usize,
    pub const_count: usize,
}

fn builtin_sigs() -> HashMap<&'static str, FnSig> {
    let mut m = HashMap::new();
    m.insert("rt_argc", FnSig { params: vec![], ret: Type::U64 });
    m.insert("rt_argv", FnSig { params: vec![Type::U64], ret: Type::U64 });
    m.insert("rt_buf_new", FnSig { params: vec![], ret: Type::U64 });
    m.insert("rt_buf_len", FnSig { params: vec![Type::U64], ret: Type::U64 });
    m.insert("rt_buf_get", FnSig { params: vec![Type::U64, Type::U64], ret: Type::U64 });
    m.insert("rt_buf_push", FnSig { params: vec![Type::U64, Type::U64], ret: Type::Void });
    m.insert("rt_buf_append", FnSig { params: vec![Type::U64, Type::U64], ret: Type::Void });
    m.insert("rt_buf_slice", FnSig { params: vec![Type::U64, Type::U64, Type::U64], ret: Type::U64 });
    m.insert("rt_buf_eq", FnSig { params: vec![Type::U64, Type::U64], ret: Type::U64 });
    m.insert("rt_buf_push_u64", FnSig { params: vec![Type::U64, Type::U64], ret: Type::Void });
    m.insert("rt_read_file", FnSig { params: vec![Type::U64], ret: Type::U64 });
    m.insert("rt_write_file", FnSig { params: vec![Type::U64, Type::U64], ret: Type::U64 });
    m.insert("rt_print", FnSig { params: vec![Type::U64], ret: Type::Void });
    m.insert("rt_eprint", FnSig { params: vec![Type::U64], ret: Type::Void });
    m.insert("rt_exit", FnSig { params: vec![Type::U64], ret: Type::Void });
    m.insert("rt_arr_new", FnSig { params: vec![], ret: Type::U64 });
    m.insert("rt_arr_len", FnSig { params: vec![Type::U64], ret: Type::U64 });
    m.insert("rt_arr_push", FnSig { params: vec![Type::U64, Type::U64], ret: Type::Void });
    m.insert("rt_arr_get", FnSig { params: vec![Type::U64, Type::U64], ret: Type::U64 });
    m.insert("rt_arr_set", FnSig { params: vec![Type::U64, Type::U64, Type::U64], ret: Type::Void });
    m
}

pub fn check_module(module: &Module) -> Result<CheckedModule, String> {
    let mut sigs: HashMap<String, FnSig> = builtin_sigs()
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();

    let mut consts: HashMap<String, Type> = HashMap::new();
    for c in &module.consts {
        if consts.contains_key(&c.name) {
            return Err(format!("{}:{}: duplicate const `{}`", c.span.line, c.span.col, c.name));
        }
        consts.insert(c.name.clone(), c.ty);
    }

    for f in &module.functions {
        if sigs.contains_key(&f.name) {
            return Err(format!("{}:{}: duplicate function `{}`", f.span.line, f.span.col, f.name));
        }
        sigs.insert(
            f.name.clone(),
            FnSig {
                params: f.params.iter().map(|p| p.ty).collect(),
                ret: f.ret_ty,
            },
        );
    }

    let empty_env = HashMap::new();
    for c in &module.consts {
        let _ = check_expr(&c.value, &sigs, &consts, &empty_env)?;
    }

    for f in &module.functions {
        check_function(f, &sigs, &consts)?;
    }

    Ok(CheckedModule {
        fn_count: module.functions.len(),
        const_count: module.consts.len(),
    })
}

fn check_function(
    f: &Function,
    sigs: &HashMap<String, FnSig>,
    consts: &HashMap<String, Type>,
) -> Result<(), String> {
    let mut env: HashMap<String, (Type, bool)> = HashMap::new();
    for p in &f.params {
        env.insert(p.name.clone(), (p.ty, true));
    }

    for s in &f.body {
        check_stmt(s, f.ret_ty, sigs, consts, &mut env, 0)?;
    }

    if let Some(tail) = &f.tail_expr {
        let ty = check_expr(tail, sigs, consts, &env)?;
        if f.ret_ty == Type::Void && ty != Type::Void {
            return Err(format!(
                "{}:{}: function `{}` returns void but has trailing value",
                f.span.line, f.span.col, f.name
            ));
        }
    }

    Ok(())
}

fn check_stmt(
    stmt: &Stmt,
    ret_ty: Type,
    sigs: &HashMap<String, FnSig>,
    consts: &HashMap<String, Type>,
    env: &mut HashMap<String, (Type, bool)>,
    loop_depth: usize,
) -> Result<(), String> {
    match stmt {
        Stmt::Let {
            mutable,
            name,
            ty,
            init,
            span,
        } => {
            let init_ty = check_expr(init, sigs, consts, env)?;
            if init_ty == Type::Void {
                return Err(format!(
                    "{}:{}: cannot bind void expression to `{}`",
                    span.line, span.col, name
                ));
            }
            env.insert(name.clone(), (*ty, *mutable));
            Ok(())
        }
        Stmt::Assign { name, value, span } => {
            let Some((_, mutable)) = env.get(name) else {
                return Err(format!("{}:{}: assignment to undeclared variable `{}`", span.line, span.col, name));
            };
            if !*mutable {
                return Err(format!("{}:{}: cannot assign to immutable variable `{}`", span.line, span.col, name));
            }
            let val_ty = check_expr(value, sigs, consts, env)?;
            if val_ty == Type::Void {
                return Err(format!("{}:{}: cannot assign void to `{}`", span.line, span.col, name));
            }
            Ok(())
        }
        Stmt::If {
            cond,
            then_body,
            else_body,
            span,
        } => {
            let cty = check_expr(cond, sigs, consts, env)?;
            if cty == Type::Void {
                return Err(format!("{}:{}: `if` condition cannot be void", span.line, span.col));
            }
            let mut then_env = env.clone();
            for s in then_body {
                check_stmt(s, ret_ty, sigs, consts, &mut then_env, loop_depth)?;
            }
            let mut else_env = env.clone();
            for s in else_body {
                check_stmt(s, ret_ty, sigs, consts, &mut else_env, loop_depth)?;
            }
            Ok(())
        }
        Stmt::While { cond, body, span } => {
            let cty = check_expr(cond, sigs, consts, env)?;
            if cty == Type::Void {
                return Err(format!("{}:{}: `while` condition cannot be void", span.line, span.col));
            }
            let mut loop_env = env.clone();
            for s in body {
                check_stmt(s, ret_ty, sigs, consts, &mut loop_env, loop_depth + 1)?;
            }
            Ok(())
        }
        Stmt::Break { span } | Stmt::Continue { span } => {
            if loop_depth == 0 {
                return Err(format!("{}:{}: break/continue outside of loop", span.line, span.col));
            }
            Ok(())
        }
        Stmt::Return { value, span } => {
            match (ret_ty, value) {
                (Type::Void, Some(_)) => {
                    return Err(format!("{}:{}: cannot return a value from void function", span.line, span.col));
                }
                (Type::Void, None) => Ok(()),
                (_, None) => {
                    return Err(format!("{}:{}: missing return value", span.line, span.col));
                }
                (_, Some(expr)) => {
                    let ety = check_expr(expr, sigs, consts, env)?;
                    if ety == Type::Void {
                        return Err(format!("{}:{}: cannot return void value", span.line, span.col));
                    }
                    Ok(())
                }
            }
        }
        Stmt::Expr { expr, .. } => {
            let _ = check_expr(expr, sigs, consts, env)?;
            Ok(())
        }
    }
}

fn check_expr(
    expr: &Expr,
    sigs: &HashMap<String, FnSig>,
    consts: &HashMap<String, Type>,
    env: &HashMap<String, (Type, bool)>,
) -> Result<Type, String> {
    match expr {
        Expr::IntLit(_) | Expr::StrLit(_) => Ok(Type::U64),
        Expr::BoolLit(_) => Ok(Type::Bool),
        Expr::Var(name) => {
            if let Some((ty, _)) = env.get(name) {
                Ok(*ty)
            } else if let Some(ty) = consts.get(name) {
                Ok(*ty)
            } else {
                Err(format!("undeclared variable `{}`", name))
            }
        }
        Expr::Unary { op, expr } => {
            let t = check_expr(expr, sigs, consts, env)?;
            if t == Type::Void {
                return Err("cannot apply unary op to void".to_string());
            }
            match op {
                UnOp::Not => Ok(Type::Bool),
                UnOp::Neg | UnOp::BitNot => Ok(t),
            }
        }
        Expr::Binary { op, lhs, rhs } => {
            let lt = check_expr(lhs, sigs, consts, env)?;
            let rt = check_expr(rhs, sigs, consts, env)?;
            if lt == Type::Void || rt == Type::Void {
                return Err("cannot apply binary op to void".to_string());
            }
            match op {
                BinOp::Or
                | BinOp::And
                | BinOp::Eq
                | BinOp::Ne
                | BinOp::Lt
                | BinOp::Le
                | BinOp::Gt
                | BinOp::Ge => Ok(Type::Bool),
                _ => Ok(Type::U64),
            }
        }
        Expr::Call { callee, args } => {
            let Some(sig) = sigs.get(callee) else {
                return Err(format!("call to undeclared function `{}`", callee));
            };
            if sig.params.len() != args.len() {
                return Err(format!(
                    "function `{}` expects {} args, got {}",
                    callee,
                    sig.params.len(),
                    args.len()
                ));
            }
            for a in args {
                let at = check_expr(a, sigs, consts, env)?;
                if at == Type::Void {
                    return Err(format!("void argument passed to `{}`", callee));
                }
            }
            Ok(sig.ret)
        }
    }
}
