//! Span-bearing views of the existing Genesis AST.
//!
//! The legacy AST remains unchanged. This module maps its nodes to exact
//! lexer-token ranges for compiler and editor tooling.

use crate::source_map::SourceSpan;
use crate::{
    lex_spanned, BinaryOp, CompareOp, Expr, LogicalOp, Parser, Program,
    SpannedParseError, SpannedToken, Statement, TokenKind,
};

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

/// Parse the existing AST and attach exact source spans without changing the
/// legacy `Program`, `Statement`, or `Expr` public types.
pub fn parse_spanned(source: &str) -> Result<SpannedProgram, SpannedParseError> {
    let tokens = lex_spanned(source)?;
    let program = Parser::new(tokens.clone()).program()?;
    SpanMapper { tokens, current: 0 }.program(program)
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

    fn take_if(
        &mut self,
        predicate: impl FnOnce(&TokenKind) -> bool,
        message: &str,
    ) -> Result<SpannedToken, SpannedParseError> {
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
        self.take(); // function name
        self.take_if(|kind| matches!(kind, TokenKind::LeftParen), "expected function parameter opener")?;
        self.take_if(|kind| matches!(kind, TokenKind::RightParen), "expected function parameter closer")?;
        let (statements, body_span) = self.block(program.statements.clone())?;
        if !matches!(self.token().kind, TokenKind::Eof) {
            return self.fail("unexpected tokens after function");
        }
        Ok(SpannedProgram {
            program,
            span: SourceSpan { start, end: body_span.end },
            statements,
        })
    }

    fn block(
        &mut self,
        statements: Vec<Statement>,
    ) -> Result<(Vec<SpannedStatement>, SourceSpan), SpannedParseError> {
        let open = self.take_if(|kind| matches!(kind, TokenKind::LeftBrace), "expected block opener")?;
        let mut mapped = Vec::with_capacity(statements.len());
        for statement in statements {
            mapped.push(self.statement(statement)?);
        }
        let close = self.take_if(|kind| matches!(kind, TokenKind::RightBrace), "expected block closer")?;
        Ok((mapped, SourceSpan { start: open.span.start, end: close.span.end }))
    }

    fn statement(&mut self, statement: Statement) -> Result<SpannedStatement, SpannedParseError> {
        let start = self.token().span.start;
        let mut expressions = Vec::new();
        let mut then_body = Vec::new();
        let mut else_body = Vec::new();

        match statement.clone() {
            Statement::Binding { value, mutable, .. } => {
                self.take(); // seed or let
                if mutable {
                    self.take_if(|kind| matches!(kind, TokenKind::Mut), "expected mut keyword")?;
                }
                self.take(); // binding name
                self.take_if(|kind| matches!(kind, TokenKind::Colon), "expected binding type separator")?;
                self.take(); // type
                self.take_if(|kind| matches!(kind, TokenKind::Equal), "expected binding initializer")?;
                expressions.push(self.expression(value)?);
                self.take_if(|kind| matches!(kind, TokenKind::Semicolon), "expected binding terminator")?;
            }
            Statement::Assignment { value, .. } => {
                self.take(); // assignment name
                self.take_if(|kind| matches!(kind, TokenKind::Equal), "expected assignment operator")?;
                expressions.push(self.expression(value)?);
                self.take_if(|kind| matches!(kind, TokenKind::Semicolon), "expected assignment terminator")?;
            }
            Statement::Output(value) => {
                self.take_if(|kind| matches!(kind, TokenKind::Echo), "expected output keyword")?;
                self.take_if(|kind| matches!(kind, TokenKind::LeftParen), "expected output opener")?;
                expressions.push(self.expression(value)?);
                self.take_if(|kind| matches!(kind, TokenKind::RightParen), "expected output closer")?;
                self.take_if(|kind| matches!(kind, TokenKind::Semicolon), "expected output terminator")?;
            }
            Statement::If { condition, then_body: body, else_body: otherwise } => {
                self.take_if(|kind| matches!(kind, TokenKind::If), "expected if keyword")?;
                expressions.push(self.expression(condition)?);
                let (mapped, _) = self.block(body)?;
                then_body = mapped;
                if !otherwise.is_empty() || matches!(self.token().kind, TokenKind::Else) {
                    self.take_if(|kind| matches!(kind, TokenKind::Else), "expected else keyword")?;
                    let (mapped, _) = self.block(otherwise)?;
                    else_body = mapped;
                }
            }
            Statement::ForRange { start: from, end: to, body, .. } => {
                self.take_if(|kind| matches!(kind, TokenKind::For), "expected for keyword")?;
                self.take(); // loop variable
                self.take_if(|kind| matches!(kind, TokenKind::In), "expected in keyword")?;
                expressions.push(self.expression(from)?);
                self.take_if(|kind| matches!(kind, TokenKind::DotDot), "expected range separator")?;
                expressions.push(self.expression(to)?);
                let (mapped, _) = self.block(body)?;
                then_body = mapped;
            }
            Statement::While { condition, body } => {
                self.take_if(|kind| matches!(kind, TokenKind::While), "expected while keyword")?;
                expressions.push(self.expression(condition)?);
                let (mapped, _) = self.block(body)?;
                then_body = mapped;
            }
            Statement::Loop { body } => {
                self.take_if(|kind| matches!(kind, TokenKind::Loop), "expected loop keyword")?;
                (then_body, _) = self.block(body)?;
            }
            Statement::Break => {
                self.take_if(|kind| matches!(kind, TokenKind::Break), "expected break keyword")?;
                self.take_if(|kind| matches!(kind, TokenKind::Semicolon), "expected break terminator")?;
            }
            Statement::Continue => {
                self.take_if(|kind| matches!(kind, TokenKind::Continue), "expected continue keyword")?;
                self.take_if(|kind| matches!(kind, TokenKind::Semicolon), "expected continue terminator")?;
            }
        }

        let end = self.tokens[self.current.saturating_sub(1)].span.end;
        Ok(SpannedStatement {
            statement,
            span: SourceSpan { start, end },
            expressions,
            then_body,
            else_body,
        })
    }

    fn expression(&mut self, expression: Expr) -> Result<SpannedExpr, SpannedParseError> {
        if matches!(self.token().kind, TokenKind::LeftParen) {
            let open = self.take();
            let mut inner = self.expression_inner(expression)?;
            let close = self.take_if(|kind| matches!(kind, TokenKind::RightParen), "expected expression closer")?;
            inner.span = SourceSpan { start: open.span.start, end: close.span.end };
            return Ok(inner);
        }
        self.expression_inner(expression)
    }

    fn expression_inner(&mut self, expression: Expr) -> Result<SpannedExpr, SpannedParseError> {
        let mut children = Vec::new();
        let start;
        let end;

        match &expression {
            Expr::Integer(_) | Expr::Boolean(_) | Expr::Name(_) => {
                let token = self.take();
                start = token.span.start;
                end = token.span.end;
            }
            Expr::Not(operand) => {
                let operator = self.take_if(|kind| matches!(kind, TokenKind::Bang), "expected unary not")?;
                let child = self.expression((**operand).clone())?;
                start = operator.span.start;
                end = child.span.end;
                children.push(child);
            }
            Expr::Binary { op, left, right } => {
                let left = self.expression((**left).clone())?;
                start = left.span.start;
                let expected = match op {
                    BinaryOp::Add => TokenKind::Plus,
                    BinaryOp::Subtract => TokenKind::Minus,
                    BinaryOp::Multiply => TokenKind::Star,
                    BinaryOp::Divide => TokenKind::Slash,
                };
                self.take_if(|kind| *kind == expected, "expected arithmetic operator")?;
                let right = self.expression((**right).clone())?;
                end = right.span.end;
                children.push(left);
                children.push(right);
            }
            Expr::Compare { op, left, right } => {
                let left = self.expression((**left).clone())?;
                start = left.span.start;
                let expected = match op {
                    CompareOp::Equal => TokenKind::EqualEqual,
                    CompareOp::NotEqual => TokenKind::BangEqual,
                    CompareOp::Less => TokenKind::Less,
                    CompareOp::LessEqual => TokenKind::LessEqual,
                    CompareOp::Greater => TokenKind::Greater,
                    CompareOp::GreaterEqual => TokenKind::GreaterEqual,
                };
                self.take_if(|kind| *kind == expected, "expected comparison operator")?;
                let right = self.expression((**right).clone())?;
                end = right.span.end;
                children.push(left);
                children.push(right);
            }
            Expr::Logical { op, left, right } => {
                let left = self.expression((**left).clone())?;
                start = left.span.start;
                let expected = match op {
                    LogicalOp::And => TokenKind::AndAnd,
                    LogicalOp::Or => TokenKind::OrOr,
                };
                self.take_if(|kind| *kind == expected, "expected logical operator")?;
                let right = self.expression((**right).clone())?;
                end = right.span.end;
                children.push(left);
                children.push(right);
            }
        }

        Ok(SpannedExpr { expression, span: SourceSpan { start, end }, children })
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_spanned;

    #[test]
    fn maps_nested_expression_and_statement_ranges_exactly() {
        let source = "sprout main() { echo(6 * (7 + 1)); }";
        let parsed = parse_spanned(source).unwrap();
        let statement = &parsed.statements[0];
        assert_eq!(&source[statement.span.start..statement.span.end], "echo(6 * (7 + 1));");

        let expression = &statement.expressions[0];
        assert_eq!(&source[expression.span.start..expression.span.end], "6 * (7 + 1)");
        assert_eq!(expression.children.len(), 2);
        let nested = &expression.children[1];
        assert_eq!(&source[nested.span.start..nested.span.end], "(7 + 1)");
        assert_eq!(nested.children.len(), 2);
        assert_eq!(&source[nested.children[0].span.start..nested.children[0].span.end], "7");
        assert_eq!(&source[nested.children[1].span.start..nested.children[1].span.end], "1");
    }

    #[test]
    fn maps_nested_statement_blocks_and_control_expressions() {
        let source = "genesis 1; sprout main() { if 1 < 2 { echo(3); } else { echo(4); } }";
        let parsed = parse_spanned(source).unwrap();
        let statement = &parsed.statements[0];
        assert_eq!(&source[statement.span.start..statement.span.end], "if 1 < 2 { echo(3); } else { echo(4); }");
        assert_eq!(&source[statement.expressions[0].span.start..statement.expressions[0].span.end], "1 < 2");
        assert_eq!(statement.then_body.len(), 1);
        assert_eq!(statement.else_body.len(), 1);
        assert_eq!(&source[statement.then_body[0].span.start..statement.then_body[0].span.end], "echo(3);");
        assert_eq!(&source[statement.else_body[0].span.start..statement.else_body[0].span.end], "echo(4);");
    }
}
