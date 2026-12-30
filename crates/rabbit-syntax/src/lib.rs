//! Small, dependency-free lexer and parser for the RABBIT Genesis syntax experiment.

pub mod source_map;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Ident(String), Integer(i64), Genesis, Sprout, Seed, Echo, If, Else, For, In,
    IntType, BoolType, True, False, Let, Mut, While, Loop, Break, Continue,
    LeftParen, RightParen, LeftBrace, RightBrace, Colon, Semicolon,
    Equal, EqualEqual, Bang, BangEqual, AndAnd, OrOr, Less, LessEqual, Greater, GreaterEqual, DotDot,
    Plus, Minus, Star, Slash, Eof,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceSpan {
    pub start_byte: usize,
    pub end_byte: usize,
}

impl SourceSpan {
    pub const fn new(start_byte: usize, end_byte: usize) -> Self { Self { start_byte, end_byte } }

    pub fn is_valid_for(self, source: &str) -> bool {
        self.start_byte <= self.end_byte
            && self.end_byte <= source.len()
            && source.is_char_boundary(self.start_byte)
            && source.is_char_boundary(self.end_byte)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token { pub kind: TokenKind, pub offset: usize, pub span: SourceSpan }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError { pub offset: usize, pub span: SourceSpan, pub message: String }

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at byte {}", self.message, self.offset)
    }
}
impl std::error::Error for ParseError {}

fn error_span(span: SourceSpan, message: impl Into<String>) -> ParseError {
    ParseError { offset: span.start_byte, span, message: message.into() }
}

pub fn lex(source: &str) -> Result<Vec<Token>, ParseError> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() { i += 1; continue; }
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' { i += 1; }
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
            let kind = match &source[start..i] {
                "genesis" => TokenKind::Genesis, "sprout" => TokenKind::Sprout, "seed" => TokenKind::Seed, "echo" => TokenKind::Echo,
                "if" => TokenKind::If, "else" => TokenKind::Else, "for" => TokenKind::For, "in" => TokenKind::In,
                "Int" => TokenKind::IntType, "Bool" => TokenKind::BoolType,
                "let" => TokenKind::Let, "mut" => TokenKind::Mut,
                "while" => TokenKind::While, "loop" => TokenKind::Loop,
                "break" => TokenKind::Break, "continue" => TokenKind::Continue,
                "true" => TokenKind::True, "false" => TokenKind::False,
                word => TokenKind::Ident(word.to_owned()),
            };
            tokens.push(Token { kind, offset: start, span: SourceSpan::new(start, i) });
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_digit() { i += 1; }
            let value = source[start..i].parse::<i64>()
                .map_err(|_| error_span(SourceSpan::new(start, i), "integer literal is out of range"))?;
            tokens.push(Token { kind: TokenKind::Integer(value), offset: start, span: SourceSpan::new(start, i) });
            continue;
        }
        let (kind, width) = match b {
            b'=' if bytes.get(i + 1) == Some(&b'=') => (TokenKind::EqualEqual, 2),
            b'!' if bytes.get(i + 1) == Some(&b'=') => (TokenKind::BangEqual, 2),
            b'!' => (TokenKind::Bang, 1),
            b'&' if bytes.get(i + 1) == Some(&b'&') => (TokenKind::AndAnd, 2),
            b'|' if bytes.get(i + 1) == Some(&b'|') => (TokenKind::OrOr, 2),
            b'<' if bytes.get(i + 1) == Some(&b'=') => (TokenKind::LessEqual, 2),
            b'>' if bytes.get(i + 1) == Some(&b'=') => (TokenKind::GreaterEqual, 2),
            b'.' if bytes.get(i + 1) == Some(&b'.') => (TokenKind::DotDot, 2),
            b'(' => (TokenKind::LeftParen, 1), b')' => (TokenKind::RightParen, 1),
            b'{' => (TokenKind::LeftBrace, 1), b'}' => (TokenKind::RightBrace, 1),
            b':' => (TokenKind::Colon, 1), b';' => (TokenKind::Semicolon, 1),
            b'=' => (TokenKind::Equal, 1), b'<' => (TokenKind::Less, 1), b'>' => (TokenKind::Greater, 1),
            b'+' => (TokenKind::Plus, 1), b'-' => (TokenKind::Minus, 1),
            b'*' => (TokenKind::Star, 1), b'/' => (TokenKind::Slash, 1),
            _ => {
                let character = source[i..].chars().next().expect("i is within source");
                return Err(error_span(SourceSpan::new(i, i + character.len_utf8()),
                    format!("unexpected character '{}'", character)));
            },
        };
        tokens.push(Token { kind, offset: i, span: SourceSpan::new(i, i + width) });
        i += width;
    }
    tokens.push(Token { kind: TokenKind::Eof, offset: source.len(), span: SourceSpan::new(source.len(), source.len()) });
    Ok(tokens)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeName { Int, Bool }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program { pub span: SourceSpan, pub language_version: u32, pub name: String, pub statements: Vec<Statement> }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Statement {
    Located { span: SourceSpan, statement: Box<Statement> },
    Binding { name: String, ty: TypeName, value: Expr, mutable: bool },
    Assignment { name: String, target_span: SourceSpan, value: Expr },
    Output(Expr),
    If { condition: Expr, then_body: Vec<Statement>, else_body: Vec<Statement> },
    ForRange { name: String, start: Expr, end: Expr, body: Vec<Statement> },
    While { condition: Expr, body: Vec<Statement> },
    Loop { body: Vec<Statement> },
    Break,
    Continue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Located { span: SourceSpan, expression: Box<Expr> },
    Integer(i64), Boolean(bool), Name(String),
    Binary { op: BinaryOp, left: Box<Expr>, right: Box<Expr> },
    /// Flat left-associative arithmetic chain used by Genesis 0 for stack-safe compatibility.
    BinaryChain { first: Box<Expr>, rest: Vec<(BinaryOp, Expr)> },
    Compare { op: CompareOp, left: Box<Expr>, right: Box<Expr> },
    Not(Box<Expr>),
    Logical { op: LogicalOp, left: Box<Expr>, right: Box<Expr> },
}

impl Statement {
    pub fn unspanned(&self) -> &Statement {
        match self {
            Statement::Located { statement, .. } => statement.unspanned(),
            statement => statement,
        }
    }
}

impl Expr {
    pub fn unspanned(&self) -> &Expr {
        match self {
            Expr::Located { expression, .. } => expression.unspanned(),
            expression => expression,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp { Add, Subtract, Multiply, Divide }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareOp { Equal, NotEqual, Less, LessEqual, Greater, GreaterEqual }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogicalOp { And, Or }

pub fn parse(source: &str) -> Result<Program, ParseError> {
    Parser::new(lex(source)?).program()
}

const MAX_PARSE_NESTING: usize = 128;
// Bound total AST nodes per expression, including iterative left-associative chains.
// This keeps recursive compiler lowering and evaluator traversal within a small bound.
const MAX_EXPRESSION_NODES: usize = 256;

struct Parser {
    tokens: Vec<Token>,
    current: usize,
    language_version: u32,
    statement_nesting_depth: usize,
    expression_nesting_depth: usize,
    expression_node_count: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            current: 0,
            language_version: 0,
            statement_nesting_depth: 0,
            expression_nesting_depth: 0,
            expression_node_count: 0,
        }
    }

    fn with_statement_nesting<T>(
        &mut self,
        parse: impl FnOnce(&mut Self) -> Result<T, ParseError>,
    ) -> Result<T, ParseError> {
        if self.statement_nesting_depth >= MAX_PARSE_NESTING {
            return Err(error_span(
                self.current().span,
                format!("maximum parser statement nesting depth of {MAX_PARSE_NESTING} exceeded"),
            ));
        }

        self.statement_nesting_depth += 1;
        let result = parse(self);
        self.statement_nesting_depth -= 1;
        result
    }

    fn with_expression_nesting<T>(
        &mut self,
        parse: impl FnOnce(&mut Self) -> Result<T, ParseError>,
    ) -> Result<T, ParseError> {
        if self.expression_nesting_depth >= MAX_PARSE_NESTING {
            return Err(error_span(
                self.current().span,
                format!("maximum parser expression nesting depth of {MAX_PARSE_NESTING} exceeded"),
            ));
        }

        self.expression_nesting_depth += 1;
        let result = parse(self);
        self.expression_nesting_depth -= 1;
        result
    }
    fn current(&self) -> &Token { &self.tokens[self.current] }
    fn advance(&mut self) -> Token {
        let token = self.tokens[self.current].clone();
        if !matches!(token.kind, TokenKind::Eof) { self.current += 1; }
        token
    }
    fn consume(&mut self, expected: TokenKind, message: &str) -> Result<Token, ParseError> {
        if self.current().kind == expected { Ok(self.advance()) }
        else { Err(error_span(self.current().span, message)) }
    }
    fn identifier(&mut self, message: &str) -> Result<String, ParseError> {
        let token = self.advance();
        match token.kind {
            TokenKind::Ident(name) => Ok(name),
            kind if self.language_version == 0 => match kind {
                TokenKind::Genesis => Ok("genesis".into()), TokenKind::If => Ok("if".into()),
                TokenKind::Else => Ok("else".into()), TokenKind::For => Ok("for".into()),
                TokenKind::In => Ok("in".into()), TokenKind::BoolType => Ok("Bool".into()),
                TokenKind::Let => Ok("let".into()), TokenKind::Mut => Ok("mut".into()),
                TokenKind::While => Ok("while".into()), TokenKind::Loop => Ok("loop".into()),
                TokenKind::Break => Ok("break".into()), TokenKind::Continue => Ok("continue".into()),
                TokenKind::True => Ok("true".into()), TokenKind::False => Ok("false".into()),
                _ => Err(error_span(token.span, message)),
            },
            _ => Err(error_span(token.span, message)),
        }
    }
    fn program(mut self) -> Result<Program, ParseError> {
        let program_start = self.current().span.start_byte;
        if matches!(self.current().kind, TokenKind::Genesis) {
            self.advance();
            let version_token = self.advance();
            let version = match version_token.kind {
                TokenKind::Integer(1) => 1,
                TokenKind::Integer(_) => return Err(error_span(version_token.span, "only Genesis 1 is currently supported as an explicit profile")),
                _ => return Err(error_span(version_token.span, "expected language version after 'genesis'")),
            };
            self.consume(TokenKind::Semicolon, "expected ';' after language version")?;
            self.language_version = version;
        }
        self.consume(TokenKind::Sprout, "expected 'sprout'")?;
        let name = self.identifier("expected function name")?;
        self.consume(TokenKind::LeftParen, "expected '(' after function name")?;
        self.consume(TokenKind::RightParen, "expected ')' (parameters are not supported yet)")?;
        let statements = self.block_body("expected '{' to begin function body")?;
        if !matches!(self.current().kind, TokenKind::Eof) {
            return Err(error_span(self.current().span, "unexpected tokens after function"));
        }
        let program_end = self.tokens[self.current.saturating_sub(1)].span.end_byte;
        Ok(Program { span: SourceSpan::new(program_start, program_end), language_version: self.language_version, name, statements })
    }
    fn block_body(&mut self, message: &str) -> Result<Vec<Statement>, ParseError> {
        self.consume(TokenKind::LeftBrace, message)?;
        let mut statements = Vec::new();
        while !matches!(self.current().kind, TokenKind::RightBrace | TokenKind::Eof) {
            statements.push(self.statement()?);
        }
        self.consume(TokenKind::RightBrace, "expected '}' to close block")?;
        Ok(statements)
    }
    fn statement(&mut self) -> Result<Statement, ParseError> {
        self.with_statement_nesting(|parser| {
            let start = parser.current().span.start_byte;
            let statement = parser.statement_inner()?;
            let end = parser.tokens[parser.current.saturating_sub(1)].span.end_byte;
            Ok(Statement::Located { span: SourceSpan::new(start, end), statement: Box::new(statement) })
        })
    }

    fn statement_inner(&mut self) -> Result<Statement, ParseError> {
        match self.current().kind {
            TokenKind::Seed | TokenKind::Let => {
                let mutable = matches!(self.current().kind, TokenKind::Let);
                if mutable && self.language_version < 1 {
                    return Err(error_span(self.current().span, "mutable bindings require the Genesis 1 profile; add 'genesis 1;'"));
                }
                self.advance();
                if mutable {
                    self.consume(TokenKind::Mut, "expected 'mut' after 'let'")?;
                }
                let name = self.identifier("expected binding name")?;
                self.consume(TokenKind::Colon, "expected ':' after binding name")?;
                let type_token = self.advance();
                let ty = match type_token.kind {
                    TokenKind::IntType => TypeName::Int,
                    TokenKind::BoolType if self.language_version >= 1 => TypeName::Bool,
                    TokenKind::BoolType => return Err(error_span(type_token.span, "Bool requires the Genesis 1 profile; add 'genesis 1;'")),
                    _ => return Err(error_span(type_token.span, "expected type 'Int' or 'Bool'")),
                };
                self.consume(TokenKind::Equal, "expected '=' in binding")?;
                let value = self.expression()?;
                self.consume(TokenKind::Semicolon, "expected ';' after binding")?;
                Ok(Statement::Binding { name, ty, value, mutable })
            }
            TokenKind::Ident(_) if matches!(self.tokens.get(self.current + 1).map(|t| &t.kind), Some(TokenKind::Equal)) => {
                if self.language_version < 1 {
                    return Err(error_span(self.current().span, "assignment requires the Genesis 1 profile; add 'genesis 1;'"));
                }
                let name_token = self.advance();
                let target_span = name_token.span;
                let name = match name_token.kind {
                    TokenKind::Ident(name) => name,
                    _ => unreachable!(),
                };
                self.consume(TokenKind::Equal, "expected '=' in assignment")?;
                let value = self.expression()?;
                self.consume(TokenKind::Semicolon, "expected ';' after assignment")?;
                Ok(Statement::Assignment { name, target_span, value })
            }
            TokenKind::Echo => {
                self.advance();
                self.consume(TokenKind::LeftParen, "expected '(' after 'echo'")?;
                let value = self.expression()?;
                self.consume(TokenKind::RightParen, "expected ')' after output expression")?;
                self.consume(TokenKind::Semicolon, "expected ';' after output")?;
                Ok(Statement::Output(value))
            }
            TokenKind::If => {
                if self.language_version < 1 { return Err(error_span(self.current().span, "if requires the Genesis 1 profile; add 'genesis 1;'")); }
                self.advance();
                let condition = self.expression()?;
                let then_body = self.block_body("expected '{' after if condition")?;
                let else_body = if matches!(self.current().kind, TokenKind::Else) {
                    self.advance();
                    self.block_body("expected '{' after 'else'")?
                } else { Vec::new() };
                Ok(Statement::If { condition, then_body, else_body })
            }
            TokenKind::For => {
                if self.language_version < 1 { return Err(error_span(self.current().span, "for requires the Genesis 1 profile; add 'genesis 1;'")); }
                self.advance();
                let name = self.identifier("expected loop variable after 'for'")?;
                self.consume(TokenKind::In, "expected 'in' after loop variable")?;
                let start = self.expression()?;
                self.consume(TokenKind::DotDot, "expected '..' between range bounds")?;
                let end = self.expression()?;
                let body = self.block_body("expected '{' after range bounds")?;
                Ok(Statement::ForRange { name, start, end, body })
            }
            TokenKind::While => {
                if self.language_version < 1 { return Err(error_span(self.current().span, "while requires the Genesis 1 profile; add 'genesis 1;'")); }
                self.advance();
                let condition = self.expression()?;
                let body = self.block_body("expected '{' after while condition")?;
                Ok(Statement::While { condition, body })
            }
            TokenKind::Loop => {
                if self.language_version < 1 { return Err(error_span(self.current().span, "loop requires the Genesis 1 profile; add 'genesis 1;'")); }
                self.advance();
                let body = self.block_body("expected '{' after loop")?;
                Ok(Statement::Loop { body })
            }
            TokenKind::Break => {
                if self.language_version < 1 { return Err(error_span(self.current().span, "break requires the Genesis 1 profile; add 'genesis 1;'")); }
                self.advance();
                self.consume(TokenKind::Semicolon, "expected ';' after break")?;
                Ok(Statement::Break)
            }
            TokenKind::Continue => {
                if self.language_version < 1 { return Err(error_span(self.current().span, "continue requires the Genesis 1 profile; add 'genesis 1;'")); }
                self.advance();
                self.consume(TokenKind::Semicolon, "expected ';' after continue")?;
                Ok(Statement::Continue)
            }
            _ => Err(error_span(self.current().span, "expected 'seed', 'let mut', assignment, 'echo', 'if', 'for', 'while', 'loop', 'break', or 'continue' statement")),
        }
    }
    fn expression(&mut self) -> Result<Expr, ParseError> {
        // Parenthesized expressions share their enclosing expression's budget.
        if self.expression_nesting_depth == 0 {
            self.expression_node_count = 0;
        }
        self.parse_precedence(0)
    }

    fn record_expression_node(&mut self, span: SourceSpan) -> Result<(), ParseError> {
        self.expression_node_count += 1;
        if self.language_version >= 1 && self.expression_node_count > MAX_EXPRESSION_NODES {
            return Err(error_span(
                span,
                format!("maximum expression node count of {MAX_EXPRESSION_NODES} exceeded"),
            ));
        }
        Ok(())
    }
    fn parse_precedence(&mut self, min_precedence: u8) -> Result<Expr, ParseError> {
        self.with_expression_nesting(|parser| {
            let start = parser.current().span.start_byte;
            let expression = parser.parse_precedence_inner(min_precedence)?;
            let end = parser.tokens[parser.current.saturating_sub(1)].span.end_byte;
            Ok(Expr::Located { span: SourceSpan::new(start, end), expression: Box::new(expression) })
        })
    }

    fn append_binary_chain(left: Expr, op: BinaryOp, right: Expr) -> Expr {
        match left {
            Expr::BinaryChain { first, mut rest } => {
                rest.push((op, right));
                Expr::BinaryChain { first, rest }
            }
            mut cursor => {
                let mut rest = vec![(op, right)];
                loop {
                    match cursor {
                        Expr::Binary { op, left, right } => {
                            rest.push((*op, *right));
                            cursor = *left;
                        }
                        other => { cursor = other; break; }
                    }
                }
                rest.reverse();
                Expr::BinaryChain { first: Box::new(cursor), rest }
            }
        }
    }

    fn parse_precedence_inner(&mut self, min_precedence: u8) -> Result<Expr, ParseError> {
        let mut left = self.primary()?;
        loop {
            let (precedence, operator) = match self.current().kind {
                TokenKind::OrOr => (0, 0),
                TokenKind::AndAnd => (1, 1),
                TokenKind::EqualEqual => (2, 2),
                TokenKind::BangEqual => (2, 3),
                TokenKind::Less => (2, 4),
                TokenKind::LessEqual => (2, 5),
                TokenKind::Greater => (2, 6),
                TokenKind::GreaterEqual => (2, 7),
                TokenKind::Plus => (3, 8),
                TokenKind::Minus => (3, 9),
                TokenKind::Star => (4, 10),
                TokenKind::Slash => (4, 11),
                _ => break,
            };
            if precedence < min_precedence { break; }
            if self.language_version < 1 && matches!(
                self.current().kind,
                TokenKind::OrOr | TokenKind::AndAnd |
                TokenKind::EqualEqual | TokenKind::BangEqual |
                TokenKind::Less | TokenKind::LessEqual |
                TokenKind::Greater | TokenKind::GreaterEqual
            ) {
                return Err(error_span(self.current().span, "Boolean and comparison operators require the Genesis 1 profile; add 'genesis 1;'"));
            }
            let token = self.advance();
            self.record_expression_node(token.span)?;
            let right = self.parse_precedence(precedence + 1)?;
            left = match operator {
                0 | 1 => Expr::Logical {
                    op: if operator == 0 { LogicalOp::Or } else { LogicalOp::And },
                    left: Box::new(left), right: Box::new(right),
                },
                2..=7 => {
                    if matches!(self.current().kind,
                        TokenKind::EqualEqual | TokenKind::BangEqual | TokenKind::Less |
                        TokenKind::LessEqual | TokenKind::Greater | TokenKind::GreaterEqual) {
                        return Err(error_span(self.current().span, "chained comparisons are not supported"));
                    }
                    let op = match operator {
                        2 => CompareOp::Equal, 3 => CompareOp::NotEqual, 4 => CompareOp::Less,
                        5 => CompareOp::LessEqual, 6 => CompareOp::Greater, 7 => CompareOp::GreaterEqual,
                        _ => unreachable!(),
                    };
                    Expr::Compare { op, left: Box::new(left), right: Box::new(right) }
                }
                _ => {
                    let op = match token.kind {
                        TokenKind::Plus => BinaryOp::Add, TokenKind::Minus => BinaryOp::Subtract,
                        TokenKind::Star => BinaryOp::Multiply, TokenKind::Slash => BinaryOp::Divide,
                        _ => unreachable!(),
                    };
                    if self.language_version == 0 && self.expression_node_count > MAX_EXPRESSION_NODES {
                        Self::append_binary_chain(left, op, right)
                    } else {
                        Expr::Binary { op, left: Box::new(left), right: Box::new(right) }
                    }
                }
            };
        }
        Ok(left)
    }
    fn primary(&mut self) -> Result<Expr, ParseError> {
        let start = self.current().span.start_byte;
        let expression = self.primary_inner()?;
        let end = self.tokens[self.current.saturating_sub(1)].span.end_byte;
        Ok(Expr::Located { span: SourceSpan::new(start, end), expression: Box::new(expression) })
    }

    fn primary_inner(&mut self) -> Result<Expr, ParseError> {
        let token = self.advance();
        if !matches!(&token.kind, TokenKind::LeftParen) {
            self.record_expression_node(token.span)?;
        }
        if token.kind == TokenKind::Bang {
            if self.language_version < 1 {
                return Err(error_span(token.span, "Boolean operators require the Genesis 1 profile; add 'genesis 1;'"));
            }
            return Ok(Expr::Not(Box::new(self.parse_precedence(5)?)));
        }
        match token.kind {
            TokenKind::Integer(value) => Ok(Expr::Integer(value)),
            TokenKind::True if self.language_version >= 1 => Ok(Expr::Boolean(true)),
            TokenKind::False if self.language_version >= 1 => Ok(Expr::Boolean(false)),
            TokenKind::True if self.language_version == 0 => Ok(Expr::Name("true".into())),
            TokenKind::False if self.language_version == 0 => Ok(Expr::Name("false".into())),
            TokenKind::If | TokenKind::Else | TokenKind::For | TokenKind::In | TokenKind::BoolType | TokenKind::Genesis | TokenKind::Let | TokenKind::Mut | TokenKind::While | TokenKind::Loop | TokenKind::Break | TokenKind::Continue
                if self.language_version == 0 => {
                    let name = match token.kind {
                        TokenKind::If => "if", TokenKind::Else => "else", TokenKind::For => "for",
                        TokenKind::In => "in", TokenKind::BoolType => "Bool", TokenKind::Genesis => "genesis",
                        TokenKind::Let => "let", TokenKind::Mut => "mut",
                        TokenKind::While => "while", TokenKind::Loop => "loop",
                        TokenKind::Break => "break", TokenKind::Continue => "continue",
                        _ => unreachable!(),
                    };
                    Ok(Expr::Name(name.into()))
                }
            TokenKind::True | TokenKind::False => Err(error_span(token.span, "Boolean literals require the Genesis 1 profile; add 'genesis 1;'")),
            TokenKind::Ident(name) => Ok(Expr::Name(name)),
            TokenKind::LeftParen => {
                let expr = self.expression()?;
                self.consume(TokenKind::RightParen, "expected ')'")?;
                Ok(expr)
            }
            _ => Err(error_span(token.span, "expected integer, Boolean, identifier, or parenthesized expression")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ignores_line_comments_and_preserves_division_tokens() {
        let source = "// leading comment λ
sprout main() {
    echo(6 / 2); // trailing comment λ
}
// final comment without a newline";
        let tokens = lex(source).unwrap();
        assert_eq!(tokens.first().map(|token| &token.kind), Some(&TokenKind::Sprout));
        assert!(tokens.iter().any(|token| token.kind == TokenKind::Slash));
        assert!(!tokens.iter().any(|token| matches!(&token.kind, TokenKind::Ident(name) if name == "leading" || name == "trailing")));
        let program = parse(source).unwrap();
        assert_eq!(program.name, "main");
    }

    #[test]
    fn lexes_reserved_words_comparisons_boolean_operators_and_ranges() {
        let tokens = lex("genesis 1; sprout main() { if true { for i in 0..3 { echo(i); } } }").unwrap();
        assert!(tokens.iter().any(|t| t.kind == TokenKind::If));
        assert!(tokens.iter().any(|t| t.kind == TokenKind::DotDot));
        let mutable = lex("let mut value: Int = 1;").unwrap();
        assert!(mutable.iter().any(|t| t.kind == TokenKind::Let));
        assert!(mutable.iter().any(|t| t.kind == TokenKind::Mut));
        let boolean = lex("!true && false || true").unwrap();
        assert!(boolean.iter().any(|t| t.kind == TokenKind::AndAnd));
        assert!(boolean.iter().any(|t| t.kind == TokenKind::OrOr));
    }
    #[test]
    fn parses_binding_and_output() {
        let program = parse("sprout main() { seed total: Int = 2 + 3 * 4; echo(total); }").unwrap();
        assert_eq!(program.name, "main");
        assert_eq!(program.statements.len(), 2);
        assert!(matches!(program.statements[0].unspanned(), Statement::Binding { value, .. } if matches!(value.unspanned(), Expr::Binary { op: BinaryOp::Add, .. })));
    }
    #[test]
    fn parses_nested_if_and_range_loop() {
        let program = parse("genesis 1; sprout main() { if 2 < 3 { for i in 0..2 { echo(i); } } else { echo(9); } }").unwrap();
        assert!(matches!(program.statements[0].unspanned(), Statement::If { then_body, else_body, .. }
            if matches!(then_body.first().map(Statement::unspanned), Some(Statement::ForRange { .. })) && else_body.len() == 1));
    }
    #[test]
    fn parses_boolean_precedence_and_unary_not() {
        let program = parse("genesis 1; sprout main() { if !false || true && false { echo(1); } }").unwrap();
        let Statement::If { condition, .. } = program.statements[0].unspanned() else { panic!("expected if"); };
        let Expr::Logical { op: LogicalOp::Or, right, .. } = condition.unspanned() else { panic!("expected OR at the root"); };
        assert!(matches!(right.unspanned(), Expr::Logical { op: LogicalOp::And, .. }));
    }
    #[test]
    fn rejects_boolean_operators_in_genesis_zero() {
        assert!(parse("sprout main() { if !true { echo(1); } }").is_err());
        assert!(parse("sprout main() { seed x: Int = 1 && 2; }").is_err());
    }
    #[test]
    fn genesis_zero_keeps_arithmetic_operators_available() {
        assert!(parse("sprout main() { seed x: Int = 20 - 5 - 3; echo((0 - 7) / 2); }").is_ok());
    }
    #[test]
    fn genesis_zero_rejects_comparison_operators() {
        for operator in ["==", "!=", "<", "<=", ">", ">="] {
            let source = format!("sprout main() {{ seed x: Int = 1 {operator} 2; }}");
            assert!(parse(&source).is_err(), "Genesis 0 unexpectedly accepted {operator}");
        }
    }
    #[test]
    fn parses_mutable_binding_and_assignment() {
        let program = parse("genesis 1; sprout main() { let mut count: Int = 0; count = count + 1; }").unwrap();
        assert!(matches!(program.statements[0].unspanned(), Statement::Binding { mutable: true, name, .. } if name == "count"));
        assert!(matches!(program.statements[1].unspanned(), Statement::Assignment { name, .. } if name == "count"));
    }
    #[test]
    fn preserves_assignment_target_identifier_span() {
        let source = "genesis 1; sprout main() { missing = 2; }";
        let program = parse(source).unwrap();
        let Statement::Assignment { target_span, .. } = program.statements[0].unspanned() else {
            panic!("expected assignment");
        };
        assert_eq!(&source[target_span.start_byte..target_span.end_byte], "missing");
    }

    #[test]
    fn rejects_mutable_syntax_in_genesis_zero() {
        assert!(parse("sprout main() { let mut count: Int = 0; }").is_err());
        assert!(parse("sprout main() { count = 1; }").is_err());
    }
    #[test]
    fn genesis_zero_keeps_let_and_mut_available_as_identifiers() {
        assert!(parse("sprout main() { seed let: Int = 1; seed mut: Int = let; echo(mut); }").is_ok());
    }
    #[test]
    fn parses_while_and_unconditional_loop_statements() {
        let program = parse("genesis 1; sprout main() {
            let mut count: Int = 0;
            while count < 3 { count = count + 1; }
            loop {}
        }").unwrap();
        assert!(matches!(program.statements[1].unspanned(), Statement::While { .. }));
        assert!(matches!(program.statements[2].unspanned(), Statement::Loop { .. }));
    }
    #[test]
    fn rejects_general_loops_in_genesis_zero() {
        assert!(parse("sprout main() { while true {} }").is_err());
        assert!(parse("sprout main() { loop {} }").is_err());
    }
    #[test]
    fn genesis_zero_keeps_while_and_loop_available_as_identifiers() {
        assert!(parse("sprout main() { seed while: Int = 1; seed loop: Int = while; echo(loop); }").is_ok());
    }
    #[test]
    fn parses_break_and_continue_statements() {
        let program = parse("genesis 1; sprout main() {
            while true { if false { break; } else { continue; } }
        }").unwrap();
        let Statement::While { body, .. } = program.statements[0].unspanned() else { panic!("expected while"); };
        let Statement::If { then_body, else_body, .. } = body[0].unspanned() else { panic!("expected if"); };
        assert!(matches!(then_body.first().map(Statement::unspanned), Some(Statement::Break)));
        assert!(matches!(else_body.first().map(Statement::unspanned), Some(Statement::Continue)));
    }
    #[test]
    fn rejects_break_and_continue_in_genesis_zero() {
        assert!(parse("sprout main() { break; }").is_err());
        assert!(parse("sprout main() { continue; }").is_err());
    }
    #[test]
    fn genesis_zero_keeps_break_and_continue_available_as_identifiers() {
        assert!(parse("sprout main() { seed break: Int = 1; seed continue: Int = break; echo(continue); }").is_ok());
    }
    #[test]
    fn rejects_missing_semicolon() {
        assert!(parse("sprout main() { seed x: Int = 1 }").is_err());
    }
    #[test]
    fn rejects_chained_comparisons_and_unknown_profiles() {
        assert!(parse("genesis 1; sprout main() { if 1 < 2 < 3 { echo(1); } }").is_err());
        assert!(parse("genesis 4294967297; sprout main() {}").is_err());
        assert!(parse("genesis 2; sprout main() {}").is_err());
    }
    #[test]
    fn accepts_bool_bindings_and_rejects_unsupported_types() {
        assert!(parse("genesis 1; sprout main() { seed ready: Bool = true; }").is_ok());
        assert!(parse("genesis 1; sprout main() { seed x: Text = 1; }").is_err());
    }
    #[test]
    fn genesis_zero_rejects_new_control_flow_syntax() {
        assert!(parse("sprout main() { if true { echo(1); } }").is_err());
        assert!(parse("sprout main() { for i in 0..2 { echo(i); } }").is_err());
    }
    #[test]
    fn genesis_one_profile_is_explicit() {
        assert_eq!(parse("genesis 1; sprout main() {}").unwrap().language_version, 1);
        assert_eq!(parse("sprout main() {}").unwrap().language_version, 0);
    }
    #[test]
    fn genesis_zero_keeps_new_keyword_spellings_available_as_identifiers() {
        assert!(parse("sprout main() { seed if: Int = 3; echo(if); }").is_ok());
        assert!(parse("sprout main() { seed true: Int = 3; echo(true); }").is_ok());
    }
    #[test]
    fn token_spans_are_half_open_and_cover_the_complete_token() {
        let source = "seed total: Int = 123;";
        let tokens = lex(source).unwrap();
        assert_eq!(tokens[0].span, SourceSpan::new(0, 4));
        let integer = tokens.iter().find(|token| token.kind == TokenKind::Integer(123)).unwrap();
        assert_eq!(&source[integer.span.start_byte..integer.span.end_byte], "123");
        assert!(tokens.iter().all(|token| token.span.is_valid_for(source)));
    }

    #[test]
    fn program_statement_and_nested_expression_spans_are_preserved() {
        let source = "sprout main() { echo(1 + (2 * 3)); }";
        let program = parse(source).unwrap();
        assert_eq!(&source[program.span.start_byte..program.span.end_byte], source);
        let Statement::Output(expression) = program.statements[0].unspanned() else { panic!("expected output"); };
        let Expr::Binary { left, right, .. } = expression.unspanned() else { panic!("expected binary expression"); };
        let outer_span = match expression { Expr::Located { span, .. } => *span, _ => unreachable!() };
        assert_eq!(&source[outer_span.start_byte..outer_span.end_byte], "1 + (2 * 3)");
        let right_span = match right.as_ref() { Expr::Located { span, .. } => *span, _ => unreachable!() };
        assert_eq!(&source[right_span.start_byte..right_span.end_byte], "(2 * 3)");
        let _ = left;
        let statement_span = match &program.statements[0] { Statement::Located { span, .. } => *span, _ => unreachable!() };
        assert_eq!(&source[statement_span.start_byte..statement_span.end_byte], "echo(1 + (2 * 3));");
    }

    #[test]
    fn eof_parse_errors_have_zero_width_spans() {
        let source = "sprout main() { echo(1);";
        let error = parse(source).unwrap_err();
        assert_eq!(error.span, SourceSpan::new(source.len(), source.len()));
    }

    #[test]
    fn unicode_error_spans_cover_a_complete_utf8_character() {
        let source = "sprout main() { echo(1); é }";
        let error = lex(source).unwrap_err();
        assert_eq!(&source[error.span.start_byte..error.span.end_byte], "é");
        assert!(error.span.is_valid_for(source));
        assert!(!SourceSpan::new(error.span.start_byte + 1, error.span.end_byte).is_valid_for(source));
    }

    #[test]
    fn accepts_expression_at_exact_256_node_budget() {
        // 128 Boolean literals + 127 logical operators + 1 unary operator = 256 nodes.
        let tail = std::iter::repeat_n(" && true", 127).collect::<String>();
        let source = format!("genesis 1; sprout main() {{ echo(!true{tail}); }}");
        assert!(parse(&source).is_ok(), "exactly 256 expression nodes must be accepted");
    }

    #[test]
    fn rejects_expression_at_first_node_over_256_budget() {
        // One additional Boolean literal and logical operator produce 257 nodes.
        let tail = std::iter::repeat_n(" && true", 128).collect::<String>();
        let source = format!("genesis 1; sprout main() {{ echo(!true{tail}); }}");
        let error = parse(&source).expect_err("257 expression nodes must be rejected");
        assert!(error.message.contains("maximum expression node count of 256 exceeded"));
        assert!(error.span.is_valid_for(&source));
    }

    #[test]
    fn parenthesized_expression_cannot_reset_node_budget() {
        // The parenthesized inner expression has 255 nodes. The outer && true
        // adds two more, so the shared expression budget must reject 257.
        let inner = std::iter::repeat_n(" && true", 127).collect::<String>();
        let source = format!("genesis 1; sprout main() {{ echo((true{inner}) && true); }}");
        let error = parse(&source).expect_err("parentheses must not reset expression budget");
        assert!(error.message.contains("maximum expression node count of 256 exceeded"));
        assert!(error.span.is_valid_for(&source));
    }

    #[test]
    fn genesis_zero_accepts_255_and_257_node_arithmetic_chains() {
        for terms in [128, 129] {
            // Binary arithmetic trees have 2*n - 1 counted nodes, so an exact
            // 256-node arithmetic-only expression is not representable.
            let chain = std::iter::repeat_n("1", terms).collect::<Vec<_>>().join(" + ");
            let source = format!("sprout main() {{ echo({chain}); }}");
            assert!(parse(&source).is_ok(), "Genesis 0 must accept {terms} terms");
        }
    }

    #[test]
    fn genesis_zero_accepts_arithmetic_chains_beyond_genesis_one_budget() {
        let chain = std::iter::repeat_n("1", 129).collect::<Vec<_>>().join(" + ");
        let source = format!("sprout main() {{ echo({chain}); }}");
        let program = parse(&source).expect("Genesis 0 arithmetic compatibility is not capped by the Genesis 1 AST budget");
        let Statement::Output(expression) = program.statements[0].unspanned() else { panic!("expected output"); };
        assert!(matches!(expression.unspanned(), Expr::BinaryChain { .. }));
    }

    #[test]
    fn rejects_long_left_associative_expression_chains_with_bounded_diagnostic() {
        let chain = std::iter::repeat_n("1", 300).collect::<Vec<_>>().join(" + ");
        let source = format!("genesis 1; sprout main() {{ echo({chain}); }}");
        let error = parse(&source).expect_err("oversized expression AST must be rejected");
        assert!(error.message.contains("maximum expression node count"));
        assert!(error.span.is_valid_for(&source));
    }

    #[test]
    fn rejects_unexpected_character() { assert!(lex("sprout main() { @ }").is_err()); }

    #[test]
    fn parser_errors_point_to_the_first_unexpected_token_at_grammar_boundaries() {
        let cases = [
            ("genesis ; sprout main() {}", Some(";")),
            ("genesis 1 sprout main() {}", Some("sprout")),
            ("sprout () {}", Some("(")),
            ("sprout main {}" , Some("{")),
            ("sprout main( {}", Some("{")),
            ("genesis 1; sprout main() { echo((1 + 2); }", Some(";")),
            ("genesis 1; sprout main() { for i 0..2 {} }", Some("0")),
            ("genesis 1; sprout main() { for i in 0 2 {} }", Some("2")),
            ("genesis 1; sprout main() { while true echo(1); }", Some("echo")),
            ("genesis 1; sprout main() { break }", Some("}")),
            ("sprout main() {} echo(1);", Some("echo")),
        ];

        for (source, unexpected) in cases {
            let error = parse(source).expect_err("malformed source must be rejected");
            let start = source.rfind(unexpected.expect("token marker")).unwrap();
            let expected = SourceSpan::new(start, start + unexpected.unwrap().len());
            assert_eq!(error.span, expected, "wrong error boundary for: {source}");
            assert!(error.span.is_valid_for(source), "invalid UTF-8 span for: {source}");
        }
    }

    #[test]
    fn parser_eof_boundaries_are_zero_width_for_truncated_constructs() {
        let cases = [
            "genesis 1",
            "sprout main(",
            "sprout main() { echo(1);",
            "genesis 1; sprout main() { if true { echo(1); }",
        ];

        for source in cases {
            let error = parse(source).expect_err("truncated source must be rejected");
            assert_eq!(
                error.span,
                SourceSpan::new(source.len(), source.len()),
                "EOF diagnostic must be zero-width for: {source}"
            );
            assert!(error.span.is_valid_for(source));
        }
    }

    #[test]
    fn oversized_integer_diagnostic_covers_the_entire_literal() {
        let source = "sprout main() { seed value: Int = 9223372036854775808; }";
        let error = lex(source).expect_err("out-of-range integer must be rejected");
        let start = source.find("9223372036854775808").unwrap();
        assert_eq!(
            error.span,
            SourceSpan::new(start, start + "9223372036854775808".len())
        );
        assert!(error.span.is_valid_for(source));
    }

    #[test]
    fn deterministic_malformed_input_fuzz_smoke_never_panics_and_keeps_spans_valid() {
        const ALPHABET: &[char] = &[
            'a', 'b', 'c', 'i', 'f', 's', 'p', 'r', 'o', 'u', 't', 'e', 'n',
            'g', '1', '0', '2', '9', '_', '(', ')', '{', '}', '[', ']', ':',
            ';', ',', '.', '+', '-', '*', '/', '=', '!', '&', '|', '<', '>',
            ' ', '\n', '\r', '\t', '@', '#', 'é', 'λ', '界', '🦀',
        ];
        let seeds = [
            "genesis 1; sprout main() { echo(true); }",
            "genesis 1; sprout main() { let mut x: Int = 0; while x < 3 { x = x + 1; } }",
            "sprout main(",
            "genesis 1; sprout main() { if true { echo(1); }",
        ];

        for seed in seeds {
            let result = std::panic::catch_unwind(|| parse(seed));
            assert!(result.is_ok(), "parser panicked for seed input: {seed:?}");
            if let Ok(Err(error)) = result {
                assert!(error.span.is_valid_for(seed), "invalid diagnostic span for seed: {seed:?}");
            }
        }

        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        for case in 0..4096 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let length = (state as usize) % 97;
            let mut source = String::with_capacity(length * 2);
            for _ in 0..length {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                source.push(ALPHABET[(state as usize) % ALPHABET.len()]);
            }

            let result = std::panic::catch_unwind(|| parse(&source));
            assert!(result.is_ok(), "parser panicked for generated case {case}: {source:?}");
            if let Ok(Err(error)) = result {
                assert!(
                    error.span.is_valid_for(&source),
                    "parser returned an invalid UTF-8 span for generated case {case}: {source:?}"
                );
            }
        }
    }

    #[test]
    fn deeply_nested_blocks_and_expressions_return_bounded_parse_errors() {
        let mut accepted_blocks = String::from("genesis 1; sprout main() {");
        for _ in 0..(MAX_PARSE_NESTING - 1) {
            accepted_blocks.push_str("if true {");
        }
        accepted_blocks.push_str("echo(1);");
        for _ in 0..(MAX_PARSE_NESTING - 1) {
            accepted_blocks.push('}');
        }
        accepted_blocks.push('}');
        assert!(parse(&accepted_blocks).is_ok(), "the documented parser limit should be inclusive");

        let mut nested_blocks = String::from("genesis 1; sprout main() {");
        for _ in 0..MAX_PARSE_NESTING {
            nested_blocks.push_str("if true {");
        }
        nested_blocks.push_str("echo(1);");
        for _ in 0..MAX_PARSE_NESTING {
            nested_blocks.push('}');
        }
        nested_blocks.push('}');
        let block_result = std::panic::catch_unwind(|| parse(&nested_blocks));
        assert!(block_result.is_ok(), "deeply nested blocks must not panic");
        let block_error = block_result.unwrap().expect_err("excessive block nesting must be rejected");
        assert!(block_error.message.contains("maximum parser statement nesting depth"));
        assert!(block_error.span.is_valid_for(&nested_blocks));

        let nested_expression = format!(
            "genesis 1; sprout main() {{ echo({}1{}); }}",
            "(".repeat(MAX_PARSE_NESTING + 8),
            ")".repeat(MAX_PARSE_NESTING + 8),
        );
        let expression_result = std::panic::catch_unwind(|| parse(&nested_expression));
        assert!(expression_result.is_ok(), "deeply nested expressions must not panic");
        let expression_error = expression_result.unwrap().expect_err("excessive expression nesting must be rejected");
        assert!(expression_error.message.contains("maximum parser expression nesting depth"));
        assert!(expression_error.span.is_valid_for(&nested_expression));
    }

}
