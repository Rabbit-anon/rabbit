//! Minimal RABBIT core language implementation (core-0).
//!
//! A dependency-free lexer, recursive-descent parser, AST, diagnostics, and
//! deterministic tree-walking interpreter. This is the executable reference
//! for the `core-0` language profile defined in spec/CORE_LANGUAGE_MINIMAL.md.

use std::collections::HashMap;

////////////////////////////////////////////////////////////////////////////////
// Phases and diagnostics

/// Phase in which an error was detected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Parse,
    Type,
    Runtime,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Parse => "parse",
            Phase::Type => "type",
            Phase::Runtime => "runtime",
        }
    }
}

/// A structured diagnostic with phase, code, message, and optional byte offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub phase: Phase,
    pub code: &'static str,
    pub message: String,
    pub byte_offset: Option<usize>,
}

impl Diagnostic {
    fn parse(code: &'static str, message: impl Into<String>, offset: usize) -> Self {
        Self { phase: Phase::Parse, code, message: message.into(), byte_offset: Some(offset) }
    }
    fn type_error(code: &'static str, message: impl Into<String>, offset: Option<usize>) -> Self {
        Self { phase: Phase::Type, code, message: message.into(), byte_offset: offset }
    }
    fn runtime_error(code: &'static str, message: impl Into<String>, offset: Option<usize>) -> Self {
        Self { phase: Phase::Runtime, code, message: message.into(), byte_offset: offset }
    }
}

////////////////////////////////////////////////////////////////////////////////
// Values

/// A runtime value in core-0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Int(i64),
    Bool(bool),
}

impl Value {
    pub fn as_int(&self) -> Option<i64> { match self { Value::Int(n) => Some(*n), _ => None } }
    pub fn as_bool(&self) -> Option<bool> { match self { Value::Bool(b) => Some(*b), _ => None } }
    pub fn type_name(self) -> &'static str { match self { Value::Int(_) => "Int", Value::Bool(_) => "Bool" } }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self { Value::Int(n) => write!(f, "{n}"), Value::Bool(b) => write!(f, "{}", if *b { "true" } else { "false" }) }
    }
}

////////////////////////////////////////////////////////////////////////////////
// AST

/// A complete program: top-level declarations plus a main block.
#[derive(Debug, Clone)]
pub struct Program {
    pub declarations: Vec<Declaration>,
    pub main: Block,
}

/// Top-level declaration: a binding (seed or let mut).
#[derive(Debug, Clone)]
pub enum Declaration {
    SeedBinding { name: String, ty: Type, value: Expression, span: SourceSpan },
    MutBinding { name: String, ty: Type, value: Expression, span: SourceSpan },
}

/// A statement within a block.
#[derive(Debug, Clone)]
pub enum Statement {
    SeedBinding { name: String, ty: Type, value: Expression, span: SourceSpan },
    MutBinding { name: String, ty: Type, value: Expression, span: SourceSpan },
    Assignment { name: String, value: Expression, span: SourceSpan },
    Output { expression: Expression, span: SourceSpan },
    If { condition: Expression, then_branch: Block, else_branch: Option<Block>, span: SourceSpan },
    For { variable: String, start: Expression, end: Expression, body: Block, span: SourceSpan },
    While { condition: Expression, body: Block, span: SourceSpan },
    Loop { body: Block, span: SourceSpan },
    Break { span: SourceSpan },
    Continue { span: SourceSpan },
}

/// A block of statements enclosed in braces.
#[derive(Debug, Clone, Default)]
pub struct Block {
    pub statements: Vec<Statement>,
    pub span: SourceSpan,
}

/// A type annotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    Int,
    Bool,
}

impl Type {
    pub fn name(self) -> &'static str { match self { Type::Int => "Int", Type::Bool => "Bool" } }
}

/// An expression.
#[derive(Debug, Clone)]
pub enum Expression {
    Literal(Value, SourceSpan),
    Identifier(String, SourceSpan),
    Unary { op: UnaryOp, operand: Box<Expression>, span: SourceSpan },
    Binary { op: BinaryOp, left: Box<Expression>, right: Box<Expression>, span: SourceSpan },
    Call { name: String, args: Vec<Expression>, span: SourceSpan },
    PostfixQuestion { inner: Box<Expression>, span: SourceSpan },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp { Negate, Not }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add, Subtract, Multiply, Divide, Remainder,
    Less, LessEqual, Greater, GreaterEqual, Equal, NotEqual,
    And, Or,
}

////////////////////////////////////////////////////////////////////////////////
// Source spans

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SourceSpan {
    pub start_byte: usize,
    pub end_byte: usize,
}

impl SourceSpan {
    pub const fn new(start_byte: usize, end_byte: usize) -> Self { Self { start_byte, end_byte } }
}

////////////////////////////////////////////////////////////////////////////////
// Tokens

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Ident(String), Integer(i64),
    Sprout, Seed, Echo, Let, Mut, If, Else, For, In,
    While, Loop, Break, Continue,
    IntType, BoolType, True, False,
    LeftParen, RightParen, LeftBrace, RightBrace,
    Colon, Semicolon, Equal, EqualEqual,
    Bang, BangEqual, AndAnd, OrOr,
    Less, LessEqual, Greater, GreaterEqual, DotDot,
    Plus, Minus, Star, Slash, Percent,
    Question, Eof,
}

#[derive(Debug, Clone)]
struct Token {
    kind: TokenKind,
    offset: usize,
}

////////////////////////////////////////////////////////////////////////////////
// Lexer

pub struct Lexer {
    source: String,
    bytes: Vec<u8>,
    pos: usize,
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        Self { source: source.to_string(), bytes: source.as_bytes().to_vec(), pos: 0 }
    }

    fn peek(&self) -> Option<u8> { self.bytes.get(self.pos).copied() }
    fn peek_next(&self) -> Option<u8> { self.bytes.get(self.pos + 1).copied() }
    fn advance(&mut self) -> Option<u8> {
        let b = self.bytes.get(self.pos).copied();
        self.pos += 1;
        b
    }
    fn skip_whitespace(&mut self) {
        while let Some(b) = self.peek() {
            match b {
                b' ' | b'\t' | b'\r' | b'\n' => { self.advance(); }
                b'/' if self.peek_next() == Some(b'/') => {
                    self.advance(); self.advance();
                    while let Some(b) = self.peek() {
                        if b == b'\n' { break; }
                        self.advance();
                    }
                }
                _ => break,
            }
        }
    }

    fn lex(&mut self) -> Result<Vec<Token>, Diagnostic> {
        let mut tokens = Vec::new();
        loop {
            self.skip_whitespace();
            let offset = self.pos;
            let b = match self.peek() {
                Some(b) => b,
                None => break,
            };
            let token = match b {
                b'(' => { self.advance(); Token { kind: TokenKind::LeftParen, offset } }
                b')' => { self.advance(); Token { kind: TokenKind::RightParen, offset } }
                b'{' => { self.advance(); Token { kind: TokenKind::LeftBrace, offset } }
                b'}' => { self.advance(); Token { kind: TokenKind::RightBrace, offset } }
                b';' => { self.advance(); Token { kind: TokenKind::Semicolon, offset } }
                b':' => { self.advance(); Token { kind: TokenKind::Colon, offset } }
                b'=' => {
                    self.advance();
                    if self.peek() == Some(b'=') { self.advance(); Token { kind: TokenKind::EqualEqual, offset } }
                    else { Token { kind: TokenKind::Equal, offset } }
                }
                b'!' => {
                    self.advance();
                    if self.peek() == Some(b'=') { self.advance(); Token { kind: TokenKind::BangEqual, offset } }
                    else { Token { kind: TokenKind::Bang, offset } }
                }
                b'&' if self.peek_next() == Some(b'&') => { self.advance(); self.advance(); Token { kind: TokenKind::AndAnd, offset } }
                b'|' if self.peek_next() == Some(b'|') => { self.advance(); self.advance(); Token { kind: TokenKind::OrOr, offset } }
                b'<' => {
                    self.advance();
                    if self.peek() == Some(b'=') { self.advance(); Token { kind: TokenKind::LessEqual, offset } }
                    else { Token { kind: TokenKind::Less, offset } }
                }
                b'>' => {
                    self.advance();
                    if self.peek() == Some(b'=') { self.advance(); Token { kind: TokenKind::GreaterEqual, offset } }
                    else { Token { kind: TokenKind::Greater, offset } }
                }
                b'.' if self.peek_next() == Some(b'.') => { self.advance(); self.advance(); Token { kind: TokenKind::DotDot, offset } }
                b'+' => { self.advance(); Token { kind: TokenKind::Plus, offset } }
                b'-' => { self.advance(); Token { kind: TokenKind::Minus, offset } }
                b'*' => { self.advance(); Token { kind: TokenKind::Star, offset } }
                b'/' => { self.advance(); Token { kind: TokenKind::Slash, offset } }
                b'%' => { self.advance(); Token { kind: TokenKind::Percent, offset } }
                b'?' => { self.advance(); Token { kind: TokenKind::Question, offset } }
                b'0'..=b'9' => {
                    let start = self.pos;
                    while let Some(d) = self.peek() { if d.is_ascii_digit() { self.advance(); } else { break; } }
                    let text = &self.source[start..self.pos];
                    let value: i64 = text.parse().map_err(|_| Diagnostic::parse("ParseError", format!("integer literal out of range: {text}"), start))?;
                    Token { kind: TokenKind::Integer(value), offset: start }
                }
                b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                    let start = self.pos;
                    while let Some(c) = self.peek() { if c.is_ascii_alphanumeric() || c == b'_' { self.advance(); } else { break; } }
                    let text = &self.source[start..self.pos];
                    let kind = match text {
                        "sprout" => TokenKind::Sprout, "seed" => TokenKind::Seed, "echo" => TokenKind::Echo,
                        "let" => TokenKind::Let, "mut" => TokenKind::Mut,
                        "if" => TokenKind::If, "else" => TokenKind::Else,
                        "for" => TokenKind::For, "in" => TokenKind::In,
                        "while" => TokenKind::While, "loop" => TokenKind::Loop,
                        "break" => TokenKind::Break, "continue" => TokenKind::Continue,
                        "Int" => TokenKind::IntType, "Bool" => TokenKind::BoolType,
                        "true" => TokenKind::True, "false" => TokenKind::False,
                        _ => TokenKind::Ident(text.to_string()),
                    };
                    Token { kind, offset: start }
                }
                _ => return Err(Diagnostic::parse("ParseError", format!("unexpected character: {:?}", b as char), offset)),
            };
            tokens.push(token);
        }
        tokens.push(Token { kind: TokenKind::Eof, offset: self.pos });
        Ok(tokens)
    }
}

////////////////////////////////////////////////////////////////////////////////
// Parser

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self { Self { tokens, pos: 0 } }

    fn peek(&self) -> &Token { &self.tokens[self.pos] }
    fn advance(&mut self) -> Token { let t = self.tokens[self.pos].clone(); if self.pos < self.tokens.len() - 1 { self.pos += 1; } t }
    fn match_token(&mut self, kind: TokenKind) -> bool {
        if self.peek().kind == kind { self.advance(); true } else { false }
    }
    fn expect(&mut self, kind: TokenKind, message: &str) -> Result<Token, Diagnostic> {
        if self.peek().kind == kind { Ok(self.advance()) } else {
            let tok = self.peek();
            Err(Diagnostic::parse("ParseError", format!("{message}, found {:?}", tok.kind), tok.offset))
        }
    }
    fn span_of(&self, start: usize, end: usize) -> SourceSpan { SourceSpan::new(start, end) }

    pub fn parse(&mut self) -> Result<Program, Diagnostic> {
        let mut declarations = Vec::new();
        loop {
            match &self.peek().kind {
                TokenKind::Sprout => break,
                TokenKind::Seed | TokenKind::Let => declarations.push(self.parse_declaration()?),
                TokenKind::Eof => return Err(Diagnostic::parse("ParseError", "expected 'sprout main()', reached end of file", self.peek().offset)),
                _ => return Err(Diagnostic::parse("ParseError", "expected declaration or 'sprout main()'", self.peek().offset)),
            }
        }
        let main = self.parse_main()?;
        Ok(Program { declarations, main })
    }

    fn parse_declaration(&mut self) -> Result<Declaration, Diagnostic> {
        let start = self.peek().offset;
        if self.match_token(TokenKind::Seed) {
            let name = self.expect_identifier()?;
            self.expect(TokenKind::Colon, "expected ':' after binding name")?;
            let ty = self.parse_type()?;
            self.expect(TokenKind::Equal, "expected '=' after type annotation")?;
            let value = self.parse_expression()?;
            self.expect(TokenKind::Semicolon, "expected ';' after declaration")?;
            Ok(Declaration::SeedBinding { name, ty, value, span: self.span_of(start, self.peek().offset) })
        } else if self.match_token(TokenKind::Let) {
            self.expect(TokenKind::Mut, "expected 'mut' after 'let'")?;
            let name = self.expect_identifier()?;
            self.expect(TokenKind::Colon, "expected ':' after binding name")?;
            let ty = self.parse_type()?;
            self.expect(TokenKind::Equal, "expected '=' after type annotation")?;
            let value = self.parse_expression()?;
            self.expect(TokenKind::Semicolon, "expected ';' after declaration")?;
            Ok(Declaration::MutBinding { name, ty, value, span: self.span_of(start, self.peek().offset) })
        } else {
            let tok = self.peek();
            Err(Diagnostic::parse("ParseError", "expected 'seed' or 'let mut'", tok.offset))
        }
    }

    fn parse_main(&mut self) -> Result<Block, Diagnostic> {
        let _start = self.peek().offset;
        self.expect(TokenKind::Sprout, "expected 'sprout'")?;
        self.expect_identifier_named("main", "expected 'main' after 'sprout'")?;
        self.expect(TokenKind::LeftParen, "expected '(' after 'main'")?;
        self.expect(TokenKind::RightParen, "expected ')' after 'main'")?;
        self.parse_block()
    }

    fn parse_block(&mut self) -> Result<Block, Diagnostic> {
        let start = self.peek().offset;
        self.expect(TokenKind::LeftBrace, "expected '{'")?;
        let mut statements = Vec::new();
        while !self.match_token(TokenKind::RightBrace) {
            statements.push(self.parse_statement()?);
        }
        Ok(Block { statements, span: self.span_of(start, self.peek().offset) })
    }

    fn parse_statement(&mut self) -> Result<Statement, Diagnostic> {
        let start = self.peek().offset;
        match &self.peek().kind {
            TokenKind::Seed => {
                self.advance();
                let name = self.expect_identifier()?;
                self.expect(TokenKind::Colon, "expected ':' after binding name")?;
                let ty = self.parse_type()?;
                self.expect(TokenKind::Equal, "expected '=' after type annotation")?;
                let value = self.parse_expression()?;
                self.expect(TokenKind::Semicolon, "expected ';' after statement")?;
                Ok(Statement::SeedBinding { name, ty, value, span: self.span_of(start, self.peek().offset) })
            }
            TokenKind::Let => {
                self.advance();
                self.expect(TokenKind::Mut, "expected 'mut' after 'let'")?;
                let name = self.expect_identifier()?;
                self.expect(TokenKind::Colon, "expected ':' after binding name")?;
                let ty = self.parse_type()?;
                self.expect(TokenKind::Equal, "expected '=' after type annotation")?;
                let value = self.parse_expression()?;
                self.expect(TokenKind::Semicolon, "expected ';' after statement")?;
                Ok(Statement::MutBinding { name, ty, value, span: self.span_of(start, self.peek().offset) })
            }
            TokenKind::If => {
                self.advance();
                let condition = self.parse_expression()?;
                let then_branch = self.parse_block()?;
                let else_branch = if self.match_token(TokenKind::Else) { Some(self.parse_block()?) } else { None };
                Ok(Statement::If { condition, then_branch, else_branch, span: self.span_of(start, self.peek().offset) })
            }
            TokenKind::For => {
                self.advance();
                let variable = self.expect_identifier()?;
                self.expect(TokenKind::In, "expected 'in' after for variable")?;
                let start_expr = self.parse_expression()?;
                self.expect(TokenKind::DotDot, "expected '..' in for range")?;
                let end_expr = self.parse_expression()?;
                let body = self.parse_block()?;
                Ok(Statement::For { variable, start: start_expr, end: end_expr, body, span: self.span_of(start, self.peek().offset) })
            }
            TokenKind::While => {
                self.advance();
                let condition = self.parse_expression()?;
                let body = self.parse_block()?;
                Ok(Statement::While { condition, body, span: self.span_of(start, self.peek().offset) })
            }
            TokenKind::Loop => {
                self.advance();
                let body = self.parse_block()?;
                Ok(Statement::Loop { body, span: self.span_of(start, self.peek().offset) })
            }
            TokenKind::Break => {
                self.advance();
                self.expect(TokenKind::Semicolon, "expected ';' after 'break'")?;
                Ok(Statement::Break { span: self.span_of(start, self.peek().offset) })
            }
            TokenKind::Continue => {
                self.advance();
                self.expect(TokenKind::Semicolon, "expected ';' after 'continue'")?;
                Ok(Statement::Continue { span: self.span_of(start, self.peek().offset) })
            }
            TokenKind::Echo => {
                self.advance();
                self.expect(TokenKind::LeftParen, "expected '(' after 'echo'")?;
                let expression = self.parse_expression()?;
                self.expect(TokenKind::RightParen, "expected ')' after echo argument")?;
                self.expect(TokenKind::Semicolon, "expected ';' after echo statement")?;
                Ok(Statement::Output { expression, span: self.span_of(start, self.peek().offset) })
            }
            TokenKind::Ident(_) => {
                let name = self.expect_identifier()?;
                self.expect(TokenKind::Equal, "expected '=' after identifier")?;
                let value = self.parse_expression()?;
                self.expect(TokenKind::Semicolon, "expected ';' after assignment")?;
                Ok(Statement::Assignment { name, value, span: self.span_of(start, self.peek().offset) })
            }
            _ => {
                let tok = self.peek();
                Err(Diagnostic::parse("ParseError", "expected statement", tok.offset))
            }
        }
    }

    fn expect_identifier(&mut self) -> Result<String, Diagnostic> {
        match &self.peek().kind {
            TokenKind::Ident(name) => {
                let name = name.clone();
                self.advance();
                Ok(name)
            }
            _ => {
                let tok = self.peek();
                Err(Diagnostic::parse("ParseError", format!("expected identifier, found {:?}", tok.kind), tok.offset))
            }
        }
    }

    fn expect_identifier_named(&mut self, expected: &str, message: &str) -> Result<(), Diagnostic> {
        match &self.peek().kind {
            TokenKind::Ident(name) if name == expected => { self.advance(); Ok(()) }
            TokenKind::Ident(name) => Err(Diagnostic::parse("ParseError", format!("{message}, found '{name}'"), self.peek().offset)),
            _ => Err(Diagnostic::parse("ParseError", format!("{message}, found {:?}", self.peek().kind), self.peek().offset)),
        }
    }

    fn parse_type(&mut self) -> Result<Type, Diagnostic> {
        match &self.peek().kind {
            TokenKind::IntType => { self.advance(); Ok(Type::Int) }
            TokenKind::BoolType => { self.advance(); Ok(Type::Bool) }
            _ => {
                let tok = self.peek();
                Err(Diagnostic::parse("ParseError", format!("expected type, found {:?}", tok.kind), tok.offset))
            }
        }
    }

    fn parse_expression(&mut self) -> Result<Expression, Diagnostic> {
        self.parse_logical_or()
    }

    fn parse_logical_or(&mut self) -> Result<Expression, Diagnostic> {
        let mut left = self.parse_logical_and()?;
        while self.match_token(TokenKind::OrOr) {
            let op_start = self.peek().offset;
            let right = self.parse_logical_and()?;
            left = Expression::Binary { op: BinaryOp::Or, left: Box::new(left), right: Box::new(right), span: self.span_of(op_start, self.peek().offset) };
        }
        Ok(left)
    }

    fn parse_logical_and(&mut self) -> Result<Expression, Diagnostic> {
        let mut left = self.parse_equality()?;
        while self.match_token(TokenKind::AndAnd) {
            let op_start = self.peek().offset;
            let right = self.parse_equality()?;
            left = Expression::Binary { op: BinaryOp::And, left: Box::new(left), right: Box::new(right), span: self.span_of(op_start, self.peek().offset) };
        }
        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expression, Diagnostic> {
        let mut left = self.parse_comparison()?;
        while matches!(&self.peek().kind, TokenKind::EqualEqual | TokenKind::BangEqual) {
            let op = match self.advance().kind { TokenKind::EqualEqual => BinaryOp::Equal, TokenKind::BangEqual => BinaryOp::NotEqual, _ => unreachable!() };
            let op_start = self.peek().offset;
            let right = self.parse_comparison()?;
            left = Expression::Binary { op, left: Box::new(left), right: Box::new(right), span: self.span_of(op_start, self.peek().offset) };
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expression, Diagnostic> {
        let mut left = self.parse_additive()?;
        while matches!(&self.peek().kind, TokenKind::Less | TokenKind::LessEqual | TokenKind::Greater | TokenKind::GreaterEqual) {
            let op = match self.advance().kind {
                TokenKind::Less => BinaryOp::Less,
                TokenKind::LessEqual => BinaryOp::LessEqual,
                TokenKind::Greater => BinaryOp::Greater,
                TokenKind::GreaterEqual => BinaryOp::GreaterEqual,
                _ => unreachable!(),
            };
            let op_start = self.peek().offset;
            let right = self.parse_additive()?;
            left = Expression::Binary { op, left: Box::new(left), right: Box::new(right), span: self.span_of(op_start, self.peek().offset) };
        }
        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<Expression, Diagnostic> {
        let mut left = self.parse_multiplicative()?;
        while matches!(&self.peek().kind, TokenKind::Plus | TokenKind::Minus) {
            let op = match self.advance().kind { TokenKind::Plus => BinaryOp::Add, TokenKind::Minus => BinaryOp::Subtract, _ => unreachable!() };
            let op_start = self.peek().offset;
            let right = self.parse_multiplicative()?;
            left = Expression::Binary { op, left: Box::new(left), right: Box::new(right), span: self.span_of(op_start, self.peek().offset) };
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expression, Diagnostic> {
        let mut left = self.parse_unary()?;
        while matches!(&self.peek().kind, TokenKind::Star | TokenKind::Slash | TokenKind::Percent) {
            let op = match self.advance().kind {
                TokenKind::Star => BinaryOp::Multiply,
                TokenKind::Slash => BinaryOp::Divide,
                TokenKind::Percent => BinaryOp::Remainder,
                _ => unreachable!(),
            };
            let op_start = self.peek().offset;
            let right = self.parse_unary()?;
            left = Expression::Binary { op, left: Box::new(left), right: Box::new(right), span: self.span_of(op_start, self.peek().offset) };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expression, Diagnostic> {
        if matches!(&self.peek().kind, TokenKind::Minus | TokenKind::Bang) {
            let op = match self.advance().kind { TokenKind::Minus => UnaryOp::Negate, TokenKind::Bang => UnaryOp::Not, _ => unreachable!() };
            let operand = self.parse_unary()?;
            let span = operand.span();
            Ok(Expression::Unary { op, operand: Box::new(operand), span })
        } else {
            self.parse_postfix()
        }
    }

    fn parse_postfix(&mut self) -> Result<Expression, Diagnostic> {
        let mut expr = self.parse_primary()?;
        while self.match_token(TokenKind::Question) {
            let span = expr.span();
            expr = Expression::PostfixQuestion { inner: Box::new(expr), span };
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expression, Diagnostic> {
        let start = self.peek().offset;
        match &self.peek().kind {
            TokenKind::Integer(n) => {
                let v = *n;
                self.advance();
                Ok(Expression::Literal(Value::Int(v), SourceSpan::new(start, self.peek().offset)))
            }
            TokenKind::True => { self.advance(); Ok(Expression::Literal(Value::Bool(true), SourceSpan::new(start, self.peek().offset))) }
            TokenKind::False => { self.advance(); Ok(Expression::Literal(Value::Bool(false), SourceSpan::new(start, self.peek().offset))) }
            TokenKind::LeftParen => {
                self.advance();
                let expr = self.parse_expression()?;
                self.expect(TokenKind::RightParen, "expected ')' after expression")?;
                Ok(expr)
            }
            TokenKind::Ident(name) => {
                let name = name.clone();
                self.advance();
                if self.match_token(TokenKind::LeftParen) {
                    let mut args = Vec::new();
                    if !self.match_token(TokenKind::RightParen) {
                        loop {
                            args.push(self.parse_expression()?);
                            if self.match_token(TokenKind::RightParen) { break; }
                            self.expect(TokenKind::Semicolon, "expected ',' or ')' after argument")?;
                        }
                    }
                    Ok(Expression::Call { name, args, span: self.span_of(start, self.peek().offset) })
                } else {
                    Ok(Expression::Identifier(name, SourceSpan::new(start, self.peek().offset)))
                }
            }
            _ => {
                let tok = self.peek();
                Err(Diagnostic::parse("ParseError", format!("unexpected token {:?} in expression", tok.kind), tok.offset))
            }
        }
    }
}

////////////////////////////////////////////////////////////////////////////////
// Expression span helper

impl Expression {
    pub fn span(&self) -> SourceSpan {
        match self {
            Expression::Literal(_, s) | Expression::Identifier(_, s) |
            Expression::Unary { span: s, .. } | Expression::Binary { span: s, .. } |
            Expression::Call { span: s, .. } | Expression::PostfixQuestion { span: s, .. } => *s,
        }
    }
}

////////////////////////////////////////////////////////////////////////////////
// Name resolution and type checking

/// Resolution context: block-scoped bindings.
#[derive(Debug, Clone, Default)]
struct Scope {
    bindings: HashMap<String, BindingInfo>,
}

/// Information about a resolved binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BindingInfo {
    ty: Type,
    mutable: bool,
    defined: bool,
}

struct Checker {
    scopes: Vec<Scope>,
    in_loop: usize,
    errors: Vec<Diagnostic>,
}

impl Checker {
    fn new() -> Self { Self { scopes: vec![Scope::default()], in_loop: 0, errors: Vec::new() } }

    fn push_scope(&mut self) { self.scopes.push(Scope::default()); }
    fn pop_scope(&mut self) { self.scopes.pop(); }

    fn current_scope_mut(&mut self) -> &mut Scope { self.scopes.last_mut().unwrap() }

    fn declare(&mut self, name: &str, ty: Type, mutable: bool, span: SourceSpan) {
        let scope = self.current_scope_mut();
        if scope.bindings.contains_key(name) {
            self.errors.push(Diagnostic::type_error("DuplicateBinding", format!("binding '{name}' is already declared in this scope"), Some(span.start_byte)));
        } else {
            scope.bindings.insert(name.to_string(), BindingInfo { ty, mutable, defined: true });
        }
    }

    fn resolve(&self, name: &str, _span: SourceSpan) -> Option<(Type, bool)> {
        for scope in self.scopes.iter().rev() {
            if let Some(info) = scope.bindings.get(name) {
                if !info.defined {
                    return None;
                }
                return Some((info.ty, info.mutable));
            }
        }
        None
    }

    fn set_mutable(&mut self, name: &str) -> Result<(), Diagnostic> {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(info) = scope.bindings.get_mut(name) {
                if !info.mutable {
                    return Err(Diagnostic::type_error("AssignmentToImmutable", format!("binding '{name}' is immutable and cannot be assigned"), None));
                }
                return Ok(());
            }
        }
        Err(Diagnostic::type_error("UndefinedName", format!("name '{name}' is not defined"), None))
    }

    fn check_expression(&mut self, expr: &Expression) -> Result<Type, Diagnostic> {
        match expr {
            Expression::Literal(Value::Int(_), _) => Ok(Type::Int),
            Expression::Literal(Value::Bool(_), _) => Ok(Type::Bool),
            Expression::Identifier(name, span) => {
                self.resolve(name, *span).map(|(t, _)| t).ok_or_else(|| Diagnostic::type_error("UndefinedName", format!("name '{name}' is not defined"), Some(span.start_byte)))
            }
            Expression::Unary { op, operand, span } => {
                let operand_ty = self.check_expression(operand)?;
                match op {
                    UnaryOp::Negate => {
                        if operand_ty != Type::Int { return Err(Diagnostic::type_error("TypeMismatch", "unary '-' requires Int operand", Some(span.start_byte))); }
                        Ok(Type::Int)
                    }
                    UnaryOp::Not => {
                        if operand_ty != Type::Bool { return Err(Diagnostic::type_error("TypeMismatch", "unary '!' requires Bool operand", Some(span.start_byte))); }
                        Ok(Type::Bool)
                    }
                }
            }
            Expression::Binary { op, left, right, span } => {
                let left_ty = self.check_expression(left)?;
                let right_ty = self.check_expression(right)?;
                let result = match op {
                    BinaryOp::Add | BinaryOp::Subtract | BinaryOp::Multiply | BinaryOp::Divide | BinaryOp::Remainder => {
                        if left_ty != Type::Int || right_ty != Type::Int {
                            return Err(Diagnostic::type_error("TypeMismatch", "arithmetic operands must be Int", Some(span.start_byte)));
                        }
                        Type::Int
                    }
                    BinaryOp::Less | BinaryOp::LessEqual | BinaryOp::Greater | BinaryOp::GreaterEqual => {
                        if left_ty != Type::Int || right_ty != Type::Int {
                            return Err(Diagnostic::type_error("TypeMismatch", "comparison operands must be Int", Some(span.start_byte)));
                        }
                        Type::Bool
                    }
                    BinaryOp::Equal | BinaryOp::NotEqual => {
                        if left_ty != right_ty {
                            return Err(Diagnostic::type_error("TypeMismatch", "equality operands must have the same type", Some(span.start_byte)));
                        }
                        Type::Bool
                    }
                    BinaryOp::And | BinaryOp::Or => {
                        if left_ty != Type::Bool || right_ty != Type::Bool {
                            return Err(Diagnostic::type_error("TypeMismatch", "logical operands must be Bool", Some(span.start_byte)));
                        }
                        Type::Bool
                    }
                };
                Ok(result)
            }
            Expression::Call { name, args, span } => {
                if name == "echo" {
                    for arg in args { self.check_expression(arg)?; }
                    Ok(Type::Int)
                } else {
                    Err(Diagnostic::type_error("UndefinedName", format!("function '{name}' is not defined"), Some(span.start_byte)))
                }
            }
            Expression::PostfixQuestion { inner, .. } => {
                self.check_expression(inner)?;
                Ok(Type::Int)
            }
        }
    }

    fn check_statement(&mut self, stmt: &Statement) -> Result<(), Diagnostic> {
        match stmt {
            Statement::SeedBinding { name, ty, value, span } => {
                let value_ty = self.check_expression(value)?;
                if value_ty != *ty {
                    return Err(Diagnostic::type_error("TypeMismatch", format!("expected type {}, found {}", ty.name(), value_ty.name()), Some(span.start_byte)));
                }
                self.declare(name, *ty, false, *span);
                Ok(())
            }
            Statement::MutBinding { name, ty, value, span } => {
                let value_ty = self.check_expression(value)?;
                if value_ty != *ty {
                    return Err(Diagnostic::type_error("TypeMismatch", format!("expected type {}, found {}", ty.name(), value_ty.name()), Some(span.start_byte)));
                }
                self.declare(name, *ty, true, *span);
                Ok(())
            }
            Statement::Assignment { name, value, span } => {
                let value_ty = self.check_expression(value)?;
                let binding = self.resolve(name, *span);
                match binding {
                    Some((binding_ty, _)) => {
                        if binding_ty != value_ty {
                            return Err(Diagnostic::type_error("TypeMismatch", format!("expected type {}, found {}", binding_ty.name(), value_ty.name()), Some(span.start_byte)));
                        }
                        self.set_mutable(name)?;
                    }
                    None => return Err(Diagnostic::type_error("UndefinedName", format!("name '{name}' is not defined"), Some(span.start_byte))),
                }
                Ok(())
            }
            Statement::Output { expression, span: _ } => {
                self.check_expression(expression)?;
                Ok(())
            }
            Statement::If { condition, then_branch, else_branch, span } => {
                let cond_ty = self.check_expression(condition)?;
                if cond_ty != Type::Bool {
                    return Err(Diagnostic::type_error("TypeMismatch", "if condition must be Bool", Some(span.start_byte)));
                }
                self.push_scope();
                for stmt in &then_branch.statements { self.check_statement(stmt)?; }
                self.pop_scope();
                if let Some(else_block) = else_branch {
                    self.push_scope();
                    for stmt in &else_block.statements { self.check_statement(stmt)?; }
                    self.pop_scope();
                }
                Ok(())
            }
            Statement::For { variable, start, end, body, span } => {
                let start_ty = self.check_expression(start)?;
                let end_ty = self.check_expression(end)?;
                if start_ty != Type::Int || end_ty != Type::Int {
                    return Err(Diagnostic::type_error("TypeMismatch", "for range bounds must be Int", Some(span.start_byte)));
                }
                self.push_scope();
                self.declare(variable, Type::Int, false, *span);
                for stmt in &body.statements { self.check_statement(stmt)?; }
                self.pop_scope();
                Ok(())
            }
            Statement::While { condition, body, span } => {
                let cond_ty = self.check_expression(condition)?;
                if cond_ty != Type::Bool {
                    return Err(Diagnostic::type_error("TypeMismatch", "while condition must be Bool", Some(span.start_byte)));
                }
                self.in_loop += 1;
                self.push_scope();
                for stmt in &body.statements { self.check_statement(stmt)?; }
                self.pop_scope();
                self.in_loop -= 1;
                Ok(())
            }
            Statement::Loop { body, span: _ } => {
                self.in_loop += 1;
                self.push_scope();
                for stmt in &body.statements { self.check_statement(stmt)?; }
                self.pop_scope();
                self.in_loop -= 1;
                Ok(())
            }
            Statement::Break { span } => {
                if self.in_loop == 0 {
                    return Err(Diagnostic::type_error("BreakOutsideLoop", "break must be inside a loop", Some(span.start_byte)));
                }
                Ok(())
            }
            Statement::Continue { span } => {
                if self.in_loop == 0 {
                    return Err(Diagnostic::type_error("ContinueOutsideLoop", "continue must be inside a loop", Some(span.start_byte)));
                }
                Ok(())
            }
        }
    }

    fn check_program(&mut self, program: &Program) -> Result<(), Diagnostic> {
        for decl in &program.declarations {
            match decl {
                Declaration::SeedBinding { name, ty, value, span } => {
                    let value_ty = self.check_expression(value)?;
                    if value_ty != *ty {
                        return Err(Diagnostic::type_error("TypeMismatch", format!("expected type {}, found {}", ty.name(), value_ty.name()), Some(span.start_byte)));
                    }
                    self.declare(name, *ty, false, *span);
                }
                Declaration::MutBinding { name, ty, value, span } => {
                    let value_ty = self.check_expression(value)?;
                    if value_ty != *ty {
                        return Err(Diagnostic::type_error("TypeMismatch", format!("expected type {}, found {}", ty.name(), value_ty.name()), Some(span.start_byte)));
                    }
                    self.declare(name, *ty, true, *span);
                }
            }
        }
        self.push_scope();
        for stmt in &program.main.statements { self.check_statement(stmt)?; }
        self.pop_scope();
        Ok(())
    }

    fn finish(self) -> Result<(), Vec<Diagnostic>> {
        if self.errors.is_empty() { Ok(()) } else { Err(self.errors) }
    }
}

////////////////////////////////////////////////////////////////////////////////
// Interpreter

/// Environment: a chain of scopes mapping names to values.
#[derive(Debug, Clone, Default)]
struct Environment {
    scopes: Vec<HashMap<String, (Value, bool)>>, // (value, is_mutable)
}

impl Environment {
    fn new() -> Self { Self { scopes: vec![HashMap::new()] } }
    fn push_scope(&mut self) { self.scopes.push(HashMap::new()); }
    fn pop_scope(&mut self) { self.scopes.pop(); }

    fn declare(&mut self, name: &str, value: Value, mutable: bool) -> Result<(), String> {
        let scope = self.scopes.last_mut().unwrap();
        if scope.contains_key(name) {
            return Err(format!("binding '{name}' already declared in this scope"));
        }
        scope.insert(name.to_string(), (value, mutable));
        Ok(())
    }

    fn get(&self, name: &str) -> Option<Value> {
        for scope in self.scopes.iter().rev() {
            if let Some((v, _)) = scope.get(name) { return Some(v.clone()); }
        }
        None
    }

    fn set(&mut self, name: &str, value: Value) -> Result<(), String> {
        for scope in self.scopes.iter_mut().rev() {
            if let Some((_, mutable)) = scope.get_mut(name) {
                if !*mutable { return Err(format!("binding '{name}' is immutable")); }
                *scope.get_mut(name).unwrap() = (value, *mutable);
                return Ok(());
            }
        }
        Err(format!("name '{name}' is not defined"))
    }
}

/// Result of interpreting a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlockResult {
    Normal,
    Break,
    Continue,
}

struct Interpreter {
    env: Environment,
    output: Vec<String>,
}

impl Interpreter {
    fn new() -> Self { Self { env: Environment::new(), output: Vec::new() } }

    fn run_program(&mut self, program: &Program) -> Result<Vec<String>, Diagnostic> {
        for decl in &program.declarations {
            self.execute_declaration(decl)?;
        }
        self.env.push_scope();
        let result = self.execute_block(&program.main)?;
        self.env.pop_scope();
        match result {
            BlockResult::Normal => Ok(std::mem::take(&mut self.output)),
            BlockResult::Break => Err(Diagnostic::runtime_error("BreakOutsideLoop", "break outside any loop", Some(program.main.span.start_byte))),
            BlockResult::Continue => Err(Diagnostic::runtime_error("ContinueOutsideLoop", "continue outside any loop", Some(program.main.span.start_byte))),
        }
    }

    fn execute_declaration(&mut self, decl: &Declaration) -> Result<(), Diagnostic> {
        match decl {
            Declaration::SeedBinding { name, value, span, .. } => {
                let v = self.eval_expression(value)?;
                self.env.declare(name, v, false).map_err(|e| Diagnostic::runtime_error("DuplicateBinding", e, Some(span.start_byte)))?;
                Ok(())
            }
            Declaration::MutBinding { name, value, span, .. } => {
                let v = self.eval_expression(value)?;
                self.env.declare(name, v, true).map_err(|e| Diagnostic::runtime_error("DuplicateBinding", e, Some(span.start_byte)))?;
                Ok(())
            }
        }
    }

    fn execute_block(&mut self, block: &Block) -> Result<BlockResult, Diagnostic> {
        self.env.push_scope();
        let mut result = BlockResult::Normal;
        for stmt in &block.statements {
            match self.execute_statement(stmt)? {
                BlockResult::Normal => {}
                BlockResult::Break => { result = BlockResult::Break; break; }
                BlockResult::Continue => { result = BlockResult::Continue; break; }
            }
        }
        self.env.pop_scope();
        Ok(result)
    }

    fn execute_statement(&mut self, stmt: &Statement) -> Result<BlockResult, Diagnostic> {
        match stmt {
            Statement::SeedBinding { name, value, span, .. } => {
                let v = self.eval_expression(value)?;
                self.env.declare(name, v, false).map_err(|e| Diagnostic::runtime_error("DuplicateBinding", e, Some(span.start_byte)))?;
                Ok(BlockResult::Normal)
            }
            Statement::MutBinding { name, value, span, .. } => {
                let v = self.eval_expression(value)?;
                self.env.declare(name, v, true).map_err(|e| Diagnostic::runtime_error("DuplicateBinding", e, Some(span.start_byte)))?;
                Ok(BlockResult::Normal)
            }
            Statement::Assignment { name, value, span } => {
                let v = self.eval_expression(value)?;
                self.env.set(name, v).map_err(|e| Diagnostic::runtime_error("UndefinedName", e, Some(span.start_byte)))?;
                Ok(BlockResult::Normal)
            }
            Statement::Output { expression, span: _ } => {
                let v = self.eval_expression(expression)?;
                self.output.push(v.to_string());
                Ok(BlockResult::Normal)
            }
            Statement::If { condition, then_branch, else_branch, span } => {
                let cond = self.eval_expression(condition)?;
                let cond_bool = cond.as_bool().ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "if condition must be Bool", Some(span.start_byte)))?;
                if cond_bool {
                    self.execute_block(then_branch)
                } else if let Some(else_block) = else_branch {
                    self.execute_block(else_block)
                } else {
                    Ok(BlockResult::Normal)
                }
            }
            Statement::For { variable, start, end, body, span } => {
                let start_val = self.eval_expression(start)?.as_int().ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "for range start must be Int", Some(span.start_byte)))?;
                let end_val = self.eval_expression(end)?.as_int().ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "for range end must be Int", Some(span.start_byte)))?;
                let mut i = start_val;
                while i < end_val {
                    self.env.push_scope();
                    self.env.declare(variable, Value::Int(i), false).map_err(|e| Diagnostic::runtime_error("DuplicateBinding", e, Some(span.start_byte)))?;
                    match self.execute_block(body)? {
                        BlockResult::Normal => {}
                        BlockResult::Break => { self.env.pop_scope(); return Ok(BlockResult::Normal); }
                        BlockResult::Continue => { self.env.pop_scope(); continue; }
                    }
                    self.env.pop_scope();
                    i += 1;
                }
                Ok(BlockResult::Normal)
            }
            Statement::While { condition, body, span } => {
                loop {
                    let cond = self.eval_expression(condition)?;
                    let cond_bool = cond.as_bool().ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "while condition must be Bool", Some(span.start_byte)))?;
                    if !cond_bool { break; }
                    match self.execute_block(body)? {
                        BlockResult::Normal => {}
                        BlockResult::Break => return Ok(BlockResult::Normal),
                        BlockResult::Continue => continue,
                    }
                }
                Ok(BlockResult::Normal)
            }
            Statement::Loop { body, span: _ } => {
                loop {
                    match self.execute_block(body)? {
                        BlockResult::Normal => continue,
                        BlockResult::Break => return Ok(BlockResult::Normal),
                        BlockResult::Continue => continue,
                    }
                }
            }
            Statement::Break { span: _ } => Ok(BlockResult::Break),
            Statement::Continue { span: _ } => Ok(BlockResult::Continue),
        }
    }

    fn eval_expression(&mut self, expr: &Expression) -> Result<Value, Diagnostic> {
        match expr {
            Expression::Literal(v, _) => Ok(v.clone()),
            Expression::Identifier(name, span) => {
                self.env.get(name).ok_or_else(|| Diagnostic::runtime_error("UndefinedName", format!("name '{name}' is not defined"), Some(span.start_byte)))
            }
            Expression::Unary { op, operand, span } => {
                let v = self.eval_expression(operand)?;
                match op {
                    UnaryOp::Negate => {
                        let n = v.as_int().ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "unary '-' requires Int", Some(span.start_byte)))?;
                        n.checked_neg().map(Value::Int).ok_or_else(|| Diagnostic::runtime_error("ArithmeticOverflow", "integer negation overflowed", Some(span.start_byte)))
                    }
                    UnaryOp::Not => {
                        let b = v.as_bool().ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "unary '!' requires Bool", Some(span.start_byte)))?;
                        Ok(Value::Bool(!b))
                    }
                }
            }
            Expression::Binary { op, left, right, span } => {
                let lv = self.eval_expression(left)?;
                match op {
                    BinaryOp::And => {
                        let lb = lv.as_bool().ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "&& requires Bool", Some(span.start_byte)))?;
                        if !lb { return Ok(Value::Bool(false)); }
                        let rv = self.eval_expression(right)?;
                        let rb = rv.as_bool().ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "&& requires Bool", Some(span.start_byte)))?;
                        Ok(Value::Bool(rb))
                    }
                    BinaryOp::Or => {
                        let lb = lv.as_bool().ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "|| requires Bool", Some(span.start_byte)))?;
                        if lb { return Ok(Value::Bool(true)); }
                        let rv = self.eval_expression(right)?;
                        let rb = rv.as_bool().ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "|| requires Bool", Some(span.start_byte)))?;
                        Ok(Value::Bool(rb))
                    }
                    _ => {
                        let rv = self.eval_expression(right)?;
                        self.eval_binary(*op, lv, rv, span)
                    }
                }
            }
            Expression::Call { name, args, span } => {
                if name == "echo" {
                    if args.len() != 1 { return Err(Diagnostic::runtime_error("TypeMismatch", "echo takes exactly one argument", Some(span.start_byte))); }
                    let v = self.eval_expression(&args[0])?;
                    self.output.push(v.to_string());
                    Ok(Value::Int(0))
                } else {
                    Err(Diagnostic::runtime_error("UndefinedName", format!("function '{name}' is not defined"), Some(span.start_byte)))
                }
            }
            Expression::PostfixQuestion { inner, .. } => self.eval_expression(inner),
        }
    }

    fn eval_binary(&self, op: BinaryOp, left: Value, right: Value, span: &SourceSpan) -> Result<Value, Diagnostic> {
        let li = left.as_int();
        let ri = right.as_int();
        match op {
            BinaryOp::Add => {
                let (a, b) = (li.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "+ requires Int", Some(span.start_byte)))?,
                               ri.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "+ requires Int", Some(span.start_byte)))?);
                a.checked_add(b).map(Value::Int).ok_or_else(|| Diagnostic::runtime_error("ArithmeticOverflow", "integer addition overflowed", Some(span.start_byte)))
            }
            BinaryOp::Subtract => {
                let (a, b) = (li.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "- requires Int", Some(span.start_byte)))?,
                               ri.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "- requires Int", Some(span.start_byte)))?);
                a.checked_sub(b).map(Value::Int).ok_or_else(|| Diagnostic::runtime_error("ArithmeticOverflow", "integer subtraction overflowed", Some(span.start_byte)))
            }
            BinaryOp::Multiply => {
                let (a, b) = (li.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "* requires Int", Some(span.start_byte)))?,
                               ri.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "* requires Int", Some(span.start_byte)))?);
                a.checked_mul(b).map(Value::Int).ok_or_else(|| Diagnostic::runtime_error("ArithmeticOverflow", "integer multiplication overflowed", Some(span.start_byte)))
            }
            BinaryOp::Divide => {
                let (a, b) = (li.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "/ requires Int", Some(span.start_byte)))?,
                               ri.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "/ requires Int", Some(span.start_byte)))?);
                if b == 0 { return Err(Diagnostic::runtime_error("DivisionByZero", "integer division by zero", Some(span.start_byte))); }
                a.checked_div(b).map(Value::Int).ok_or_else(|| Diagnostic::runtime_error("ArithmeticOverflow", "integer division overflowed", Some(span.start_byte)))
            }
            BinaryOp::Remainder => {
                let (a, b) = (li.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "% requires Int", Some(span.start_byte)))?,
                               ri.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "% requires Int", Some(span.start_byte)))?);
                if b == 0 { return Err(Diagnostic::runtime_error("DivisionByZero", "integer remainder by zero", Some(span.start_byte))); }
                a.checked_rem(b).map(Value::Int).ok_or_else(|| Diagnostic::runtime_error("ArithmeticOverflow", "integer remainder overflowed", Some(span.start_byte)))
            }
            BinaryOp::Less => {
                let a = li.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "< requires Int", Some(span.start_byte)))?;
                let b = ri.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "< requires Int", Some(span.start_byte)))?;
                Ok(Value::Bool(a < b))
            }
            BinaryOp::LessEqual => {
                let a = li.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "<= requires Int", Some(span.start_byte)))?;
                let b = ri.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "<= requires Int", Some(span.start_byte)))?;
                Ok(Value::Bool(a <= b))
            }
            BinaryOp::Greater => {
                let a = li.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "> requires Int", Some(span.start_byte)))?;
                let b = ri.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", "> requires Int", Some(span.start_byte)))?;
                Ok(Value::Bool(a > b))
            }
            BinaryOp::GreaterEqual => {
                let a = li.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", ">= requires Int", Some(span.start_byte)))?;
                let b = ri.ok_or_else(|| Diagnostic::runtime_error("TypeMismatch", ">= requires Int", Some(span.start_byte)))?;
                Ok(Value::Bool(a >= b))
            }
            BinaryOp::Equal => Ok(Value::Bool(left == right)),
            BinaryOp::NotEqual => Ok(Value::Bool(left != right)),
            BinaryOp::And | BinaryOp::Or => unreachable!("handled in eval_expression for short-circuit"),
        }
    }
}

////////////////////////////////////////////////////////////////////////////////
// Public entry point

/// Run a source string through the full pipeline: lex, parse, check, interpret.
/// Returns the stdout lines on success, or a Diagnostic on failure.
pub fn run(source: &str) -> Result<Vec<String>, Diagnostic> {
    let mut lexer = Lexer::new(source);
    let tokens = lexer.lex()?;
    let mut parser = Parser::new(tokens);
    let program = parser.parse()?;
    let mut checker = Checker::new();
    checker.check_program(&program)?;
    checker.finish().map_err(|mut errs| errs.remove(0))?;
    let mut interp = Interpreter::new();
    interp.run_program(&program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_arithmetic() {
        let result = run("sprout main() { seed total: Int = 2 + 3 * 4; echo(total); }");
        assert_eq!(result, Ok(vec!["14".to_string()]));
    }

    #[test]
    fn division_by_zero() {
        let result = run("sprout main() { echo(10 / 0); }");
        assert!(matches!(result, Err(Diagnostic { phase: Phase::Runtime, code: "DivisionByZero", .. })));
    }

    #[test]
    fn overflow() {
        let result = run("sprout main() { echo(9223372036854775807 + 1); }");
        assert!(matches!(result, Err(Diagnostic { phase: Phase::Runtime, code: "ArithmeticOverflow", .. })));
    }

    #[test]
    fn duplicate_binding() {
        let result = run("sprout main() { seed value: Int = 1; seed value: Int = 2; }");
        assert!(matches!(result, Err(Diagnostic { phase: Phase::Type, code: "DuplicateBinding", .. })));
    }

    #[test]
    fn undefined_name() {
        let result = run("sprout main() { echo(missing); }");
        assert!(matches!(result, Err(Diagnostic { phase: Phase::Type, code: "UndefinedName", .. })));
    }

    #[test]
    fn bool_condition() {
        let result = run("sprout main() { seed x: Bool = true; if x { echo(1); } else { echo(2); } }");
        assert_eq!(result, Ok(vec!["1".to_string()]));
    }

    #[test]
    fn for_loop_shadowing() {
        let result = run("sprout main() { seed sum: Int = 0; for i in 0 .. 5 { seed sum: Int = sum + i; } echo(sum); }");
        // Shadowing: each iteration creates a new sum, final echo prints 0
        assert_eq!(result, Ok(vec!["0".to_string()]));
    }

    #[test]
    fn while_loop() {
        let result = run("sprout main() { let mut i: Int = 0; while i < 3 { echo(i); i = i + 1; } }");
        assert_eq!(result, Ok(vec!["0".to_string(), "1".to_string(), "2".to_string()]));
    }

    #[test]
    fn break_continue() {
        let result = run("sprout main() { let mut i: Int = 0; loop { i = i + 1; if i == 2 { continue; } echo(i); if i == 5 { break; } } }");
        assert_eq!(result, Ok(vec!["1".to_string(), "3".to_string(), "4".to_string(), "5".to_string()]));
    }

    #[test]
    fn short_circuit_and() {
        let result = run("sprout main() { seed a: Bool = false; seed b: Bool = true; if a && b { echo(1); } else { echo(2); } }");
        assert_eq!(result, Ok(vec!["2".to_string()]));
    }

    #[test]
    fn parse_error() {
        let result = run("sprout main() { seed value: Int = 1 }");
        assert!(matches!(result, Err(Diagnostic { phase: Phase::Parse, code: "ParseError", .. })));
    }

    #[test]
    fn assignment_to_immutable() {
        let result = run("sprout main() { seed x: Int = 1; x = 2; }");
        assert!(matches!(result, Err(Diagnostic { phase: Phase::Type, code: "AssignmentToImmutable", .. })));
    }

    #[test]
    fn break_outside_loop() {
        let result = run("sprout main() { break; }");
        assert!(matches!(result, Err(Diagnostic { phase: Phase::Type, code: "BreakOutsideLoop", .. })));
    }
}
