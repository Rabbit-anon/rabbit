//! Small, dependency-free lexer and parser for the RABBIT Genesis syntax experiment.
//! This crate parses syntax only; it does not execute programs or claim full language support.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Ident(String),
    Integer(i64),
    Sprout,
    Seed,
    Echo,
    IntType,
    LeftParen,
    RightParen,
    LeftBrace,
    RightBrace,
    Colon,
    Semicolon,
    Equal,
    Plus,
    Minus,
    Star,
    Slash,
    Eof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub offset: usize,
    pub message: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at byte {}", self.message, self.offset)
    }
}

impl std::error::Error for ParseError {}

fn error(offset: usize, message: impl Into<String>) -> ParseError {
    ParseError { offset, message: message.into() }
}

pub fn lex(source: &str) -> Result<Vec<Token>, ParseError> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &source[start..i];
            let kind = match word {
                "sprout" => TokenKind::Sprout,
                "seed" => TokenKind::Seed,
                "echo" => TokenKind::Echo,
                "Int" => TokenKind::IntType,
                _ => TokenKind::Ident(word.to_owned()),
            };
            tokens.push(Token { kind, offset: start });
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let value = source[start..i]
                .parse::<i64>()
                .map_err(|_| error(start, "integer literal is out of range"))?;
            tokens.push(Token { kind: TokenKind::Integer(value), offset: start });
            continue;
        }

        let kind = match b {
            b'(' => TokenKind::LeftParen,
            b')' => TokenKind::RightParen,
            b'{' => TokenKind::LeftBrace,
            b'}' => TokenKind::RightBrace,
            b':' => TokenKind::Colon,
            b';' => TokenKind::Semicolon,
            b'=' => TokenKind::Equal,
            b'+' => TokenKind::Plus,
            b'-' => TokenKind::Minus,
            b'*' => TokenKind::Star,
            b'/' => TokenKind::Slash,
            _ => return Err(error(i, format!("unexpected character '{}'", b as char))),
        };
        tokens.push(Token { kind, offset: i });
        i += 1;
    }

    tokens.push(Token { kind: TokenKind::Eof, offset: source.len() });
    Ok(tokens)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub name: String,
    pub statements: Vec<Statement>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Statement {
    Binding { name: String, value: Expr },
    Output(Expr),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Integer(i64),
    Name(String),
    Binary { op: BinaryOp, left: Box<Expr>, right: Box<Expr> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp { Add, Subtract, Multiply, Divide }

pub fn parse(source: &str) -> Result<Program, ParseError> {
    Parser::new(lex(source)?).program()
}

struct Parser {
    tokens: Vec<Token>,
    current: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self { Self { tokens, current: 0 } }

    fn current(&self) -> &Token { &self.tokens[self.current] }

    fn advance(&mut self) -> Token {
        let token = self.tokens[self.current].clone();
        if !matches!(token.kind, TokenKind::Eof) { self.current += 1; }
        token
    }

    fn consume(&mut self, expected: TokenKind, message: &str) -> Result<Token, ParseError> {
        if self.current().kind == expected { Ok(self.advance()) }
        else { Err(error(self.current().offset, message)) }
    }

    fn program(mut self) -> Result<Program, ParseError> {
        self.consume(TokenKind::Sprout, "expected 'sprout'")?;
        let name = match self.advance().kind {
            TokenKind::Ident(name) => name,
            _ => return Err(error(self.current().offset, "expected function name")),
        };
        self.consume(TokenKind::LeftParen, "expected '(' after function name")?;
        self.consume(TokenKind::RightParen, "expected ')' (parameters are not supported yet)")?;
        self.consume(TokenKind::LeftBrace, "expected '{' to begin function body")?;

        let mut statements = Vec::new();
        while !matches!(self.current().kind, TokenKind::RightBrace | TokenKind::Eof) {
            statements.push(self.statement()?);
        }
        self.consume(TokenKind::RightBrace, "expected '}' to close function body")?;
        if !matches!(self.current().kind, TokenKind::Eof) {
            return Err(error(self.current().offset, "unexpected tokens after function"));
        }
        Ok(Program { name, statements })
    }

    fn statement(&mut self) -> Result<Statement, ParseError> {
        match self.current().kind {
            TokenKind::Seed => {
                self.advance();
                let name = match self.advance().kind {
                    TokenKind::Ident(name) => name,
                    _ => return Err(error(self.current().offset, "expected binding name")),
                };
                self.consume(TokenKind::Colon, "expected ':' after binding name")?;
                self.consume(TokenKind::IntType, "only type 'Int' is supported in this prototype")?;
                self.consume(TokenKind::Equal, "expected '=' in binding")?;
                let value = self.expression()?;
                self.consume(TokenKind::Semicolon, "expected ';' after binding")?;
                Ok(Statement::Binding { name, value })
            }
            TokenKind::Echo => {
                self.advance();
                self.consume(TokenKind::LeftParen, "expected '(' after 'echo'")?;
                let value = self.expression()?;
                self.consume(TokenKind::RightParen, "expected ')' after output expression")?;
                self.consume(TokenKind::Semicolon, "expected ';' after output")?;
                Ok(Statement::Output(value))
            }
            _ => Err(error(self.current().offset, "expected 'seed' or 'echo' statement")),
        }
    }

    fn expression(&mut self) -> Result<Expr, ParseError> { self.parse_precedence(0) }

    fn parse_precedence(&mut self, min_precedence: u8) -> Result<Expr, ParseError> {
        let mut left = self.primary()?;
        loop {
            let (op, precedence) = match self.current().kind {
                TokenKind::Plus => (BinaryOp::Add, 1),
                TokenKind::Minus => (BinaryOp::Subtract, 1),
                TokenKind::Star => (BinaryOp::Multiply, 2),
                TokenKind::Slash => (BinaryOp::Divide, 2),
                _ => break,
            };
            if precedence < min_precedence { break; }
            self.advance();
            let right = self.parse_precedence(precedence + 1)?;
            left = Expr::Binary { op, left: Box::new(left), right: Box::new(right) };
        }
        Ok(left)
    }

    fn primary(&mut self) -> Result<Expr, ParseError> {
        let token = self.advance();
        match token.kind {
            TokenKind::Integer(value) => Ok(Expr::Integer(value)),
            TokenKind::Ident(name) => Ok(Expr::Name(name)),
            TokenKind::LeftParen => {
                let expr = self.expression()?;
                self.consume(TokenKind::RightParen, "expected ')'")?;
                Ok(expr)
            }
            _ => Err(error(token.offset, "expected integer, identifier, or parenthesized expression")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexes_reserved_words_and_operators() {
        let tokens = lex("sprout main() { seed x: Int = 2 + 3; }").unwrap();
        assert!(tokens.iter().any(|t| t.kind == TokenKind::Sprout));
        assert!(tokens.iter().any(|t| t.kind == TokenKind::Plus));
    }

    #[test]
    fn parses_binding_and_output() {
        let program = parse("sprout main() { seed total: Int = 2 + 3 * 4; echo(total); }").unwrap();
        assert_eq!(program.name, "main");
        assert_eq!(program.statements.len(), 2);
        match &program.statements[0] {
            Statement::Binding { value: Expr::Binary { op: BinaryOp::Add, .. }, .. } => {}
            other => panic!("unexpected AST: {other:?}"),
        }
    }

    #[test]
    fn rejects_missing_semicolon() {
        assert!(parse("sprout main() { seed x: Int = 1 }").is_err());
    }

    #[test]
    fn rejects_unsupported_type() {
        assert!(parse("sprout main() { seed x: Text = 1; }").is_err());
    }

    #[test]
    fn rejects_unexpected_character() {
        assert!(lex("sprout main() { @ }").is_err());
    }
}
