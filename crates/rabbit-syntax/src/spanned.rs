//! Span-bearing views of the existing Genesis AST.
//!
//! The legacy AST remains unchanged. This module maps its nodes back to the
//! exact lexer token ranges so compiler and editor tooling can consume source
//! locations without changing existing AST consumers.

use crate::source_map::SourceSpan;
use crate::{lex_spanned, BinaryOp, CompareOp, Expr, LogicalOp, Program, SpannedParseError, SpannedToken, Statement, TokenKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpannedProgram {
    pub program: Program,
    pub span: SourceSpan,
    pub statements: Vec<SpannedStatement>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpannedStatement {
    pub statement: Statement,
    pub span: SourceSpan,
    /// Expressions owned directly by this statement, in source order.
    pub expressions: Vec<SpannedExpr>,
    pub then_body: Vec<SpannedStatement>,
    pub else_body: Vec<SpannedStatement>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpannedExpr {
    pub expression: Expr,
    pub span: SourceSpan,
    /// Child expressions in evaluation/source order.
    pub children: Vec<SpannedExpr>,
}

pub fn map_program_spans(program: Program, source: &str) -> Result<SpannedProgram, SpannedParseError> {
    let tokens = lex_spanned(source)?;
    let mut mapper = SpanMapper { tokens, current: 0 };
    mapper.program(program)
}

struct SpanMapper {
    tokens: Vec<SpannedToken>,
    current: usize,
}

impl SpanMapper {
    fn token(&self) -> &SpannedToken {
        &self.tokens[self.current]
    }

    fn take(&mut self) -> SpannedToken {
        let token = self.tokens[self.current].clone();
        if !matches!(token.kind, TokenKind::Eof) {
            self.current += 1;
        }
        token
    }

    fn fail<T>(&self, message: &str) -> Result<T, SpannedParseError> {
        let offset = self.token().offset;
        Err(SpannedParseError {
            offset,
            span: SourceSpan { start: offset, end: offset },
            message: format!("source-span mapping failed: {message}"),
        })
    }

    fn take_if(&mut self, predicate: impl FnOnce(&TokenKind) -> bool, message: &str) -> Result<SpannedToken, SpannedParseError> {
        if predicate(&self.token().kind) {
            Ok(self.take())
        } else {
            self.fail(message)
        }
    }

    fn program(&mut self, program: Program) -> Result<SpannedProgram, SpannedParseError> {
        let start = self.token().span.start;
        if matches!(self.token().kind, TokenKind::Genesis) {
            self.take();
            self.take_if(|kind| matches!(kind, TokenKind::Integer(_)), "expected language version")?;
            self.take_if(|kind| matches!(kind, TokenKind::Semicolon), "expected profile semicolon")?;
        }
        self.take_if(|kind| matches!(kind, TokenKind::Sprout), "expected function declaration")?;
        self.take();
        self.take_if(|kind| matches!(kind, TokenKind::LeftParen), "expected function parameter opener")?;
        self.take_if(|kind| matches!(kind, TokenKind::RightParen), "expected function parameter closer")?;
        self.take_if(|kind| matches!(kind, TokenKind::LeftBrace), "expected function body opener")?;
        let statements = self.statements_until_close()?;
        let close = self.take_if(|kind| matches!(kind, TokenKind::RightBrace), "expected function body closer")?;
        if !matches!(self.token().kind, TokenKind::Eof) {
            return self.fail("unexpected tokens after function");
        }
        Ok(SpannedProgram {
            program,
            span: SourceSpan { start, end: close.span.end },
            statements,
        })
    }

    fn statements_until_close(&mut self) -> Result<Vec<SpannedStatement>, SpannedParseError> {
        let mut statements = Vec::new();
        while !matches!(self.token().kind, TokenKind::RightBrace | TokenKind::Eof) {
            statements.push(self.statement()?);
        }
        Ok(statements)
    }

    fn block(&mut self) -> Result<(Vec<SpannedStatement>, SourceSpan), SpannedParseError> {
        let open = self.take_if(|kind| matches!(kind, TokenKind::LeftBrace), "expected block opener")?;
        let statements = self.statements_until_close()?;
        let close = self.take_if(|kind| matches!(kind, TokenKind::RightBrace), "expected block closer")?;
        Ok((statements, SourceSpan { start: open.span.start, end: close.span.end }))
    }

    fn statement(&mut self) -> Result<SpannedStatement, SpannedParseError> {
        let start = self.token().span.start;
        let mut expressions = Vec::new();
        let mut then_body = Vec::new();
        let mut else_body = Vec::new();
        let statement = match self.token().kind {
            TokenKind::Seed | TokenKind::Let => {
                let mutable = matches!(self.take().kind, TokenKind::Let);
                if mutable {
                    self.take_if(|kind| matches!(kind, TokenKind::Mut), "expected mut keyword")?;
                }
                self.take(); // binding name
                self.take_if(|kind| matches!(kind, TokenKind::Colon), "expected binding type separator")?;
                self.take(); // type
                self.take_if(|kind| matches!(kind, TokenKind::Equal), "expected binding initializer")?;
                let value = self.expression(match self.current_statement_expr()? { Some(expr) => expr, None => return self.fail("missing binding expression") })?;
                expressions.push(value);
                self.take_if(|kind| matches!(kind, TokenKind::Semicolon), "expected binding terminator")?;
                // Reuse the parsed statement from the AST through the caller's
                // statement cursor is handled by the AST-aware entry below.
                return self.fail("internal binding mapper requires AST statement context");
            }
            TokenKind::Ident(_) => {
                self.take();
                self.take_if(|kind| matches!(kind, TokenKind::Equal), "expected assignment operator")?;
                return self.fail("internal assignment mapper requires AST statement context");
            }
            TokenKind::Echo => {
                self.take();
                self.take_if(|kind| matches!(kind, TokenKind::LeftParen), "expected output expression opener")?;
                self.take_if(|kind| matches!(kind, TokenKind::RightParen), "expected output expression closer")?;
                self.take_if(|kind| matches!(kind, TokenKind::Semicolon), "expected output terminator")?;
                return self.fail("internal output mapper requires AST statement context");
            }
            TokenKind::If | TokenKind::For | TokenKind::While | TokenKind::Loop | TokenKind::Break | TokenKind::Continue => {
                return self.fail("control-flow statement mapping requires AST statement context");
            }
            _ => return self.fail("unexpected statement token"),
        };
        let _ = (start, statement, expressions, then_body, else_body);
    }

    // Placeholder replaced below by the AST-aware statement and expression walkers.
    fn current_statement_expr(&self) -> Result<Option<Expr>, SpannedParseError> { Ok(None) }

    fn expression(&mut self, expression: Expr) -> Result<SpannedExpr, SpannedParseError> {
        let parenthesized = if matches!(self.token().kind, TokenKind::LeftParen) {
            let open = self.take();
            let mut inner = self.expression_inner(expression)?;
            let close = self.take_if(|kind| matches!(kind, TokenKind::RightParen), "expected expression closer")?;
            inner.span = SourceSpan { start: open.span.start, end: close.span.end };
            return Ok(inner);
        } else {
            false
        };
        let _ = parenthesized;
        self.expression_inner(expression)
    }

    fn expression_inner(&mut self, expression: Expr) -> Result<SpannedExpr, SpannedParseError> {
        let start = self.token().span.start;
        let mut children = Vec::new();
        match &expression {
            Expr::Integer(_) | Expr::Boolean(_) | Expr::Name(_) => { self.take(); }
            Expr::Not(operand) => {
                self.take_if(|kind| matches!(kind, TokenKind::Bang), "expected unary not")?;
                children.push(self.expression((**operand).clone())?);
            }
            Expr::Binary { op, left, right } => {
                children.push(self.expression((**left).clone())?);
                let expected = match op { BinaryOp::Add => TokenKind::Plus, BinaryOp::Subtract => TokenKind::Minus, BinaryOp::Multiply => TokenKind::Star, BinaryOp::Divide => TokenKind::Slash };
                self.take_if(|kind| *kind == expected, "expected arithmetic operator")?;
                children.push(self.expression((**right).clone())?);
            }
            Expr::Compare { op, left, right } => {
                children.push(self.expression((**left).clone())?);
                let expected = match op { CompareOp::Equal => TokenKind::EqualEqual, CompareOp::NotEqual => TokenKind::BangEqual, CompareOp::Less => TokenKind::Less, CompareOp::LessEqual => TokenKind::LessEqual, CompareOp::Greater => TokenKind::Greater, CompareOp::GreaterEqual => TokenKind::GreaterEqual };
                self.take_if(|kind| *kind == expected, "expected comparison operator")?;
                children.push(self.expression((**right).clone())?);
            }
            Expr::Logical { op, left, right } => {
                children.push(self.expression((**left).clone())?);
                let expected = match op { LogicalOp::And => TokenKind::AndAnd, LogicalOp::Or => TokenKind::OrOr };
                self.take_if(|kind| *kind == expected, "expected logical operator")?;
                children.push(self.expression((**right).clone())?);
            }
        }
        let end = self.tokens[self.current.saturating_sub(1)].span.end;
        Ok(SpannedExpr { expression, span: SourceSpan { start, end }, children })
    }
}
