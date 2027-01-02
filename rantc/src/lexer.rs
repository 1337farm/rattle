//! Pure-`std` lexer for Rant (`.rt`) source files.

use crate::ast::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    // Keywords
    Module,
    Pub,
    Fn,
    Const,
    Let,
    Mut,
    If,
    Else,
    While,
    Break,
    Continue,
    Return,
    True,
    False,
    Struct,
    Enum,
    Match,
    As,
    // Literals & identifiers
    Ident(String),
    Int(u64),
    Str(Vec<u8>),
    // Delimiters
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Colon,
    ColonColon,
    Semi,
    Dot,
    Arrow,
    FatArrow,
    // Operators
    Eq,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    Shl,
    Shr,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Amp,
    AmpAmp,
    Pipe,
    PipePipe,
    Caret,
    Bang,
    Tilde,
    Eof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

pub fn lex(src: &str) -> Result<Vec<Token>, String> {
    let bytes = src.as_bytes();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut col = 1usize;
    let mut out = Vec::new();

    while i < bytes.len() {
        let b = bytes[i];
        // Whitespace
        if b == b' ' || b == b'\t' || b == b'\r' {
            i += 1;
            col += 1;
            continue;
        }
        if b == b'\n' {
            i += 1;
            line += 1;
            col = 1;
            continue;
        }
        // Comments: `-- ...` or `// ...`
        if (b == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b'-')
            || (b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/')
        {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
                col += 1;
            }
            continue;
        }

        let span = Span { line, col };

        // String literal
        if b == b'"' {
            i += 1;
            col += 1;
            let mut s = Vec::new();
            let mut closed = false;
            while i < bytes.len() {
                let c = bytes[i];
                if c == b'"' {
                    i += 1;
                    col += 1;
                    closed = true;
                    break;
                }
                if c == b'\\' {
                    i += 1;
                    col += 1;
                    if i >= bytes.len() {
                        return Err(format!("{}:{}: unterminated escape in string", span.line, span.col));
                    }
                    let esc = match bytes[i] {
                        b'n' => b'\n',
                        b'r' => b'\r',
                        b't' => b'\t',
                        b'0' => 0,
                        b'\\' => b'\\',
                        b'"' => b'"',
                        b'\'' => b'\'',
                        other => {
                            return Err(format!(
                                "{}:{}: unknown escape '\\{}'",
                                line, col, other as char
                            ));
                        }
                    };
                    s.push(esc);
                    i += 1;
                    col += 1;
                } else {
                    if c == b'\n' {
                        line += 1;
                        col = 1;
                    } else {
                        col += 1;
                    }
                    s.push(c);
                    i += 1;
                }
            }
            if !closed {
                return Err(format!("{}:{}: unterminated string literal", span.line, span.col));
            }
            out.push(Token {
                kind: TokenKind::Str(s),
                span,
            });
            continue;
        }

        // Char literal -> Int(u64)
        if b == b'\'' {
            i += 1;
            col += 1;
            if i >= bytes.len() {
                return Err(format!("{}:{}: unterminated char literal", span.line, span.col));
            }
            let ch = if bytes[i] == b'\\' {
                i += 1;
                col += 1;
                if i >= bytes.len() {
                    return Err(format!("{}:{}: unterminated char escape", span.line, span.col));
                }
                let esc = match bytes[i] {
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'0' => 0,
                    b'\\' => b'\\',
                    b'\'' => b'\'',
                    b'"' => b'"',
                    other => {
                        return Err(format!(
                            "{}:{}: unknown char escape '\\{}'",
                            line, col, other as char
                        ));
                    }
                };
                i += 1;
                col += 1;
                esc
            } else {
                let c = bytes[i];
                i += 1;
                col += 1;
                c
            };
            if i >= bytes.len() || bytes[i] != b'\'' {
                return Err(format!("{}:{}: expected closing quote for char literal", line, col));
            }
            i += 1;
            col += 1;
            out.push(Token {
                kind: TokenKind::Int(ch as u64),
                span,
            });
            continue;
        }

        // Number literal (decimal or 0x hex, underscores allowed)
        if b.is_ascii_digit() {
            let mut val: u64 = 0;
            if b == b'0' && i + 1 < bytes.len() && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X') {
                i += 2;
                col += 2;
                let mut digits = 0usize;
                while i < bytes.len() {
                    let c = bytes[i];
                    if c == b'_' {
                        i += 1;
                        col += 1;
                        continue;
                    }
                    let d = match c {
                        b'0'..=b'9' => (c - b'0') as u64,
                        b'a'..=b'f' => (c - b'a' + 10) as u64,
                        b'A'..=b'F' => (c - b'A' + 10) as u64,
                        _ => break,
                    };
                    val = val
                        .checked_mul(16)
                        .and_then(|v| v.checked_add(d))
                        .ok_or_else(|| format!("{}:{}: hex literal overflow", span.line, span.col))?;
                    digits += 1;
                    i += 1;
                    col += 1;
                }
                if digits == 0 {
                    return Err(format!("{}:{}: empty hex literal", span.line, span.col));
                }
            } else {
                while i < bytes.len() {
                    let c = bytes[i];
                    if c == b'_' {
                        i += 1;
                        col += 1;
                        continue;
                    }
                    if !c.is_ascii_digit() {
                        break;
                    }
                    let d = (c - b'0') as u64;
                    val = val
                        .checked_mul(10)
                        .and_then(|v| v.checked_add(d))
                        .ok_or_else(|| format!("{}:{}: integer literal overflow", span.line, span.col))?;
                    i += 1;
                    col += 1;
                }
            }
            out.push(Token {
                kind: TokenKind::Int(val),
                span,
            });
            continue;
        }

        // Identifiers & keywords
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
                col += 1;
            }
            let text = &src[start..i];
            let kind = match text {
                "module" => TokenKind::Module,
                "pub" => TokenKind::Pub,
                "fn" => TokenKind::Fn,
                "const" => TokenKind::Const,
                "let" => TokenKind::Let,
                "mut" => TokenKind::Mut,
                "if" => TokenKind::If,
                "else" => TokenKind::Else,
                "while" => TokenKind::While,
                "break" => TokenKind::Break,
                "continue" => TokenKind::Continue,
                "return" => TokenKind::Return,
                "true" => TokenKind::True,
                "false" => TokenKind::False,
                "struct" => TokenKind::Struct,
                "enum" => TokenKind::Enum,
                "match" => TokenKind::Match,
                "as" => TokenKind::As,
                _ => TokenKind::Ident(text.to_string()),
            };
            out.push(Token { kind, span });
            continue;
        }

        // Two-char punctuation/operators
        let next = if i + 1 < bytes.len() { Some(bytes[i + 1]) } else { None };
        let two = match (b, next) {
            (b'-', Some(b'>')) => Some(TokenKind::Arrow),
            (b'=', Some(b'>')) => Some(TokenKind::FatArrow),
            (b':', Some(b':')) => Some(TokenKind::ColonColon),
            (b'=', Some(b'=')) => Some(TokenKind::EqEq),
            (b'!', Some(b'=')) => Some(TokenKind::NotEq),
            (b'<', Some(b'=')) => Some(TokenKind::Le),
            (b'>', Some(b'=')) => Some(TokenKind::Ge),
            (b'<', Some(b'<')) => Some(TokenKind::Shl),
            (b'>', Some(b'>')) => Some(TokenKind::Shr),
            (b'&', Some(b'&')) => Some(TokenKind::AmpAmp),
            (b'|', Some(b'|')) => Some(TokenKind::PipePipe),
            _ => None,
        };
        if let Some(kind) = two {
            i += 2;
            col += 2;
            out.push(Token { kind, span });
            continue;
        }

        // Single-char punctuation/operators
        let one = match b {
            b'(' => TokenKind::LParen,
            b')' => TokenKind::RParen,
            b'{' => TokenKind::LBrace,
            b'}' => TokenKind::RBrace,
            b'[' => TokenKind::LBracket,
            b']' => TokenKind::RBracket,
            b',' => TokenKind::Comma,
            b':' => TokenKind::Colon,
            b';' => TokenKind::Semi,
            b'.' => TokenKind::Dot,
            b'=' => TokenKind::Eq,
            b'<' => TokenKind::Lt,
            b'>' => TokenKind::Gt,
            b'+' => TokenKind::Plus,
            b'-' => TokenKind::Minus,
            b'*' => TokenKind::Star,
            b'/' => TokenKind::Slash,
            b'%' => TokenKind::Percent,
            b'&' => TokenKind::Amp,
            b'|' => TokenKind::Pipe,
            b'^' => TokenKind::Caret,
            b'!' => TokenKind::Bang,
            b'~' => TokenKind::Tilde,
            _ => {
                return Err(format!(
                    "{}:{}: unexpected character '{}' (0x{:02x})",
                    span.line, span.col, b as char, b
                ));
            }
        };
        i += 1;
        col += 1;
        out.push(Token { kind: one, span });
    }

    out.push(Token {
        kind: TokenKind::Eof,
        span: Span { line, col },
    });
    Ok(out)
}
