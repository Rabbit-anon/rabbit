//! Small, dependency-free lexer and parser for the RABBIT Genesis syntax experiment.

pub mod source_map;
pub mod spanned;
pub use spanned::{parse_spanned, SpannedExpr, SpannedProgram, SpannedStatement};

use source_map::SourceSpan;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Ident(String), Integer(i64), Genesis, Sprout, Seed, Echo, If, Else, For, In,
    IntType, BoolType, True, False, Let, Mut, While, Loop, Break, Continue,
    LeftParen, RightParen, LeftBrace, RightBrace, Colon, Semicolon,
    Equal, EqualEqual, Bang, BangEqual, AndAnd, OrOr, Less, LessEqual, Greater, GreaterEqual, DotDot,
    Plus, Minus, Star, Slash, Eof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token { pub kind: TokenKind, pub offset: usize }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpannedToken { pub kind: TokenKind, pub offset: usize, pub span: SourceSpan }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError { pub offset: usize, pub message: String }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpannedParseError { pub offset: usize, pub span: SourceSpan, pub message: String }

impl std::fmt::Display for SpannedParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at byte {}", self.message, self.offset)
    }
}
impl std::error::Error for SpannedParseError {}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at byte {}", self.message, self.offset)
    }
}
impl std::error::Error for ParseError {}

fn error(offset: usize, message: impl Into<String>) -> SpannedParseError {
    SpannedParseError { offset, span: SourceSpan { start: offset, end: offset }, message: message.into() }
}

pub fn lex(source: &str) -> Result<Vec<Token>, ParseError> {
    lex_spanned(source)
        .map(|tokens| tokens.into_iter().map(|token| Token { kind: token.kind, offset: token.offset }).collect())
        .map_err(|error| ParseError { offset: error.offset, message: error.message })
}

pub fn lex_spanned(source: &str) -> Result<Vec<SpannedToken>, SpannedParseError> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() { i += 1; continue; }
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
            tokens.push(SpannedToken { kind, offset: start, span: SourceSpan { start, end: i } });
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_digit() { i += 1; }
            let value = source[start..i].parse::<i64>()
                .map_err(|_| error(start, "integer literal is out of range"))?;
            tokens.push(SpannedToken { kind: TokenKind::Integer(value), offset: start, span: SourceSpan { start, end: i } });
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
            _ => return Err(error(i, format!("unexpected character '{}'", b as char))),
        };
        tokens.push(SpannedToken { kind, offset: i, span: SourceSpan { start: i, end: i + width } });
        i += width;
    }
    tokens.push(SpannedToken { kind: TokenKind::Eof, offset: source.len(), span: SourceSpan { start: source.len(), end: source.len() } });
    Ok(tokens)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeName { Int, Bool }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program { pub language_version: u32, pub name: String, pub statements: Vec<Statement> }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Statement {
    Binding { name: String, ty: TypeName, value: Expr, mutable: bool },
    Assignment { name: String, value: Expr },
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
    Integer(i64), Boolean(bool), Name(String),
    Binary { op: BinaryOp, left: Box<Expr>, right: Box<Expr> },
    Compare { op: CompareOp, left: Box<Expr>, right: Box<Expr> },
    Not(Box<Expr>),
    Logical { op: LogicalOp, left: Box<Expr>, right: Box<Expr> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp { Add, Subtract, Multiply, Divide }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareOp { Equal, NotEqual, Less, LessEqual, Greater, GreaterEqual }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogicalOp { And, Or }

pub fn parse(source: &str) -> Result<Program, ParseError> {
    Parser::new(lex_spanned(source).map_err(|error| ParseError { offset: error.offset, message: error.message })?)
        .program().map_err(|error| ParseError { offset: error.offset, message: error.message })
}

struct Parser { tokens: Vec<SpannedToken>, current: usize, language_version: u32 }

impl Parser {
    fn new(tokens: Vec<SpannedToken>) -> Self { Self { tokens, current: 0, language_version: 0 } }
    fn current(&self) -> &SpannedToken { &self.tokens[self.current] }
    fn advance(&mut self) -> SpannedToken {
        let token = self.tokens[self.current].clone();
        if !matches!(token.kind, TokenKind::Eof) { self.current += 1; }
        token
    }
    fn consume(&mut self, expected: TokenKind, message: &str) -> Result<SpannedToken, SpannedParseError> {
        if self.current().kind == expected { Ok(self.advance()) }
        else { Err(error(self.current().offset, message)) }
    }
    fn identifier(&mut self, message: &str) -> Result<String, SpannedParseError> {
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
                _ => Err(error(token.offset, message)),
            },
            _ => Err(error(token.offset, message)),
        }
    }
    fn program(mut self) -> Result<Program, SpannedParseError> {
        if matches!(self.current().kind, TokenKind::Genesis) {
            self.advance();
            let version = match self.advance().kind {
                TokenKind::Integer(1) => 1,
                TokenKind::Integer(_) => return Err(error(self.current().offset, "only Genesis 1 is currently supported as an explicit profile")),
                _ => return Err(error(self.current().offset, "expected language version after 'genesis'")),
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
            return Err(error(self.current().offset, "unexpected tokens after function"));
        }
        Ok(Program { language_version: self.language_version, name, statements })
    }
    fn block_body(&mut self, message: &str) -> Result<Vec<Statement>, SpannedParseError> {
        self.consume(TokenKind::LeftBrace, message)?;
        let mut statements = Vec::new();
        while !matches!(self.current().kind, TokenKind::RightBrace | TokenKind::Eof) {
            statements.push(self.statement()?);
        }
        self.consume(TokenKind::RightBrace, "expected '}' to close block")?;
        Ok(statements)
    }
    fn statement(&mut self) -> Result<Statement, SpannedParseError> {
        match self.current().kind {
            TokenKind::Seed | TokenKind::Let => {
                let mutable = matches!(self.current().kind, TokenKind::Let);
                if mutable && self.language_version < 1 {
                    return Err(error(self.current().offset, "mutable bindings require the Genesis 1 profile; add 'genesis 1;'"));
                }
                self.advance();
                if mutable {
                    self.consume(TokenKind::Mut, "expected 'mut' after 'let'")?;
                }
                let name = self.identifier("expected binding name")?;
                self.consume(TokenKind::Colon, "expected ':' after binding name")?;
                let ty = match self.advance().kind {
                    TokenKind::IntType => TypeName::Int,
                    TokenKind::BoolType if self.language_version >= 1 => TypeName::Bool,
                    TokenKind::BoolType => return Err(error(self.current().offset, "Bool requires the Genesis 1 profile; add 'genesis 1;'")),
                    _ => return Err(error(self.current().offset, "expected type 'Int' or 'Bool'")),
                };
                self.consume(TokenKind::Equal, "expected '=' in binding")?;
                let value = self.expression()?;
                self.consume(TokenKind::Semicolon, "expected ';' after binding")?;
                Ok(Statement::Binding { name, ty, value, mutable })
            }
            TokenKind::Ident(_) if matches!(self.tokens.get(self.current + 1).map(|t| &t.kind), Some(TokenKind::Equal)) => {
                if self.language_version < 1 {
                    return Err(error(self.current().offset, "assignment requires the Genesis 1 profile; add 'genesis 1;'"));
                }
                let name = match self.advance().kind {
                    TokenKind::Ident(name) => name,
                    _ => unreachable!(),
                };
                self.consume(TokenKind::Equal, "expected '=' in assignment")?;
                let value = self.expression()?;
                self.consume(TokenKind::Semicolon, "expected ';' after assignment")?;
                Ok(Statement::Assignment { name, value })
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
                if self.language_version < 1 { return Err(error(self.current().offset, "if requires the Genesis 1 profile; add 'genesis 1;'")); }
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
                if self.language_version < 1 { return Err(error(self.current().offset, "for requires the Genesis 1 profile; add 'genesis 1;'")); }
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
                if self.language_version < 1 { return Err(error(self.current().offset, "while requires the Genesis 1 profile; add 'genesis 1;'")); }
                self.advance();
                let condition = self.expression()?;
                let body = self.block_body("expected '{' after while condition")?;
                Ok(Statement::While { condition, body })
            }
            TokenKind::Loop => {
                if self.language_version < 1 { return Err(error(self.current().offset, "loop requires the Genesis 1 profile; add 'genesis 1;'")); }
                self.advance();
                let body = self.block_body("expected '{' after loop")?;
                Ok(Statement::Loop { body })
            }
            TokenKind::Break => {
                if self.language_version < 1 { return Err(error(self.current().offset, "break requires the Genesis 1 profile; add 'genesis 1;'")); }
                self.advance();
                self.consume(TokenKind::Semicolon, "expected ';' after break")?;
                Ok(Statement::Break)
            }
            TokenKind::Continue => {
                if self.language_version < 1 { return Err(error(self.current().offset, "continue requires the Genesis 1 profile; add 'genesis 1;'")); }
                self.advance();
                self.consume(TokenKind::Semicolon, "expected ';' after continue")?;
                Ok(Statement::Continue)
            }
            _ => Err(error(self.current().offset, "expected 'seed', 'let mut', assignment, 'echo', 'if', 'for', 'while', 'loop', 'break', or 'continue' statement")),
        }
    }
    fn expression(&mut self) -> Result<Expr, SpannedParseError> { self.parse_precedence(0) }
    fn parse_precedence(&mut self, min_precedence: u8) -> Result<Expr, SpannedParseError> {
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
                return Err(error(self.current().offset, "Boolean and comparison operators require the Genesis 1 profile; add 'genesis 1;'"));
            }
            let token = self.advance();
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
                        return Err(error(self.current().offset, "chained comparisons are not supported"));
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
                    Expr::Binary { op, left: Box::new(left), right: Box::new(right) }
                }
            };
        }
        Ok(left)
    }
    fn primary(&mut self) -> Result<Expr, SpannedParseError> {
        let token = self.advance();
        if token.kind == TokenKind::Bang {
            if self.language_version < 1 {
                return Err(error(token.offset, "Boolean operators require the Genesis 1 profile; add 'genesis 1;'"));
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
            TokenKind::True | TokenKind::False => Err(error(token.offset, "Boolean literals require the Genesis 1 profile; add 'genesis 1;'")),
            TokenKind::Ident(name) => Ok(Expr::Name(name)),
            TokenKind::LeftParen => {
                let expr = self.expression()?;
                self.consume(TokenKind::RightParen, "expected ')'")?;
                Ok(expr)
            }
            _ => Err(error(token.offset, "expected integer, Boolean, identifier, or parenthesized expression")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lexes_reserved_words_comparisons_boolean_operators_and_ranges() {
        let tokens = lex("genesis 1; sprout main() { if true { for i in 0..3 { echo(i); } } }").unwrap();
        assert!(tokens.iter().any(|t| t.kind == TokenKind::If));
        assert_eq!(lex_spanned("sprout").unwrap()[0].span, SourceSpan { start: 0, end: 6 });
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
        assert!(matches!(&program.statements[0], Statement::Binding { value: Expr::Binary { op: BinaryOp::Add, .. }, .. }));
    }
    #[test]
    fn parses_nested_if_and_range_loop() {
        let program = parse("genesis 1; sprout main() { if 2 < 3 { for i in 0..2 { echo(i); } } else { echo(9); } }").unwrap();
        assert!(matches!(&program.statements[0], Statement::If { then_body, else_body, .. }
            if matches!(then_body.first(), Some(Statement::ForRange { .. })) && else_body.len() == 1));
    }
    #[test]
    fn parses_boolean_precedence_and_unary_not() {
        let program = parse("genesis 1; sprout main() { if !false || true && false { echo(1); } }").unwrap();
        let Statement::If { condition: Expr::Logical { op: LogicalOp::Or, right, .. }, .. } = &program.statements[0] else { panic!("expected OR at the root"); };
        assert!(matches!(right.as_ref(), Expr::Logical { op: LogicalOp::And, .. }));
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
        assert!(matches!(&program.statements[0], Statement::Binding { mutable: true, name, .. } if name == "count"));
        assert!(matches!(&program.statements[1], Statement::Assignment { name, .. } if name == "count"));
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
        assert!(matches!(&program.statements[1], Statement::While { .. }));
        assert!(matches!(&program.statements[2], Statement::Loop { .. }));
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
        let Statement::While { body, .. } = &program.statements[0] else { panic!("expected while"); };
        let Statement::If { then_body, else_body, .. } = &body[0] else { panic!("expected if"); };
        assert!(matches!(then_body.first(), Some(Statement::Break)));
        assert!(matches!(else_body.first(), Some(Statement::Continue)));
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
    fn rejects_unexpected_character() { assert!(lex("sprout main() { @ }").is_err()); }

    #[test]
    fn legacy_lexer_and_parser_errors_keep_their_original_public_shape() {
        let tokens = lex("sprout").unwrap();
        assert_eq!(tokens[0].offset, 0);
        assert_eq!(tokens[0].kind, TokenKind::Sprout);

        let error = lex("@").unwrap_err();
        assert_eq!(error.offset, 0);
        assert!(error.message.contains("unexpected character"));

        let parse_error = parse("sprout main() { seed x: Int = 1 }").unwrap_err();
        assert_eq!(parse_error.offset, 32);
        assert!(parse_error.message.contains("expected ';'"));
    }

    #[test]
    fn token_spans_cover_multichar_operators_and_eof() {
        let tokens = lex_spanned("a == b..c").unwrap();
        assert_eq!(tokens[1].span, SourceSpan { start: 2, end: 4 });
        assert_eq!(tokens[3].span, SourceSpan { start: 6, end: 8 });
        assert_eq!(tokens.last().unwrap().span, SourceSpan { start: 9, end: 9 });
    }

    #[test]
    fn lexical_parse_errors_expose_empty_source_spans_at_error_offsets() {
        let error = lex_spanned("@").unwrap_err();
        assert_eq!(error.span, SourceSpan { start: 0, end: 0 });
    }
}
