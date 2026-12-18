//! Recursive-descent parser with Pratt-style expression precedence.

use std::mem::discriminant;

use crate::ast::*;
use crate::diag::{Diagnostic, Span};
use crate::lexer::{Token, TokenKind};

pub fn parse(tokens: Vec<Token>, source_len: usize) -> (Program, Vec<Diagnostic>) {
    let mut parser = Parser {
        tokens,
        pos: 0,
        errors: Vec::new(),
    };
    let items = parser.parse_program();
    let span = Span::new(0, source_len);
    (Program { items, span }, parser.errors)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    errors: Vec<Diagnostic>,
}

enum StmtOrTail {
    Stmt(Stmt),
    Tail(Expr),
}

fn binop_info(kind: &TokenKind) -> Option<(BinOp, u8)> {
    Some(match kind {
        TokenKind::OrOr => (BinOp::Or, 1),
        TokenKind::AndAnd => (BinOp::And, 2),
        TokenKind::EqEq => (BinOp::Eq, 3),
        TokenKind::NotEq => (BinOp::Ne, 3),
        TokenKind::Lt => (BinOp::Lt, 4),
        TokenKind::Le => (BinOp::Le, 4),
        TokenKind::Gt => (BinOp::Gt, 4),
        TokenKind::Ge => (BinOp::Ge, 4),
        TokenKind::Plus => (BinOp::Add, 5),
        TokenKind::Minus => (BinOp::Sub, 5),
        TokenKind::Star => (BinOp::Mul, 6),
        TokenKind::Slash => (BinOp::Div, 6),
        TokenKind::Percent => (BinOp::Rem, 6),
        _ => return None,
    })
}

fn is_block_like(expr: &Expr) -> bool {
    matches!(
        expr.kind,
        ExprKind::Block(_)
            | ExprKind::If { .. }
            | ExprKind::Match { .. }
            | ExprKind::While { .. }
            | ExprKind::For { .. }
    )
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn peek_kind(&self) -> &TokenKind {
        &self.peek().kind
    }

    fn peek_at(&self, n: usize) -> &TokenKind {
        &self.tokens[(self.pos + n).min(self.tokens.len() - 1)].kind
    }

    fn advance(&mut self) -> Token {
        let tok = self.peek().clone();
        if !matches!(tok.kind, TokenKind::Eof) {
            self.pos += 1;
        }
        tok
    }

    fn check(&self, kind: &TokenKind) -> bool {
        discriminant(self.peek_kind()) == discriminant(kind)
    }

    fn eat(&mut self, kind: &TokenKind) -> Option<Token> {
        if self.check(kind) {
            Some(self.advance())
        } else {
            None
        }
    }

    fn error_here(&mut self, message: impl Into<String>) {
        let span = self.peek().span;
        self.errors.push(Diagnostic::error(message, span));
    }

    fn error_here_note(&mut self, message: impl Into<String>, note: impl Into<String>) {
        let span = self.peek().span;
        self.errors
            .push(Diagnostic::error(message, span).with_note(note));
    }

    /// Skip line-break tokens where line breaks carry no meaning.
    fn skip_newlines(&mut self) {
        while self.check(&TokenKind::Newline) {
            self.advance();
        }
    }

    /// Consume a statement terminator: `;`, a line break, or the end of a
    /// block/file. Returns the end position of the statement.
    fn consume_stmt_end(&mut self, what: &str) -> Result<usize, ()> {
        if let Some(tok) = self.eat(&TokenKind::Semicolon) {
            return Ok(tok.span.end);
        }
        if let Some(tok) = self.eat(&TokenKind::Newline) {
            return Ok(tok.span.start);
        }
        if self.check(&TokenKind::RBrace) || self.check(&TokenKind::Eof) {
            return Ok(self.peek().span.start);
        }
        let found = self.peek().kind.describe();
        let span = self.peek().span;
        self.errors.push(
            Diagnostic::error(
                format!("expected `;`, a newline, or `}}` after {what}, found {found}"),
                span,
            )
            .with_note("statements end at a newline or `;`; semicolons are optional"),
        );
        Err(())
    }

    fn expect(&mut self, kind: &TokenKind) -> Result<Token, ()> {
        if self.check(kind) {
            Ok(self.advance())
        } else {
            let found = self.peek().kind.describe();
            let mut diag =
                Diagnostic::error(format!("expected {}, found {}", kind.describe(), found), self.peek().span);
            if matches!(kind, TokenKind::Semicolon) {
                diag = diag.with_note("statements end with `;` (block expressions may omit it)");
            }
            self.errors.push(diag);
            Err(())
        }
    }

    fn expect_ident(&mut self, what: &str) -> Result<Ident, ()> {
        let found = self.peek().kind.describe();
        match self.peek_kind().clone() {
            TokenKind::Ident(name) => {
                let tok = self.advance();
                Ok(Ident::new(name, tok.span))
            }
            _ => {
                self.error_here(format!("expected {what}, found {found}"));
                Err(())
            }
        }
    }

    fn sync_item(&mut self) {
        loop {
            match self.peek_kind() {
                TokenKind::Eof => break,
                TokenKind::Fn | TokenKind::Struct | TokenKind::Enum | TokenKind::Group
                | TokenKind::Import => break,
                _ => {
                    self.advance();
                }
            }
        }
    }

    fn sync_stmt(&mut self) {
        loop {
            match self.peek_kind() {
                TokenKind::Eof | TokenKind::RBrace => break,
                TokenKind::Semicolon | TokenKind::Newline => {
                    self.advance();
                    break;
                }
                _ => {
                    self.advance();
                }
            }
        }
    }

    fn parse_program(&mut self) -> Vec<Item> {
        let mut items = Vec::new();
        loop {
            self.skip_newlines();
            match self.peek_kind() {
                TokenKind::Eof => break,
                TokenKind::Fn => match self.parse_function() {
                    Ok(f) => items.push(Item::Function(f)),
                    Err(()) => self.sync_item(),
                },
                TokenKind::Struct => match self.parse_struct() {
                    Ok(s) => items.push(Item::Struct(s)),
                    Err(()) => self.sync_item(),
                },
                TokenKind::Enum => match self.parse_enum() {
                    Ok(e) => items.push(Item::Enum(e)),
                    Err(()) => self.sync_item(),
                },
                TokenKind::Group => match self.parse_group() {
                    Ok(g) => items.push(Item::Group(g)),
                    Err(()) => self.sync_item(),
                },
                TokenKind::Import => match self.parse_import() {
                    Ok(i) => items.push(Item::Import(i)),
                    Err(()) => self.sync_item(),
                },
                _ => {
                    let found_token = self.peek_kind().clone();
                    if matches!(&found_token, TokenKind::Ident(name) if name == "fn" || name == "func") {
                        let name = match found_token {
                            TokenKind::Ident(name) => name,
                            _ => unreachable!(),
                        };
                        self.error_here(format!(
                            "VEYR uses `fun` to declare functions, not `{name}`"
                        ));
                    } else {
                        let found = found_token.describe();
                        self.error_here(format!(
                            "expected `fun`, `struct`, `enum`, `group`, or `import` at top level, found {found}"
                        ));
                    }
                    self.advance();
                    self.sync_item();
                }
            }
        }
        items
    }

    fn parse_import(&mut self) -> Result<ImportDef, ()> {
        let start = self.expect(&TokenKind::Import)?;
        let path = match self.peek_kind().clone() {
            TokenKind::String(path) => {
                self.advance();
                path
            }
            other => {
                let found = other.describe();
                self.error_here(format!(
                    "expected a string path after `import`, found {found}"
                ));
                return Err(());
            }
        };
        if path.is_empty() {
            self.error_here("import path cannot be empty");
            return Err(());
        }
        let end = match self.consume_stmt_end("`import`") {
            Ok(end) => end,
            Err(()) => return Err(()),
        };
        Ok(ImportDef {
            path,
            span: Span::new(start.span.start, end),
        })
    }

    fn parse_function(&mut self) -> Result<Function, ()> {
        let start = self.expect(&TokenKind::Fn)?;
        let name = self.expect_ident("function name")?;
        self.skip_newlines();
        self.expect(&TokenKind::LParen)?;
        self.skip_newlines();
        let mut params = Vec::new();
        if !self.check(&TokenKind::RParen) {
            loop {
                self.skip_newlines();
                if self.check(&TokenKind::RParen) {
                    break;
                }
                let pname = self.expect_ident("parameter name")?;
                self.expect(&TokenKind::Colon)?;
                let ty = self.parse_type()?;
                let span = pname.span.join(ty.span);
                params.push(Param {
                    name: pname,
                    ty,
                    span,
                });
                if self.eat(&TokenKind::Comma).is_some() {
                    self.skip_newlines();
                    continue;
                }
                if self.eat(&TokenKind::Newline).is_some() {
                    self.skip_newlines();
                    continue;
                }
                break;
            }
        }
        self.skip_newlines();
        self.expect(&TokenKind::RParen)?;
        self.skip_newlines();
        let ret = if self.eat(&TokenKind::Arrow).is_some() {
            self.skip_newlines();
            Some(self.parse_type()?)
        } else {
            None
        };
        self.skip_newlines();
        let body = self.parse_block()?;
        let span = Span::new(start.span.start, body.span.end);
        Ok(Function {
            name,
            params,
            ret,
            body,
            span,
        })
    }

    fn parse_type(&mut self) -> Result<TypeExpr, ()> {
        if self.check(&TokenKind::LParen) {
            let open = self.advance();
            let close = self.expect(&TokenKind::RParen)?;
            return Ok(TypeExpr {
                name: "Unit".to_string(),
                args: Vec::new(),
                span: open.span.join(close.span),
            });
        }
        let ident = self.expect_ident("type name")?;
        let mut args = Vec::new();
        let mut end = ident.span;
        if self.check(&TokenKind::Lt) {
            self.advance();
            loop {
                self.skip_newlines();
                if self.check(&TokenKind::Gt) {
                    break;
                }
                if self.check(&TokenKind::Eof) {
                    self.error_here("unexpected end of file; expected `>` to close type arguments");
                    return Err(());
                }
                let arg = self.parse_type()?;
                args.push(arg);
                if self.check(&TokenKind::Comma) {
                    self.advance();
                    self.skip_newlines();
                } else if self.eat(&TokenKind::Newline).is_some() {
                    self.skip_newlines();
                    continue;
                } else {
                    break;
                }
            }
            let close = self.expect(&TokenKind::Gt)?;
            end = close.span;
        }
        Ok(TypeExpr {
            name: ident.name,
            args,
            span: ident.span.join(end),
        })
    }

    fn parse_struct(&mut self) -> Result<StructDef, ()> {
        let start = self.expect(&TokenKind::Struct)?;
        let name = self.expect_ident("struct name")?;
        self.skip_newlines();
        self.expect(&TokenKind::LBrace)?;
        let mut fields = Vec::new();
        loop {
            self.skip_newlines();
            if self.check(&TokenKind::RBrace) {
                break;
            }
            if self.check(&TokenKind::Eof) {
                self.error_here("unexpected end of file; expected `}` to close struct");
                return Err(());
            }
            let fname = self.expect_ident("field name")?;
            self.expect(&TokenKind::Colon)?;
            let ty = self.parse_type()?;
            let span = fname.span.join(ty.span);
            fields.push(FieldDef {
                name: fname,
                ty,
                span,
            });
            if self.eat(&TokenKind::Comma).is_some() || self.eat(&TokenKind::Newline).is_some() {
                continue;
            }
            break;
        }
        let close = self.expect(&TokenKind::RBrace)?;
        Ok(StructDef {
            name,
            fields,
            span: Span::new(start.span.start, close.span.end),
        })
    }

    fn parse_enum(&mut self) -> Result<EnumDef, ()> {
        let start = self.expect(&TokenKind::Enum)?;
        let name = self.expect_ident("enum name")?;
        self.skip_newlines();
        self.expect(&TokenKind::LBrace)?;
        let mut variants = Vec::new();
        loop {
            self.skip_newlines();
            if self.check(&TokenKind::RBrace) {
                break;
            }
            if self.check(&TokenKind::Eof) {
                self.error_here("unexpected end of file; expected `}` to close enum");
                return Err(());
            }
            let vname = self.expect_ident("variant name")?;
            let mut fields = Vec::new();
            let mut end = vname.span.end;
            if self.eat(&TokenKind::LParen).is_some() {
                self.skip_newlines();
                if !self.check(&TokenKind::RParen) {
                    loop {
                        self.skip_newlines();
                        if self.check(&TokenKind::RParen) {
                            break;
                        }
                        let ty = self.parse_type()?;
                        end = ty.span.end;
                        fields.push(ty);
                        if self.eat(&TokenKind::Comma).is_some() {
                            self.skip_newlines();
                            continue;
                        }
                        if self.eat(&TokenKind::Newline).is_some() {
                            self.skip_newlines();
                            continue;
                        }
                        break;
                    }
                }
                let close = self.expect(&TokenKind::RParen)?;
                end = end.max(close.span.end);
            }
            variants.push(VariantDef {
                name: vname.clone(),
                fields,
                span: Span::new(vname.span.start, end),
            });
            if self.eat(&TokenKind::Comma).is_some() || self.eat(&TokenKind::Newline).is_some() {
                continue;
            }
            break;
        }
        let close = self.expect(&TokenKind::RBrace)?;
        Ok(EnumDef {
            name,
            variants,
            span: Span::new(start.span.start, close.span.end),
        })
    }

    fn parse_group(&mut self) -> Result<GroupDef, ()> {
        let start = self.expect(&TokenKind::Group)?;
        let name = self.expect_ident("group name")?;
        self.skip_newlines();
        self.expect(&TokenKind::LBrace)?;
        let mut fields = Vec::new();
        loop {
            self.skip_newlines();
            if self.check(&TokenKind::RBrace) {
                break;
            }
            if self.check(&TokenKind::Eof) {
                self.error_here("unexpected end of file; expected `}` to close group");
                return Err(());
            }
            if !self.check(&TokenKind::Let) && !self.check(&TokenKind::Var) {
                let found = self.peek().kind.describe();
                self.error_here(format!(
                    "expected `let` or `var` inside `group`, found {found}"
                ));
                // Skip the malformed member up to its terminator so the rest
                // of the group can still be parsed.
                while !self.check(&TokenKind::Semicolon)
                    && !self.check(&TokenKind::Newline)
                    && !self.check(&TokenKind::RBrace)
                    && !self.check(&TokenKind::Eof)
                {
                    self.advance();
                }
                if self.check(&TokenKind::Semicolon) || self.check(&TokenKind::Newline) {
                    self.advance();
                }
                continue;
            }
            let kw = self.advance();
            let mutable = matches!(kw.kind, TokenKind::Var);
            let fname = self.expect_ident("group member name")?;
            let ty = if self.eat(&TokenKind::Colon).is_some() {
                Some(self.parse_type()?)
            } else {
                None
            };
            self.skip_newlines();
            self.expect(&TokenKind::Assign)?;
            self.skip_newlines();
            let init = self.parse_expr(true)?;
            let end = match self.consume_stmt_end("a group member") {
                Ok(end) => end.max(init.span.end),
                Err(()) => return Err(()),
            };
            fields.push(GroupFieldDef {
                mutable,
                name: fname,
                ty,
                init,
                span: Span::new(kw.span.start, end),
            });
        }
        let close = self.expect(&TokenKind::RBrace)?;
        Ok(GroupDef {
            name,
            fields,
            span: Span::new(start.span.start, close.span.end),
        })
    }

    fn parse_block(&mut self) -> Result<Block, ()> {
        self.skip_newlines();
        let open = self.expect(&TokenKind::LBrace)?;
        let mut stmts = Vec::new();
        let mut tail = None;
        loop {
            self.skip_newlines();
            if self.check(&TokenKind::RBrace) {
                break;
            }
            if self.check(&TokenKind::Eof) {
                self.error_here("unexpected end of file; expected `}`");
                return Err(());
            }
            match self.parse_stmt() {
                Ok(StmtOrTail::Stmt(stmt)) => stmts.push(stmt),
                Ok(StmtOrTail::Tail(expr)) => {
                    tail = Some(Box::new(expr));
                    self.skip_newlines();
                    if !self.check(&TokenKind::RBrace) {
                        let found = self.peek().kind.describe();
                        self.error_here(format!(
                            "expected `}}` after tail expression, found {found}"
                        ));
                        return Err(());
                    }
                    break;
                }
                Err(()) => {
                    self.sync_stmt();
                    if self.check(&TokenKind::Eof) {
                        self.error_here("unexpected end of file; expected `}`");
                        return Err(());
                    }
                }
            }
        }
        let close = self.expect(&TokenKind::RBrace)?;
        Ok(Block {
            stmts,
            tail,
            span: Span::new(open.span.start, close.span.end),
        })
    }

    fn parse_stmt(&mut self) -> Result<StmtOrTail, ()> {
        if self.check(&TokenKind::Group) {
            let group = self.parse_group()?;
            return Ok(StmtOrTail::Stmt(Stmt::Group(group)));
        }
        if self.check(&TokenKind::Let) || self.check(&TokenKind::Var) {
            let kw = self.advance();
            let mutable = matches!(kw.kind, TokenKind::Var);
            if !mutable && matches!(self.peek_kind(), TokenKind::Ident(name) if name == "mut") {
                self.error_here(
                    "VEYR uses `var` for mutable variables; write `var name = ...` instead of `let mut name = ...`",
                );
                return Err(());
            }
            let name = self.expect_ident("variable name")?;
            let ty = if self.eat(&TokenKind::Colon).is_some() {
                Some(self.parse_type()?)
            } else {
                None
            };
            self.skip_newlines();
            self.expect(&TokenKind::Assign)?;
            self.skip_newlines();
            let init = self.parse_expr(true)?;
            let end = match self.consume_stmt_end("a `let`/`var` declaration") {
                Ok(end) => end.max(init.span.end),
                Err(()) => return Err(()),
            };
            return Ok(StmtOrTail::Stmt(Stmt::Let {
                mutable,
                name,
                ty,
                init,
                span: Span::new(kw.span.start, end),
            }));
        }

        let expr = self.parse_expr(true)?;
        let start = expr.span.start;
        if self.eat(&TokenKind::Assign).is_some() {
            self.skip_newlines();
            let value = self.parse_expr(true)?;
            let end = match self.consume_stmt_end("an assignment") {
                Ok(end) => end.max(value.span.end),
                Err(()) => return Err(()),
            };
            return Ok(StmtOrTail::Stmt(Stmt::Assign {
                target: expr,
                value,
                span: Span::new(start, end),
            }));
        }
        if self.eat(&TokenKind::Semicolon).is_some() {
            return Ok(StmtOrTail::Stmt(Stmt::Expr(expr)));
        }
        if self.check(&TokenKind::Newline) {
            self.skip_newlines();
            if self.check(&TokenKind::RBrace) {
                return Ok(StmtOrTail::Tail(expr));
            }
            return Ok(StmtOrTail::Stmt(Stmt::Expr(expr)));
        }
        if self.check(&TokenKind::RBrace) {
            return Ok(StmtOrTail::Tail(expr));
        }
        if is_block_like(&expr) {
            return Ok(StmtOrTail::Stmt(Stmt::Expr(expr)));
        }
        let found = self.peek().kind.describe();
        let span = self.peek().span;
        self.errors.push(
            Diagnostic::error(
                format!("expected `;`, a newline, or `}}` after expression, found {found}"),
                span,
            )
            .with_note("statements end at a newline or `;`; semicolons are optional"),
        );
        Err(())
    }

    fn parse_expr(&mut self, allow_struct: bool) -> Result<Expr, ()> {
        self.parse_binary(allow_struct, 1)
    }

    fn parse_binary(&mut self, allow_struct: bool, min_prec: u8) -> Result<Expr, ()> {
        let mut lhs = self.parse_unary(allow_struct)?;
        loop {
            // A binary operator at the start of the next line continues the
            // expression; otherwise the newline ends the statement.
            let mut look = 0usize;
            while matches!(self.peek_at(look), TokenKind::Newline) {
                look += 1;
            }
            let Some((_, _)) = binop_info(self.peek_at(look)) else {
                break;
            };
            let (op, prec) = binop_info(self.peek_at(look)).unwrap();
            if prec < min_prec {
                break;
            }
            if look > 0 {
                self.skip_newlines();
            }
            self.advance();
            self.skip_newlines();
            let rhs = self.parse_binary(allow_struct, prec + 1)?;
            let span = lhs.span.join(rhs.span);
            lhs = Expr {
                kind: ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                span,
            };
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self, allow_struct: bool) -> Result<Expr, ()> {
        if self.check(&TokenKind::Bang) || self.check(&TokenKind::Minus) {
            let tok = self.advance();
            let op = if matches!(tok.kind, TokenKind::Bang) {
                UnOp::Not
            } else {
                UnOp::Neg
            };
            self.skip_newlines();
            let expr = self.parse_unary(allow_struct)?;
            let span = tok.span.join(expr.span);
            return Ok(Expr {
                kind: ExprKind::Unary {
                    op,
                    expr: Box::new(expr),
                },
                span,
            });
        }
        self.parse_postfix(allow_struct)
    }

    fn parse_call_args(&mut self) -> Result<(Vec<Expr>, Span), ()> {
        self.skip_newlines();
        let mut args = Vec::new();
        if !self.check(&TokenKind::RParen) {
            loop {
                self.skip_newlines();
                if self.check(&TokenKind::RParen) {
                    break;
                }
                args.push(self.parse_expr(true)?);
                if self.eat(&TokenKind::Comma).is_some() {
                    self.skip_newlines();
                    continue;
                }
                if self.eat(&TokenKind::Newline).is_some() {
                    self.skip_newlines();
                    continue;
                }
                break;
            }
        }
        self.skip_newlines();
        let close = self.expect(&TokenKind::RParen)?;
        Ok((args, close.span))
    }

    fn parse_postfix(&mut self, allow_struct: bool) -> Result<Expr, ()> {
        let mut expr = self.parse_primary(allow_struct)?;
        loop {
            if self.check(&TokenKind::LParen) {
                self.advance();
                let (args, close_span) = self.parse_call_args()?;
                let span = Span::new(expr.span.start, close_span.end);
                expr = Expr {
                    kind: ExprKind::Call {
                        callee: Box::new(expr),
                        args,
                    },
                    span,
                };
            } else {
                // Allow a chained `.field`/`.method(...)` on the next line when
                // the line begins with a dot.
                let mut look = 0usize;
                while matches!(self.peek_at(look), TokenKind::Newline) {
                    look += 1;
                }
                if look > 0 && matches!(self.peek_at(look), TokenKind::Dot) {
                    self.skip_newlines();
                }
                if self.eat(&TokenKind::Dot).is_some() {
                    let field = self.expect_ident("field name after `.`")?;
                    let span = expr.span.join(field.span);
                    expr = Expr {
                        kind: ExprKind::Field {
                            base: Box::new(expr),
                            field,
                        },
                        span,
                    };
                } else {
                    break;
                }
            }
        }
        Ok(expr)
    }

    fn is_struct_lit_start(&self) -> bool {
        let mut n = 1usize;
        while matches!(self.peek_at(n), TokenKind::Newline) {
            n += 1;
        }
        matches!(self.peek_at(n), TokenKind::RBrace | TokenKind::Ident(_))
    }

    fn parse_struct_init(&mut self, name: Ident, start: Span) -> Result<Expr, ()> {
        self.expect(&TokenKind::LBrace)?;
        let mut fields = Vec::new();
        loop {
            self.skip_newlines();
            if self.check(&TokenKind::RBrace) {
                break;
            }
            if self.check(&TokenKind::Eof) {
                self.error_here("unexpected end of file; expected `}` to close struct literal");
                return Err(());
            }
            let fname = self.expect_ident("field name")?;
            let value = if self.eat(&TokenKind::Colon).is_some() {
                self.skip_newlines();
                self.parse_expr(true)?
            } else {
                // Shorthand: `Point { x }` means `Point { x: x }`.
                Expr {
                    kind: ExprKind::Ident(fname.name.clone()),
                    span: fname.span,
                }
            };
            fields.push(FieldInit {
                name: fname,
                value,
            });
            if self.eat(&TokenKind::Comma).is_some() {
                continue;
            }
            if self.eat(&TokenKind::Newline).is_some() {
                continue;
            }
            break;
        }
        self.skip_newlines();
        let close = self.expect(&TokenKind::RBrace)?;
        Ok(Expr {
            kind: ExprKind::StructInit { name, fields },
            span: start.join(close.span),
        })
    }

    fn parse_interpolation(&mut self) -> Result<Expr, ()> {
        let first = self.advance();
        let TokenKind::InterpStart(first_seg) = first.kind else {
            unreachable!();
        };
        let start = first.span;
        let mut parts: Vec<InterpPart> = Vec::new();
        let mut seg = first_seg;
        loop {
            if !seg.is_empty() {
                parts.push(InterpPart::Literal(seg));
            }
            if self.check(&TokenKind::RBrace) {
                self.error_here(
                    "empty string interpolation; write `{{` and `}}` for literal braces",
                );
                self.advance();
            } else {
                let expr = self.parse_expr(true)?;
                parts.push(InterpPart::Expr(Box::new(expr)));
                self.expect(&TokenKind::RBrace)?;
            }
            match self.peek_kind().clone() {
                TokenKind::InterpMid(next) => {
                    self.advance();
                    seg = next;
                }
                TokenKind::InterpEnd(next) => {
                    self.advance();
                    if !next.is_empty() {
                        parts.push(InterpPart::Literal(next));
                    }
                    break;
                }
                other => {
                    let found = other.describe();
                    self.error_here(format!(
                        "expected the rest of the interpolated string, found {found}"
                    ));
                    break;
                }
            }
        }
        let end = self.tokens[self.pos.saturating_sub(1)].span.end;
        Ok(Expr {
            kind: ExprKind::Interp(parts),
            span: Span::new(start.start, end),
        })
    }

    fn parse_primary(&mut self, allow_struct: bool) -> Result<Expr, ()> {
        match self.peek_kind().clone() {
            TokenKind::Int(n) => {
                let tok = self.advance();
                Ok(Expr {
                    kind: ExprKind::Int(n),
                    span: tok.span,
                })
            }
            TokenKind::Float(f) => {
                let tok = self.advance();
                Ok(Expr {
                    kind: ExprKind::Float(f),
                    span: tok.span,
                })
            }
            TokenKind::String(s) => {
                let tok = self.advance();
                Ok(Expr {
                    kind: ExprKind::String(s),
                    span: tok.span,
                })
            }
            TokenKind::InterpStart(_) => self.parse_interpolation(),
            TokenKind::True | TokenKind::False => {
                let tok = self.advance();
                let value = matches!(tok.kind, TokenKind::True);
                Ok(Expr {
                    kind: ExprKind::Bool(value),
                    span: tok.span,
                })
            }
            TokenKind::LParen => {
                let open = self.advance();
                self.skip_newlines();
                if let Some(close) = self.eat(&TokenKind::RParen) {
                    return Ok(Expr {
                        kind: ExprKind::Unit,
                        span: open.span.join(close.span),
                    });
                }
                let mut inner = self.parse_expr(true)?;
                self.skip_newlines();
                let close = self.expect(&TokenKind::RParen)?;
                inner.span = open.span.join(close.span);
                Ok(inner)
            }
            TokenKind::LBrace => {
                let block = self.parse_block()?;
                let span = block.span;
                Ok(Expr {
                    kind: ExprKind::Block(block),
                    span,
                })
            }
            TokenKind::If => self.parse_if(),
            TokenKind::While => {
                let kw = self.advance();
                self.skip_newlines();
                let cond = self.parse_expr(false)?;
                self.skip_newlines();
                let body = self.parse_block()?;
                let span = Span::new(kw.span.start, body.span.end);
                Ok(Expr {
                    kind: ExprKind::While {
                        cond: Box::new(cond),
                        body,
                    },
                    span,
                })
            }
            TokenKind::For => self.parse_for(),
            TokenKind::Match => self.parse_match(),
            TokenKind::Return => {
                let kw = self.advance();
                let operand = if self.check(&TokenKind::Semicolon)
                    || self.check(&TokenKind::Newline)
                    || self.check(&TokenKind::RBrace)
                    || self.check(&TokenKind::Comma)
                    || self.check(&TokenKind::RParen)
                    || self.check(&TokenKind::Eof)
                {
                    None
                } else {
                    Some(Box::new(self.parse_expr(true)?))
                };
                let span = match &operand {
                    Some(expr) => Span::new(kw.span.start, expr.span.end),
                    None => kw.span,
                };
                Ok(Expr {
                    kind: ExprKind::Return(operand),
                    span,
                })
            }
            TokenKind::Break => {
                let tok = self.advance();
                Ok(Expr {
                    kind: ExprKind::Break,
                    span: tok.span,
                })
            }
            TokenKind::Continue => {
                let tok = self.advance();
                Ok(Expr {
                    kind: ExprKind::Continue,
                    span: tok.span,
                })
            }
            TokenKind::At => {
                let at = self.advance();
                let group = self.expect_ident("group name after `@`")?;
                if self.eat(&TokenKind::ColonColon).is_none() {
                    self.error_here_note(
                        "expected `::` after group name in `@group::member`",
                        "use `@group::member` to access a group member",
                    );
                    return Err(());
                }
                let member = self.expect_ident("group member name after `::`")?;
                let span = Span::new(at.span.start, member.span.end);
                let base = Expr {
                    kind: ExprKind::Ident(group.name),
                    span: group.span,
                };
                Ok(Expr {
                    kind: ExprKind::Field {
                        base: Box::new(base),
                        field: member,
                    },
                    span,
                })
            }
            TokenKind::Ident(name) => {
                let tok = self.advance();
                if self.check(&TokenKind::ColonColon) {
                    self.error_here_note(
                        "`::` path syntax was removed",
                        "use `.` to access enum variants, for example `Shape.Circle(...)`",
                    );
                    return Err(());
                }
                if allow_struct && self.check(&TokenKind::LBrace) && self.is_struct_lit_start() {
                    return self.parse_struct_init(Ident::new(name, tok.span), tok.span);
                }
                Ok(Expr {
                    kind: ExprKind::Ident(name),
                    span: tok.span,
                })
            }
            TokenKind::Underscore => {
                self.error_here("wildcard `_` is only valid in patterns");
                Err(())
            }
            other => {
                self.error_here(format!("expected expression, found {}", other.describe()));
                Err(())
            }
        }
    }

    fn parse_if(&mut self) -> Result<Expr, ()> {
        let kw = self.expect(&TokenKind::If)?;
        self.skip_newlines();
        let cond = self.parse_expr(false)?;
        self.skip_newlines();
        let then_branch = self.parse_block()?;
        let mut end = then_branch.span.end;
        let mut else_found = self.eat(&TokenKind::Else).is_some();
        if !else_found && self.check(&TokenKind::Newline) {
            let save = self.pos;
            self.skip_newlines();
            if self.eat(&TokenKind::Else).is_some() {
                else_found = true;
            } else {
                self.pos = save;
            }
        }
        let else_branch = if else_found {
            self.skip_newlines();
            if self.check(&TokenKind::If) {
                let e = self.parse_if()?;
                end = e.span.end;
                Some(Box::new(e))
            } else {
                let block = self.parse_block()?;
                end = block.span.end;
                let span = block.span;
                Some(Box::new(Expr {
                    kind: ExprKind::Block(block),
                    span,
                }))
            }
        } else {
            None
        };
        Ok(Expr {
            kind: ExprKind::If {
                cond: Box::new(cond),
                then_branch,
                else_branch,
            },
            span: Span::new(kw.span.start, end),
        })
    }

    fn parse_for(&mut self) -> Result<Expr, ()> {
        let kw = self.expect(&TokenKind::For)?;
        self.skip_newlines();
        let var = self.expect_ident("loop variable name")?;
        self.skip_newlines();
        if self.eat(&TokenKind::In).is_none() {
            let found = self.peek().kind.describe();
            self.error_here(format!("expected `in` after `for` loop variable, found {found}"));
            return Err(());
        }
        self.skip_newlines();
        let first = self.parse_expr(false)?;
        let iter = if self.eat(&TokenKind::DotDot).is_some() {
            self.skip_newlines();
            let end = self.parse_expr(false)?;
            ForIter::Range {
                start: Box::new(first),
                end: Box::new(end),
                inclusive: false,
            }
        } else if self.eat(&TokenKind::DotDotEq).is_some() {
            self.skip_newlines();
            let end = self.parse_expr(false)?;
            ForIter::Range {
                start: Box::new(first),
                end: Box::new(end),
                inclusive: true,
            }
        } else {
            ForIter::List(Box::new(first))
        };
        self.skip_newlines();
        let body = self.parse_block()?;
        let span = Span::new(kw.span.start, body.span.end);
        Ok(Expr {
            kind: ExprKind::For { var, iter, body },
            span,
        })
    }

    fn parse_match(&mut self) -> Result<Expr, ()> {
        let kw = self.expect(&TokenKind::Match)?;
        self.skip_newlines();
        let scrutinee = self.parse_expr(false)?;
        self.skip_newlines();
        self.expect(&TokenKind::LBrace)?;
        let mut arms = Vec::new();
        loop {
            self.skip_newlines();
            if self.check(&TokenKind::RBrace) {
                break;
            }
            if self.check(&TokenKind::Eof) {
                self.error_here("unexpected end of file; expected `}` to close match");
                return Err(());
            }
            match self.parse_match_arm() {
                Ok(arm) => arms.push(arm),
                Err(()) => {
                    loop {
                        match self.peek_kind() {
                            TokenKind::Eof | TokenKind::RBrace => break,
                            TokenKind::Comma | TokenKind::Newline => {
                                self.advance();
                                break;
                            }
                            _ => {
                                self.advance();
                            }
                        }
                    }
                }
            }
        }
        let close = self.expect(&TokenKind::RBrace)?;
        Ok(Expr {
            kind: ExprKind::Match {
                scrutinee: Box::new(scrutinee),
                arms,
            },
            span: Span::new(kw.span.start, close.span.end),
        })
    }

    fn parse_match_arm(&mut self) -> Result<MatchArm, ()> {
        let pattern = self.parse_pattern()?;
        let start = pattern.span.start;
        let guard = if self.eat(&TokenKind::If).is_some() {
            self.skip_newlines();
            Some(self.parse_expr(true)?)
        } else {
            None
        };
        self.expect(&TokenKind::FatArrow)?;
        self.skip_newlines();
        let body = self.parse_expr(true)?;
        let end = body.span.end;
        // As in Rust, the comma after a block-like arm body is optional.
        let block_body = is_block_like(&body);
        if self.eat(&TokenKind::Comma).is_none()
            && !self.check(&TokenKind::RBrace)
            && !block_body
        {
            if self.eat(&TokenKind::Newline).is_some() {
                return Ok(MatchArm {
                    pattern,
                    guard,
                    body,
                    span: Span::new(start, end),
                });
            }
            let found = self.peek().kind.describe();
            self.error_here(format!(
                "expected `,`, a newline, or `}}` to close the match, found {found}"
            ));
            return Err(());
        }
        Ok(MatchArm {
            pattern,
            guard,
            body,
            span: Span::new(start, end),
        })
    }

    fn parse_pattern(&mut self) -> Result<Pattern, ()> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Underscore => {
                self.advance();
                Ok(Pattern {
                    kind: PatternKind::Wildcard,
                    span: tok.span,
                })
            }
            TokenKind::Int(n) => {
                self.advance();
                Ok(Pattern {
                    kind: PatternKind::Int(n),
                    span: tok.span,
                })
            }
            TokenKind::Float(f) => {
                self.advance();
                Ok(Pattern {
                    kind: PatternKind::Float(f),
                    span: tok.span,
                })
            }
            TokenKind::String(ref s) => {
                let s = s.clone();
                self.advance();
                Ok(Pattern {
                    kind: PatternKind::String(s),
                    span: tok.span,
                })
            }
            TokenKind::True | TokenKind::False => {
                self.advance();
                Ok(Pattern {
                    kind: PatternKind::Bool(matches!(tok.kind, TokenKind::True)),
                    span: tok.span,
                })
            }
            TokenKind::Minus => {
                self.advance();
                match self.peek_kind().clone() {
                    TokenKind::Int(n) => {
                        let num = self.advance();
                        Ok(Pattern {
                            kind: PatternKind::Int(n.wrapping_neg()),
                            span: tok.span.join(num.span),
                        })
                    }
                    TokenKind::Float(f) => {
                        let num = self.advance();
                        Ok(Pattern {
                            kind: PatternKind::Float(-f),
                            span: tok.span.join(num.span),
                        })
                    }
                    other => {
                        let found = other.describe();
                        self.error_here(format!(
                            "expected integer or float literal after `-` in pattern, found {found}"
                        ));
                        Err(())
                    }
                }
            }
            TokenKind::LParen => {
                let open = self.advance();
                let close = self.expect(&TokenKind::RParen)?;
                Ok(Pattern {
                    kind: PatternKind::Unit,
                    span: open.span.join(close.span),
                })
            }
            TokenKind::Ident(ref name) => {
                let name = name.clone();
                let name_tok = self.advance();
                if self.check(&TokenKind::ColonColon) {
                    self.error_here_note(
                        "`::` path syntax was removed",
                        "use `.` in patterns, for example `Shape.Circle(r)`",
                    );
                    return Err(());
                }
                if self.eat(&TokenKind::Dot).is_some() {
                    let variant = self.expect_ident("variant name after `.`")?;
                    let mut fields = Vec::new();
                    let mut end = variant.span.end;
                    self.skip_newlines();
                    if self.eat(&TokenKind::LParen).is_some() {
                        self.skip_newlines();
                        if !self.check(&TokenKind::RParen) {
                            loop {
                                self.skip_newlines();
                                if self.check(&TokenKind::RParen) {
                                    break;
                                }
                                let pat = self.parse_pattern()?;
                                end = end.max(pat.span.end);
                                fields.push(pat);
                                if self.eat(&TokenKind::Comma).is_some() {
                                    self.skip_newlines();
                                    continue;
                                }
                                if self.eat(&TokenKind::Newline).is_some() {
                                    self.skip_newlines();
                                    continue;
                                }
                                break;
                            }
                        }
                        self.skip_newlines();
                        let close = self.expect(&TokenKind::RParen)?;
                        end = end.max(close.span.end);
                    }
                    Ok(Pattern {
                        kind: PatternKind::Enum {
                            enum_name: name,
                            variant: variant.name,
                            fields,
                        },
                        span: Span::new(name_tok.span.start, end),
                    })
                } else if self.eat(&TokenKind::LBrace).is_some() {
                    let mut fields = Vec::new();
                    loop {
                        self.skip_newlines();
                        if self.check(&TokenKind::RBrace) {
                            break;
                        }
                        if self.check(&TokenKind::Eof) {
                            self.error_here(
                                "unexpected end of file; expected `}` to close struct pattern",
                            );
                            return Err(());
                        }
                        let fname = self.expect_ident("field name")?;
                        let pat = if self.eat(&TokenKind::Colon).is_some() {
                            self.parse_pattern()?
                        } else {
                            Pattern {
                                kind: PatternKind::Binding(fname.name.clone()),
                                span: fname.span,
                            }
                        };
                        fields.push(PatternField {
                            name: fname,
                            pattern: pat,
                        });
                        if self.eat(&TokenKind::Comma).is_some() {
                            continue;
                        }
                        if self.eat(&TokenKind::Newline).is_some() {
                            continue;
                        }
                        break;
                    }
                    self.skip_newlines();
                    let close = self.expect(&TokenKind::RBrace)?;
                    Ok(Pattern {
                        kind: PatternKind::Struct { name, fields },
                        span: name_tok.span.join(close.span),
                    })
                } else {
                    Ok(Pattern {
                        kind: PatternKind::Binding(name),
                        span: name_tok.span,
                    })
                }
            }
            other => {
                self.error_here(format!("expected pattern, found {}", other.describe()));
                Err(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;

    fn parse_src(src: &str) -> (Program, Vec<Diagnostic>) {
        let (tokens, lex_errors) = lex(src);
        assert!(lex_errors.is_empty(), "{lex_errors:?}");
        parse(tokens, src.len())
    }

    #[test]
    fn parses_function_and_control_flow() {
        let src = r#"
fun main() {
    let x: Int = 1 + 2 * 3;
    var i = 0;
    while i < x {
        i = i + 1;
    }
    println(if i == x { "ok" } else { "bad" });
}
"#;
        let (program, errors) = parse_src(src);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(program.items.len(), 1);
    }

    #[test]
    fn parses_enum_match_struct() {
        let src = r#"
struct Point { x: Int, y: Int }
enum Shape { Circle(Float), Rect(Float, Float), Empty }

fun area(s: Shape) -> Float {
    match s {
        Shape.Circle(r) => 3.14 * r * r,
        Shape.Rect(w, h) => w * h,
        Shape.Empty => 0.0,
    }
}

fun main() {
    let p = Point { x: 1, y: 2 };
    println(p.x);
}
"#;
        let (program, errors) = parse_src(src);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(program.items.len(), 4);
    }

    #[test]
    fn if_condition_does_not_parse_as_struct_literal() {
        let src = "fun main() { let flag = true; if flag { println(1); } }";
        let (_, errors) = parse_src(src);
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn allows_newline_and_brace_statement_endings() {
        let src = "fun main() {\n    let x = 1\n    let y = 2 }\n";
        let (_, errors) = parse_src(src);
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn allows_block_match_arms_without_commas() {
        let src = r#"
fun main() {
    let n = match 1 {
        -1 => { println("neg"); 0 }
        1 => { println("one"); 1 }
        _ => 2,
    };
    println(n);
}
"#;
        let (_, errors) = parse_src(src);
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn parses_struct_literal_shorthand() {
        let src = r#"
struct Point { x: Int, y: Int }
fun main() {
    let x = 1;
    let y = 2;
    let p = Point { x, y };
    let q = Point { x, y: 3 };
    println(p.x + q.y);
}
"#;
        let (_, errors) = parse_src(src);
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn suggests_var_for_let_mut() {
        let (_, errors) = parse_src("fun main() { let mut x = 1; x = 2; }");
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].message.contains("`var`"), "{errors:?}");
    }

    #[test]
    fn missing_statement_separator_has_hint() {
        let (_, errors) = parse_src("fun main() { let x = 1 println(x); }");
        assert!(!errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn parses_global_and_local_groups() {
        let src = r#"
group config {
    let title = "demo";
    var count: Int = 0;
}
fun main() {
    group local {
        var x = config.count + 1;
    }
    local.x = local.x + 1;
    println(local.x);
}
"#;
        let (program, errors) = parse_src(src);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(program.items.len(), 2);
        let Item::Group(group) = &program.items[0] else {
            panic!("expected group item");
        };
        assert_eq!(group.fields.len(), 2);
        assert!(group.fields[1].mutable);
        assert!(group.fields[1].ty.is_some());
    }

    #[test]
    fn rejects_fn_and_func_with_migration_hint() {
        for keyword in ["fn", "func"] {
            let src = format!("{keyword} main() {{}}");
            let (_, errors) = parse_src(&src);
            assert!(
                errors
                    .iter()
                    .any(|e| e.message.contains("uses `fun` to declare functions")),
                "{errors:?}"
            );
        }
    }

    #[test]
    fn parses_group_dot_and_at_access() {
        let src = r#"
group siswa {
    var berat = 40;
}
fun main() {
    siswa.berat = siswa.berat + 1;
    println(siswa.berat);
    println(@siswa::berat);
    @siswa::berat = @siswa::berat + 1;
    println(@siswa::berat);
}
"#;
        let (program, errors) = parse_src(src);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(program.items.len(), 2);
    }

    #[test]
    fn at_group_access_requires_double_colon_and_enum_keeps_dot_hint() {
        let (_, errors) = parse_src("fun main() { println(@siswa.berat); }");
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("expected `::` after group name")),
            "{errors:?}"
        );
        let (_, errors) = parse_src("fun main() { let c = Color::Red; }");
        assert!(
            errors.iter().any(|e| e.message.contains("`::` path syntax was removed")),
            "{errors:?}"
        );
    }

    #[test]
    fn rejects_non_variable_inside_group() {
        let (_, errors) = parse_src(
            "group g { println(1); let x = 1; }\nfun main() { }",
        );
        assert!(
            errors.iter().any(|e| e.message.contains("expected `let` or `var` inside `group`")),
            "{errors:?}"
        );
    }
}
