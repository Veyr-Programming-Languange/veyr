//! Lexical analysis for VEYR source files.

use crate::diag::{Diagnostic, Span};

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Literals and identifiers
    Int(i64),
    Float(f64),
    String(String),
    /// Literal prefix of an interpolated string before its first `{expr}`.
    InterpStart(String),
    /// Literal segment between `}` and the next `{expr}` in an interpolated string.
    InterpMid(String),
    /// Literal suffix of an interpolated string after its last `{expr}`.
    InterpEnd(String),
    Ident(String),
    Underscore,

    // Keywords
    Fn,
    Let,
    Var,
    If,
    Else,
    While,
    For,
    Match,
    Struct,
    Enum,
    Group,
    Import,
    In,
    Return,
    Break,
    Continue,
    True,
    False,

    // Delimiters
    LParen,
    RParen,
    LBrace,
    RBrace,
    Comma,
    Colon,
    ColonColon,
    Semicolon,
    Newline,
    Dot,
    DotDot,
    DotDotEq,
    At,
    Arrow,
    FatArrow,

    // Operators
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Assign,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    AndAnd,
    OrOr,
    Bang,

    Eof,
}

impl TokenKind {
    pub fn describe(&self) -> String {
        match self {
            TokenKind::Int(n) => format!("`{n}`"),
            TokenKind::Float(f) => format!("`{f}`"),
            TokenKind::String(_) => "string literal".to_string(),
            TokenKind::InterpStart(_) | TokenKind::InterpMid(_) | TokenKind::InterpEnd(_) => {
                "interpolated string".to_string()
            }
            TokenKind::Ident(name) => format!("`{name}`"),
            TokenKind::Underscore => "`_`".to_string(),
            TokenKind::Fn => "`fun`".to_string(),
            TokenKind::Let => "`let`".to_string(),
            TokenKind::Var => "`var`".to_string(),
            TokenKind::If => "`if`".to_string(),
            TokenKind::Else => "`else`".to_string(),
            TokenKind::While => "`while`".to_string(),
            TokenKind::For => "`for`".to_string(),
            TokenKind::Match => "`match`".to_string(),
            TokenKind::Struct => "`struct`".to_string(),
            TokenKind::Enum => "`enum`".to_string(),
            TokenKind::Group => "`group`".to_string(),
            TokenKind::Import => "`import`".to_string(),
            TokenKind::In => "`in`".to_string(),
            TokenKind::Return => "`return`".to_string(),
            TokenKind::Break => "`break`".to_string(),
            TokenKind::Continue => "`continue`".to_string(),
            TokenKind::True => "`true`".to_string(),
            TokenKind::False => "`false`".to_string(),
            TokenKind::LParen => "`(`".to_string(),
            TokenKind::RParen => "`)`".to_string(),
            TokenKind::LBrace => "`{`".to_string(),
            TokenKind::RBrace => "`}`".to_string(),
            TokenKind::Comma => "`,`".to_string(),
            TokenKind::Colon => "`:`".to_string(),
            TokenKind::ColonColon => "`::`".to_string(),
            TokenKind::Semicolon => "`;`".to_string(),
            TokenKind::Newline => "newline".to_string(),
            TokenKind::Dot => "`.`".to_string(),
            TokenKind::DotDot => "`..`".to_string(),
            TokenKind::DotDotEq => "`..=`".to_string(),
            TokenKind::At => "`@`".to_string(),
            TokenKind::Arrow => "`->`".to_string(),
            TokenKind::FatArrow => "`=>`".to_string(),
            TokenKind::Plus => "`+`".to_string(),
            TokenKind::Minus => "`-`".to_string(),
            TokenKind::Star => "`*`".to_string(),
            TokenKind::Slash => "`/`".to_string(),
            TokenKind::Percent => "`%`".to_string(),
            TokenKind::Assign => "`=`".to_string(),
            TokenKind::EqEq => "`==`".to_string(),
            TokenKind::NotEq => "`!=`".to_string(),
            TokenKind::Lt => "`<`".to_string(),
            TokenKind::Le => "`<=`".to_string(),
            TokenKind::Gt => "`>`".to_string(),
            TokenKind::Ge => "`>=`".to_string(),
            TokenKind::AndAnd => "`&&`".to_string(),
            TokenKind::OrOr => "`||`".to_string(),
            TokenKind::Bang => "`!`".to_string(),
            TokenKind::Eof => "end of file".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
    tokens: Vec<Token>,
    errors: Vec<Diagnostic>,
}

impl<'a> Lexer<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            pos: 0,
            tokens: Vec::new(),
            errors: Vec::new(),
        }
    }

    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn peek_at(&self, n: usize) -> Option<char> {
        self.src[self.pos..].chars().nth(n)
    }

    fn peek_byte(&self) -> Option<u8> {
        self.src.as_bytes().get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn bump_byte(&mut self) -> Option<u8> {
        let b = self.peek_byte()?;
        self.pos += 1;
        Some(b)
    }

    fn error(&mut self, message: impl Into<String>, start: usize, end: usize) {
        self.errors.push(Diagnostic::error(message, Span::new(start, end)));
    }

    fn push(&mut self, kind: TokenKind, start: usize) {
        let span = Span::new(start, self.pos);
        self.tokens.push(Token { kind, span });
    }

    /// Skip whitespace and comments. When `emit_newlines` is true, each line
    /// break outside strings/comments (and one for a block comment that spans
    /// lines) produces a `Newline` token so the parser can end statements by
    /// line. Inside string interpolation expressions, newlines are plain
    /// whitespace.
    fn skip_trivia(&mut self, emit_newlines: bool) {
        loop {
            while let Some(c) = self.peek() {
                if c == '\n' {
                    let start = self.pos;
                    self.bump();
                    if emit_newlines {
                        self.push(TokenKind::Newline, start);
                    }
                } else if c.is_whitespace() {
                    self.bump();
                } else {
                    break;
                }
            }
            if self.peek_byte() == Some(b'/') && self.src.as_bytes().get(self.pos + 1) == Some(&b'/')
            {
                while let Some(c) = self.peek() {
                    if c == '\n' {
                        break;
                    }
                    self.bump();
                }
                continue;
            }
            if self.peek_byte() == Some(b'/') && self.src.as_bytes().get(self.pos + 1) == Some(&b'*')
            {
                let start = self.pos;
                self.pos += 2;
                let mut depth = 1usize;
                let mut had_newline = false;
                while depth > 0 {
                    match (self.peek_byte(), self.src.as_bytes().get(self.pos + 1).copied()) {
                        (Some(b'/'), Some(b'*')) => {
                            self.pos += 2;
                            depth += 1;
                        }
                        (Some(b'*'), Some(b'/')) => {
                            self.pos += 2;
                            depth -= 1;
                        }
                        (Some(b'\n'), _) => {
                            had_newline = true;
                            self.pos += 1;
                        }
                        (Some(_), _) => {
                            self.bump();
                        }
                        (None, _) => {
                            self.error("unterminated block comment", start, self.pos);
                            return;
                        }
                    }
                }
                if had_newline && emit_newlines {
                    let at = self.pos;
                    self.tokens.push(Token {
                        kind: TokenKind::Newline,
                        span: Span::new(at, at),
                    });
                }
                continue;
            }
            break;
        }
    }

    fn lex_ident(&mut self) {
        let start = self.pos;
        self.bump();
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == '_' {
                self.bump();
            } else {
                break;
            }
        }
        let text = &self.src[start..self.pos];
        if text == "_" {
            self.push(TokenKind::Underscore, start);
            return;
        }
        let kind = match text {
            "fun" => TokenKind::Fn,
            "let" => TokenKind::Let,
            "var" => TokenKind::Var,
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "while" => TokenKind::While,
            "for" => TokenKind::For,
            "match" => TokenKind::Match,
            "struct" => TokenKind::Struct,
            "enum" => TokenKind::Enum,
            "group" => TokenKind::Group,
            "import" => TokenKind::Import,
            "in" => TokenKind::In,
            "return" => TokenKind::Return,
            "break" => TokenKind::Break,
            "continue" => TokenKind::Continue,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            // Word-form logical operators, for readability.
            "and" => TokenKind::AndAnd,
            "or" => TokenKind::OrOr,
            "not" => TokenKind::Bang,
            _ => TokenKind::Ident(text.to_string()),
        };
        self.push(kind, start);
    }

    fn lex_number(&mut self) {
        let start = self.pos;
        let mut is_float = false;

        if self.peek_byte() == Some(b'0') {
            match self.peek_at(1) {
                Some('x') | Some('X') => {
                    self.pos += 2;
                    self.lex_radix_int(start, 16);
                    return;
                }
                Some('b') | Some('B') => {
                    self.pos += 2;
                    self.lex_radix_int(start, 2);
                    return;
                }
                Some('o') | Some('O') => {
                    self.pos += 2;
                    self.lex_radix_int(start, 8);
                    return;
                }
                _ => {}
            }
        }

        while let Some(c) = self.peek() {
            if c.is_ascii_digit() || c == '_' {
                self.bump();
            } else {
                break;
            }
        }
        if self.peek_byte() == Some(b'.') {
            if self.peek_at(1).is_some_and(|c| c.is_ascii_digit()) {
                is_float = true;
                self.bump();
                while let Some(c) = self.peek() {
                    if c.is_ascii_digit() || c == '_' {
                        self.bump();
                    } else {
                        break;
                    }
                }
            }
        }
        if matches!(self.peek(), Some('e') | Some('E')) {
            is_float = true;
            self.bump();
            if matches!(self.peek(), Some('+') | Some('-')) {
                self.bump();
            }
            let exp_start = self.pos;
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() || c == '_' {
                    self.bump();
                } else {
                    break;
                }
            }
            if self.pos == exp_start {
                self.error("expected digits after exponent in float literal", start, self.pos);
            }
        }

        let raw = &self.src[start..self.pos];
        let cleaned: String = raw.chars().filter(|c| *c != '_').collect();
        if is_float {
            match cleaned.parse::<f64>() {
                Ok(v) => self.push(TokenKind::Float(v), start),
                Err(_) => {
                    self.error(format!("invalid float literal `{raw}`"), start, self.pos);
                    self.push(TokenKind::Float(0.0), start);
                }
            }
        } else {
            match cleaned.parse::<i64>() {
                Ok(v) => self.push(TokenKind::Int(v), start),
                Err(_) => {
                    self.error(
                        format!("invalid integer literal `{raw}` (does not fit in Int)"),
                        start,
                        self.pos,
                    );
                    self.push(TokenKind::Int(0), start);
                }
            }
        }
        self.reject_number_suffix(start);
    }

    fn lex_radix_int(&mut self, start: usize, radix: u32) {
        let digits_start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == '_' {
                self.bump();
            } else {
                break;
            }
        }
        let digits_raw = &self.src[digits_start..self.pos];
        let cleaned: String = digits_raw.chars().filter(|c| *c != '_').collect();
        if cleaned.is_empty() {
            self.error(format!("expected digits after base-{radix} prefix"), start, self.pos);
            self.push(TokenKind::Int(0), start);
            return;
        }
        let valid = match radix {
            2 => cleaned.chars().all(|c| matches!(c, '0' | '1')),
            8 => cleaned.chars().all(|c| matches!(c, '0'..='7')),
            16 => cleaned.chars().all(|c| c.is_ascii_hexdigit()),
            _ => false,
        };
        if !valid {
            self.error(
                format!("invalid digit in base-{radix} integer literal"),
                start,
                self.pos,
            );
            self.push(TokenKind::Int(0), start);
            return;
        }
        match i64::from_str_radix(&cleaned, radix) {
            Ok(v) => self.push(TokenKind::Int(v), start),
            Err(_) => {
                self.error(
                    "integer literal does not fit in Int",
                    start,
                    self.pos,
                );
                self.push(TokenKind::Int(0), start);
            }
        }
        self.reject_number_suffix(start);
    }

    fn reject_number_suffix(&mut self, start: usize) {
        if self.peek().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') {
            while let Some(c) = self.peek() {
                if c.is_ascii_alphanumeric() || c == '_' {
                    self.bump();
                } else {
                    break;
                }
            }
            let raw = &self.src[start..self.pos];
            self.error(
                format!("invalid suffix on numeric literal `{raw}`; VEYR has no numeric suffixes"),
                start,
                self.pos,
            );
        }
    }

    fn lex_string_tokens(&mut self) {
        let start = self.pos;
        self.bump(); // opening quote
        let mut value = String::new();
        let mut any_interp = false;
        let mut seg_start = start;
        let mut terminated = false;
        loop {
            match self.peek() {
                None => break,
                Some('\n') | Some('\r') => break,
                Some('"') => {
                    self.bump();
                    terminated = true;
                    break;
                }
                Some('{') if self.peek_at(1) == Some('{') => {
                    self.bump();
                    self.bump();
                    value.push('{');
                }
                Some('}') if self.peek_at(1) == Some('}') => {
                    self.bump();
                    self.bump();
                    value.push('}');
                }
                Some('{') => {
                    self.bump();
                    let end = self.pos;
                    let text = std::mem::take(&mut value);
                    let kind = if any_interp {
                        TokenKind::InterpMid(text)
                    } else {
                        TokenKind::InterpStart(text)
                    };
                    any_interp = true;
                    self.tokens.push(Token {
                        kind,
                        span: Span::new(seg_start, end),
                    });
                    self.lex_interp_expr();
                    seg_start = self.pos;
                    value = String::new();
                }
                Some('\\') => {
                    self.bump();
                    match self.peek() {
                        Some('n') => {
                            self.bump();
                            value.push('\n');
                        }
                        Some('r') => {
                            self.bump();
                            value.push('\r');
                        }
                        Some('t') => {
                            self.bump();
                            value.push('\t');
                        }
                        Some('\\') => {
                            self.bump();
                            value.push('\\');
                        }
                        Some('"') => {
                            self.bump();
                            value.push('"');
                        }
                        Some('\'') => {
                            self.bump();
                            value.push('\'');
                        }
                        Some('{') => {
                            self.bump();
                            value.push('{');
                        }
                        Some('}') => {
                            self.bump();
                            value.push('}');
                        }
                        Some('0') => {
                            self.bump();
                            self.error(
                                "NUL bytes are not allowed in string literals",
                                self.pos - 1,
                                self.pos,
                            );
                            value.push('0');
                        }
                        Some(other) => {
                            let esc_start = self.pos;
                            self.bump();
                            self.error(
                                format!("unknown escape sequence `\\{other}`"),
                                esc_start,
                                self.pos,
                            );
                            value.push(other);
                        }
                        None => break,
                    }
                }
                Some(c) => {
                    self.bump();
                    value.push(c);
                }
            }
        }
        if !terminated {
            self.error("unterminated string literal", start, self.pos);
        }
        let end = self.pos;
        if any_interp {
            self.tokens.push(Token {
                kind: TokenKind::InterpEnd(value),
                span: Span::new(seg_start, end),
            });
        } else {
            self.tokens.push(Token {
                kind: TokenKind::String(value),
                span: Span::new(start, end),
            });
        }
    }

    fn lex_interp_expr(&mut self) {
        let mut depth = 0usize;
        loop {
            self.skip_trivia(false);
            let Some(c) = self.peek() else {
                let at = self.pos;
                self.error("unterminated string interpolation", at, at);
                self.push(TokenKind::RBrace, at);
                return;
            };
            if c == '}' && depth == 0 {
                let at = self.pos;
                self.bump();
                self.push(TokenKind::RBrace, at);
                return;
            }
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
            }
            self.lex_single_token();
        }
    }

    fn lex_single_token(&mut self) {
        let Some(c) = self.peek() else {
            return;
        };
        let start = self.pos;
        if c.is_ascii_alphabetic() || c == '_' {
            self.lex_ident();
            return;
        }
        if c.is_ascii_digit() {
            self.lex_number();
            return;
        }
        if c == '"' {
            self.lex_string_tokens();
            return;
        }
        let next = self.peek_at(1);
        if c == '.' && next == Some('.') && self.peek_at(2) == Some('=') {
            self.bump();
            self.bump();
            self.bump();
            self.push(TokenKind::DotDotEq, start);
            return;
        }
        let two = match (c, next) {
            ('-', Some('>')) => Some(TokenKind::Arrow),
            ('=', Some('>')) => Some(TokenKind::FatArrow),
            (':', Some(':')) => Some(TokenKind::ColonColon),
            ('=', Some('=')) => Some(TokenKind::EqEq),
            ('!', Some('=')) => Some(TokenKind::NotEq),
            ('<', Some('=')) => Some(TokenKind::Le),
            ('>', Some('=')) => Some(TokenKind::Ge),
            ('&', Some('&')) => Some(TokenKind::AndAnd),
            ('|', Some('|')) => Some(TokenKind::OrOr),
            ('.', Some('.')) => Some(TokenKind::DotDot),
            _ => None,
        };
        if let Some(kind) = two {
            self.bump();
            self.bump();
            self.push(kind, start);
            return;
        }
        let single = match c {
            '(' => Some(TokenKind::LParen),
            ')' => Some(TokenKind::RParen),
            '{' => Some(TokenKind::LBrace),
            '}' => Some(TokenKind::RBrace),
            ',' => Some(TokenKind::Comma),
            ':' => Some(TokenKind::Colon),
            ';' => Some(TokenKind::Semicolon),
            '.' => Some(TokenKind::Dot),
            '@' => Some(TokenKind::At),
            '+' => Some(TokenKind::Plus),
            '-' => Some(TokenKind::Minus),
            '*' => Some(TokenKind::Star),
            '/' => Some(TokenKind::Slash),
            '%' => Some(TokenKind::Percent),
            '=' => Some(TokenKind::Assign),
            '<' => Some(TokenKind::Lt),
            '>' => Some(TokenKind::Gt),
            '!' => Some(TokenKind::Bang),
            _ => None,
        };
        if let Some(kind) = single {
            self.bump_byte();
            self.push(kind, start);
            return;
        }
        // Report and consume the full character so we always make progress.
        self.bump();
        let hint = match c {
            '&' => " (did you mean `&&` or `and`?)",
            '|' => " (did you mean `||` or `or`?)",
            _ => "",
        };
        self.error(
            format!("unexpected character `{}`{hint}", c.escape_default()),
            start,
            self.pos,
        );
    }

    fn run(mut self) -> (Vec<Token>, Vec<Diagnostic>) {
        loop {
            self.skip_trivia(true);
            if self.peek().is_none() {
                break;
            }
            self.lex_single_token();
        }
        self.tokens.push(Token {
            kind: TokenKind::Eof,
            span: Span::new(self.pos, self.pos),
        });
        (self.tokens, self.errors)
    }
}

pub fn lex(source: &str) -> (Vec<Token>, Vec<Diagnostic>) {
    Lexer::new(source).run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<TokenKind> {
        let (tokens, errors) = lex(src);
        assert!(errors.is_empty(), "{errors:?}");
        tokens.into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn lexes_keywords_and_numbers() {
        let ks = kinds("fun main() { let x = 0x10 + 1_000; var y = 2.5; }");
        assert_eq!(ks[0], TokenKind::Fn);
        assert!(ks.contains(&TokenKind::Int(16)));
        assert!(ks.contains(&TokenKind::Int(1000)));
        assert!(ks.contains(&TokenKind::Float(2.5)));
    }

    #[test]
    fn lexes_string_escapes() {
        let ks = kinds(r#""a\nb\t\"c\\""#);
        assert_eq!(ks[0], TokenKind::String("a\nb\t\"c\\".to_string()));
    }

    #[test]
    fn reports_unknown_character() {
        let (_, errors) = lex("let x = ?;");
        assert_eq!(errors.len(), 1);
        assert!(errors[0].message.contains("unexpected character"));
    }

    #[test]
    fn lexes_dot_access_and_range_tokens() {
        let ks = kinds("siswa.berat .. ..=");
        assert_eq!(ks[..5], [
            TokenKind::Ident("siswa".to_string()),
            TokenKind::Dot,
            TokenKind::Ident("berat".to_string()),
            TokenKind::DotDot,
            TokenKind::DotDotEq,
        ]);
    }

    #[test]
    fn lexes_interpolated_string_parts() {
        let ks = kinds(r#""hi {x} and {{ok}}""#);
        assert_eq!(ks[0], TokenKind::InterpStart("hi ".to_string()));
        assert_eq!(ks[1], TokenKind::Ident("x".to_string()));
        assert_eq!(ks[2], TokenKind::RBrace);
        assert_eq!(ks[3], TokenKind::InterpEnd(" and {ok}".to_string()));
    }

    #[test]
    fn accepts_word_operators_and_fun_keyword() {
        let ks = kinds("fun f() { return not true and false or true; } fun g() {}");
        assert_eq!(ks[0], TokenKind::Fn);
        assert!(ks.contains(&TokenKind::Bang));
        assert!(ks.contains(&TokenKind::AndAnd));
        assert!(ks.contains(&TokenKind::OrOr));
        assert!(ks.iter().filter(|k| **k == TokenKind::Fn).count() == 2);
    }

    #[test]
    fn fn_and_func_are_not_function_keywords() {
        for src in ["fn f() {}", "func f() {}"] {
            let (tokens, errors) = lex(src);
            assert!(errors.is_empty(), "{errors:?}");
            assert!(
                matches!(&tokens[0].kind, TokenKind::Ident(name) if name == "fn" || name == "func"),
                "expected a plain identifier, got {:?}",
                tokens[0].kind
            );
        }
    }
}
