//! Recursive-descent + precedence-climbing parser for Rant (`.rt`).

use crate::ast::{BinOp, ConstDecl, Expr, Function, Module, Param, Span, Stmt, Type, UnOp};
use crate::lexer::{Token, TokenKind};

pub fn parse(tokens: &[Token]) -> Result<Module, String> {
    let mut p = Parser { tokens, pos: 0 };
    p.parse_module()
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> &'a Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn peek_kind(&self) -> &'a TokenKind {
        &self.peek().kind
    }

    fn advance(&mut self) -> &'a Token {
        let t = self.peek();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        t
    }

    fn expect(&mut self, expected: &TokenKind) -> Result<Span, String> {
        let t = self.peek();
        if &t.kind == expected {
            let span = t.span.clone();
            self.advance();
            Ok(span)
        } else {
            Err(format!(
                "{}:{}: expected {:?}, found {:?}",
                t.span.line, t.span.col, expected, t.kind
            ))
        }
    }

    fn expect_ident(&mut self) -> Result<(String, Span), String> {
        let t = self.peek();
        if let TokenKind::Ident(name) = &t.kind {
            let res = (name.clone(), t.span.clone());
            self.advance();
            Ok(res)
        } else {
            Err(format!(
                "{}:{}: expected identifier, found {:?}",
                t.span.line, t.span.col, t.kind
            ))
        }
    }

    fn parse_type(&mut self) -> Result<Type, String> {
        let (name, span) = self.expect_ident()?;
        match name.as_str() {
            "u64" => Ok(Type::U64),
            "i64" => Ok(Type::I64),
            "u8" => Ok(Type::U8),
            "bool" => Ok(Type::Bool),
            "void" => Ok(Type::Void),
            _ => Err(format!("{}:{}: unknown type `{}`", span.line, span.col, name)),
        }
    }

    fn parse_module(&mut self) -> Result<Module, String> {
        let mut name = None;
        if matches!(self.peek_kind(), TokenKind::Module) {
            self.advance();
            let (mut mod_name, _) = self.expect_ident()?;
            while matches!(self.peek_kind(), TokenKind::Dot) {
                self.advance();
                let (seg, _) = self.expect_ident()?;
                mod_name.push('.');
                mod_name.push_str(&seg);
            }
            if matches!(self.peek_kind(), TokenKind::Semi) {
                self.advance();
            }
            name = Some(mod_name);
        }

        let mut consts = Vec::new();
        let mut functions = Vec::new();

        while !matches!(self.peek_kind(), TokenKind::Eof) {
            let is_pub = if matches!(self.peek_kind(), TokenKind::Pub) {
                self.advance();
                true
            } else {
                false
            };

            match self.peek_kind() {
                TokenKind::Const => {
                    consts.push(self.parse_const(is_pub)?);
                }
                TokenKind::Fn => {
                    functions.push(self.parse_function(is_pub)?);
                }
                other => {
                    let sp = &self.peek().span;
                    return Err(format!(
                        "{}:{}: expected `fn` or `const`, found {:?}",
                        sp.line, sp.col, other
                    ));
                }
            }
        }

        Ok(Module {
            name,
            consts,
            functions,
        })
    }

    fn parse_const(&mut self, is_pub: bool) -> Result<ConstDecl, String> {
        let span = self.expect(&TokenKind::Const)?;
        let (name, _) = self.expect_ident()?;
        self.expect(&TokenKind::Colon)?;
        let ty = self.parse_type()?;
        self.expect(&TokenKind::Eq)?;
        let value = self.parse_expr()?;
        self.expect(&TokenKind::Semi)?;
        Ok(ConstDecl {
            is_pub,
            name,
            ty,
            value,
            span,
        })
    }

    fn parse_function(&mut self, is_pub: bool) -> Result<Function, String> {
        let span = self.expect(&TokenKind::Fn)?;
        let (name, _) = self.expect_ident()?;
        self.expect(&TokenKind::LParen)?;
        let mut params = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::RParen | TokenKind::Eof) {
            let (pname, pspan) = self.expect_ident()?;
            self.expect(&TokenKind::Colon)?;
            let pty = self.parse_type()?;
            params.push(Param {
                name: pname,
                ty: pty,
                span: pspan,
            });
            if matches!(self.peek_kind(), TokenKind::Comma) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(&TokenKind::RParen)?;

        let ret_ty = if matches!(self.peek_kind(), TokenKind::Arrow) {
            self.advance();
            self.parse_type()?
        } else {
            Type::Void
        };

        let (body, tail_expr) = self.parse_block(true)?;
        Ok(Function {
            is_pub,
            name,
            params,
            ret_ty,
            body,
            tail_expr,
            span,
        })
    }

    fn parse_block(&mut self, allow_tail: bool) -> Result<(Vec<Stmt>, Option<Expr>), String> {
        self.expect(&TokenKind::LBrace)?;
        let mut stmts = Vec::new();
        let mut tail = None;

        while !matches!(self.peek_kind(), TokenKind::RBrace | TokenKind::Eof) {
            match self.peek_kind() {
                TokenKind::Let => stmts.push(self.parse_let()?),
                TokenKind::If => stmts.push(self.parse_if()?),
                TokenKind::While => stmts.push(self.parse_while()?),
                TokenKind::Break => {
                    let span = self.advance().span.clone();
                    self.expect(&TokenKind::Semi)?;
                    stmts.push(Stmt::Break { span });
                }
                TokenKind::Continue => {
                    let span = self.advance().span.clone();
                    self.expect(&TokenKind::Semi)?;
                    stmts.push(Stmt::Continue { span });
                }
                TokenKind::Return => {
                    let span = self.advance().span.clone();
                    let value = if matches!(self.peek_kind(), TokenKind::Semi) {
                        None
                    } else {
                        Some(self.parse_expr()?)
                    };
                    self.expect(&TokenKind::Semi)?;
                    stmts.push(Stmt::Return { value, span });
                }
                _ => {
                    // Check assignment `ident = expr;`
                    if let TokenKind::Ident(var_name) = self.peek_kind() {
                        if self.pos + 1 < self.tokens.len()
                            && matches!(self.tokens[self.pos + 1].kind, TokenKind::Eq)
                        {
                            let name = var_name.clone();
                            let span = self.advance().span.clone();
                            self.advance(); // '='
                            let value = self.parse_expr()?;
                            self.expect(&TokenKind::Semi)?;
                            stmts.push(Stmt::Assign { name, value, span });
                            continue;
                        }
                    }

                    let span = self.peek().span.clone();
                    let expr = self.parse_expr()?;
                    if matches!(self.peek_kind(), TokenKind::Semi) {
                        self.advance();
                        stmts.push(Stmt::Expr { expr, span });
                    } else if allow_tail && matches!(self.peek_kind(), TokenKind::RBrace) {
                        tail = Some(expr);
                        break;
                    } else {
                        let t = self.peek();
                        return Err(format!(
                            "{}:{}: expected `;` after expression, found {:?}",
                            t.span.line, t.span.col, t.kind
                        ));
                    }
                }
            }
        }

        self.expect(&TokenKind::RBrace)?;
        Ok((stmts, tail))
    }

    fn parse_let(&mut self) -> Result<Stmt, String> {
        let span = self.expect(&TokenKind::Let)?;
        let mutable = if matches!(self.peek_kind(), TokenKind::Mut) {
            self.advance();
            true
        } else {
            false
        };
        let (name, _) = self.expect_ident()?;
        let ty = if matches!(self.peek_kind(), TokenKind::Colon) {
            self.advance();
            self.parse_type()?
        } else {
            Type::U64
        };
        self.expect(&TokenKind::Eq)?;
        let init = self.parse_expr()?;
        self.expect(&TokenKind::Semi)?;
        Ok(Stmt::Let {
            mutable,
            name,
            ty,
            init,
            span,
        })
    }

    fn parse_if(&mut self) -> Result<Stmt, String> {
        let span = self.expect(&TokenKind::If)?;
        let cond = self.parse_expr()?;
        let (then_body, _) = self.parse_block(false)?;
        let else_body = if matches!(self.peek_kind(), TokenKind::Else) {
            self.advance();
            if matches!(self.peek_kind(), TokenKind::If) {
                vec![self.parse_if()?]
            } else {
                let (eb, _) = self.parse_block(false)?;
                eb
            }
        } else {
            Vec::new()
        };
        Ok(Stmt::If {
            cond,
            then_body,
            else_body,
            span,
        })
    }

    fn parse_while(&mut self) -> Result<Stmt, String> {
        let span = self.expect(&TokenKind::While)?;
        let cond = self.parse_expr()?;
        let (body, _) = self.parse_block(false)?;
        Ok(Stmt::While { cond, body, span })
    }

    fn parse_expr(&mut self) -> Result<Expr, String> {
        self.parse_prec(1)
    }

    fn parse_prec(&mut self, min_prec: u8) -> Result<Expr, String> {
        let mut lhs = self.parse_unary()?;
        loop {
            let Some((op, prec)) = Self::bin_op(self.peek_kind()) else {
                break;
            };
            if prec < min_prec {
                break;
            }
            self.advance();
            let rhs = self.parse_prec(prec + 1)?;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn bin_op(kind: &TokenKind) -> Option<(BinOp, u8)> {
        match kind {
            TokenKind::PipePipe => Some((BinOp::Or, 1)),
            TokenKind::AmpAmp => Some((BinOp::And, 2)),
            TokenKind::Pipe => Some((BinOp::BitOr, 3)),
            TokenKind::Caret => Some((BinOp::BitXor, 4)),
            TokenKind::Amp => Some((BinOp::BitAnd, 5)),
            TokenKind::EqEq => Some((BinOp::Eq, 6)),
            TokenKind::NotEq => Some((BinOp::Ne, 6)),
            TokenKind::Lt => Some((BinOp::Lt, 7)),
            TokenKind::Le => Some((BinOp::Le, 7)),
            TokenKind::Gt => Some((BinOp::Gt, 7)),
            TokenKind::Ge => Some((BinOp::Ge, 7)),
            TokenKind::Shl => Some((BinOp::Shl, 8)),
            TokenKind::Shr => Some((BinOp::Shr, 8)),
            TokenKind::Plus => Some((BinOp::Add, 9)),
            TokenKind::Minus => Some((BinOp::Sub, 9)),
            TokenKind::Star => Some((BinOp::Mul, 10)),
            TokenKind::Slash => Some((BinOp::Div, 10)),
            TokenKind::Percent => Some((BinOp::Mod, 10)),
            _ => None,
        }
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        match self.peek_kind() {
            TokenKind::Bang => {
                self.advance();
                Ok(Expr::Unary {
                    op: UnOp::Not,
                    expr: Box::new(self.parse_unary()?),
                })
            }
            TokenKind::Minus => {
                self.advance();
                Ok(Expr::Unary {
                    op: UnOp::Neg,
                    expr: Box::new(self.parse_unary()?),
                })
            }
            TokenKind::Tilde => {
                self.advance();
                Ok(Expr::Unary {
                    op: UnOp::BitNot,
                    expr: Box::new(self.parse_unary()?),
                })
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        let t = self.peek().clone();
        match t.kind {
            TokenKind::Int(v) => {
                self.advance();
                Ok(Expr::IntLit(v))
            }
            TokenKind::True => {
                self.advance();
                Ok(Expr::BoolLit(true))
            }
            TokenKind::False => {
                self.advance();
                Ok(Expr::BoolLit(false))
            }
            TokenKind::Str(bytes) => {
                self.advance();
                Ok(Expr::StrLit(bytes))
            }
            TokenKind::LParen => {
                self.advance();
                let e = self.parse_expr()?;
                self.expect(&TokenKind::RParen)?;
                Ok(e)
            }
            TokenKind::Ident(name) => {
                self.advance();
                if matches!(self.peek_kind(), TokenKind::LParen) {
                    self.advance();
                    let mut args = Vec::new();
                    while !matches!(self.peek_kind(), TokenKind::RParen | TokenKind::Eof) {
                        args.push(self.parse_expr()?);
                        if matches!(self.peek_kind(), TokenKind::Comma) {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    self.expect(&TokenKind::RParen)?;
                    Ok(Expr::Call { callee: name, args })
                } else {
                    Ok(Expr::Var(name))
                }
            }
            other => Err(format!(
                "{}:{}: unexpected token in expression: {:?}",
                t.span.line, t.span.col, other
            )),
        }
    }
}
