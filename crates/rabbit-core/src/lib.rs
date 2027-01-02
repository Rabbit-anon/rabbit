//! Minimal RABBIT core language implementation (core-0, genesis-2, genesis-3).
//!
//! A dependency-free lexer, recursive-descent parser, AST, diagnostics, and
//! deterministic tree-walking interpreter. This is the executable reference
//! for the `core-0` language profile (spec/CORE_LANGUAGE_MINIMAL.md) and its
//! `genesis-2` additive expansion (spec/GENESIS_2.md: functions, strings).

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
        Self {
            phase: Phase::Parse,
            code,
            message: message.into(),
            byte_offset: Some(offset),
        }
    }
    fn type_error(code: &'static str, message: impl Into<String>, offset: Option<usize>) -> Self {
        Self {
            phase: Phase::Type,
            code,
            message: message.into(),
            byte_offset: offset,
        }
    }
    fn runtime_error(
        code: &'static str,
        message: impl Into<String>,
        offset: Option<usize>,
    ) -> Self {
        Self {
            phase: Phase::Runtime,
            code,
            message: message.into(),
            byte_offset: offset,
        }
    }
}

////////////////////////////////////////////////////////////////////////////////
// Values

/// A runtime value in Genesis 3 (extends genesis-2).
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i64),
    Float(f64),
    Bool(bool),
    String(String),
    Seq(Vec<Value>),
    Bytes(Vec<u8>),
    Record(String, Vec<(String, Value)>),
    Union(String, Vec<(String, Value)>),
    /// `Some(v)` or `None` — genesis-3 generic option.
    Option(Box<Option<Value>>),
    /// `Ok(v)` or `Err(e)` — genesis-3 generic result.
    Result(Box<Result<Value, Value>>),
}

impl Value {
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(n) => Some(*n),
            _ => None,
        }
    }
    pub fn as_float(&self) -> Option<f64> {
        match self {
            Value::Float(f) => Some(*f),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn as_string(&self) -> Option<&String> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_seq(&self) -> Option<&[Value]> {
        match self {
            Value::Seq(v) => Some(v),
            _ => None,
        }
    }
    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Value::Bytes(b) => Some(b),
            _ => None,
        }
    }
    pub fn as_option(&self) -> Option<&Option<Value>> {
        match self {
            Value::Option(o) => Some(o),
            _ => None,
        }
    }
    pub fn as_result(&self) -> Option<&Result<Value, Value>> {
        match self {
            Value::Result(r) => Some(r),
            _ => None,
        }
    }
    pub fn type_name(&self) -> String {
        match self {
            Value::Int(_) => "Int".to_string(),
            Value::Float(_) => "Float".to_string(),
            Value::Bool(_) => "Bool".to_string(),
            Value::String(_) => "String".to_string(),
            Value::Seq(_) => "Seq".to_string(),
            Value::Bytes(_) => "Bytes".to_string(),
            Value::Record(name, _) => name.clone(),
            Value::Union(name, _) => name.clone(),
            Value::Option(_) => "Option".to_string(),
            Value::Result(_) => "Result".to_string(),
        }
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Int(n) => write!(f, "{n}"),
            Value::Float(fl) => write!(f, "{fl}"),
            Value::Bool(b) => write!(f, "{}", if *b { "true" } else { "false" }),
            Value::String(s) => write!(f, "{s}"),
            Value::Seq(elements) => {
                write!(f, "[")?;
                for (i, value) in elements.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{value}")?;
                }
                write!(f, "]")
            }
            Value::Bytes(bytes) => {
                write!(f, "Bytes([")?;
                for (i, byte) in bytes.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{byte}")?;
                }
                write!(f, "])")
            }
            Value::Record(name, fields) => {
                write!(f, "{} {{ ", name)?;
                for (i, (field, value)) in fields.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{field}: {value}")?;
                }
                write!(f, " }}")
            }
            Value::Union(name, fields) => {
                if fields.is_empty() {
                    write!(f, "{name}")
                } else {
                    write!(f, "{} {{ ", name)?;
                    for (i, (field, value)) in fields.iter().enumerate() {
                        if i > 0 {
                            write!(f, ", ")?;
                        }
                        write!(f, "{field}: {value}")?;
                    }
                    write!(f, " }}")
                }
            }
            Value::Option(opt) => match &**opt {
                Some(v) => write!(f, "Some({v})"),
                None => write!(f, "None"),
            },
            Value::Result(res) => match &**res {
                Ok(v) => write!(f, "Ok({v})"),
                Err(e) => write!(f, "Err({e})"),
            },
        }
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

/// Top-level declaration: a binding, function, record, tagged union, module, or import.
#[derive(Debug, Clone)]
pub enum Declaration {
    SeedBinding {
        name: String,
        ty: Type,
        value: Expression,
        span: SourceSpan,
        pub_: bool,
    },
    MutBinding {
        name: String,
        ty: Type,
        value: Expression,
        span: SourceSpan,
        pub_: bool,
    },
    FunctionDeclaration {
        name: String,
        params: Vec<(String, Type)>,
        return_ty: Type,
        body: Block,
        span: SourceSpan,
        pub_: bool,
    },
    RecordDecl {
        name: String,
        fields: Vec<(String, Type)>,
        span: SourceSpan,
        pub_: bool,
    },
    UnionDecl {
        name: String,
        variants: Vec<(String, Vec<(String, Type)>)>,
        span: SourceSpan,
        pub_: bool,
    },
    /// `module name { ... }` — genesis-4 module namespace.
    Module {
        name: String,
        items: Vec<Declaration>,
        span: SourceSpan,
    },
    /// `import name;` — genesis-4 import of a module's public items.
    Import { name: String, span: SourceSpan },
}

/// A statement within a block.
#[derive(Debug, Clone)]
pub enum Statement {
    SeedBinding {
        name: String,
        ty: Type,
        value: Expression,
        span: SourceSpan,
    },
    MutBinding {
        name: String,
        ty: Type,
        value: Expression,
        span: SourceSpan,
    },
    Assignment {
        name: String,
        value: Expression,
        span: SourceSpan,
    },
    Output {
        expression: Expression,
        span: SourceSpan,
    },
    If {
        condition: Expression,
        then_branch: Block,
        else_branch: Option<Block>,
        span: SourceSpan,
    },
    For {
        variable: String,
        start: Expression,
        end: Expression,
        body: Block,
        span: SourceSpan,
    },
    While {
        condition: Expression,
        body: Block,
        span: SourceSpan,
    },
    Loop {
        body: Block,
        span: SourceSpan,
    },
    Break {
        span: SourceSpan,
    },
    Continue {
        span: SourceSpan,
    },
    Match {
        expression: Expression,
        span: SourceSpan,
    },
    Return {
        expression: Expression,
        span: SourceSpan,
    },
}

/// A block of statements enclosed in braces.
#[derive(Debug, Clone, Default)]
pub struct Block {
    pub statements: Vec<Statement>,
    pub span: SourceSpan,
}

/// A type annotation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    Int,
    Float,
    Bool,
    String,
    Unit,
    Bytes,
    Record(String),
    Union(String),
    Seq(Box<Type>),
    Option(Box<Type>),
    Result(Box<Type>, Box<Type>),
}

impl Type {
    pub fn name(&self) -> String {
        match self {
            Type::Int => "Int".to_string(),
            Type::Float => "Float".to_string(),
            Type::Bool => "Bool".to_string(),
            Type::String => "String".to_string(),
            Type::Unit => "Unit".to_string(),
            Type::Bytes => "Bytes".to_string(),
            Type::Record(n) => n.clone(),
            Type::Union(n) => n.clone(),
            Type::Seq(_) => "Seq".to_string(),
            Type::Option(_) => "Option".to_string(),
            Type::Result(_, _) => "Result".to_string(),
        }
    }
}

/// A pattern for match expressions.
#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    Wildcard,
    Literal(Value),
    Constructor {
        name: String,
        bindings: Vec<String>,
    },
    Record {
        name: String,
        fields: Vec<(String, Pattern)>,
    },
}

/// An expression.
#[derive(Debug, Clone)]
pub enum Expression {
    Literal(Value, SourceSpan),
    Identifier(String, SourceSpan),
    Unary {
        op: UnaryOp,
        operand: Box<Expression>,
        span: SourceSpan,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expression>,
        right: Box<Expression>,
        span: SourceSpan,
    },
    Call {
        name: String,
        args: Vec<Expression>,
        span: SourceSpan,
    },
    PostfixQuestion {
        inner: Box<Expression>,
        span: SourceSpan,
    },
    FieldAccess {
        object: Box<Expression>,
        field: String,
        span: SourceSpan,
    },
    RecordConstruct {
        name: String,
        fields: Vec<(String, Expression)>,
        span: SourceSpan,
    },
    UnionConstruct {
        name: String,
        variant: String,
        fields: Vec<(String, Expression)>,
        span: SourceSpan,
    },
    SeqLiteral {
        elements: Vec<Expression>,
        span: SourceSpan,
    },
    Index {
        object: Box<Expression>,
        index: Box<Expression>,
        span: SourceSpan,
    },
    Match {
        scrutinee: Box<Expression>,
        arms: Vec<(Pattern, Expression)>,
        span: SourceSpan,
    },
    /// `Some(expr)` — genesis-3 Option construction.
    Some {
        inner: Box<Expression>,
        span: SourceSpan,
    },
    /// `None` — genesis-3 Option construction (absent value).
    None {
        span: SourceSpan,
    },
    /// `Ok(expr)` — genesis-3 Result construction (success).
    Ok {
        inner: Box<Expression>,
        span: SourceSpan,
    },
    /// `Err(expr)` — genesis-3 Result construction (error).
    Err {
        inner: Box<Expression>,
        span: SourceSpan,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Negate,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Equal,
    NotEqual,
    And,
    Or,
}

////////////////////////////////////////////////////////////////////////////////
// Source spans

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SourceSpan {
    pub start_byte: usize,
    pub end_byte: usize,
}

impl SourceSpan {
    pub const fn new(start_byte: usize, end_byte: usize) -> Self {
        Self {
            start_byte,
            end_byte,
        }
    }
}

////////////////////////////////////////////////////////////////////////////////
// Tokens

#[derive(Debug, Clone, PartialEq)]
enum TokenKind {
    Ident(String),
    Integer(i64),
    Float(f64),
    StringLit(String),
    Sprout,
    Seed,
    Echo,
    Let,
    Mut,
    If,
    Else,
    For,
    In,
    While,
    Loop,
    Break,
    Continue,
    Return,
    Genesis,
    Fn,
    Record,
    Union,
    Match,
    New,
    IntType,
    FloatType,
    BoolType,
    StringType,
    True,
    False,
    // Genesis 3 generics: Option and Result are handled as identifiers
    // followed by '<' in parse_type (like Seq). Some/None/Ok/Err remain
    // identifiers; the parser intercepts them contextually in parse_primary.
    LeftParen,
    RightParen,
    LeftBrace,
    RightBrace,
    LeftBracket,
    RightBracket,
    Dot,
    Colon,
    Semicolon,
    Comma,
    Equal,
    EqualEqual,
    Bang,
    BangEqual,
    AndAnd,
    OrOr,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    DotDot,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Question,
    Arrow,
    Eof,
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
        Self {
            source: source.to_string(),
            bytes: source.as_bytes().to_vec(),
            pos: 0,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }
    fn peek_next(&self) -> Option<u8> {
        self.bytes.get(self.pos + 1).copied()
    }
    fn advance(&mut self) -> Option<u8> {
        let b = self.bytes.get(self.pos).copied();
        self.pos += 1;
        b
    }
    fn skip_whitespace(&mut self) {
        while let Some(b) = self.peek() {
            match b {
                b' ' | b'\t' | b'\r' | b'\n' => {
                    self.advance();
                }
                b'/' if self.peek_next() == Some(b'/') => {
                    self.advance();
                    self.advance();
                    while let Some(b) = self.peek() {
                        if b == b'\n' {
                            break;
                        }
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
                b'(' => {
                    self.advance();
                    Token {
                        kind: TokenKind::LeftParen,
                        offset,
                    }
                }
                b')' => {
                    self.advance();
                    Token {
                        kind: TokenKind::RightParen,
                        offset,
                    }
                }
                b'{' => {
                    self.advance();
                    Token {
                        kind: TokenKind::LeftBrace,
                        offset,
                    }
                }
                b'}' => {
                    self.advance();
                    Token {
                        kind: TokenKind::RightBrace,
                        offset,
                    }
                }
                b'[' => {
                    self.advance();
                    Token {
                        kind: TokenKind::LeftBracket,
                        offset,
                    }
                }
                b']' => {
                    self.advance();
                    Token {
                        kind: TokenKind::RightBracket,
                        offset,
                    }
                }
                b';' => {
                    self.advance();
                    Token {
                        kind: TokenKind::Semicolon,
                        offset,
                    }
                }
                b':' => {
                    self.advance();
                    Token {
                        kind: TokenKind::Colon,
                        offset,
                    }
                }
                b',' => {
                    self.advance();
                    Token {
                        kind: TokenKind::Comma,
                        offset,
                    }
                }
                b'=' => {
                    self.advance();
                    if self.peek() == Some(b'=') {
                        self.advance();
                        Token {
                            kind: TokenKind::EqualEqual,
                            offset,
                        }
                    } else if self.peek() == Some(b'>') {
                        self.advance();
                        Token {
                            kind: TokenKind::Arrow,
                            offset,
                        }
                    } else {
                        Token {
                            kind: TokenKind::Equal,
                            offset,
                        }
                    }
                }
                b'!' => {
                    self.advance();
                    if self.peek() == Some(b'=') {
                        self.advance();
                        Token {
                            kind: TokenKind::BangEqual,
                            offset,
                        }
                    } else {
                        Token {
                            kind: TokenKind::Bang,
                            offset,
                        }
                    }
                }
                b'&' if self.peek_next() == Some(b'&') => {
                    self.advance();
                    self.advance();
                    Token {
                        kind: TokenKind::AndAnd,
                        offset,
                    }
                }
                b'|' if self.peek_next() == Some(b'|') => {
                    self.advance();
                    self.advance();
                    Token {
                        kind: TokenKind::OrOr,
                        offset,
                    }
                }
                b'<' => {
                    self.advance();
                    if self.peek() == Some(b'=') {
                        self.advance();
                        Token {
                            kind: TokenKind::LessEqual,
                            offset,
                        }
                    } else {
                        Token {
                            kind: TokenKind::Less,
                            offset,
                        }
                    }
                }
                b'>' => {
                    self.advance();
                    if self.peek() == Some(b'=') {
                        self.advance();
                        Token {
                            kind: TokenKind::GreaterEqual,
                            offset,
                        }
                    } else {
                        Token {
                            kind: TokenKind::Greater,
                            offset,
                        }
                    }
                }
                b'.' if self.peek_next() == Some(b'.') => {
                    self.advance();
                    self.advance();
                    Token {
                        kind: TokenKind::DotDot,
                        offset,
                    }
                }
                b'.' => {
                    self.advance();
                    Token {
                        kind: TokenKind::Dot,
                        offset,
                    }
                }
                b'+' => {
                    self.advance();
                    Token {
                        kind: TokenKind::Plus,
                        offset,
                    }
                }
                b'-' => {
                    self.advance();
                    Token {
                        kind: TokenKind::Minus,
                        offset,
                    }
                }
                b'*' => {
                    self.advance();
                    Token {
                        kind: TokenKind::Star,
                        offset,
                    }
                }
                b'/' => {
                    self.advance();
                    Token {
                        kind: TokenKind::Slash,
                        offset,
                    }
                }
                b'%' => {
                    self.advance();
                    Token {
                        kind: TokenKind::Percent,
                        offset,
                    }
                }
                b'?' => {
                    self.advance();
                    Token {
                        kind: TokenKind::Question,
                        offset,
                    }
                }
                b'"' => {
                    let start = self.pos;
                    self.advance(); // opening quote
                    let mut s = String::new();
                    loop {
                        match self.peek() {
                            Some(b'"') => {
                                self.advance();
                                break;
                            }
                            Some(b'\\') => {
                                self.advance();
                                match self.peek() {
                                    Some(b'"') => {
                                        s.push('"');
                                        self.advance();
                                    }
                                    Some(b'\\') => {
                                        s.push('\\');
                                        self.advance();
                                    }
                                    Some(b'n') => {
                                        s.push('\n');
                                        self.advance();
                                    }
                                    Some(b't') => {
                                        s.push('\t');
                                        self.advance();
                                    }
                                    Some(b'r') => {
                                        s.push('\r');
                                        self.advance();
                                    }
                                    _ => {
                                        return Err(Diagnostic::parse(
                                            "ParseError",
                                            "invalid escape sequence in string literal",
                                            self.pos,
                                        ))
                                    }
                                }
                            }
                            Some(c) if c == b'\n' || c == b'\r' => {
                                return Err(Diagnostic::parse(
                                    "ParseError",
                                    "unterminated string literal",
                                    start,
                                ));
                            }
                            Some(c) => {
                                s.push(c as char);
                                self.advance();
                            }
                            None => {
                                return Err(Diagnostic::parse(
                                    "ParseError",
                                    "unterminated string literal",
                                    start,
                                ))
                            }
                        }
                    }
                    Token {
                        kind: TokenKind::StringLit(s),
                        offset: start,
                    }
                }
                b'0'..=b'9' => {
                    let start = self.pos;
                    while let Some(d) = self.peek() {
                        if d.is_ascii_digit() {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    // A '.' followed by a digit makes this a float literal;
                    // otherwise the '.' belongs to the next token (e.g. a field access or range).
                    if self.peek() == Some(b'.')
                        && self
                            .peek_next()
                            .map(|c| c.is_ascii_digit())
                            .unwrap_or(false)
                    {
                        self.advance(); // consume '.'
                        while let Some(d) = self.peek() {
                            if d.is_ascii_digit() {
                                self.advance();
                            } else {
                                break;
                            }
                        }
                        let text = &self.source[start..self.pos];
                        let value: f64 = text.parse().map_err(|_| {
                            Diagnostic::parse(
                                "ParseError",
                                format!("float literal out of range: {text}"),
                                start,
                            )
                        })?;
                        Token {
                            kind: TokenKind::Float(value),
                            offset: start,
                        }
                    } else {
                        let text = &self.source[start..self.pos];
                        let value: i64 = text.parse().map_err(|_| {
                            Diagnostic::parse(
                                "ParseError",
                                format!("integer literal out of range: {text}"),
                                start,
                            )
                        })?;
                        Token {
                            kind: TokenKind::Integer(value),
                            offset: start,
                        }
                    }
                }
                b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                    let start = self.pos;
                    while let Some(c) = self.peek() {
                        if c.is_ascii_alphanumeric() || c == b'_' {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    let text = &self.source[start..self.pos];
                    let kind = match text {
                        "sprout" => TokenKind::Sprout,
                        "seed" => TokenKind::Seed,
                        "echo" => TokenKind::Echo,
                        "let" => TokenKind::Let,
                        "mut" => TokenKind::Mut,
                        "if" => TokenKind::If,
                        "else" => TokenKind::Else,
                        "for" => TokenKind::For,
                        "in" => TokenKind::In,
                        "while" => TokenKind::While,
                        "loop" => TokenKind::Loop,
                        "break" => TokenKind::Break,
                        "continue" => TokenKind::Continue,
                        "Int" => TokenKind::IntType,
                        "Float" => TokenKind::FloatType,
                        "Bool" => TokenKind::BoolType,
                        "String" => TokenKind::StringType,
                        "true" => TokenKind::True,
                        "false" => TokenKind::False,
                        "genesis" => TokenKind::Genesis,
                        "fn" => TokenKind::Fn,
                        "return" => TokenKind::Return,
                        "record" => TokenKind::Record,
                        "union" => TokenKind::Union,
                        "match" => TokenKind::Match,
                        "new" => TokenKind::New,
                        // Genesis 3: Option/Result are identifiers in type position
                        // (handled in parse_type when followed by '<').
                        // Some/None/Ok/Err remain identifiers; parser handles
                        // them contextually in parse_primary.
                        _ => TokenKind::Ident(text.to_string()),
                    };
                    Token {
                        kind,
                        offset: start,
                    }
                }
                _ => {
                    return Err(Diagnostic::parse(
                        "ParseError",
                        format!("unexpected character: {:?}", b as char),
                        offset,
                    ))
                }
            };
            tokens.push(token);
        }
        tokens.push(Token {
            kind: TokenKind::Eof,
            offset: self.pos,
        });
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
    fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }
    fn advance(&mut self) -> Token {
        let t = self.tokens[self.pos].clone();
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        t
    }
    fn match_token(&mut self, kind: TokenKind) -> bool {
        if self.peek().kind == kind {
            self.advance();
            true
        } else {
            false
        }
    }
    fn expect(&mut self, kind: TokenKind, message: &str) -> Result<Token, Diagnostic> {
        if self.peek().kind == kind {
            Ok(self.advance())
        } else {
            let tok = self.peek();
            Err(Diagnostic::parse(
                "ParseError",
                format!("{message}, found {:?}", tok.kind),
                tok.offset,
            ))
        }
    }
    fn span_of(&self, start: usize, end: usize) -> SourceSpan {
        SourceSpan::new(start, end)
    }

    pub fn parse(&mut self) -> Result<Program, Diagnostic> {
        // Optional genesis profile prefix: "genesis 2;" / "genesis 3;" / "genesis 4;"
        if self.match_token(TokenKind::Genesis) {
            match &self.peek().kind {
                TokenKind::Integer(2) | TokenKind::Integer(3) | TokenKind::Integer(4) => {
                    self.advance();
                }
                _ => {
                    return Err(Diagnostic::parse(
                        "ParseError",
                        "expected profile version '2', '3' or '4' after 'genesis'",
                        self.peek().offset,
                    ))
                }
            }
            self.expect(
                TokenKind::Semicolon,
                "expected ';' after genesis profile declaration",
            )?;
        }
        let mut declarations = Vec::new();
        loop {
            match &self.peek().kind {
                TokenKind::Sprout => break,
                TokenKind::Seed
                | TokenKind::Let
                | TokenKind::Fn
                | TokenKind::Record
                | TokenKind::Union => {
                    declarations.push(self.parse_declaration_item(false)?);
                }
                TokenKind::Ident(name) if name == "module" => {
                    declarations.push(self.parse_module_declaration()?)
                }
                TokenKind::Ident(name) if name == "import" => {
                    declarations.push(self.parse_import_declaration()?)
                }
                TokenKind::Ident(name) if name == "pub" => {
                    self.advance(); // consume 'pub'
                    declarations.push(self.parse_declaration_item(true)?);
                }
                TokenKind::Eof => {
                    return Err(Diagnostic::parse(
                        "ParseError",
                        "expected 'sprout main()', reached end of file",
                        self.peek().offset,
                    ))
                }
                _ => {
                    return Err(Diagnostic::parse(
                        "ParseError",
                        "expected declaration or 'sprout main()'",
                        self.peek().offset,
                    ))
                }
            }
        }
        let main = self.parse_main()?;
        Ok(Program { declarations, main })
    }

    /// Parse one item inside a module body: an optional `pub` visibility modifier
    /// followed by a declaration, or an `import`.
    fn parse_module_item(&mut self) -> Result<Declaration, Diagnostic> {
        let pub_ = self.match_ident_text("pub");
        match &self.peek().kind {
            TokenKind::Seed
            | TokenKind::Let
            | TokenKind::Fn
            | TokenKind::Record
            | TokenKind::Union => self.parse_declaration_item(pub_),
            TokenKind::Ident(name) if name == "import" => self.parse_import_declaration(),
            TokenKind::Ident(name) if name == "module" => Err(Diagnostic::parse(
                "ParseError",
                "nested module declarations are not supported",
                self.peek().offset,
            )),
            _ => Err(Diagnostic::parse(
                "ParseError",
                "expected module item declaration",
                self.peek().offset,
            )),
        }
    }

    /// Parse a declaration with an already-resolved `pub` visibility flag.
    fn parse_declaration_item(&mut self, pub_: bool) -> Result<Declaration, Diagnostic> {
        let start = self.peek().offset;
        if self.match_token(TokenKind::Seed) {
            let name = self.expect_identifier()?;
            self.expect(TokenKind::Colon, "expected ':' after binding name")?;
            let ty = self.parse_type()?;
            self.expect(TokenKind::Equal, "expected '=' after type annotation")?;
            let value = self.parse_expression()?;
            self.expect(TokenKind::Semicolon, "expected ';' after declaration")?;
            Ok(Declaration::SeedBinding {
                name,
                ty,
                value,
                span: self.span_of(start, self.peek().offset),
                pub_,
            })
        } else if self.match_token(TokenKind::Let) {
            self.expect(TokenKind::Mut, "expected 'mut' after 'let'")?;
            let name = self.expect_identifier()?;
            self.expect(TokenKind::Colon, "expected ':' after binding name")?;
            let ty = self.parse_type()?;
            self.expect(TokenKind::Equal, "expected '=' after type annotation")?;
            let value = self.parse_expression()?;
            self.expect(TokenKind::Semicolon, "expected ';' after declaration")?;
            Ok(Declaration::MutBinding {
                name,
                ty,
                value,
                span: self.span_of(start, self.peek().offset),
                pub_,
            })
        } else if self.match_token(TokenKind::Fn) {
            self.parse_function_declaration_with_visibility(start, pub_)
        } else if self.match_token(TokenKind::Record) {
            self.parse_record_declaration_with_visibility(start, pub_)
        } else if self.match_token(TokenKind::Union) {
            self.parse_union_declaration_with_visibility(start, pub_)
        } else {
            let tok = self.peek();
            Err(Diagnostic::parse(
                "ParseError",
                "expected 'seed', 'let mut', 'fn', 'record', or 'union'",
                tok.offset,
            ))
        }
    }

    fn match_ident_text(&mut self, text: &str) -> bool {
        match &self.peek().kind {
            TokenKind::Ident(name) if name == text => {
                self.advance();
                true
            }
            _ => false,
        }
    }

    fn expect_ident_text(&mut self, text: &str) -> Result<(), Diagnostic> {
        match &self.peek().kind {
            TokenKind::Ident(name) if name == text => {
                self.advance();
                Ok(())
            }
            _ => {
                let tok = self.peek();
                Err(Diagnostic::parse(
                    "ParseError",
                    format!("expected '{text}', found {:?}", tok.kind),
                    tok.offset,
                ))
            }
        }
    }

    fn parse_module_declaration(&mut self) -> Result<Declaration, Diagnostic> {
        let start = self.peek().offset;
        self.expect_ident_text("module")?;
        let name = self.expect_identifier()?;
        self.expect(TokenKind::LeftBrace, "expected '{' after module name")?;
        let mut items = Vec::new();
        while !self.match_token(TokenKind::RightBrace) {
            items.push(self.parse_module_item()?);
        }
        Ok(Declaration::Module {
            name,
            items,
            span: self.span_of(start, self.peek().offset),
        })
    }

    fn parse_import_declaration(&mut self) -> Result<Declaration, Diagnostic> {
        let start = self.peek().offset;
        self.expect_ident_text("import")?;
        let name = self.expect_identifier()?;
        self.expect(
            TokenKind::Semicolon,
            "expected ';' after import module name",
        )?;
        Ok(Declaration::Import {
            name,
            span: self.span_of(start, self.peek().offset),
        })
    }

    fn parse_function_declaration_with_visibility(
        &mut self,
        start: usize,
        pub_: bool,
    ) -> Result<Declaration, Diagnostic> {
        let name = self.expect_identifier()?;
        self.expect(TokenKind::LeftParen, "expected '(' after function name")?;
        let mut params = Vec::new();
        if !self.match_token(TokenKind::RightParen) {
            loop {
                let param_name = self.expect_identifier()?;
                self.expect(TokenKind::Colon, "expected ':' after parameter name")?;
                let param_ty = self.parse_type()?;
                params.push((param_name, param_ty));
                if self.match_token(TokenKind::RightParen) {
                    break;
                }
                self.expect(TokenKind::Comma, "expected ',' or ')' after parameter")?;
            }
        }
        self.expect(TokenKind::Colon, "expected ':' before return type")?;
        let return_ty = self.parse_type()?;
        let body = self.parse_block()?;
        Ok(Declaration::FunctionDeclaration {
            name,
            params,
            return_ty,
            body,
            span: self.span_of(start, self.peek().offset),
            pub_,
        })
    }

    fn parse_record_declaration_with_visibility(
        &mut self,
        start: usize,
        pub_: bool,
    ) -> Result<Declaration, Diagnostic> {
        let name = self.expect_identifier()?;
        self.expect(TokenKind::LeftBrace, "expected '{' after record name")?;
        let mut fields = Vec::new();
        while !self.match_token(TokenKind::RightBrace) {
            let field_name = self.expect_identifier()?;
            self.expect(TokenKind::Colon, "expected ':' after field name")?;
            let field_ty = self.parse_type()?;
            self.expect(TokenKind::Semicolon, "expected ';' after field declaration")?;
            fields.push((field_name, field_ty));
        }
        Ok(Declaration::RecordDecl {
            name,
            fields,
            span: self.span_of(start, self.peek().offset),
            pub_,
        })
    }

    fn parse_union_declaration_with_visibility(
        &mut self,
        start: usize,
        pub_: bool,
    ) -> Result<Declaration, Diagnostic> {
        let name = self.expect_identifier()?;
        self.expect(TokenKind::LeftBrace, "expected '{' after union name")?;
        let mut variants = Vec::new();
        while !self.match_token(TokenKind::RightBrace) {
            let variant_name = self.expect_identifier()?;
            let mut fields = Vec::new();
            if self.match_token(TokenKind::LeftBrace) {
                let first = self.expect_identifier()?;
                self.expect(TokenKind::Colon, "expected ':' after payload field name")?;
                let field_ty = self.parse_type()?;
                fields.push((first, field_ty));
                while self.match_token(TokenKind::Comma) {
                    let field_name = self.expect_identifier()?;
                    self.expect(TokenKind::Colon, "expected ':' after payload field name")?;
                    let field_ty = self.parse_type()?;
                    fields.push((field_name, field_ty));
                }
                self.expect(TokenKind::RightBrace, "expected '}' after payload fields")?;
            }
            variants.push((variant_name, fields));
            if self.match_token(TokenKind::Comma) { /* allow trailing comma */ }
        }
        Ok(Declaration::UnionDecl {
            name,
            variants,
            span: self.span_of(start, self.peek().offset),
            pub_,
        })
    }

    fn parse_main(&mut self) -> Result<Block, Diagnostic> {
        let _start = self.peek().offset;
        self.expect(TokenKind::Sprout, "expected 'sprout'")?;
        match &self.peek().kind {
            TokenKind::Ident(name) if name == "main" => {
                self.advance();
            }
            _ => {
                return Err(Diagnostic::parse(
                    "ParseError",
                    "expected 'main' after 'sprout'",
                    self.peek().offset,
                ))
            }
        }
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
        Ok(Block {
            statements,
            span: self.span_of(start, self.peek().offset),
        })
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
                Ok(Statement::SeedBinding {
                    name,
                    ty,
                    value,
                    span: self.span_of(start, self.peek().offset),
                })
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
                Ok(Statement::MutBinding {
                    name,
                    ty,
                    value,
                    span: self.span_of(start, self.peek().offset),
                })
            }
            TokenKind::If => {
                self.advance();
                let condition = self.parse_expression()?;
                let then_branch = self.parse_block()?;
                let else_branch = if self.match_token(TokenKind::Else) {
                    Some(self.parse_block()?)
                } else {
                    None
                };
                Ok(Statement::If {
                    condition,
                    then_branch,
                    else_branch,
                    span: self.span_of(start, self.peek().offset),
                })
            }
            TokenKind::For => {
                self.advance();
                let variable = self.expect_identifier()?;
                self.expect(TokenKind::In, "expected 'in' after for variable")?;
                let start_expr = self.parse_expression()?;
                self.expect(TokenKind::DotDot, "expected '..' in for range")?;
                let end_expr = self.parse_expression()?;
                let body = self.parse_block()?;
                Ok(Statement::For {
                    variable,
                    start: start_expr,
                    end: end_expr,
                    body,
                    span: self.span_of(start, self.peek().offset),
                })
            }
            TokenKind::While => {
                self.advance();
                let condition = self.parse_expression()?;
                let body = self.parse_block()?;
                Ok(Statement::While {
                    condition,
                    body,
                    span: self.span_of(start, self.peek().offset),
                })
            }
            TokenKind::Loop => {
                self.advance();
                let body = self.parse_block()?;
                Ok(Statement::Loop {
                    body,
                    span: self.span_of(start, self.peek().offset),
                })
            }
            TokenKind::Break => {
                self.advance();
                self.expect(TokenKind::Semicolon, "expected ';' after 'break'")?;
                Ok(Statement::Break {
                    span: self.span_of(start, self.peek().offset),
                })
            }
            TokenKind::Continue => {
                self.advance();
                self.expect(TokenKind::Semicolon, "expected ';' after 'continue'")?;
                Ok(Statement::Continue {
                    span: self.span_of(start, self.peek().offset),
                })
            }
            TokenKind::Match => {
                let expression = self.parse_expression()?;
                Ok(Statement::Match {
                    expression,
                    span: self.span_of(start, self.peek().offset),
                })
            }
            TokenKind::Return => {
                self.advance();
                let expression = self.parse_expression()?;
                self.expect(TokenKind::Semicolon, "expected ';' after return expression")?;
                Ok(Statement::Return {
                    expression,
                    span: self.span_of(start, self.peek().offset),
                })
            }
            TokenKind::Echo => {
                self.advance();
                self.expect(TokenKind::LeftParen, "expected '(' after 'echo'")?;
                let expression = self.parse_expression()?;
                self.expect(TokenKind::RightParen, "expected ')' after echo argument")?;
                self.expect(TokenKind::Semicolon, "expected ';' after echo statement")?;
                Ok(Statement::Output {
                    expression,
                    span: self.span_of(start, self.peek().offset),
                })
            }
            TokenKind::Ident(_) => {
                let name = self.expect_identifier()?;
                self.expect(TokenKind::Equal, "expected '=' after identifier")?;
                let value = self.parse_expression()?;
                self.expect(TokenKind::Semicolon, "expected ';' after assignment")?;
                Ok(Statement::Assignment {
                    name,
                    value,
                    span: self.span_of(start, self.peek().offset),
                })
            }
            _ => {
                let tok = self.peek();
                Err(Diagnostic::parse(
                    "ParseError",
                    "expected statement",
                    tok.offset,
                ))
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
                Err(Diagnostic::parse(
                    "ParseError",
                    format!("expected identifier, found {:?}", tok.kind),
                    tok.offset,
                ))
            }
        }
    }

    fn parse_type(&mut self) -> Result<Type, Diagnostic> {
        match &self.peek().kind {
            TokenKind::IntType => {
                self.advance();
                Ok(Type::Int)
            }
            TokenKind::FloatType => {
                self.advance();
                Ok(Type::Float)
            }
            TokenKind::BoolType => {
                self.advance();
                Ok(Type::Bool)
            }
            TokenKind::StringType => {
                self.advance();
                Ok(Type::String)
            }
            TokenKind::Ident(name) => {
                let name = name.clone();
                self.advance();
                match name.as_str() {
                    "Unit" => Ok(Type::Unit),
                    "Bytes" => Ok(Type::Bytes),
                    "Seq" if self.peek().kind == TokenKind::Less => {
                        self.advance(); // consume '<'
                        let elem = self.parse_type()?;
                        self.expect(
                            TokenKind::Greater,
                            "expected '>' after sequence element type",
                        )?;
                        Ok(Type::Seq(Box::new(elem))) // parameterized sequence type
                    }
                    "Option" if self.peek().kind == TokenKind::Less => {
                        self.advance(); // consume '<'
                        let elem = self.parse_type()?;
                        self.expect(TokenKind::Greater, "expected '>' after Option element type")?;
                        Ok(Type::Option(Box::new(elem))) // parameterized option type
                    }
                    "Result" if self.peek().kind == TokenKind::Less => {
                        self.advance(); // consume '<'
                        let ok_ty = self.parse_type()?;
                        self.expect(TokenKind::Comma, "expected ',' after Result OK type")?;
                        let err_ty = self.parse_type()?;
                        self.expect(TokenKind::Greater, "expected '>' after Result error type")?;
                        Ok(Type::Result(Box::new(ok_ty), Box::new(err_ty))) // parameterized result type
                    }
                    _ => Ok(Type::Record(name)), // nominal type; checker validates record vs union
                }
            }
            _ => {
                let tok = self.peek();
                Err(Diagnostic::parse(
                    "ParseError",
                    format!("expected type, found {:?}", tok.kind),
                    tok.offset,
                ))
            }
        }
    }

    fn parse_pattern(&mut self) -> Result<Pattern, Diagnostic> {
        let _start = self.peek().offset;
        match &self.peek().kind {
            TokenKind::Ident(name) if name == "_" => {
                self.advance();
                Ok(Pattern::Wildcard)
            }
            TokenKind::True => {
                self.advance();
                Ok(Pattern::Literal(Value::Bool(true)))
            }
            TokenKind::False => {
                self.advance();
                Ok(Pattern::Literal(Value::Bool(false)))
            }
            TokenKind::Integer(n) => {
                let v = *n;
                self.advance();
                Ok(Pattern::Literal(Value::Int(v)))
            }
            TokenKind::Float(fl) => {
                let v = *fl;
                self.advance();
                Ok(Pattern::Literal(Value::Float(v)))
            }
            TokenKind::StringLit(s) => {
                let value = s.clone();
                self.advance();
                Ok(Pattern::Literal(Value::String(value)))
            }
            TokenKind::Ident(name) => {
                let name = name.clone();
                self.advance();
                if self.match_token(TokenKind::LeftBrace) {
                    // Record pattern: Name { field: pattern, ... }
                    let mut fields = Vec::new();
                    if !self.match_token(TokenKind::RightBrace) {
                        loop {
                            let field_name = self.expect_identifier()?;
                            let field_pattern = if self.match_token(TokenKind::Colon) {
                                self.parse_pattern()?
                            } else {
                                Pattern::Constructor {
                                    name: field_name.clone(),
                                    bindings: vec![],
                                }
                            };
                            fields.push((field_name, field_pattern));
                            if self.match_token(TokenKind::RightBrace) {
                                break;
                            }
                            self.expect(
                                TokenKind::Comma,
                                "expected ',' or '}' after pattern field",
                            )?;
                        }
                    }
                    Ok(Pattern::Record { name, fields })
                } else if self.match_token(TokenKind::LeftParen) {
                    // Constructor pattern: Name(...) or Name { ... } - Simple constructor with bindings
                    let mut bindings = Vec::new();
                    if !self.match_token(TokenKind::RightParen) {
                        loop {
                            let binding = self.expect_identifier()?;
                            bindings.push(binding);
                            if self.match_token(TokenKind::RightParen) {
                                break;
                            }
                            self.expect(
                                TokenKind::Comma,
                                "expected ',' or ')' after pattern binding",
                            )?;
                        }
                    }
                    Ok(Pattern::Constructor { name, bindings })
                } else {
                    Ok(Pattern::Constructor {
                        name,
                        bindings: vec![],
                    })
                }
            }
            _ => {
                let tok = self.peek();
                Err(Diagnostic::parse(
                    "ParseError",
                    format!("unexpected token in pattern: {:?}", tok.kind),
                    tok.offset,
                ))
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
            left = Expression::Binary {
                op: BinaryOp::Or,
                left: Box::new(left),
                right: Box::new(right),
                span: self.span_of(op_start, self.peek().offset),
            };
        }
        Ok(left)
    }

    fn parse_logical_and(&mut self) -> Result<Expression, Diagnostic> {
        let mut left = self.parse_equality()?;
        while self.match_token(TokenKind::AndAnd) {
            let op_start = self.peek().offset;
            let right = self.parse_equality()?;
            left = Expression::Binary {
                op: BinaryOp::And,
                left: Box::new(left),
                right: Box::new(right),
                span: self.span_of(op_start, self.peek().offset),
            };
        }
        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expression, Diagnostic> {
        let mut left = self.parse_comparison()?;
        while matches!(
            &self.peek().kind,
            TokenKind::EqualEqual | TokenKind::BangEqual
        ) {
            let op = match self.advance().kind {
                TokenKind::EqualEqual => BinaryOp::Equal,
                TokenKind::BangEqual => BinaryOp::NotEqual,
                _ => unreachable!(),
            };
            let op_start = self.peek().offset;
            let right = self.parse_comparison()?;
            left = Expression::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span: self.span_of(op_start, self.peek().offset),
            };
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expression, Diagnostic> {
        let mut left = self.parse_additive()?;
        while matches!(
            &self.peek().kind,
            TokenKind::Less | TokenKind::LessEqual | TokenKind::Greater | TokenKind::GreaterEqual
        ) {
            let op = match self.advance().kind {
                TokenKind::Less => BinaryOp::Less,
                TokenKind::LessEqual => BinaryOp::LessEqual,
                TokenKind::Greater => BinaryOp::Greater,
                TokenKind::GreaterEqual => BinaryOp::GreaterEqual,
                _ => unreachable!(),
            };
            let op_start = self.peek().offset;
            let right = self.parse_additive()?;
            left = Expression::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span: self.span_of(op_start, self.peek().offset),
            };
        }
        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<Expression, Diagnostic> {
        let mut left = self.parse_multiplicative()?;
        while matches!(&self.peek().kind, TokenKind::Plus | TokenKind::Minus) {
            let op = match self.advance().kind {
                TokenKind::Plus => BinaryOp::Add,
                TokenKind::Minus => BinaryOp::Subtract,
                _ => unreachable!(),
            };
            let op_start = self.peek().offset;
            let right = self.parse_multiplicative()?;
            left = Expression::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span: self.span_of(op_start, self.peek().offset),
            };
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expression, Diagnostic> {
        let mut left = self.parse_unary()?;
        while matches!(
            &self.peek().kind,
            TokenKind::Star | TokenKind::Slash | TokenKind::Percent
        ) {
            let op = match self.advance().kind {
                TokenKind::Star => BinaryOp::Multiply,
                TokenKind::Slash => BinaryOp::Divide,
                TokenKind::Percent => BinaryOp::Remainder,
                _ => unreachable!(),
            };
            let op_start = self.peek().offset;
            let right = self.parse_unary()?;
            left = Expression::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span: self.span_of(op_start, self.peek().offset),
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expression, Diagnostic> {
        if matches!(&self.peek().kind, TokenKind::Minus | TokenKind::Bang) {
            let op = match self.advance().kind {
                TokenKind::Minus => UnaryOp::Negate,
                TokenKind::Bang => UnaryOp::Not,
                _ => unreachable!(),
            };
            let operand = self.parse_unary()?;
            let span = operand.span();
            Ok(Expression::Unary {
                op,
                operand: Box::new(operand),
                span,
            })
        } else {
            self.parse_postfix()
        }
    }

    fn parse_postfix(&mut self) -> Result<Expression, Diagnostic> {
        let mut expr = self.parse_primary()?;
        loop {
            if self.match_token(TokenKind::Question) {
                let span = expr.span();
                expr = Expression::PostfixQuestion {
                    inner: Box::new(expr),
                    span,
                };
            } else if self.match_token(TokenKind::Dot) {
                let field = self.expect_identifier()?;
                let span = self.span_of(expr.span().start_byte, self.peek().offset);
                expr = Expression::FieldAccess {
                    object: Box::new(expr),
                    field,
                    span,
                };
            } else if self.match_token(TokenKind::LeftBracket) {
                let index = self.parse_expression()?;
                self.expect(
                    TokenKind::RightBracket,
                    "expected ']' after index expression",
                )?;
                let span = self.span_of(expr.span().start_byte, self.peek().offset);
                expr = Expression::Index {
                    object: Box::new(expr),
                    index: Box::new(index),
                    span,
                };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expression, Diagnostic> {
        let start = self.peek().offset;
        match &self.peek().kind {
            TokenKind::Integer(n) => {
                let v = *n;
                self.advance();
                Ok(Expression::Literal(
                    Value::Int(v),
                    SourceSpan::new(start, self.peek().offset),
                ))
            }
            TokenKind::Float(fl) => {
                let v = *fl;
                self.advance();
                Ok(Expression::Literal(
                    Value::Float(v),
                    SourceSpan::new(start, self.peek().offset),
                ))
            }
            TokenKind::True => {
                self.advance();
                Ok(Expression::Literal(
                    Value::Bool(true),
                    SourceSpan::new(start, self.peek().offset),
                ))
            }
            TokenKind::False => {
                self.advance();
                Ok(Expression::Literal(
                    Value::Bool(false),
                    SourceSpan::new(start, self.peek().offset),
                ))
            }
            TokenKind::StringLit(s) => {
                let value = s.clone();
                self.advance();
                Ok(Expression::Literal(
                    Value::String(value),
                    SourceSpan::new(start, self.peek().offset),
                ))
            }
            TokenKind::LeftParen => {
                self.advance();
                let expr = self.parse_expression()?;
                self.expect(TokenKind::RightParen, "expected ')' after expression")?;
                Ok(expr)
            }
            TokenKind::LeftBracket => {
                self.advance();
                let mut elements = Vec::new();
                if !self.match_token(TokenKind::RightBracket) {
                    loop {
                        elements.push(self.parse_expression()?);
                        if self.match_token(TokenKind::RightBracket) {
                            break;
                        }
                        self.expect(
                            TokenKind::Comma,
                            "expected ',' or ']' after sequence element",
                        )?;
                    }
                }
                if elements.is_empty() {
                    return Err(Diagnostic::parse(
                        "ParseError",
                        "sequence literal must contain at least one element",
                        start,
                    ));
                }
                Ok(Expression::SeqLiteral {
                    elements,
                    span: self.span_of(start, self.peek().offset),
                })
            }
            TokenKind::Ident(name) => {
                let name = name.clone();
                self.advance();
                // Genesis 3: Some(expr), Ok(expr), Err(expr) — generic constructors.
                // These must be intercepted before the function-call branch because
                // `Some`/`Ok`/`Err` are identifiers, not keywords.
                if (name == "Some" || name == "Ok" || name == "Err")
                    && self.match_token(TokenKind::LeftParen)
                {
                    let inner = self.parse_expression()?;
                    self.expect(
                        TokenKind::RightParen,
                        &format!("expected ')' after '{name}' argument"),
                    )?;
                    let expr = match name.as_str() {
                        "Some" => Expression::Some {
                            inner: Box::new(inner),
                            span: self.span_of(start, self.peek().offset),
                        },
                        "Ok" => Expression::Ok {
                            inner: Box::new(inner),
                            span: self.span_of(start, self.peek().offset),
                        },
                        "Err" => Expression::Err {
                            inner: Box::new(inner),
                            span: self.span_of(start, self.peek().offset),
                        },
                        _ => unreachable!(),
                    };
                    return Ok(expr);
                }
                // Genesis 3: None (absent value) — only when NOT followed by '{'.
                // `None {}` is genesis-2 union unit-variant construction and is
                // handled by the union-construct branch below.
                if name == "None" && !matches!(&self.peek().kind, TokenKind::LeftBrace) {
                    return Ok(Expression::None {
                        span: self.span_of(start, self.peek().offset),
                    });
                }
                if self.match_token(TokenKind::LeftParen) {
                    let mut args = Vec::new();
                    if !self.match_token(TokenKind::RightParen) {
                        loop {
                            args.push(self.parse_expression()?);
                            if self.match_token(TokenKind::RightParen) {
                                break;
                            }
                            self.expect(TokenKind::Comma, "expected ',' or ')' after argument")?;
                        }
                    }
                    Ok(Expression::Call {
                        name,
                        args,
                        span: self.span_of(start, self.peek().offset),
                    })
                } else if matches!(&self.peek().kind, TokenKind::LeftBrace) {
                    // Union construction: Variant { field: value, ... }.
                    // An identifier followed by a block is only a union
                    // construction when the block parses as payload fields;
                    // otherwise fall back to a bare identifier so that
                    // `if x { ... }`, `while x { ... }`, `match x { ... }`,
                    // etc. parse correctly.
                    let checkpoint = self.pos;
                    let fields = (|| -> Result<Vec<(String, Expression)>, Diagnostic> {
                        self.expect(TokenKind::LeftBrace, "expected '{'")?;
                        let mut fields = Vec::new();
                        if !self.match_token(TokenKind::RightBrace) {
                            loop {
                                let field_name = self.expect_identifier()?;
                                self.expect(
                                    TokenKind::Colon,
                                    "expected ':' after payload field name",
                                )?;
                                let field_value = self.parse_expression()?;
                                fields.push((field_name, field_value));
                                if self.match_token(TokenKind::RightBrace) {
                                    return Ok(fields);
                                }
                                self.expect(
                                    TokenKind::Comma,
                                    "expected ',' or '}' after payload field",
                                )?;
                            }
                        }
                        Ok(fields)
                    })();
                    match fields {
                        Ok(fields) => Ok(Expression::UnionConstruct {
                            name: name.clone(),
                            variant: name,
                            fields,
                            span: self.span_of(start, self.peek().offset),
                        }),
                        Err(_) => {
                            self.pos = checkpoint;
                            Ok(Expression::Identifier(
                                name,
                                SourceSpan::new(start, self.peek().offset),
                            ))
                        }
                    }
                } else {
                    Ok(Expression::Identifier(
                        name,
                        SourceSpan::new(start, self.peek().offset),
                    ))
                }
            }
            TokenKind::New => {
                self.advance();
                let type_name = self.expect_identifier()?;
                self.expect(
                    TokenKind::LeftBrace,
                    "expected '{' after type name in 'new' expression",
                )?;
                let mut fields = Vec::new();
                if !self.match_token(TokenKind::RightBrace) {
                    loop {
                        let field_name = self.expect_identifier()?;
                        self.expect(TokenKind::Colon, "expected ':' after field name")?;
                        let field_value = self.parse_expression()?;
                        fields.push((field_name, field_value));
                        if self.match_token(TokenKind::RightBrace) {
                            break;
                        }
                        self.expect(TokenKind::Comma, "expected ',' or '}' after record field")?;
                    }
                }
                Ok(Expression::RecordConstruct {
                    name: type_name,
                    fields,
                    span: self.span_of(start, self.peek().offset),
                })
            }
            TokenKind::Match => {
                self.advance();
                let scrutinee = self.parse_expression()?;
                self.expect(TokenKind::LeftBrace, "expected '{' after match scrutinee")?;
                let mut arms = Vec::new();
                while !self.match_token(TokenKind::RightBrace) {
                    let pattern = self.parse_pattern()?;
                    // Optional "if" guard
                    let _guard = if self.match_token(TokenKind::If) {
                        Some(self.parse_expression()?)
                    } else {
                        None
                    };
                    let _ = self.expect(TokenKind::Arrow, "expected '=>' after match pattern");
                    let body = self.parse_expression()?;
                    arms.push((pattern, body));
                    let _ = self.match_token(TokenKind::Comma);
                    let _ = self.match_token(TokenKind::Semicolon);
                }
                Ok(Expression::Match {
                    scrutinee: Box::new(scrutinee),
                    arms,
                    span: self.span_of(start, self.peek().offset),
                })
            }
            _ => {
                let tok = self.peek();
                Err(Diagnostic::parse(
                    "ParseError",
                    format!("unexpected token {:?} in expression", tok.kind),
                    tok.offset,
                ))
            }
        }
    }
}

////////////////////////////////////////////////////////////////////////////////
// Expression span helper

impl Expression {
    pub fn span(&self) -> SourceSpan {
        match self {
            Expression::Literal(_, s)
            | Expression::Identifier(_, s)
            | Expression::Unary { span: s, .. }
            | Expression::Binary { span: s, .. }
            | Expression::Call { span: s, .. }
            | Expression::PostfixQuestion { span: s, .. }
            | Expression::FieldAccess { span: s, .. }
            | Expression::RecordConstruct { span: s, .. }
            | Expression::UnionConstruct { span: s, .. }
            | Expression::SeqLiteral { span: s, .. }
            | Expression::Index { span: s, .. }
            | Expression::Match { span: s, .. }
            | Expression::Some { span: s, .. }
            | Expression::None { span: s, .. }
            | Expression::Ok { span: s, .. }
            | Expression::Err { span: s, .. } => *s,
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
#[derive(Debug, Clone, PartialEq, Eq)]
struct BindingInfo {
    ty: Type,
    mutable: bool,
    defined: bool,
}

/// A module's checked public items, used to resolve `import` declarations.
struct CheckedModule {
    pub_bindings: Vec<(String, Type)>,
    /// Function name -> (params, return type).
    pub_functions: Vec<PubFunction>,
}

/// Function name -> (params, return type).
type Signature = (Box<[(String, Type)]>, Type);

/// A public function entry: (name, params, return type).
type PubFunction = (String, Box<[(String, Type)]>, Type);

/// A union variant: (variant name, payload fields).
type UnionVariant = (String, Vec<(String, Type)>);

struct Checker {
    scopes: Vec<Scope>,
    in_loop: usize,
    current_return_ty: Option<Type>,
    errors: Vec<Diagnostic>,
    /// Function name -> (params, return type) for the unit currently being checked.
    functions: HashMap<String, Signature>,
    /// Record name -> its fields (name, type). Record and union names are program-wide.
    record_types: HashMap<String, Vec<(String, Type)>>,
    /// Union name -> its variants (variant name, payload fields).
    union_types: HashMap<String, Vec<UnionVariant>>,
    /// Module name -> its parsed items.
    modules: HashMap<String, (Vec<Declaration>, SourceSpan)>,
    /// Module name -> its own function signatures (module-local namespace).
    module_functions: HashMap<String, HashMap<String, Signature>>,
    /// Module name -> its checked public items, for resolving `import`.
    checked_modules: HashMap<String, CheckedModule>,
    /// Imported name -> source module, for the unit currently being checked.
    imported_names: HashMap<String, String>,
}

impl Checker {
    fn new() -> Self {
        Self {
            scopes: vec![Scope::default()],
            in_loop: 0,
            current_return_ty: None,
            errors: Vec::new(),
            functions: HashMap::new(),
            record_types: HashMap::new(),
            union_types: HashMap::new(),
            modules: HashMap::new(),
            module_functions: HashMap::new(),
            checked_modules: HashMap::new(),
            imported_names: HashMap::new(),
        }
    }

    fn push_scope(&mut self) {
        self.scopes.push(Scope::default());
    }
    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn current_scope_mut(&mut self) -> &mut Scope {
        self.scopes.last_mut().unwrap()
    }

    fn declare(&mut self, name: &str, ty: Type, mutable: bool, span: SourceSpan) {
        let scope = self.current_scope_mut();
        if scope.bindings.contains_key(name) {
            self.errors.push(Diagnostic::type_error(
                "DuplicateBinding",
                format!("binding '{name}' is already declared in this scope"),
                Some(span.start_byte),
            ));
        } else {
            scope.bindings.insert(
                name.to_string(),
                BindingInfo {
                    ty,
                    mutable,
                    defined: true,
                },
            );
        }
    }

    fn resolve(&self, name: &str, _span: SourceSpan) -> Option<(Type, bool)> {
        for scope in self.scopes.iter().rev() {
            if let Some(info) = scope.bindings.get(name) {
                if !info.defined {
                    return None;
                }
                return Some((info.ty.clone(), info.mutable));
            }
        }
        None
    }

    /// Resolve a nominal type annotation: the parser has no separate union
    /// type keyword, so an annotation naming a union type denotes that union.
    fn nominal_type(&self, ty: &Type) -> Type {
        match ty {
            Type::Record(name) if self.union_types.contains_key(name) => Type::Union(name.clone()),
            other => other.clone(),
        }
    }

    fn set_mutable(&mut self, name: &str) -> Result<(), Diagnostic> {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(info) = scope.bindings.get_mut(name) {
                if !info.mutable {
                    return Err(Diagnostic::type_error(
                        "AssignmentToImmutable",
                        format!("binding '{name}' is immutable and cannot be assigned"),
                        None,
                    ));
                }
                return Ok(());
            }
        }
        Err(Diagnostic::type_error(
            "UndefinedName",
            format!("name '{name}' is not defined"),
            None,
        ))
    }

    fn check_expression(&mut self, expr: &Expression) -> Result<Type, Diagnostic> {
        match expr {
            Expression::Literal(v, span) => match v {
                Value::Int(_) => Ok(Type::Int),
                Value::Float(_) => Ok(Type::Float),
                Value::Bool(_) => Ok(Type::Bool),
                Value::String(_) => Ok(Type::String),
                Value::Seq(_)
                | Value::Bytes(_)
                | Value::Record(..)
                | Value::Union(..)
                | Value::Option(_)
                | Value::Result(_) => Err(Diagnostic::type_error(
                    "TypeMismatch",
                    format!(
                        "literal of type '{}' cannot be used in an expression",
                        v.type_name()
                    ),
                    Some(span.start_byte),
                )),
            },
            Expression::Identifier(name, span) => {
                self.resolve(name, *span).map(|(t, _)| t).ok_or_else(|| {
                    Diagnostic::type_error(
                        "UndefinedName",
                        format!("name '{name}' is not defined"),
                        Some(span.start_byte),
                    )
                })
            }
            Expression::Unary { op, operand, span } => {
                let operand_ty = self.check_expression(operand)?;
                match op {
                    UnaryOp::Negate => {
                        if operand_ty != Type::Int && operand_ty != Type::Float {
                            return Err(Diagnostic::type_error(
                                "TypeMismatch",
                                "unary '-' requires Int or Float operand",
                                Some(span.start_byte),
                            ));
                        }
                        Ok(operand_ty)
                    }
                    UnaryOp::Not => {
                        if operand_ty != Type::Bool {
                            return Err(Diagnostic::type_error(
                                "TypeMismatch",
                                "unary '!' requires Bool operand",
                                Some(span.start_byte),
                            ));
                        }
                        Ok(Type::Bool)
                    }
                }
            }
            Expression::Binary {
                op,
                left,
                right,
                span,
            } => {
                let left_ty = self.check_expression(left)?;
                let right_ty = self.check_expression(right)?;
                let result = match op {
                    BinaryOp::Add
                    | BinaryOp::Subtract
                    | BinaryOp::Multiply
                    | BinaryOp::Divide
                    | BinaryOp::Remainder => {
                        let numeric = |t: &Type| matches!(t, Type::Int | Type::Float);
                        if !numeric(&left_ty) || !numeric(&right_ty) {
                            return Err(Diagnostic::type_error(
                                "TypeMismatch",
                                "arithmetic operands must be Int or Float",
                                Some(span.start_byte),
                            ));
                        }
                        if left_ty == Type::Float || right_ty == Type::Float {
                            Type::Float
                        } else {
                            Type::Int
                        }
                    }
                    BinaryOp::Less
                    | BinaryOp::LessEqual
                    | BinaryOp::Greater
                    | BinaryOp::GreaterEqual => {
                        let numeric = |t: &Type| matches!(t, Type::Int | Type::Float);
                        if !numeric(&left_ty) || !numeric(&right_ty) {
                            return Err(Diagnostic::type_error(
                                "TypeMismatch",
                                "comparison operands must be Int or Float",
                                Some(span.start_byte),
                            ));
                        }
                        Type::Bool
                    }
                    BinaryOp::Equal | BinaryOp::NotEqual => {
                        if left_ty != right_ty {
                            return Err(Diagnostic::type_error(
                                "TypeMismatch",
                                "equality operands must have the same type",
                                Some(span.start_byte),
                            ));
                        }
                        Type::Bool
                    }
                    BinaryOp::And | BinaryOp::Or => {
                        if left_ty != Type::Bool || right_ty != Type::Bool {
                            return Err(Diagnostic::type_error(
                                "TypeMismatch",
                                "logical operands must be Bool",
                                Some(span.start_byte),
                            ));
                        }
                        Type::Bool
                    }
                };
                Ok(result)
            }
            Expression::Call { name, args, span } => {
                if name == "echo" {
                    for arg in args {
                        self.check_expression(arg)?;
                    }
                    Ok(Type::Int)
                } else if name == "len" {
                    if args.len() != 1 {
                        return Err(Diagnostic::type_error(
                            "TypeMismatch",
                            "len takes exactly one argument",
                            Some(span.start_byte),
                        ));
                    }
                    let arg_ty = self.check_expression(&args[0])?;
                    match arg_ty {
                        Type::Seq(_) | Type::Bytes => Ok(Type::Int),
                        other => Err(Diagnostic::type_error(
                            "TypeMismatch",
                            format!("len cannot be applied to type {}", other.name()),
                            Some(span.start_byte),
                        )),
                    }
                } else if name == "bytes" {
                    for arg in args {
                        let arg_ty = self.check_expression(arg)?;
                        if arg_ty != Type::Int {
                            return Err(Diagnostic::type_error(
                                "TypeMismatch",
                                "bytes arguments must be Int",
                                Some(span.start_byte),
                            ));
                        }
                    }
                    Ok(Type::Bytes)
                } else if let Some((params, return_ty)) = self.functions.get(name).cloned() {
                    if args.len() != params.len() {
                        return Err(Diagnostic::type_error(
                            "TypeMismatch",
                            format!(
                                "function '{name}' expects {} arguments, got {}",
                                params.len(),
                                args.len()
                            ),
                            Some(span.start_byte),
                        ));
                    }
                    for (arg, (_, param_ty)) in args.iter().zip(params.iter()) {
                        let arg_ty = self.check_expression(arg)?;
                        if arg_ty != *param_ty {
                            return Err(Diagnostic::type_error(
                                "TypeMismatch",
                                format!("argument type mismatch for function '{name}'"),
                                Some(span.start_byte),
                            ));
                        }
                    }
                    Ok(return_ty)
                } else {
                    Err(Diagnostic::type_error(
                        "UndefinedName",
                        format!("function '{name}' is not defined"),
                        Some(span.start_byte),
                    ))
                }
            }
            Expression::Some { inner, span: _ } => {
                let inner_ty = self.check_expression(inner)?;
                Ok(Type::Option(Box::new(inner_ty)))
            }
            Expression::None { span: _ } => {
                // Type parameter inferred from context at the binding site;
                // Int is a placeholder default.
                Ok(Type::Option(Box::new(Type::Int)))
            }
            Expression::Ok { inner, span: _ } => {
                let inner_ty = self.check_expression(inner)?;
                // Error type parameter inferred from context; Int is a placeholder default.
                Ok(Type::Result(Box::new(inner_ty), Box::new(Type::Int)))
            }
            Expression::Err { inner, span: _ } => {
                let inner_ty = self.check_expression(inner)?;
                // OK type parameter inferred from context; Int is a placeholder default.
                Ok(Type::Result(Box::new(Type::Int), Box::new(inner_ty)))
            }
            Expression::PostfixQuestion { inner, span } => {
                let inner_ty = self.check_expression(inner)?;
                match inner_ty {
                    Type::Option(elem_ty) => Ok((*elem_ty).clone()),
                    Type::Result(elem_ty, _) => Ok((*elem_ty).clone()),
                    Type::Union(_) => Ok(Type::Int), // genesis-2 union-encoded ?: payload type not statically known
                    other => Err(Diagnostic::type_error(
                        "TypeMismatch",
                        format!(
                            "unwrap expects Option<T> or Result<T, E>, found {}",
                            other.name()
                        ),
                        Some(span.start_byte),
                    )),
                }
            }
            Expression::SeqLiteral { elements, span } => {
                if elements.is_empty() {
                    return Err(Diagnostic::type_error(
                        "TypeMismatch",
                        "sequence literal must contain at least one element",
                        Some(span.start_byte),
                    ));
                }
                let elem_ty = self.check_expression(&elements[0])?;
                for expr in &elements[1..] {
                    let element_ty = self.check_expression(expr)?;
                    if element_ty != elem_ty {
                        return Err(Diagnostic::type_error(
                            "TypeMismatch",
                            "sequence elements must all have the same type",
                            Some(span.start_byte),
                        ));
                    }
                }
                Ok(Type::Seq(Box::new(elem_ty)))
            }
            Expression::Index {
                object,
                index,
                span,
            } => {
                let object_ty = self.check_expression(object)?;
                let index_ty = self.check_expression(index)?;
                if index_ty != Type::Int {
                    return Err(Diagnostic::type_error(
                        "TypeMismatch",
                        "sequence index must be Int",
                        Some(span.start_byte),
                    ));
                }
                match object_ty {
                    Type::Seq(elem_ty) => Ok((*elem_ty).clone()),
                    Type::Bytes => Ok(Type::Int),
                    other => Err(Diagnostic::type_error(
                        "TypeMismatch",
                        format!("cannot index into type {}", other.name()),
                        Some(span.start_byte),
                    )),
                }
            }
            Expression::FieldAccess {
                object,
                field,
                span,
            } => {
                let object_ty = self.check_expression(object)?;
                match object_ty {
                    Type::Record(type_name) => {
                        let fields = self.record_types.get(&type_name).ok_or_else(|| {
                            Diagnostic::type_error(
                                "UnknownType",
                                format!("record type '{type_name}' is not defined"),
                                Some(span.start_byte),
                            )
                        })?;
                        fields
                            .iter()
                            .find(|(fname, _)| fname == field)
                            .map(|(_, ty)| ty.clone())
                            .ok_or_else(|| {
                                Diagnostic::type_error(
                                    "UnknownField",
                                    format!("record type '{type_name}' has no field '{field}'"),
                                    Some(span.start_byte),
                                )
                            })
                    }
                    other => Err(Diagnostic::type_error(
                        "TypeMismatch",
                        format!("cannot access field '{field}' on type {}", other.name()),
                        Some(span.start_byte),
                    )),
                }
            }
            Expression::RecordConstruct { name, fields, span } => {
                let fields_decl = self
                    .record_types
                    .get(name)
                    .ok_or_else(|| {
                        Diagnostic::type_error(
                            "UnknownType",
                            format!("record type '{name}' is not defined"),
                            Some(span.start_byte),
                        )
                    })?
                    .clone();
                if fields.len() != fields_decl.len() {
                    return Err(Diagnostic::type_error(
                        "TypeMismatch",
                        format!(
                            "record '{name}' expects {} fields, got {}",
                            fields_decl.len(),
                            fields.len()
                        ),
                        Some(span.start_byte),
                    ));
                }
                let by_name: HashMap<String, (String, Type)> = fields_decl
                    .iter()
                    .map(|(fname, ty)| (fname.clone(), (fname.clone(), ty.clone())))
                    .collect();
                for (fname, expr) in fields {
                    let (_dname, dty) = by_name.get(fname.as_str()).ok_or_else(|| {
                        Diagnostic::type_error(
                            "UnknownField",
                            format!("record type '{name}' has no field '{fname}'"),
                            Some(span.start_byte),
                        )
                    })?;
                    let arg_ty = self.check_expression(expr)?;
                    if arg_ty != *dty {
                        return Err(Diagnostic::type_error(
                            "TypeMismatch",
                            format!(
                                "field '{fname}' of record '{name}' expects type {}, found {}",
                                dty.name(),
                                arg_ty.name()
                            ),
                            Some(span.start_byte),
                        ));
                    }
                }
                for (_dname, _) in fields_decl {
                    if !fields.iter().any(|(fname, _)| fname == _dname.as_str()) {
                        return Err(Diagnostic::type_error(
                            "TypeMismatch",
                            format!("record '{name}' is missing field '{_dname}'"),
                            Some(span.start_byte),
                        ));
                    }
                }
                Ok(Type::Record(name.clone()))
            }
            Expression::UnionConstruct {
                name: _,
                variant,
                fields,
                span,
            } => {
                // Variant names are looked up across all union types to find the
                // union type the variant belongs to; the syntax carries only the
                // variant, e.g. `JNum { value: 41 }`.
                let mut found: Option<(String, Vec<(String, Type)>)> = None;
                for (union_name, variants) in &self.union_types {
                    if let Some((_, payload)) = variants.iter().find(|(vn, _)| vn == variant) {
                        found = Some((union_name.clone(), payload.clone()));
                        break;
                    }
                }
                let (union_name, payload) = found.ok_or_else(|| {
                    Diagnostic::type_error(
                        "UnknownVariant",
                        format!("variant '{variant}' is not declared in any union type"),
                        Some(span.start_byte),
                    )
                })?;
                if fields.len() != payload.len() {
                    return Err(Diagnostic::type_error(
                        "TypeMismatch",
                        format!(
                            "variant '{variant}' of union '{union_name}' expects {} fields, got {}",
                            payload.len(),
                            fields.len()
                        ),
                        Some(span.start_byte),
                    ));
                }
                let by_name: HashMap<String, (String, Type)> = payload
                    .iter()
                    .map(|(fname, ty)| (fname.clone(), (fname.clone(), ty.clone())))
                    .collect();
                for (fname, expr) in fields {
                    let (_dname, dty) = by_name.get(fname.as_str()).ok_or_else(|| Diagnostic::type_error("UnknownField", format!("variant '{variant}' of union '{union_name}' has no field '{fname}'"), Some(span.start_byte)))?;
                    let arg_ty = self.check_expression(expr)?;
                    if arg_ty != *dty {
                        return Err(Diagnostic::type_error(
                            "TypeMismatch",
                            format!(
                                "field '{fname}' of variant '{variant}' expects type {}, found {}",
                                dty.name(),
                                arg_ty.name()
                            ),
                            Some(span.start_byte),
                        ));
                    }
                }
                for (_dname, _) in &payload {
                    if !fields.iter().any(|(fname, _)| fname == _dname.as_str()) {
                        return Err(Diagnostic::type_error("TypeMismatch", format!("variant '{variant}' of union '{union_name}' is missing field '{_dname}'"), Some(span.start_byte)));
                    }
                }
                Ok(Type::Union(union_name))
            }
            Expression::Match {
                scrutinee,
                arms,
                span,
            } => {
                let scrutinee_ty = self.check_expression(scrutinee)?;
                let mut arm_type: Option<Type> = None;
                for (pattern, body) in arms {
                    self.push_scope();
                    self.check_pattern(pattern, &scrutinee_ty, span)?;
                    let body_ty = self.check_expression(body)?;
                    self.pop_scope();
                    match &arm_type {
                        None => arm_type = Some(body_ty),
                        Some(expected) if *expected != body_ty => {
                            return Err(Diagnostic::type_error(
                                "TypeMismatch",
                                "match arms must all have the same type",
                                Some(span.start_byte),
                            ))
                        }
                        Some(_) => {}
                    }
                }
                arm_type.ok_or_else(|| {
                    Diagnostic::type_error(
                        "TypeMismatch",
                        "match expression must have at least one arm",
                        Some(span.start_byte),
                    )
                })
            }
        }
    }

    /// Check an expression against an expected type, using the expected type
    /// to infer type parameters for `None` (any `Option<T>`) and `Err(e)`
    /// (any `Result<T, E>` where `e: E`). Falls back to `check_expression`
    /// for all other expressions.
    fn check_expression_expected(
        &mut self,
        expr: &Expression,
        expected: &Type,
    ) -> Result<Type, Diagnostic> {
        match expr {
            Expression::None { span } => {
                if let Type::Option(_) = expected {
                    Ok(expected.clone())
                } else {
                    Err(Diagnostic::type_error(
                        "TypeMismatch",
                        format!("expected type {}, found None", expected.name()),
                        Some(span.start_byte),
                    ))
                }
            }
            Expression::Some { inner, span } => {
                if let Type::Option(elem_ty) = expected {
                    let inner_ty = self.check_expression_expected(inner, elem_ty)?;
                    if inner_ty != **elem_ty {
                        return Err(Diagnostic::type_error(
                            "TypeMismatch",
                            format!(
                                "Some payload expects type {}, found {}",
                                elem_ty.name(),
                                inner_ty.name()
                            ),
                            Some(span.start_byte),
                        ));
                    }
                    Ok(expected.clone())
                } else {
                    Err(Diagnostic::type_error(
                        "TypeMismatch",
                        format!("expected type {}, found Some", expected.name()),
                        Some(span.start_byte),
                    ))
                }
            }
            Expression::Err { inner, span } => {
                if let Type::Result(_, err_ty) = expected {
                    let inner_ty = self.check_expression(inner)?;
                    if inner_ty != **err_ty {
                        return Err(Diagnostic::type_error(
                            "TypeMismatch",
                            format!(
                                "Err payload expects type {}, found {}",
                                err_ty.name(),
                                inner_ty.name()
                            ),
                            Some(span.start_byte),
                        ));
                    }
                    Ok(expected.clone())
                } else {
                    Err(Diagnostic::type_error(
                        "TypeMismatch",
                        format!("expected type {}, found Err", expected.name()),
                        Some(span.start_byte),
                    ))
                }
            }
            Expression::Ok { inner, span } => {
                if let Type::Result(ok_ty, _) = expected {
                    let inner_ty = self.check_expression_expected(inner, ok_ty)?;
                    if inner_ty != **ok_ty {
                        return Err(Diagnostic::type_error(
                            "TypeMismatch",
                            format!(
                                "Ok payload expects type {}, found {}",
                                ok_ty.name(),
                                inner_ty.name()
                            ),
                            Some(span.start_byte),
                        ));
                    }
                    Ok(expected.clone())
                } else {
                    Err(Diagnostic::type_error(
                        "TypeMismatch",
                        format!("expected type {}, found Ok", expected.name()),
                        Some(span.start_byte),
                    ))
                }
            }
            _ => self.check_expression(expr),
        }
    }

    /// Check a pattern against an expected type, declaring any bindings it
    /// introduces into the current scope.
    fn check_pattern(
        &mut self,
        pattern: &Pattern,
        expected: &Type,
        _span: &SourceSpan,
    ) -> Result<(), Diagnostic> {
        match pattern {
            Pattern::Wildcard => Ok(()),
            Pattern::Literal(Value::Int(_)) => {
                if *expected != Type::Int {
                    return Err(Diagnostic::type_error(
                        "TypeMismatch",
                        format!("integer pattern cannot match type {}", expected.name()),
                        None,
                    ));
                }
                Ok(())
            }
            Pattern::Literal(Value::Float(_)) => {
                if *expected != Type::Float {
                    return Err(Diagnostic::type_error(
                        "TypeMismatch",
                        format!("float pattern cannot match type {}", expected.name()),
                        None,
                    ));
                }
                Ok(())
            }
            Pattern::Literal(Value::Bool(_)) => {
                if *expected != Type::Bool {
                    return Err(Diagnostic::type_error(
                        "TypeMismatch",
                        format!("boolean pattern cannot match type {}", expected.name()),
                        None,
                    ));
                }
                Ok(())
            }
            Pattern::Literal(Value::String(_)) => {
                if *expected != Type::String {
                    return Err(Diagnostic::type_error(
                        "TypeMismatch",
                        format!("string pattern cannot match type {}", expected.name()),
                        None,
                    ));
                }
                Ok(())
            }
            Pattern::Literal(lit) => Err(Diagnostic::type_error(
                "TypeMismatch",
                format!(
                    "pattern literal of type {} cannot match type {}",
                    lit.type_name(),
                    expected.name()
                ),
                None,
            )),
            Pattern::Constructor { name, bindings } => {
                if bindings.is_empty() {
                    // A constructor with no bindings is either a unit variant of
                    // a union, or a plain variable binding for any value.
                    match expected {
                        Type::Union(union_name) => {
                            let variants = self.union_types.get(union_name).ok_or_else(|| {
                                Diagnostic::type_error(
                                    "UnknownType",
                                    format!("union type '{union_name}' is not defined"),
                                    None,
                                )
                            })?;
                            let payload = variants
                                .iter()
                                .find(|(vn, _)| vn == name)
                                .map(|(_, p)| p.clone())
                                .ok_or_else(|| {
                                    Diagnostic::type_error(
                                        "UnknownVariant",
                                        format!(
                                            "union type '{union_name}' has no variant '{name}'"
                                        ),
                                        None,
                                    )
                                })?;
                            if !payload.is_empty() {
                                return Err(Diagnostic::type_error("TypeMismatch", format!("variant '{name}' of union '{union_name}' expects {} bindings, got 0", payload.len()), None));
                            }
                            Ok(())
                        }
                        _ => {
                            self.declare(name, expected.clone(), false, SourceSpan::new(0, 0));
                            Ok(())
                        }
                    }
                } else {
                    match expected {
                        Type::Union(union_name) => {
                            let variants = self.union_types.get(union_name).ok_or_else(|| {
                                Diagnostic::type_error(
                                    "UnknownType",
                                    format!("union type '{union_name}' is not defined"),
                                    None,
                                )
                            })?;
                            let payload = variants
                                .iter()
                                .find(|(vn, _)| vn == name)
                                .map(|(_, p)| p.clone())
                                .ok_or_else(|| {
                                    Diagnostic::type_error(
                                        "UnknownVariant",
                                        format!(
                                            "union type '{union_name}' has no variant '{name}'"
                                        ),
                                        None,
                                    )
                                })?;
                            if payload.len() != bindings.len() {
                                return Err(Diagnostic::type_error("TypeMismatch", format!("variant '{name}' of union '{union_name}' expects {} bindings, got {}", payload.len(), bindings.len()), None));
                            }
                            let bound: Vec<(&str, Type)> = bindings
                                .iter()
                                .zip(payload.iter())
                                .map(|(b, (_, t))| (b.as_str(), t.clone()))
                                .collect();
                            for (binding, pty) in bound {
                                self.declare(binding, pty, false, SourceSpan::new(0, 0));
                            }
                            Ok(())
                        }
                        other => Err(Diagnostic::type_error(
                            "TypeMismatch",
                            format!(
                                "constructor pattern '{name}' expects a union value, found {}",
                                other.name()
                            ),
                            None,
                        )),
                    }
                }
            }
            Pattern::Record { name, fields } => match expected {
                Type::Record(record_name) if record_name == name => {
                    let rec_fields = self
                        .record_types
                        .get(name)
                        .ok_or_else(|| {
                            Diagnostic::type_error(
                                "UnknownType",
                                format!("record type '{name}' is not defined"),
                                None,
                            )
                        })?
                        .clone();
                    if fields.len() != rec_fields.len() {
                        return Err(Diagnostic::type_error(
                            "TypeMismatch",
                            format!(
                                "record pattern '{name}' expects {} fields, got {}",
                                rec_fields.len(),
                                fields.len()
                            ),
                            None,
                        ));
                    }
                    for (fname, pat) in fields {
                        let dty = rec_fields
                            .iter()
                            .find(|(dn, _)| dn == fname)
                            .map(|(_, ty)| ty.clone())
                            .ok_or_else(|| {
                                Diagnostic::type_error(
                                    "UnknownField",
                                    format!("record type '{name}' has no field '{fname}'"),
                                    None,
                                )
                            })?;
                        self.check_pattern(pat, &dty, _span)?;
                    }
                    for (dname, _) in &rec_fields {
                        if !fields.iter().any(|(fname, _)| fname == dname) {
                            return Err(Diagnostic::type_error(
                                "TypeMismatch",
                                format!("record pattern '{name}' is missing field '{dname}'"),
                                None,
                            ));
                        }
                    }
                    Ok(())
                }
                other => Err(Diagnostic::type_error(
                    "TypeMismatch",
                    format!(
                        "record pattern '{name}' expects a record value, found {}",
                        other.name()
                    ),
                    None,
                )),
            },
        }
    }

    fn check_statement(&mut self, stmt: &Statement) -> Result<(), Diagnostic> {
        match stmt {
            Statement::SeedBinding {
                name,
                ty,
                value,
                span,
            } => {
                let expected = self.nominal_type(ty);
                let value_ty = self.check_expression_expected(value, &expected)?;
                if value_ty != expected {
                    return Err(Diagnostic::type_error(
                        "TypeMismatch",
                        format!(
                            "expected type {}, found {}",
                            expected.name(),
                            value_ty.name()
                        ),
                        Some(span.start_byte),
                    ));
                }
                self.declare(name, expected.clone(), false, *span);
                Ok(())
            }
            Statement::MutBinding {
                name,
                ty,
                value,
                span,
            } => {
                let expected = self.nominal_type(ty);
                let value_ty = self.check_expression_expected(value, &expected)?;
                if value_ty != expected {
                    return Err(Diagnostic::type_error(
                        "TypeMismatch",
                        format!(
                            "expected type {}, found {}",
                            expected.name(),
                            value_ty.name()
                        ),
                        Some(span.start_byte),
                    ));
                }
                self.declare(name, expected.clone(), true, *span);
                Ok(())
            }
            Statement::Assignment { name, value, span } => {
                let value_ty = self.check_expression(value)?;
                let binding = self.resolve(name, *span);
                match binding {
                    Some((binding_ty, _)) => {
                        if binding_ty != value_ty {
                            return Err(Diagnostic::type_error(
                                "TypeMismatch",
                                format!(
                                    "expected type {}, found {}",
                                    binding_ty.name(),
                                    value_ty.name()
                                ),
                                Some(span.start_byte),
                            ));
                        }
                        self.set_mutable(name)?;
                    }
                    None => {
                        return Err(Diagnostic::type_error(
                            "UndefinedName",
                            format!("name '{name}' is not defined"),
                            Some(span.start_byte),
                        ))
                    }
                }
                Ok(())
            }
            Statement::Output {
                expression,
                span: _,
            } => {
                self.check_expression(expression)?;
                Ok(())
            }
            Statement::If {
                condition,
                then_branch,
                else_branch,
                span,
            } => {
                let cond_ty = self.check_expression(condition)?;
                if cond_ty != Type::Bool {
                    return Err(Diagnostic::type_error(
                        "TypeMismatch",
                        "if condition must be Bool",
                        Some(span.start_byte),
                    ));
                }
                self.push_scope();
                for stmt in &then_branch.statements {
                    self.check_statement(stmt)?;
                }
                self.pop_scope();
                if let Some(else_block) = else_branch {
                    self.push_scope();
                    for stmt in &else_block.statements {
                        self.check_statement(stmt)?;
                    }
                    self.pop_scope();
                }
                Ok(())
            }
            Statement::For {
                variable,
                start,
                end,
                body,
                span,
            } => {
                let start_ty = self.check_expression(start)?;
                let end_ty = self.check_expression(end)?;
                if start_ty != Type::Int || end_ty != Type::Int {
                    return Err(Diagnostic::type_error(
                        "TypeMismatch",
                        "for range bounds must be Int",
                        Some(span.start_byte),
                    ));
                }
                self.push_scope();
                self.declare(variable, Type::Int, false, *span);
                for stmt in &body.statements {
                    self.check_statement(stmt)?;
                }
                self.pop_scope();
                Ok(())
            }
            Statement::While {
                condition,
                body,
                span,
            } => {
                let cond_ty = self.check_expression(condition)?;
                if cond_ty != Type::Bool {
                    return Err(Diagnostic::type_error(
                        "TypeMismatch",
                        "while condition must be Bool",
                        Some(span.start_byte),
                    ));
                }
                self.in_loop += 1;
                self.push_scope();
                for stmt in &body.statements {
                    self.check_statement(stmt)?;
                }
                self.pop_scope();
                self.in_loop -= 1;
                Ok(())
            }
            Statement::Loop { body, span: _ } => {
                self.in_loop += 1;
                self.push_scope();
                for stmt in &body.statements {
                    self.check_statement(stmt)?;
                }
                self.pop_scope();
                self.in_loop -= 1;
                Ok(())
            }
            Statement::Break { span } => {
                if self.in_loop == 0 {
                    return Err(Diagnostic::type_error(
                        "BreakOutsideLoop",
                        "break must be inside a loop",
                        Some(span.start_byte),
                    ));
                }
                Ok(())
            }
            Statement::Continue { span } => {
                if self.in_loop == 0 {
                    return Err(Diagnostic::type_error(
                        "ContinueOutsideLoop",
                        "continue must be inside a loop",
                        Some(span.start_byte),
                    ));
                }
                Ok(())
            }
            Statement::Match {
                expression,
                span: _,
            } => {
                self.check_expression(expression)?;
                Ok(())
            }
            Statement::Return { expression, span } => {
                let return_ty = self.current_return_ty.clone().ok_or_else(|| {
                    Diagnostic::type_error(
                        "ParseError",
                        "return outside a function",
                        Some(span.start_byte),
                    )
                })?;
                let expr_ty = self.check_expression_expected(expression, &return_ty)?;
                if expr_ty != return_ty {
                    return Err(Diagnostic::type_error(
                        "TypeMismatch",
                        format!(
                            "return type mismatch: expected {}, found {}",
                            return_ty.name(),
                            expr_ty.name()
                        ),
                        Some(span.start_byte),
                    ));
                }
                Ok(())
            }
        }
    }

    fn check_program(&mut self, program: &Program) -> Result<(), Diagnostic> {
        // Pass 0: collect modules and register every nominal type name
        // (record/union names are program-wide, including types declared inside modules).
        for decl in &program.declarations {
            match decl {
                Declaration::Module { name, items, span } => {
                    if self
                        .modules
                        .insert(name.clone(), (items.clone(), *span))
                        .is_some()
                    {
                        return Err(Diagnostic::type_error(
                            "DuplicateModule",
                            format!("module '{name}' is already declared"),
                            Some(span.start_byte),
                        ));
                    }
                    for item in items {
                        self.register_module_item_types(item)?;
                    }
                }
                Declaration::FunctionDeclaration {
                    name,
                    params,
                    return_ty,
                    span,
                    ..
                } => {
                    if self.functions.contains_key(name) {
                        return Err(Diagnostic::type_error(
                            "DuplicateBinding",
                            format!("function '{name}' is already declared"),
                            Some(span.start_byte),
                        ));
                    }
                    self.functions.insert(
                        name.clone(),
                        (
                            params
                                .iter()
                                .map(|(n, t)| (n.clone(), t.clone()))
                                .collect::<Box<[(String, Type)]>>(),
                            return_ty.clone(),
                        ),
                    );
                }
                Declaration::RecordDecl {
                    name, fields, span, ..
                } => {
                    if self
                        .record_types
                        .insert(name.clone(), fields.clone())
                        .is_some()
                    {
                        return Err(Diagnostic::type_error(
                            "DuplicateBinding",
                            format!("record type '{name}' is already declared"),
                            Some(span.start_byte),
                        ));
                    }
                }
                Declaration::UnionDecl {
                    name,
                    variants,
                    span,
                    ..
                } => {
                    if self
                        .union_types
                        .insert(name.clone(), variants.clone())
                        .is_some()
                    {
                        return Err(Diagnostic::type_error(
                            "DuplicateBinding",
                            format!("union type '{name}' is already declared"),
                            Some(span.start_byte),
                        ));
                    }
                }
                Declaration::SeedBinding { .. }
                | Declaration::MutBinding { .. }
                | Declaration::Import { .. } => {}
            }
        }
        // Pass 1: record each module's own function signatures (allows mutual
        // recursion inside a module). Module functions are not visible outside the
        // module unless imported.
        for (name, (items, _)) in &self.modules {
            let mut sigs = HashMap::new();
            for item in items {
                if let Declaration::FunctionDeclaration {
                    name: fn_name,
                    params,
                    return_ty,
                    ..
                } = item
                {
                    let sig = (
                        params
                            .iter()
                            .map(|(n, t)| (n.clone(), t.clone()))
                            .collect::<Box<[(String, Type)]>>(),
                        return_ty.clone(),
                    );
                    if sigs.insert(fn_name.clone(), sig).is_some() {
                        return Err(Diagnostic::type_error(
                            "DuplicateBinding",
                            format!("function '{fn_name}' is already declared in module '{name}'"),
                            None,
                        ));
                    }
                }
            }
            self.module_functions.insert(name.clone(), sigs);
        }
        // Pass 2: check modules in dependency order (imported modules first).
        for name in self.module_order()? {
            let items = self.modules.get(&name).unwrap().0.clone();
            self.check_module(&name, &items)?;
        }
        // Pass 3: check the main unit. Imports are resolved into the global scope
        // first, so bindings and function bodies can refer to imported names
        // regardless of textual position.
        self.imported_names.clear();
        for decl in &program.declarations {
            if let Declaration::Import { name, span } = decl {
                self.resolve_import(name, span)?;
            }
        }
        for decl in &program.declarations {
            match decl {
                Declaration::SeedBinding {
                    name,
                    ty,
                    value,
                    span,
                    ..
                } => {
                    let expected = self.nominal_type(ty);
                    let value_ty = self.check_expression_expected(value, &expected)?;
                    if value_ty != expected {
                        return Err(Diagnostic::type_error(
                            "TypeMismatch",
                            format!(
                                "expected type {}, found {}",
                                expected.name(),
                                value_ty.name()
                            ),
                            Some(span.start_byte),
                        ));
                    }
                    self.declare(name, expected.clone(), false, *span);
                }
                Declaration::MutBinding {
                    name,
                    ty,
                    value,
                    span,
                    ..
                } => {
                    let expected = self.nominal_type(ty);
                    let value_ty = self.check_expression_expected(value, &expected)?;
                    if value_ty != expected {
                        return Err(Diagnostic::type_error(
                            "TypeMismatch",
                            format!(
                                "expected type {}, found {}",
                                expected.name(),
                                value_ty.name()
                            ),
                            Some(span.start_byte),
                        ));
                    }
                    self.declare(name, expected.clone(), true, *span);
                }
                Declaration::FunctionDeclaration {
                    name: _,
                    params,
                    return_ty,
                    body,
                    span,
                    ..
                } => {
                    self.push_scope();
                    self.current_return_ty = Some(self.nominal_type(return_ty));
                    for (param_name, param_ty) in params {
                        self.declare(param_name, self.nominal_type(param_ty), false, *span);
                    }
                    for stmt in &body.statements {
                        self.check_statement(stmt)?;
                    }
                    self.current_return_ty = None;
                    self.pop_scope();
                }
                Declaration::RecordDecl { .. }
                | Declaration::UnionDecl { .. }
                | Declaration::Module { .. }
                | Declaration::Import { .. } => {}
            }
        }
        self.push_scope();
        for stmt in &program.main.statements {
            self.check_statement(stmt)?;
        }
        self.pop_scope();
        Ok(())
    }

    /// Register the nominal type declarations (records/unions) contained in a
    /// module item into the program-wide type tables.
    fn register_module_item_types(&mut self, item: &Declaration) -> Result<(), Diagnostic> {
        match item {
            Declaration::RecordDecl {
                name, fields, span, ..
            } => {
                if self
                    .record_types
                    .insert(name.clone(), fields.clone())
                    .is_some()
                {
                    return Err(Diagnostic::type_error(
                        "DuplicateBinding",
                        format!("record type '{name}' is already declared"),
                        Some(span.start_byte),
                    ));
                }
            }
            Declaration::UnionDecl {
                name,
                variants,
                span,
                ..
            } => {
                if self
                    .union_types
                    .insert(name.clone(), variants.clone())
                    .is_some()
                {
                    return Err(Diagnostic::type_error(
                        "DuplicateBinding",
                        format!("union type '{name}' is already declared"),
                        Some(span.start_byte),
                    ));
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Resolve the module import graph: returns modules in an order where every
    /// module appears after the modules it imports, or a `ModuleCycle` error.
    fn module_order(&self) -> Result<Vec<String>, Diagnostic> {
        let mut colors: HashMap<String, u8> = HashMap::new(); // 0 = unvisited, 1 = visiting, 2 = done
        let mut order = Vec::new();
        for name in self.modules.keys() {
            self.visit_module(name, &mut colors, &mut order)?;
        }
        Ok(order)
    }

    fn visit_module(
        &self,
        name: &str,
        colors: &mut HashMap<String, u8>,
        order: &mut Vec<String>,
    ) -> Result<(), Diagnostic> {
        match colors.get(name) {
            Some(2) => return Ok(()),
            Some(1) => {
                let (_, span) = self.modules.get(name).unwrap();
                return Err(Diagnostic::type_error(
                    "ModuleCycle",
                    format!("module import cycle involving '{name}'"),
                    Some(span.start_byte),
                ));
            }
            _ => {}
        }
        colors.insert(name.to_string(), 1);
        let (items, _) = self.modules.get(name).unwrap();
        for item in items {
            if let Declaration::Import { name: imp, .. } = item {
                if self.modules.contains_key(imp) {
                    self.visit_module(imp, colors, order)?;
                }
            }
        }
        colors.insert(name.to_string(), 2);
        order.push(name.to_string());
        Ok(())
    }

    /// Check one module's body: its own signatures are registered first (mutual
    /// recursion inside the module), then its imports are resolved, then its
    /// bindings are checked in order, then its function bodies.
    fn check_module(&mut self, name: &str, items: &[Declaration]) -> Result<(), Diagnostic> {
        let saved_functions = std::mem::take(&mut self.functions);
        self.functions = self.module_functions.get(name).cloned().unwrap_or_default();
        self.imported_names.clear();

        self.push_scope(); // module scope
                           // Imports first: resolution is whole-program and order-independent.
        for item in items {
            if let Declaration::Import { name: imp, span } = item {
                self.resolve_import(imp, span)?;
            }
        }
        // Bindings in textual order.
        let mut pub_bindings = Vec::new();
        for item in items {
            match item {
                Declaration::SeedBinding {
                    name,
                    ty,
                    value,
                    span,
                    pub_,
                } => {
                    let expected = self.nominal_type(ty);
                    let value_ty = self.check_expression_expected(value, &expected)?;
                    if value_ty != expected {
                        return Err(Diagnostic::type_error(
                            "TypeMismatch",
                            format!(
                                "expected type {}, found {}",
                                expected.name(),
                                value_ty.name()
                            ),
                            Some(span.start_byte),
                        ));
                    }
                    self.declare(name, expected.clone(), false, *span);
                    if *pub_ {
                        pub_bindings.push((name.clone(), expected.clone()));
                    }
                }
                Declaration::MutBinding {
                    name,
                    ty,
                    value,
                    span,
                    pub_,
                } => {
                    let expected = self.nominal_type(ty);
                    let value_ty = self.check_expression_expected(value, &expected)?;
                    if value_ty != expected {
                        return Err(Diagnostic::type_error(
                            "TypeMismatch",
                            format!(
                                "expected type {}, found {}",
                                expected.name(),
                                value_ty.name()
                            ),
                            Some(span.start_byte),
                        ));
                    }
                    self.declare(name, expected.clone(), true, *span);
                    if *pub_ {
                        pub_bindings.push((name.clone(), expected.clone()));
                    }
                }
                _ => {}
            }
        }
        // Function bodies.
        for item in items {
            if let Declaration::FunctionDeclaration {
                name: _,
                params,
                return_ty,
                body,
                span,
                ..
            } = item
            {
                self.push_scope();
                self.current_return_ty = Some(self.nominal_type(return_ty));
                for (param_name, param_ty) in params {
                    self.declare(param_name, self.nominal_type(param_ty), false, *span);
                }
                for stmt in &body.statements {
                    self.check_statement(stmt)?;
                }
                self.current_return_ty = None;
                self.pop_scope();
            }
        }
        let pub_functions: Vec<PubFunction> = items
            .iter()
            .filter_map(|item| {
                if let Declaration::FunctionDeclaration {
                    name,
                    params,
                    return_ty,
                    pub_: true,
                    ..
                } = item
                {
                    Some((
                        name.clone(),
                        params
                            .iter()
                            .map(|(n, t)| (n.clone(), t.clone()))
                            .collect::<Box<[(String, Type)]>>(),
                        return_ty.clone(),
                    ))
                } else {
                    None
                }
            })
            .collect();
        self.checked_modules.insert(
            name.to_string(),
            CheckedModule {
                pub_bindings,
                pub_functions,
            },
        );
        self.pop_scope();
        self.functions = saved_functions;
        Ok(())
    }

    /// Resolve one `import` declaration: import the public bindings and functions
    /// of the named module into the unit being checked.
    fn resolve_import(&mut self, imp: &str, span: &SourceSpan) -> Result<(), Diagnostic> {
        let (pub_bindings, pub_functions) = {
            let checked = self.checked_modules.get(imp).ok_or_else(|| {
                Diagnostic::type_error(
                    "UndefinedModule",
                    format!("module '{imp}' is not defined"),
                    Some(span.start_byte),
                )
            })?;
            (checked.pub_bindings.clone(), checked.pub_functions.clone())
        };
        for (name, ty) in &pub_bindings {
            match self.imported_names.get(name) {
                Some(src) if src != imp => {
                    return Err(Diagnostic::type_error(
                        "AmbiguousImport",
                        format!("binding '{name}' is imported from both '{src}' and '{imp}'"),
                        Some(span.start_byte),
                    ));
                }
                Some(_) => {} // re-import from the same module is idempotent
                None => {
                    if self.resolve(name, *span).is_some() {
                        return Err(Diagnostic::type_error(
                            "DuplicateBinding",
                            format!("binding '{name}' is already declared"),
                            Some(span.start_byte),
                        ));
                    }
                    self.declare(name, ty.clone(), false, *span);
                    self.imported_names.insert(name.clone(), imp.to_string());
                }
            }
        }
        for (name, params, return_ty) in &pub_functions {
            match self.imported_names.get(name) {
                Some(src) if src != imp => {
                    return Err(Diagnostic::type_error(
                        "AmbiguousImport",
                        format!("function '{name}' is imported from both '{src}' and '{imp}'"),
                        Some(span.start_byte),
                    ));
                }
                Some(_) => {}
                None => {
                    if self.functions.contains_key(name) {
                        return Err(Diagnostic::type_error(
                            "ImportConflict",
                            format!("function '{name}' is already declared"),
                            Some(span.start_byte),
                        ));
                    }
                    self.functions
                        .insert(name.clone(), (params.clone(), return_ty.clone()));
                    self.imported_names.insert(name.clone(), imp.to_string());
                }
            }
        }
        Ok(())
    }

    fn finish(self) -> Result<(), Vec<Diagnostic>> {
        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(self.errors)
        }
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
    fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
        }
    }
    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }
    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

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
            if let Some((v, _)) = scope.get(name) {
                return Some(v.clone());
            }
        }
        None
    }

    fn set(&mut self, name: &str, value: Value) -> Result<(), String> {
        for scope in self.scopes.iter_mut().rev() {
            if let Some((_, mutable)) = scope.get_mut(name) {
                if !*mutable {
                    return Err(format!("binding '{name}' is immutable"));
                }
                *scope.get_mut(name).unwrap() = (value, *mutable);
                return Ok(());
            }
        }
        Err(format!("name '{name}' is not defined"))
    }
}

/// Result of interpreting a block.
#[derive(Debug, Clone, PartialEq)]
enum BlockResult {
    Normal,
    Break,
    Continue,
    Return(Value),
}

/// Execution context of a function: either the main (top-level) unit or a module.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Home {
    Global,
    Module(String),
}

/// A compiled function definition with the module it is defined in (home).
/// The home determines which module's binding tables are visible while
/// executing its body.
#[derive(Debug, Clone)]
struct FnDef {
    params: Vec<(String, Type)>,
    return_ty: Type,
    body: Block,
    home: Home,
}

/// Runtime representation of a loaded module: its binding values (snapshot at
/// initialization time) and the bindings it imported. All bindings are kept so
/// that the module's functions can resolve their own bindings; only `pub`
/// bindings are copied to importers.
#[derive(Debug, Clone, Default)]
struct ModuleRuntime {
    bindings: HashMap<String, Value>, // all bindings initialized by the module
    pub_bindings: HashMap<String, Value>, // bindings exported by the module
    imports: HashMap<String, Value>,  // bindings imported by the module (snapshot)
}

struct Interpreter {
    env: Environment,
    output: Vec<String>,
    /// Top-level function definitions (home = Global) plus functions imported
    /// into the main unit (home = their defining module).
    functions: HashMap<String, FnDef>,
    /// Module name -> function table usable while executing that module's code
    /// (own functions plus functions imported into the module).
    module_functions: HashMap<String, HashMap<String, FnDef>>,
    /// Module name -> its initialized runtime state.
    modules: HashMap<String, ModuleRuntime>,
    /// Imported binding values visible in the unit currently being executed.
    import_bindings: HashMap<String, Value>,
    current_home: Home,
}

impl Interpreter {
    fn new() -> Self {
        Self {
            env: Environment::new(),
            output: Vec::new(),
            functions: HashMap::new(),
            module_functions: HashMap::new(),
            modules: HashMap::new(),
            import_bindings: HashMap::new(),
            current_home: Home::Global,
        }
    }

    fn run_program(&mut self, program: &Program) -> Result<Vec<String>, Diagnostic> {
        // Phase 1: initialize modules in dependency order (imported modules first).
        let module_decls: Vec<(String, Vec<Declaration>, SourceSpan)> = program
            .declarations
            .iter()
            .filter_map(|decl| {
                if let Declaration::Module { name, items, span } = decl {
                    Some((name.clone(), items.clone(), *span))
                } else {
                    None
                }
            })
            .collect();
        let order = self.module_init_order(&module_decls)?;
        for name in &order {
            let (_, items, span) = module_decls
                .iter()
                .find(|(n, _, _)| n == name)
                .expect("module in init order must exist in module declarations");
            self.execute_module(name, items, span)?;
        }
        // Phase 2: the main unit. Imports are resolved first, then declarations.
        self.current_home = Home::Global;
        self.import_bindings.clear();
        for decl in &program.declarations {
            if let Declaration::Import { name, span } = decl {
                self.resolve_import_value(name, span)?;
            }
        }
        for decl in &program.declarations {
            match decl {
                Declaration::Module { .. } | Declaration::Import { .. } => {} // handled above
                Declaration::SeedBinding {
                    name, value, span, ..
                } => {
                    let v = self.eval_expression(value)?;
                    self.env.declare(name, v, false).map_err(|e| {
                        Diagnostic::runtime_error("DuplicateBinding", e, Some(span.start_byte))
                    })?;
                }
                Declaration::MutBinding {
                    name, value, span, ..
                } => {
                    let v = self.eval_expression(value)?;
                    self.env.declare(name, v, true).map_err(|e| {
                        Diagnostic::runtime_error("DuplicateBinding", e, Some(span.start_byte))
                    })?;
                }
                Declaration::FunctionDeclaration {
                    name,
                    params,
                    return_ty,
                    body,
                    ..
                } => {
                    self.functions.insert(
                        name.clone(),
                        FnDef {
                            params: params.clone(),
                            return_ty: return_ty.clone(),
                            body: body.clone(),
                            home: Home::Global,
                        },
                    );
                }
                Declaration::RecordDecl { .. } | Declaration::UnionDecl { .. } => {}
            }
        }
        self.env.push_scope();
        let result = self.execute_block(&program.main)?;
        self.env.pop_scope();
        match result {
            BlockResult::Normal => Ok(std::mem::take(&mut self.output)),
            BlockResult::Break => Err(Diagnostic::runtime_error(
                "BreakOutsideLoop",
                "break outside any loop",
                Some(program.main.span.start_byte),
            )),
            BlockResult::Continue => Err(Diagnostic::runtime_error(
                "ContinueOutsideLoop",
                "continue outside any loop",
                Some(program.main.span.start_byte),
            )),
            BlockResult::Return(_) => Err(Diagnostic::runtime_error(
                "ParseError",
                "return outside a function",
                Some(program.main.span.start_byte),
            )),
        }
    }

    /// Topological order of module initialization: every module is initialized
    /// before the modules that import it.
    fn module_init_order(
        &self,
        module_decls: &[(String, Vec<Declaration>, SourceSpan)],
    ) -> Result<Vec<String>, Diagnostic> {
        let mut index: HashMap<String, usize> = HashMap::new();
        for (i, (name, _, _)) in module_decls.iter().enumerate() {
            index.insert(name.clone(), i);
        }
        let mut colors: HashMap<String, u8> = HashMap::new();
        let mut order = Vec::new();
        for (name, _, _) in module_decls {
            self.visit_init_module(name, module_decls, &index, &mut colors, &mut order)?;
        }
        Ok(order)
    }

    fn visit_init_module(
        &self,
        name: &str,
        module_decls: &[(String, Vec<Declaration>, SourceSpan)],
        index: &HashMap<String, usize>,
        colors: &mut HashMap<String, u8>,
        order: &mut Vec<String>,
    ) -> Result<(), Diagnostic> {
        match colors.get(name) {
            Some(2) => return Ok(()),
            Some(1) => {
                let span = module_decls
                    .iter()
                    .find(|(n, _, _)| n == name)
                    .map(|(_, _, s)| s)
                    .unwrap();
                return Err(Diagnostic::runtime_error(
                    "ModuleCycle",
                    format!("module import cycle involving '{name}'"),
                    Some(span.start_byte),
                ));
            }
            _ => {}
        }
        colors.insert(name.to_string(), 1);
        let (_, items, _) = module_decls.iter().find(|(n, _, _)| n == name).unwrap();
        for item in items {
            if let Declaration::Import { name: imp, .. } = item {
                if index.contains_key(imp) {
                    self.visit_init_module(imp, module_decls, index, colors, order)?;
                }
            }
        }
        colors.insert(name.to_string(), 2);
        order.push(name.to_string());
        Ok(())
    }

    /// Initialize one module: evaluate its bindings, register its functions, and
    /// record its public runtime state.
    fn execute_module(
        &mut self,
        name: &str,
        items: &[Declaration],
        _span: &SourceSpan,
    ) -> Result<(), Diagnostic> {
        let saved_home = self.current_home.clone();
        let saved_imports = std::mem::take(&mut self.import_bindings);
        self.current_home = Home::Module(name.to_string());
        self.env.push_scope(); // module scope persists for the whole program
        let mut own_functions = HashMap::new();
        for item in items {
            if let Declaration::FunctionDeclaration {
                name: fn_name,
                params,
                return_ty,
                body,
                ..
            } = item
            {
                own_functions.insert(
                    fn_name.clone(),
                    FnDef {
                        params: params.clone(),
                        return_ty: return_ty.clone(),
                        body: body.clone(),
                        home: Home::Module(name.to_string()),
                    },
                );
            }
        }
        self.module_functions
            .insert(name.to_string(), own_functions);
        // Imports first: order-independent within the module.
        for item in items {
            if let Declaration::Import {
                name: imp,
                span: imp_span,
            } = item
            {
                self.resolve_module_import(name, imp, imp_span)?;
            }
        }
        // Bindings in textual order; remember which ones are `pub`.
        let mut pub_names = Vec::new();
        for item in items {
            match item {
                Declaration::SeedBinding {
                    name,
                    ty: _,
                    value,
                    span,
                    pub_,
                } => {
                    let v = self.eval_expression(value)?;
                    self.env.declare(name, v, false).map_err(|e| {
                        Diagnostic::runtime_error("DuplicateBinding", e, Some(span.start_byte))
                    })?;
                    if *pub_ {
                        pub_names.push(name.clone());
                    }
                }
                Declaration::MutBinding {
                    name,
                    ty: _,
                    value,
                    span,
                    pub_,
                } => {
                    let v = self.eval_expression(value)?;
                    self.env.declare(name, v, true).map_err(|e| {
                        Diagnostic::runtime_error("DuplicateBinding", e, Some(span.start_byte))
                    })?;
                    if *pub_ {
                        pub_names.push(name.clone());
                    }
                }
                _ => {}
            }
        }
        // Snapshot the module's runtime state.
        let module_scope = self.env.scopes.last().unwrap();
        let bindings: HashMap<String, Value> = module_scope
            .iter()
            .map(|(n, (v, _))| (n.clone(), v.clone()))
            .collect();
        let pub_bindings: HashMap<String, Value> = pub_names
            .iter()
            .filter_map(|n| module_scope.get(n).map(|(v, _)| (n.clone(), v.clone())))
            .collect();
        self.modules.insert(
            name.to_string(),
            ModuleRuntime {
                bindings,
                pub_bindings,
                imports: self.import_bindings.clone(),
            },
        );
        self.env.pop_scope(); // bindings stay alive via the snapshot above
        self.import_bindings = saved_imports;
        self.current_home = saved_home;
        Ok(())
    }

    /// Resolve `import` inside module `home`: copy the imported module's public
    /// binding values and its own functions into this module's tables.
    fn resolve_module_import(
        &mut self,
        home: &str,
        imp: &str,
        span: &SourceSpan,
    ) -> Result<(), Diagnostic> {
        let source = self.modules.get(imp).ok_or_else(|| {
            Diagnostic::runtime_error(
                "UndefinedModule",
                format!("module '{imp}' is not defined"),
                Some(span.start_byte),
            )
        })?;
        for (k, v) in &source.pub_bindings {
            if !self.import_bindings.contains_key(k) {
                self.import_bindings.insert(k.clone(), v.clone());
            } // re-import from the same source is idempotent
        }
        // Copy the source module's own functions (not functions it imported:
        // imports are not transitive). A function's home marks where it was defined.
        let fns_to_copy: Vec<(String, FnDef)> = self
            .module_functions
            .get(imp)
            .map(|table| {
                table
                    .iter()
                    .filter(|(_, v)| matches!(v.home, Home::Module(ref m) if m == imp))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let dest = self.module_functions.get_mut(home).unwrap();
        for (k, v) in fns_to_copy {
            dest.insert(k, v);
        }
        Ok(())
    }

    /// Resolve `import` in the main unit: copy public binding values and
    /// functions into the main tables.
    fn resolve_import_value(&mut self, imp: &str, span: &SourceSpan) -> Result<(), Diagnostic> {
        let source = self.modules.get(imp).ok_or_else(|| {
            Diagnostic::runtime_error(
                "UndefinedModule",
                format!("module '{imp}' is not defined"),
                Some(span.start_byte),
            )
        })?;
        for (k, v) in &source.pub_bindings {
            if !self.import_bindings.contains_key(k) {
                self.import_bindings.insert(k.clone(), v.clone());
            }
        }
        if let Some(table) = self.module_functions.get(imp) {
            for (k, v) in table {
                if matches!(v.home, Home::Module(ref m) if m == imp) {
                    if self.functions.contains_key(k) {
                        return Err(Diagnostic::runtime_error(
                            "ImportConflict",
                            format!("function '{k}' is already declared"),
                            Some(span.start_byte),
                        ));
                    }
                    self.functions.insert(k.clone(), v.clone());
                }
            }
        }
        Ok(())
    }

    /// Resolve a value name in the unit currently being executed: local scopes
    /// first, then the home module's tables (its bindings and the bindings it
    /// imported), then the main unit's imported bindings.
    ///
    /// During module initialization the module is not yet registered in
    /// `self.modules`, so `self.import_bindings` (being populated by
    /// `resolve_module_import`) is used as a fallback.
    fn resolve_value(&self, name: &str) -> Option<Value> {
        if let Some(v) = self.env.get(name) {
            return Some(v);
        }
        match &self.current_home {
            Home::Module(m) => match self.modules.get(m) {
                Some(rt) => rt
                    .bindings
                    .get(name)
                    .cloned()
                    .or_else(|| rt.imports.get(name).cloned()),
                None => self.import_bindings.get(name).cloned(),
            },
            Home::Global => self.import_bindings.get(name).cloned(),
        }
    }

    /// Resolve a function name in the unit currently being executed.
    fn resolve_function(&self, name: &str, span: &SourceSpan) -> Result<FnDef, Diagnostic> {
        let def = match &self.current_home {
            Home::Module(m) => self
                .module_functions
                .get(m)
                .and_then(|t| t.get(name))
                .cloned()
                .or_else(|| self.functions.get(name).cloned()),
            Home::Global => self.functions.get(name).cloned(),
        };
        def.ok_or_else(|| {
            Diagnostic::runtime_error(
                "UndefinedName",
                format!("function '{name}' is not defined"),
                Some(span.start_byte),
            )
        })
    }

    fn execute_block(&mut self, block: &Block) -> Result<BlockResult, Diagnostic> {
        self.env.push_scope();
        let mut result = BlockResult::Normal;
        for stmt in &block.statements {
            match self.execute_statement(stmt)? {
                BlockResult::Normal => {}
                BlockResult::Break => {
                    result = BlockResult::Break;
                    break;
                }
                BlockResult::Continue => {
                    result = BlockResult::Continue;
                    break;
                }
                BlockResult::Return(v) => {
                    result = BlockResult::Return(v);
                    break;
                }
            }
        }
        self.env.pop_scope();
        Ok(result)
    }

    fn execute_statement(&mut self, stmt: &Statement) -> Result<BlockResult, Diagnostic> {
        match stmt {
            Statement::SeedBinding {
                name, value, span, ..
            } => {
                let v = self.eval_expression(value)?;
                self.env.declare(name, v, false).map_err(|e| {
                    Diagnostic::runtime_error("DuplicateBinding", e, Some(span.start_byte))
                })?;
                Ok(BlockResult::Normal)
            }
            Statement::MutBinding {
                name, value, span, ..
            } => {
                let v = self.eval_expression(value)?;
                self.env.declare(name, v, true).map_err(|e| {
                    Diagnostic::runtime_error("DuplicateBinding", e, Some(span.start_byte))
                })?;
                Ok(BlockResult::Normal)
            }
            Statement::Assignment { name, value, span } => {
                let v = self.eval_expression(value)?;
                self.env.set(name, v).map_err(|e| {
                    Diagnostic::runtime_error("UndefinedName", e, Some(span.start_byte))
                })?;
                Ok(BlockResult::Normal)
            }
            Statement::Output {
                expression,
                span: _,
            } => {
                let v = self.eval_expression(expression)?;
                self.output.push(v.to_string());
                Ok(BlockResult::Normal)
            }
            Statement::If {
                condition,
                then_branch,
                else_branch,
                span,
            } => {
                let cond = self.eval_expression(condition)?;
                let cond_bool = cond.as_bool().ok_or_else(|| {
                    Diagnostic::runtime_error(
                        "TypeMismatch",
                        "if condition must be Bool",
                        Some(span.start_byte),
                    )
                })?;
                if cond_bool {
                    self.execute_block(then_branch)
                } else if let Some(else_block) = else_branch {
                    self.execute_block(else_block)
                } else {
                    Ok(BlockResult::Normal)
                }
            }
            Statement::For {
                variable,
                start,
                end,
                body,
                span,
            } => {
                let start_val = self.eval_expression(start)?.as_int().ok_or_else(|| {
                    Diagnostic::runtime_error(
                        "TypeMismatch",
                        "for range start must be Int",
                        Some(span.start_byte),
                    )
                })?;
                let end_val = self.eval_expression(end)?.as_int().ok_or_else(|| {
                    Diagnostic::runtime_error(
                        "TypeMismatch",
                        "for range end must be Int",
                        Some(span.start_byte),
                    )
                })?;
                let mut i = start_val;
                while i < end_val {
                    self.env.push_scope();
                    self.env
                        .declare(variable, Value::Int(i), false)
                        .map_err(|e| {
                            Diagnostic::runtime_error("DuplicateBinding", e, Some(span.start_byte))
                        })?;
                    match self.execute_block(body)? {
                        BlockResult::Normal => {}
                        BlockResult::Break => {
                            self.env.pop_scope();
                            return Ok(BlockResult::Normal);
                        }
                        BlockResult::Continue => {
                            self.env.pop_scope();
                            continue;
                        }
                        BlockResult::Return(v) => {
                            self.env.pop_scope();
                            return Ok(BlockResult::Return(v));
                        }
                    }
                    self.env.pop_scope();
                    i += 1;
                }
                Ok(BlockResult::Normal)
            }
            Statement::While {
                condition,
                body,
                span,
            } => {
                loop {
                    let cond = self.eval_expression(condition)?;
                    let cond_bool = cond.as_bool().ok_or_else(|| {
                        Diagnostic::runtime_error(
                            "TypeMismatch",
                            "while condition must be Bool",
                            Some(span.start_byte),
                        )
                    })?;
                    if !cond_bool {
                        break;
                    }
                    match self.execute_block(body)? {
                        BlockResult::Normal => {}
                        BlockResult::Break => return Ok(BlockResult::Normal),
                        BlockResult::Continue => continue,
                        BlockResult::Return(v) => return Ok(BlockResult::Return(v)),
                    }
                }
                Ok(BlockResult::Normal)
            }
            Statement::Loop { body, span: _ } => loop {
                match self.execute_block(body)? {
                    BlockResult::Normal => continue,
                    BlockResult::Break => return Ok(BlockResult::Normal),
                    BlockResult::Continue => continue,
                    BlockResult::Return(v) => return Ok(BlockResult::Return(v)),
                }
            },
            Statement::Break { span: _ } => Ok(BlockResult::Break),
            Statement::Continue { span: _ } => Ok(BlockResult::Continue),
            Statement::Match {
                expression,
                span: _,
            } => {
                self.eval_expression(expression)?;
                Ok(BlockResult::Normal)
            }
            Statement::Return {
                expression,
                span: _,
            } => {
                let v = self.eval_expression(expression)?;
                Ok(BlockResult::Return(v))
            }
        }
    }

    fn eval_expression(&mut self, expr: &Expression) -> Result<Value, Diagnostic> {
        match expr {
            Expression::Literal(v, _) => Ok(v.clone()),
            Expression::Identifier(name, span) => self.resolve_value(name).ok_or_else(|| {
                Diagnostic::runtime_error(
                    "UndefinedName",
                    format!("name '{name}' is not defined"),
                    Some(span.start_byte),
                )
            }),
            Expression::Unary { op, operand, span } => {
                let v = self.eval_expression(operand)?;
                match op {
                    UnaryOp::Negate => {
                        if let Some(n) = v.as_int() {
                            n.checked_neg().map(Value::Int).ok_or_else(|| {
                                Diagnostic::runtime_error(
                                    "ArithmeticOverflow",
                                    "integer negation overflowed",
                                    Some(span.start_byte),
                                )
                            })
                        } else {
                            let fl = v.as_float().ok_or_else(|| {
                                Diagnostic::runtime_error(
                                    "TypeMismatch",
                                    "unary '-' requires Int or Float",
                                    Some(span.start_byte),
                                )
                            })?;
                            Ok(Value::Float(-fl))
                        }
                    }
                    UnaryOp::Not => {
                        let b = v.as_bool().ok_or_else(|| {
                            Diagnostic::runtime_error(
                                "TypeMismatch",
                                "unary '!' requires Bool",
                                Some(span.start_byte),
                            )
                        })?;
                        Ok(Value::Bool(!b))
                    }
                }
            }
            Expression::Binary {
                op,
                left,
                right,
                span,
            } => {
                let lv = self.eval_expression(left)?;
                match op {
                    BinaryOp::And => {
                        let lb = lv.as_bool().ok_or_else(|| {
                            Diagnostic::runtime_error(
                                "TypeMismatch",
                                "&& requires Bool",
                                Some(span.start_byte),
                            )
                        })?;
                        if !lb {
                            return Ok(Value::Bool(false));
                        }
                        let rv = self.eval_expression(right)?;
                        let rb = rv.as_bool().ok_or_else(|| {
                            Diagnostic::runtime_error(
                                "TypeMismatch",
                                "&& requires Bool",
                                Some(span.start_byte),
                            )
                        })?;
                        Ok(Value::Bool(rb))
                    }
                    BinaryOp::Or => {
                        let lb = lv.as_bool().ok_or_else(|| {
                            Diagnostic::runtime_error(
                                "TypeMismatch",
                                "|| requires Bool",
                                Some(span.start_byte),
                            )
                        })?;
                        if lb {
                            return Ok(Value::Bool(true));
                        }
                        let rv = self.eval_expression(right)?;
                        let rb = rv.as_bool().ok_or_else(|| {
                            Diagnostic::runtime_error(
                                "TypeMismatch",
                                "|| requires Bool",
                                Some(span.start_byte),
                            )
                        })?;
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
                    if args.len() != 1 {
                        return Err(Diagnostic::runtime_error(
                            "TypeMismatch",
                            "echo takes exactly one argument",
                            Some(span.start_byte),
                        ));
                    }
                    let v = self.eval_expression(&args[0])?;
                    self.output.push(v.to_string());
                    Ok(Value::Int(0))
                } else if name == "len" {
                    if args.len() != 1 {
                        return Err(Diagnostic::runtime_error(
                            "TypeMismatch",
                            "len takes exactly one argument",
                            Some(span.start_byte),
                        ));
                    }
                    let v = self.eval_expression(&args[0])?;
                    match v {
                        Value::Seq(elements) => Ok(Value::Int(elements.len() as i64)),
                        Value::Bytes(bytes) => Ok(Value::Int(bytes.len() as i64)),
                        other => Err(Diagnostic::runtime_error(
                            "TypeMismatch",
                            format!("len cannot be applied to {}", other.type_name()),
                            Some(span.start_byte),
                        )),
                    }
                } else if name == "bytes" {
                    let mut out = Vec::with_capacity(args.len());
                    for arg in args {
                        let n = self.eval_expression(arg)?.as_int().ok_or_else(|| {
                            Diagnostic::runtime_error(
                                "TypeMismatch",
                                "bytes arguments must be Int",
                                Some(span.start_byte),
                            )
                        })?;
                        if !(0..=255).contains(&n) {
                            return Err(Diagnostic::runtime_error(
                                "TypeMismatch",
                                format!("byte value {n} is out of range 0..=255"),
                                Some(span.start_byte),
                            ));
                        }
                        out.push(n as u8);
                    }
                    Ok(Value::Bytes(out))
                } else {
                    // Resolve the function relative to the unit currently
                    // executing (module code sees its module's functions first).
                    let def = self.resolve_function(name, span)?;
                    // Arguments are evaluated left-to-right before the call.
                    let mut arg_values = Vec::with_capacity(args.len());
                    for arg in args {
                        arg_values.push(self.eval_expression(arg)?);
                    }
                    // Execute the body in the function's home module so its free
                    // names resolve against that module's bindings and imports.
                    let saved_home = self.current_home.clone();
                    self.current_home = def.home.clone();
                    self.env.push_scope();
                    for ((param_name, _param_ty), arg_value) in
                        def.params.iter().zip(arg_values.iter())
                    {
                        self.env
                            .declare(param_name, arg_value.clone(), false)
                            .map_err(|e| {
                                Diagnostic::runtime_error(
                                    "DuplicateBinding",
                                    e,
                                    Some(span.start_byte),
                                )
                            })?;
                    }
                    let result = self.execute_block(&def.body);
                    self.env.pop_scope();
                    self.current_home = saved_home;
                    match result? {
                        BlockResult::Normal => {
                            // Fell off the end of the body without returning: yield the
                            // default value of the declared return type.
                            match def.return_ty {
                                Type::Int => Ok(Value::Int(0)),
                                Type::Bool => Ok(Value::Bool(false)),
                                Type::String => Ok(Value::String(String::new())),
                                Type::Option(_) => Ok(Value::Option(Box::new(None))),
                                _ => Ok(Value::String(String::new())),
                            }
                        }
                        BlockResult::Break | BlockResult::Continue => {
                            unreachable!("break/continue cannot escape a function body")
                        }
                        BlockResult::Return(v) => Ok(v),
                    }
                }
            }
            Expression::PostfixQuestion { inner, span } => {
                let v = self.eval_expression(inner)?;
                match v {
                    // Genesis 3: dedicated Option/Result values
                    Value::Option(opt) => match opt.as_ref() {
                        Some(v) => Ok(v.clone()),
                        None => Err(Diagnostic::runtime_error(
                            "NoValue",
                            "cannot unwrap an absent value",
                            Some(span.start_byte),
                        )),
                    },
                    Value::Result(res) => match res.as_ref() {
                        Ok(v) => Ok(v.clone()),
                        Err(_e) => Err(Diagnostic::runtime_error(
                            "NoValue",
                            "cannot unwrap an error value",
                            Some(span.start_byte),
                        )),
                    },
                    // Genesis 2: union-encoded Option/Result (backward compatible)
                    Value::Union(name, fields) => match name.as_str() {
                        "Some" | "Ok" => {
                            if fields.len() != 1 {
                                return Err(Diagnostic::runtime_error(
                                    "TypeMismatch",
                                    format!(
                                        "unwrap expects a single payload field, found {}",
                                        fields.len()
                                    ),
                                    Some(span.start_byte),
                                ));
                            }
                            Ok(fields[0].1.clone())
                        }
                        "None" | "Err" => Err(Diagnostic::runtime_error(
                            "NoValue",
                            "cannot unwrap an absent value",
                            Some(span.start_byte),
                        )),
                        _ => Err(Diagnostic::runtime_error(
                            "TypeMismatch",
                            format!("cannot unwrap variant '{name}'"),
                            Some(span.start_byte),
                        )),
                    },
                    other => Err(Diagnostic::runtime_error(
                        "TypeMismatch",
                        format!("cannot unwrap a value of type {}", other.type_name()),
                        Some(span.start_byte),
                    )),
                }
            }
            Expression::FieldAccess {
                object,
                field,
                span,
            } => {
                let v = self.eval_expression(object)?;
                match v {
                    Value::Record(_, fields) => fields
                        .iter()
                        .find(|(fname, _)| fname == field)
                        .map(|(_, value)| value.clone())
                        .ok_or_else(|| {
                            Diagnostic::runtime_error(
                                "UnknownField",
                                format!("record has no field '{field}'"),
                                Some(span.start_byte),
                            )
                        }),
                    other => Err(Diagnostic::runtime_error(
                        "TypeMismatch",
                        format!("cannot access field '{field}' on {}", other.type_name()),
                        Some(span.start_byte),
                    )),
                }
            }
            Expression::RecordConstruct {
                name,
                fields,
                span: _,
            } => {
                let mut values = Vec::with_capacity(fields.len());
                for (fname, expr) in fields {
                    values.push((fname.clone(), self.eval_expression(expr)?));
                }
                Ok(Value::Record(name.clone(), values))
            }
            Expression::SeqLiteral { elements, span: _ } => {
                let mut values = Vec::with_capacity(elements.len());
                for expr in elements {
                    values.push(self.eval_expression(expr)?);
                }
                Ok(Value::Seq(values))
            }
            Expression::Index {
                object,
                index,
                span,
            } => {
                let idx = self.eval_expression(index)?.as_int().ok_or_else(|| {
                    Diagnostic::runtime_error(
                        "TypeMismatch",
                        "sequence index must be Int",
                        Some(span.start_byte),
                    )
                })?;
                let object = self.eval_expression(object)?;
                match object {
                    Value::Seq(elements) => {
                        let i = usize::try_from(idx).map_err(|_| {
                            Diagnostic::runtime_error(
                                "TypeMismatch",
                                "sequence index must be a non-negative Int",
                                Some(span.start_byte),
                            )
                        })?;
                        elements.get(i).cloned().ok_or_else(|| {
                            Diagnostic::runtime_error(
                                "IndexOutOfBounds",
                                "sequence index out of bounds",
                                Some(span.start_byte),
                            )
                        })
                    }
                    Value::Bytes(bytes) => {
                        let i = usize::try_from(idx).map_err(|_| {
                            Diagnostic::runtime_error(
                                "TypeMismatch",
                                "sequence index must be a non-negative Int",
                                Some(span.start_byte),
                            )
                        })?;
                        bytes
                            .get(i)
                            .copied()
                            .map(|b| Value::Int(b as i64))
                            .ok_or_else(|| {
                                Diagnostic::runtime_error(
                                    "IndexOutOfBounds",
                                    "sequence index out of bounds",
                                    Some(span.start_byte),
                                )
                            })
                    }
                    other => Err(Diagnostic::runtime_error(
                        "TypeMismatch",
                        format!("cannot index into {}", other.type_name()),
                        Some(span.start_byte),
                    )),
                }
            }
            Expression::UnionConstruct {
                name,
                variant: _,
                fields,
                span: _,
            } => {
                let mut values = Vec::with_capacity(fields.len());
                for (fname, expr) in fields {
                    values.push((fname.clone(), self.eval_expression(expr)?));
                }
                Ok(Value::Union(name.clone(), values))
            }
            Expression::Match {
                scrutinee,
                arms,
                span,
            } => {
                let value = self.eval_expression(scrutinee)?;
                for (pattern, body) in arms {
                    if let Some(bindings) = self.match_pattern(&value, pattern) {
                        self.env.push_scope();
                        for (binding_name, binding_value) in bindings {
                            self.env
                                .declare(&binding_name, binding_value, false)
                                .map_err(|e| {
                                    Diagnostic::runtime_error(
                                        "DuplicateBinding",
                                        e,
                                        Some(span.start_byte),
                                    )
                                })?;
                        }
                        let result = self.eval_expression(body)?;
                        self.env.pop_scope();
                        return Ok(result);
                    }
                }
                Err(Diagnostic::runtime_error(
                    "NoMatchingArm",
                    "no match arm matched the scrutinee value",
                    Some(span.start_byte),
                ))
            }
            Expression::Some { inner, span: _ } => {
                let v = self.eval_expression(inner)?;
                Ok(Value::Option(Box::new(Some(v))))
            }
            Expression::None { span: _ } => Ok(Value::Option(Box::new(None))),
            Expression::Ok { inner, span: _ } => {
                let v = self.eval_expression(inner)?;
                Ok(Value::Result(Box::new(Ok(v))))
            }
            Expression::Err { inner, span: _ } => {
                let e = self.eval_expression(inner)?;
                Ok(Value::Result(Box::new(Err(e))))
            }
        }
    }

    /// Match a value against a pattern, returning the values bound to the
    /// pattern's bindings (in declaration order) if the pattern matches.
    fn match_pattern(&self, value: &Value, pattern: &Pattern) -> Option<Vec<(String, Value)>> {
        match pattern {
            Pattern::Wildcard => Some(vec![]),
            Pattern::Literal(lit) => {
                if value == lit {
                    Some(vec![])
                } else {
                    None
                }
            }
            Pattern::Constructor { name, bindings } => {
                if let Value::Union(vname, fields) = value {
                    // A constructor pattern only matches a union value with the
                    // same variant name; a bare name never binds a union value.
                    if vname == name && fields.len() == bindings.len() {
                        return Some(
                            bindings
                                .iter()
                                .zip(fields.iter())
                                .map(|(binding, (_, field_value))| {
                                    (binding.clone(), field_value.clone())
                                })
                                .collect(),
                        );
                    }
                    return None;
                }
                // Non-union value: a constructor without bindings is a variable
                // binding for the whole value.
                if bindings.is_empty() {
                    Some(vec![(name.clone(), value.clone())])
                } else {
                    None
                }
            }
            Pattern::Record { name, fields } => {
                if let Value::Record(vname, vfields) = value {
                    if vname == name {
                        let mut acc = Vec::new();
                        for (fname, pat) in fields {
                            let field_value = vfields
                                .iter()
                                .find(|(fn_, _)| fn_ == fname)
                                .map(|(_, v)| v.clone())?;
                            let mut bs = self.match_pattern(&field_value, pat)?;
                            acc.append(&mut bs);
                        }
                        return Some(acc);
                    }
                }
                None
            }
        }
    }

    fn eval_binary(
        &self,
        op: BinaryOp,
        left: Value,
        right: Value,
        span: &SourceSpan,
    ) -> Result<Value, Diagnostic> {
        // Equality is defined for every value type; ordering and arithmetic are
        // numeric only.
        match op {
            BinaryOp::Equal => return Ok(Value::Bool(left == right)),
            BinaryOp::NotEqual => return Ok(Value::Bool(left != right)),
            _ => {}
        }
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => self.eval_int_binary(op, a, b, span),
            (Value::Float(a), Value::Float(b)) => self.eval_float_binary(op, a, b, span),
            (Value::Int(a), Value::Float(b)) => self.eval_float_binary(op, a as f64, b, span),
            (Value::Float(a), Value::Int(b)) => self.eval_float_binary(op, a, b as f64, span),
            _ => Err(Diagnostic::runtime_error(
                "TypeMismatch",
                "operands must be Int or Float",
                Some(span.start_byte),
            )),
        }
    }

    fn eval_int_binary(
        &self,
        op: BinaryOp,
        a: i64,
        b: i64,
        span: &SourceSpan,
    ) -> Result<Value, Diagnostic> {
        match op {
            BinaryOp::Add => a.checked_add(b).map(Value::Int).ok_or_else(|| {
                Diagnostic::runtime_error(
                    "ArithmeticOverflow",
                    "integer addition overflowed",
                    Some(span.start_byte),
                )
            }),
            BinaryOp::Subtract => a.checked_sub(b).map(Value::Int).ok_or_else(|| {
                Diagnostic::runtime_error(
                    "ArithmeticOverflow",
                    "integer subtraction overflowed",
                    Some(span.start_byte),
                )
            }),
            BinaryOp::Multiply => a.checked_mul(b).map(Value::Int).ok_or_else(|| {
                Diagnostic::runtime_error(
                    "ArithmeticOverflow",
                    "integer multiplication overflowed",
                    Some(span.start_byte),
                )
            }),
            BinaryOp::Divide => {
                if b == 0 {
                    return Err(Diagnostic::runtime_error(
                        "DivisionByZero",
                        "integer division by zero",
                        Some(span.start_byte),
                    ));
                }
                a.checked_div(b).map(Value::Int).ok_or_else(|| {
                    Diagnostic::runtime_error(
                        "ArithmeticOverflow",
                        "integer division overflowed",
                        Some(span.start_byte),
                    )
                })
            }
            BinaryOp::Remainder => {
                if b == 0 {
                    return Err(Diagnostic::runtime_error(
                        "DivisionByZero",
                        "integer remainder by zero",
                        Some(span.start_byte),
                    ));
                }
                a.checked_rem(b).map(Value::Int).ok_or_else(|| {
                    Diagnostic::runtime_error(
                        "ArithmeticOverflow",
                        "integer remainder overflowed",
                        Some(span.start_byte),
                    )
                })
            }
            BinaryOp::Less => Ok(Value::Bool(a < b)),
            BinaryOp::LessEqual => Ok(Value::Bool(a <= b)),
            BinaryOp::Greater => Ok(Value::Bool(a > b)),
            BinaryOp::GreaterEqual => Ok(Value::Bool(a >= b)),
            BinaryOp::Equal => Ok(Value::Bool(a == b)),
            BinaryOp::NotEqual => Ok(Value::Bool(a != b)),
            BinaryOp::And | BinaryOp::Or => {
                unreachable!("handled in eval_expression for short-circuit")
            }
        }
    }

    fn eval_float_binary(
        &self,
        op: BinaryOp,
        a: f64,
        b: f64,
        span: &SourceSpan,
    ) -> Result<Value, Diagnostic> {
        let _ = span;
        match op {
            BinaryOp::Add => Ok(Value::Float(a + b)),
            BinaryOp::Subtract => Ok(Value::Float(a - b)),
            BinaryOp::Multiply => Ok(Value::Float(a * b)),
            BinaryOp::Divide => Ok(Value::Float(a / b)),
            BinaryOp::Remainder => Ok(Value::Float(a % b)),
            BinaryOp::Less => Ok(Value::Bool(a < b)),
            BinaryOp::LessEqual => Ok(Value::Bool(a <= b)),
            BinaryOp::Greater => Ok(Value::Bool(a > b)),
            BinaryOp::GreaterEqual => Ok(Value::Bool(a >= b)),
            BinaryOp::Equal => Ok(Value::Bool(a == b)),
            BinaryOp::NotEqual => Ok(Value::Bool(a != b)),
            BinaryOp::And | BinaryOp::Or => {
                unreachable!("handled in eval_expression for short-circuit")
            }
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
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Runtime,
                code: "DivisionByZero",
                ..
            })
        ));
    }

    #[test]
    fn overflow() {
        let result = run("sprout main() { echo(9223372036854775807 + 1); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Runtime,
                code: "ArithmeticOverflow",
                ..
            })
        ));
    }

    #[test]
    fn duplicate_binding() {
        let result = run("sprout main() { seed value: Int = 1; seed value: Int = 2; }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "DuplicateBinding",
                ..
            })
        ));
    }

    #[test]
    fn undefined_name() {
        let result = run("sprout main() { echo(missing); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "UndefinedName",
                ..
            })
        ));
    }

    #[test]
    fn bool_condition() {
        let result =
            run("sprout main() { seed x: Bool = true; if x { echo(1); } else { echo(2); } }");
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
        let result =
            run("sprout main() { let mut i: Int = 0; while i < 3 { echo(i); i = i + 1; } }");
        assert_eq!(
            result,
            Ok(vec!["0".to_string(), "1".to_string(), "2".to_string()])
        );
    }

    #[test]
    fn break_continue() {
        let result = run("sprout main() { let mut i: Int = 0; loop { i = i + 1; if i == 2 { continue; } echo(i); if i == 5 { break; } } }");
        assert_eq!(
            result,
            Ok(vec![
                "1".to_string(),
                "3".to_string(),
                "4".to_string(),
                "5".to_string()
            ])
        );
    }

    #[test]
    fn short_circuit_and() {
        let result = run("sprout main() { seed a: Bool = false; seed b: Bool = true; if a && b { echo(1); } else { echo(2); } }");
        assert_eq!(result, Ok(vec!["2".to_string()]));
    }

    #[test]
    fn parse_error() {
        let result = run("sprout main() { seed value: Int = 1 }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Parse,
                code: "ParseError",
                ..
            })
        ));
    }

    #[test]
    fn assignment_to_immutable() {
        let result = run("sprout main() { seed x: Int = 1; x = 2; }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "AssignmentToImmutable",
                ..
            })
        ));
    }

    #[test]
    fn break_outside_loop() {
        let result = run("sprout main() { break; }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "BreakOutsideLoop",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_function_call() {
        let result = run("genesis 2;\nfn add(a: Int, b: Int): Int { seed s: Int = a + b; return s; }\nsprout main() { echo(add(2, 3)); }");
        assert_eq!(result, Ok(vec!["5".to_string()]));
    }

    #[test]
    fn genesis_2_mutual_recursion() {
        let result = run("genesis 2;\nfn fact(n: Int): Int { if n <= 0 { return 1; } return n * fact(n - 1); }\nsprout main() { echo(fact(5)); }");
        assert_eq!(result, Ok(vec!["120".to_string()]));
    }

    #[test]
    fn genesis_2_string_literal() {
        let result = run("genesis 2;\nsprout main() { echo(\"hello\"); }");
        assert_eq!(result, Ok(vec!["hello".to_string()]));
    }

    #[test]
    fn genesis_2_string_escape() {
        let result = run("genesis 2;\nsprout main() { echo(\"a\\nb\\tc\"); }");
        assert_eq!(result, Ok(vec!["a\nb\tc".to_string()]));
    }

    #[test]
    fn genesis_2_string_equality() {
        let result = run("genesis 2;\nfn eq(a: String, b: String): Bool { return a == b; }\nsprout main() { echo(eq(\"a\", \"a\")); echo(eq(\"a\", \"b\")); }");
        assert_eq!(result, Ok(vec!["true".to_string(), "false".to_string()]));
    }

    #[test]
    fn genesis_2_return_outside_function() {
        let result = run("genesis 2;\nsprout main() { return 1; }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "ParseError",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_undeclared_function() {
        let result = run("genesis 2;\nsprout main() { echo(missing()); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "UndefinedName",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_argument_type_mismatch() {
        let result =
            run("genesis 2;\nfn id(x: Int): Int { return x; }\nsprout main() { echo(id(true)); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "TypeMismatch",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_return_type_mismatch() {
        let result = run("genesis 2;\nfn f(): Int { return true; }\nsprout main() { echo(f()); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "TypeMismatch",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_duplicate_parameter() {
        let result = run(
            "genesis 2;\nfn f(x: Int, x: Int): Int { return x; }\nsprout main() { echo(f(1, 2)); }",
        );
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "DuplicateBinding",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_unknown_profile_version() {
        let result = run("genesis 5;\nsprout main() { echo(1); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Parse,
                code: "ParseError",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_missing_semicolon() {
        let result = run("genesis 2;\nsprout main() { echo(1) }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Parse,
                code: "ParseError",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_unterminated_string() {
        let result = run("genesis 2;\nsprout main() { echo(\"unterminated); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Parse,
                code: "ParseError",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_core_0_still_works() {
        let result = run("sprout main() { seed total: Int = 2 + 3 * 4; echo(total); }");
        assert_eq!(result, Ok(vec!["14".to_string()]));
    }

    #[test]
    fn genesis_2_record_field_access() {
        let result = run("genesis 2;\nrecord Point { x: Int; y: Int; }\nsprout main() { seed p: Point = new Point { x: 1, y: 2 }; echo(p); echo(p.x); echo(p.y); }");
        assert_eq!(
            result,
            Ok(vec![
                "Point { x: 1, y: 2 }".to_string(),
                "1".to_string(),
                "2".to_string()
            ])
        );
    }

    #[test]
    fn genesis_2_record_missing_field() {
        let result = run("genesis 2;\nrecord Point { x: Int; y: Int; }\nsprout main() { seed p: Point = new Point { x: 1 }; }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "TypeMismatch",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_unknown_field() {
        let result = run("genesis 2;\nrecord Point { x: Int; y: Int; }\nsprout main() { seed p: Point = new Point { x: 1, y: 2 }; echo(p.z); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "UnknownField",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_record_pattern_match() {
        let result = run("genesis 2;\nrecord Point { x: Int; y: Int; }\nsprout main() { seed p: Point = new Point { x: 3, y: 4 }; echo(match p { Point { x: a, y: b } => a + b, _ => 0 }); }");
        assert_eq!(result, Ok(vec!["7".to_string()]));
    }

    #[test]
    fn genesis_2_union_construct_and_match() {
        let result = run("genesis 2;\nunion Json { JNull, JNum { value: Int }, JStr { text: String } }\nsprout main() { seed v: Json = JNum { value: 41 }; echo(match v { JNull => 0, JNum(n) => n, JStr(s) => 2, _ => 3 }); }");
        assert_eq!(result, Ok(vec!["41".to_string()]));
    }

    #[test]
    fn genesis_2_union_unit_variant() {
        let result = run("genesis 2;\nunion Json { JNull, JNum { value: Int } }\nsprout main() { seed v: Json = JNull {}; echo(match v { JNull => 7, JNum(n) => n }); }");
        assert_eq!(result, Ok(vec!["7".to_string()]));
    }

    #[test]
    fn genesis_2_no_matching_arm() {
        let result = run("genesis 2;\nunion Json { JNull, JNum { value: Int } }\nsprout main() { seed v: Json = JNum { value: 1 }; match v { JNull => 0; } }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Runtime,
                code: "NoMatchingArm",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_unknown_union_variant() {
        let result = run("genesis 2;\nunion Json { JNull }\nsprout main() { seed v: Json = JNull {}; match v { Other => 0; } }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "UnknownVariant",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_float_arithmetic() {
        let result = run("genesis 2;\nsprout main() { seed x: Float = 1.25; echo(x * 1.25); echo(x + 1.25); echo(-x); }");
        assert_eq!(
            result,
            Ok(vec![
                "1.5625".to_string(),
                "2.5".to_string(),
                "-1.25".to_string()
            ])
        );
    }

    #[test]
    fn genesis_2_float_comparison() {
        let result = run("genesis 2;\nsprout main() { echo(0.5 + 0.25 == 0.75); echo(2.5 > 1.5); echo(1.5 != 2.5); }");
        assert_eq!(
            result,
            Ok(vec![
                "true".to_string(),
                "true".to_string(),
                "true".to_string()
            ])
        );
    }

    #[test]
    fn genesis_2_float_pattern_match() {
        let result = run("genesis 2;\nsprout main() { seed x: Float = 2.5; echo(match x { 2.5 => 1, _ => 2 }); }");
        assert_eq!(result, Ok(vec!["1".to_string()]));
    }

    #[test]
    fn genesis_2_float_mixed_arithmetic() {
        let result =
            run("genesis 2;\nsprout main() { seed x: Float = 1 + 2.5; echo(x); echo(3.5 / 2); }");
        assert_eq!(result, Ok(vec!["3.5".to_string(), "1.75".to_string()]));
    }

    #[test]
    fn genesis_2_float_no_implicit_conversion() {
        let result = run("genesis 2;\nsprout main() { seed x: Float = 1; echo(x); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "TypeMismatch",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_float_non_numeric_arithmetic() {
        let result = run("genesis 2;\nsprout main() { echo(true + false); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "TypeMismatch",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_sequence_literal_and_index() {
        let result = run("genesis 2;\nsprout main() { seed nums: Seq<Int> = [1, 2, 3]; echo(nums[0]); echo(nums[2]); echo(len(nums)); }");
        assert_eq!(
            result,
            Ok(vec!["1".to_string(), "3".to_string(), "3".to_string()])
        );
    }

    #[test]
    fn genesis_2_sequence_heterogeneous_error() {
        let result = run("genesis 2;\nsprout main() { echo([1, true]); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "TypeMismatch",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_bytes() {
        let result = run("genesis 2;\nsprout main() { seed b: Bytes = bytes(65, 66, 67); echo(len(b)); echo(b[0]); echo(b[2]); }");
        assert_eq!(
            result,
            Ok(vec!["3".to_string(), "65".to_string(), "67".to_string()])
        );
    }

    #[test]
    fn genesis_2_index_out_of_bounds() {
        let result = run("genesis 2;\nsprout main() { echo([1, 2][5]); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Runtime,
                code: "IndexOutOfBounds",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_seq_equality() {
        let result =
            run("genesis 2;\nsprout main() { echo([1, 2] == [1, 2]); echo([1, 2] == [1, 3]); }");
        assert_eq!(result, Ok(vec!["true".to_string(), "false".to_string()]));
    }

    #[test]
    fn genesis_2_question_unwrap_some() {
        let result = run("genesis 2;\nunion Option { None, Some { value: Int} }\nsprout main() { seed v: Option = Some { value: 42 }; echo(v?); }");
        assert_eq!(result, Ok(vec!["42".to_string()]));
    }

    #[test]
    fn genesis_2_question_unwrap_ok() {
        let result = run("genesis 2;\nunion Result { Ok { value: Int }, Err { msg: String} }\nsprout main() { seed r: Result = Ok { value: 7 }; echo(r? * 2); }");
        assert_eq!(result, Ok(vec!["14".to_string()]));
    }

    #[test]
    fn genesis_2_question_none_errors() {
        let result = run("genesis 2;\nunion Option { None, Some { value: Int} }\nsprout main() { seed v: Option = None {}; echo(v?); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Runtime,
                code: "NoValue",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_question_err_errors() {
        let result = run("genesis 2;\nunion Result { Ok { value: Int }, Err { msg: String} }\nsprout main() { seed r: Result = Err { msg: \"bad\" }; echo(r?); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Runtime,
                code: "NoValue",
                ..
            })
        ));
    }

    #[test]
    fn genesis_2_question_non_union_errors() {
        let result = run("genesis 2;\nsprout main() { seed x: Int = 5; echo(x?); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "TypeMismatch",
                ..
            })
        ));
    }

    // ---- Genesis 3: generics (Option/Result) ----

    #[test]
    fn genesis_3_option_some() {
        let result = run("genesis 3;\nsprout main() { seed x: Option<Int> = Some(42); echo(x?); }");
        assert_eq!(result, Ok(vec!["42".to_string()]));
    }

    #[test]
    fn genesis_3_option_none_runtime_error() {
        let result = run("genesis 3;\nsprout main() { seed x: Option<Int> = None; echo(x?); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Runtime,
                code: "NoValue",
                ..
            })
        ));
    }

    #[test]
    fn genesis_3_result_ok() {
        let result =
            run("genesis 3;\nsprout main() { seed r: Result<Int, String> = Ok(7); echo(r?); }");
        assert_eq!(result, Ok(vec!["7".to_string()]));
    }

    #[test]
    fn genesis_3_result_err_runtime_error() {
        let result = run(
            "genesis 3;\nsprout main() { seed r: Result<Int, String> = Err(\"bad\"); echo(r?); }",
        );
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Runtime,
                code: "NoValue",
                ..
            })
        ));
    }

    #[test]
    fn genesis_3_option_display() {
        let result = run("genesis 3;\nsprout main() { seed x: Option<Int> = Some(3); echo(x); }");
        assert_eq!(result, Ok(vec!["Some(3)".to_string()]));
    }

    #[test]
    fn genesis_3_result_display() {
        let result = run(
            "genesis 3;\nsprout main() { seed r: Result<Int, String> = Err(\"nope\"); echo(r); }",
        );
        assert_eq!(result, Ok(vec!["Err(nope)".to_string()]));
    }

    #[test]
    fn genesis_3_function_returns_option() {
        let result = run("genesis 3;\nfn head(xs: Seq<Int>): Option<Int> { seed r: Option<Int> = Some(xs[0]); return r; }\nsprout main() { seed xs: Seq<Int> = [1, 2, 3]; echo(head(xs)?); }");
        assert_eq!(result, Ok(vec!["1".to_string()]));
    }

    #[test]
    fn genesis_3_function_returns_result() {
        let result = run("genesis 3;\nfn divide(a: Int, b: Int): Result<Int, String> { if b == 0 { return Err(\"div by zero\"); } return Ok(a / b); }\nsprout main() { echo(divide(10, 2)?); }");
        assert_eq!(result, Ok(vec!["5".to_string()]));
    }

    #[test]
    fn genesis_3_question_on_non_option_type_error() {
        let result = run("genesis 3;\nsprout main() { seed x: Int = 5; echo(x?); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "TypeMismatch",
                ..
            })
        ));
    }

    #[test]
    fn genesis_3_nested_generics() {
        let result = run("genesis 3;\nsprout main() { seed x: Option<Result<Int, String>> = Some(Ok(5)); echo(x??); }");
        assert_eq!(result, Ok(vec!["5".to_string()]));
    }

    #[test]
    fn genesis_3_genesis_prefix_version_3() {
        let result = run("genesis 3;\nsprout main() { echo(1); }");
        assert_eq!(result, Ok(vec!["1".to_string()]));
    }

    #[test]
    fn genesis_4_genesis_prefix_version_4() {
        let result = run("genesis 4;\nsprout main() { echo(1); }");
        assert_eq!(result, Ok(vec!["1".to_string()]));
    }

    #[test]
    fn genesis_4_unknown_profile_version_still_rejected() {
        let result = run("genesis 5;\nsprout main() { echo(1); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Parse,
                code: "ParseError",
                ..
            })
        ));
    }

    #[test]
    fn genesis_4_basic_module() {
        let result = run(
            "genesis 4;\nmodule m { pub seed x: Int = 7; }\nimport m;\nsprout main() { echo(x); }",
        );
        assert_eq!(result, Ok(vec!["7".to_string()]));
    }

    #[test]
    fn genesis_4_import_before_module_decl() {
        let result = run(
            "genesis 4;\nimport m;\nmodule m { pub seed x: Int = 9; }\nsprout main() { echo(x); }",
        );
        assert_eq!(result, Ok(vec!["9".to_string()]));
    }

    #[test]
    fn genesis_4_module_function_call() {
        let result = run("genesis 4;\nmodule m { pub fn add(a: Int, b: Int): Int { return a + b; } }\nimport m;\nsprout main() { echo(add(2, 3)); }");
        assert_eq!(result, Ok(vec!["5".to_string()]));
    }

    #[test]
    fn genesis_4_private_binding_not_visible() {
        let result =
            run("genesis 4;\nmodule m { seed x: Int = 7; }\nimport m;\nsprout main() { echo(x); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "UndefinedName",
                ..
            })
        ));
    }

    #[test]
    fn genesis_4_duplicate_module() {
        let result = run("genesis 4;\nmodule m { seed x: Int = 1; }\nmodule m { seed y: Int = 2; }\nsprout main() { echo(0); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "DuplicateModule",
                ..
            })
        ));
    }

    #[test]
    fn genesis_4_undefined_module() {
        let result = run("genesis 4;\nimport nope;\nsprout main() { echo(0); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "UndefinedModule",
                ..
            })
        ));
    }

    #[test]
    fn genesis_4_import_cycle() {
        let result = run("genesis 4;\nmodule a { import b; }\nmodule b { import a; }\nsprout main() { echo(0); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "ModuleCycle",
                ..
            })
        ));
    }

    #[test]
    fn genesis_4_ambiguous_import() {
        let result = run("genesis 4;\nmodule a { pub seed x: Int = 1; }\nmodule b { pub seed x: Int = 2; }\nimport a;\nimport b;\nsprout main() { echo(0); }");
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Type,
                code: "AmbiguousImport",
                ..
            })
        ));
    }

    #[test]
    fn genesis_4_nested_module_parse_error() {
        let result = run(
            "genesis 4;\nmodule m { module n { seed x: Int = 1; } }\nsprout main() { echo(0); }",
        );
        assert!(matches!(
            result,
            Err(Diagnostic {
                phase: Phase::Parse,
                code: "ParseError",
                ..
            })
        ));
    }
}
