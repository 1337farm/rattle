//! Static type and scope checker for Rant (`.rt`) modules.

use crate::ast::{
    BinOp, Expr, Function, MatchPat, Module, Stmt, Type, TypeDecl, UnOp,
};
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

struct TypeEnv {
    structs: HashMap<String, HashMap<String, Type>>,
    enums: HashMap<String, HashMap<String, usize>>,
}

fn builtin_sigs() -> HashMap<&'static str, FnSig> {
    let mut m = HashMap::new();
    m.insert("rt_argc", FnSig { params: vec![], ret: Type::U64 });
    m.insert("rt_argv", FnSig { params: vec![Type::U64], ret: Type::U64 });
    m.insert("rt_buf_new", FnSig { params: vec![], ret: Type::U64 });
    m.insert("rt_buf_free", FnSig { params: vec![Type::U64], ret: Type::Void });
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
    m.insert("rt_arr_get_checked", FnSig { params: vec![Type::U64, Type::U64], ret: Type::U64 });
    m.insert("rt_arr_set_checked", FnSig { params: vec![Type::U64, Type::U64, Type::U64], ret: Type::Void });
    m
}

pub fn check_module(module: &Module) -> Result<CheckedModule, String> {
    let mut tenv = TypeEnv {
        structs: HashMap::new(),
        enums: HashMap::new(),
    };
    for td in &module.types {
        match td {
            TypeDecl::Struct(s) => {
                if tenv.structs.contains_key(&s.name) || tenv.enums.contains_key(&s.name) {
                    return Err(format!("{}:{}: duplicate type `{}`", s.span.line, s.span.col, s.name));
                }
                let mut flds = HashMap::new();
                for f in &s.fields {
                    flds.insert(f.name.clone(), f.ty.clone());
                }
                tenv.structs.insert(s.name.clone(), flds);
            }
            TypeDecl::Enum(e) => {
                if tenv.structs.contains_key(&e.name) || tenv.enums.contains_key(&e.name) {
                    return Err(format!("{}:{}: duplicate type `{}`", e.span.line, e.span.col, e.name));
                }
                let mut vars = HashMap::new();
                for v in &e.variants {
                    vars.insert(v.name.clone(), v.payload.len());
                }
                tenv.enums.insert(e.name.clone(), vars);
            }
        }
    }

    let mut sigs: HashMap<String, FnSig> = builtin_sigs()
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();

    let mut consts: HashMap<String, Type> = HashMap::new();
    for c in &module.consts {
        if consts.contains_key(&c.name) {
            return Err(format!("{}:{}: duplicate const `{}`", c.span.line, c.span.col, c.name));
        }
        consts.insert(c.name.clone(), c.ty.clone());
    }

    for f in &module.functions {
        if sigs.contains_key(&f.name) {
            return Err(format!("{}:{}: duplicate function `{}`", f.span.line, f.span.col, f.name));
        }
        sigs.insert(
            f.name.clone(),
            FnSig {
                params: f.params.iter().map(|p| p.ty.clone()).collect(),
                ret: f.ret_ty.clone(),
            },
        );
    }

    let empty_env = HashMap::new();
    for c in &module.consts {
        let _ = check_expr(&c.value, &sigs, &consts, &tenv, &empty_env)?;
    }

    for f in &module.functions {
        check_function(f, &sigs, &consts, &tenv)?;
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
    tenv: &TypeEnv,
) -> Result<(), String> {
    let mut env: HashMap<String, (Type, bool)> = HashMap::new();
    for p in &f.params {
        env.insert(p.name.clone(), (p.ty.clone(), true));
    }

    for s in &f.body {
        check_stmt(s, &f.ret_ty, sigs, consts, tenv, &mut env, 0)?;
    }

    if let Some(tail) = &f.tail_expr {
        let ty = check_expr(tail, sigs, consts, tenv, &env)?;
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
    ret_ty: &Type,
    sigs: &HashMap<String, FnSig>,
    consts: &HashMap<String, Type>,
    tenv: &TypeEnv,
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
            let init_ty = check_expr(init, sigs, consts, tenv, env)?;
            if init_ty == Type::Void {
                return Err(format!(
                    "{}:{}: cannot bind void expression to `{}`",
                    span.line, span.col, name
                ));
            }
            env.insert(name.clone(), (ty.clone(), *mutable));
            Ok(())
        }
        Stmt::IndexAssign { base, index, value } => {
            check_expr(base, sigs, consts, tenv, env)?;
            check_expr(index, sigs, consts, tenv, env)?;
            check_expr(value, sigs, consts, tenv, env)?;
            Ok(())
        }
        Stmt::Assign {
            name,
            fields: _,
            value,
            span,
        } => {
            let Some((_, mutable)) = env.get(name) else {
                return Err(format!("{}:{}: assignment to undeclared variable `{}`", span.line, span.col, name));
            };
            if !*mutable {
                return Err(format!("{}:{}: cannot assign to immutable variable `{}`", span.line, span.col, name));
            }
            let val_ty = check_expr(value, sigs, consts, tenv, env)?;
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
            let cty = check_expr(cond, sigs, consts, tenv, env)?;
            if cty == Type::Void {
                return Err(format!("{}:{}: `if` condition cannot be void", span.line, span.col));
            }
            let mut then_env = env.clone();
            for s in then_body {
                check_stmt(s, ret_ty, sigs, consts, tenv, &mut then_env, loop_depth)?;
            }
            let mut else_env = env.clone();
            for s in else_body {
                check_stmt(s, ret_ty, sigs, consts, tenv, &mut else_env, loop_depth)?;
            }
            Ok(())
        }
        Stmt::While { cond, body, span } => {
            let cty = check_expr(cond, sigs, consts, tenv, env)?;
            if cty == Type::Void {
                return Err(format!("{}:{}: `while` condition cannot be void", span.line, span.col));
            }
            let mut loop_env = env.clone();
            for s in body {
                check_stmt(s, ret_ty, sigs, consts, tenv, &mut loop_env, loop_depth + 1)?;
            }
            Ok(())
        }
        Stmt::Match {
            scrutinee,
            enum_name: _,
            arms,
            span,
        } => {
            let sty = check_expr(scrutinee, sigs, consts, tenv, env)?;
            if sty == Type::Void {
                return Err(format!("{}:{}: `match` scrutinee cannot be void", span.line, span.col));
            }
            for arm in arms {
                let mut arm_env = env.clone();
                if let MatchPat::EnumVariant {
                    enum_name,
                    variant,
                    bindings,
                } = &arm.pat
                {
                    let Some(vars) = tenv.enums.get(enum_name) else {
                        return Err(format!("{}:{}: unknown enum `{}`", arm.span.line, arm.span.col, enum_name));
                    };
                    let Some(&arity) = vars.get(variant) else {
                        return Err(format!("{}:{}: unknown variant `{}::{}`", arm.span.line, arm.span.col, enum_name, variant));
                    };
                    if bindings.len() != arity {
                        return Err(format!(
                            "{}:{}: variant `{}::{}` expects {} bindings, got {}",
                            arm.span.line, arm.span.col, enum_name, variant, arity, bindings.len()
                        ));
                    }
                    for b in bindings {
                        arm_env.insert(b.clone(), (Type::U64, false));
                    }
                }
                for s in &arm.body {
                    check_stmt(s, ret_ty, sigs, consts, tenv, &mut arm_env, loop_depth)?;
                }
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
                    let ety = check_expr(expr, sigs, consts, tenv, env)?;
                    if ety == Type::Void {
                        return Err(format!("{}:{}: cannot return void value", span.line, span.col));
                    }
                    Ok(())
                }
            }
        }
        Stmt::Expr { expr, .. } => {
            let _ = check_expr(expr, sigs, consts, tenv, env)?;
            Ok(())
        }
    }
}

fn check_expr(
    expr: &Expr,
    sigs: &HashMap<String, FnSig>,
    consts: &HashMap<String, Type>,
    tenv: &TypeEnv,
    env: &HashMap<String, (Type, bool)>,
) -> Result<Type, String> {
    match expr {
        Expr::IntLit(_) | Expr::StrLit(_) => Ok(Type::U64),
        Expr::BoolLit(_) => Ok(Type::Bool),
        Expr::Var(name) => {
            if let Some((ty, _)) = env.get(name) {
                Ok(ty.clone())
            } else if let Some(ty) = consts.get(name) {
                Ok(ty.clone())
            } else {
                Err(format!("undeclared variable `{}`", name))
            }
        }
        Expr::StructLit { name, fields } => {
            let Some(sf) = tenv.structs.get(name) else {
                return Err(format!("unknown struct `{}`", name));
            };
            for (fname, fexpr) in fields {
                if !sf.contains_key(fname) {
                    return Err(format!("unknown field `{}` on struct `{}`", fname, name));
                }
                let _ = check_expr(fexpr, sigs, consts, tenv, env)?;
            }
            Ok(Type::Named(name.clone()))
        }
        Expr::EnumLit {
            enum_name,
            variant,
            args,
        } => {
            let Some(vars) = tenv.enums.get(enum_name) else {
                return Err(format!("unknown enum `{}`", enum_name));
            };
            let Some(&arity) = vars.get(variant) else {
                return Err(format!("unknown variant `{}::{}`", enum_name, variant));
            };
            if args.len() != arity {
                return Err(format!(
                    "variant `{}::{}` expects {} args, got {}",
                    enum_name,
                    variant,
                    arity,
                    args.len()
                ));
            }
            for a in args {
                let _ = check_expr(a, sigs, consts, tenv, env)?;
            }
            Ok(Type::Named(enum_name.clone()))
        }
        Expr::Index { base, index } => {
            check_expr(base, sigs, consts, tenv, env)?;
            check_expr(index, sigs, consts, tenv, env)?;
            Ok(Type::U64)
        }
        Expr::FieldAccess { base, field } => {
            let bty = check_expr(base, sigs, consts, tenv, env)?;
            if let Type::Named(sname) = bty {
                if let Some(sf) = tenv.structs.get(&sname) {
                    if let Some(fty) = sf.get(field) {
                        return Ok(fty.clone());
                    }
                    return Err(format!("unknown field `{}` on struct `{}`", field, sname));
                }
            }
            Err(format!("field access `.{}` on non-struct type", field))
        }
        Expr::Cast { expr, ty } => {
            let _ = check_expr(expr, sigs, consts, tenv, env)?;
            Ok(ty.clone())
        }
        Expr::Unary { op, expr } => {
            let t = check_expr(expr, sigs, consts, tenv, env)?;
            if t == Type::Void {
                return Err("cannot apply unary op to void".to_string());
            }
            match op {
                UnOp::Not => Ok(Type::Bool),
                UnOp::Neg | UnOp::BitNot => Ok(t),
            }
        }
        Expr::Binary { op, lhs, rhs } => {
            let lt = check_expr(lhs, sigs, consts, tenv, env)?;
            let rt = check_expr(rhs, sigs, consts, tenv, env)?;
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
            if args.len() != sig.params.len() {
                return Err(format!(
                    "function `{}` expects {} arguments, got {}",
                    callee,
                    sig.params.len(),
                    args.len()
                ));
            }
            for a in args {
                let aty = check_expr(a, sigs, consts, tenv, env)?;
                if aty == Type::Void {
                    return Err(format!("void argument passed to `{}`", callee));
                }
            }
            Ok(sig.ret.clone())
        }
    }
}
