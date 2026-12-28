//! Small reference evaluator for the currently implemented RABBIT Genesis subset.
//! It is intentionally not a compiler or a full implementation of the formal semantics.

use rabbit_syntax::{parse, BinaryOp, Expr, ParseError, Program, Statement};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase { Parse, Type, Runtime }

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self { Self::Parse => "parse", Self::Type => "type", Self::Runtime => "runtime" }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub phase: Phase,
    pub code: &'static str,
    pub message: String,
    pub byte_offset: Option<usize>,
}

impl Diagnostic {
    fn parse(error: ParseError) -> Self {
        Self { phase: Phase::Parse, code: "ParseError", message: error.message, byte_offset: Some(error.offset) }
    }
    fn type_error(code: &'static str, message: impl Into<String>) -> Self {
        Self { phase: Phase::Type, code, message: message.into(), byte_offset: None }
    }
    fn runtime_error(code: &'static str, message: impl Into<String>) -> Self {
        Self { phase: Phase::Runtime, code, message: message.into(), byte_offset: None }
    }
}

/// Parse, statically validate, and evaluate one Genesis program.
/// Returns one decimal string for each echo statement, in source order.
pub fn run(source: &str) -> Result<Vec<String>, Diagnostic> {
    let program = parse(source).map_err(Diagnostic::parse)?;
    type_check(&program)?;
    evaluate(&program)
}

fn type_check(program: &Program) -> Result<(), Diagnostic> {
    let mut declared = HashSet::new();
    for statement in &program.statements {
        match statement {
            Statement::Binding { name, value } => {
                check_expression(value, &declared)?;
                if !declared.insert(name.as_str()) {
                    return Err(Diagnostic::type_error("DuplicateBinding",
                        format!("binding '{name}' is already declared in this scope")));
                }
            }
            Statement::Output(value) => check_expression(value, &declared)?,
        }
    }
    Ok(())
}

fn check_expression(expression: &Expr, declared: &HashSet<&str>) -> Result<(), Diagnostic> {
    match expression {
        Expr::Integer(_) => Ok(()),
        Expr::Name(name) if declared.contains(name.as_str()) => Ok(()),
        Expr::Name(name) => Err(Diagnostic::type_error("UndefinedName",
            format!("name '{name}' is not defined before this use"))),
        Expr::Binary { left, right, .. } => {
            check_expression(left, declared)?;
            check_expression(right, declared)
        }
    }
}

fn evaluate(program: &Program) -> Result<Vec<String>, Diagnostic> {
    let mut values = HashMap::<String, i64>::new();
    let mut output = Vec::new();
    for statement in &program.statements {
        match statement {
            Statement::Binding { name, value } => {
                let result = evaluate_expression(value, &values)?;
                values.insert(name.clone(), result);
            }
            Statement::Output(expression) => output.push(evaluate_expression(expression, &values)?.to_string()),
        }
    }
    Ok(output)
}

fn evaluate_expression(expression: &Expr, values: &HashMap<String, i64>) -> Result<i64, Diagnostic> {
    match expression {
        Expr::Integer(value) => Ok(*value),
        Expr::Name(name) => values.get(name).copied().ok_or_else(|| {
            Diagnostic::runtime_error("InternalInvariant", format!("type checker missed name '{name}'"))
        }),
        Expr::Binary { op, left, right } => {
            // Evaluate the left operand completely before evaluating the right operand.
            let lhs = evaluate_expression(left, values)?;
            let rhs = evaluate_expression(right, values)?;
            let result = match op {
                BinaryOp::Add => lhs.checked_add(rhs),
                BinaryOp::Subtract => lhs.checked_sub(rhs),
                BinaryOp::Multiply => lhs.checked_mul(rhs),
                BinaryOp::Divide if rhs == 0 => return Err(Diagnostic::runtime_error("DivisionByZero", "integer division by zero")),
                BinaryOp::Divide => lhs.checked_div(rhs),
            };
            result.ok_or_else(|| Diagnostic::runtime_error("ArithmeticOverflow", "checked Int arithmetic overflowed"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Suite { format_version: u32, language_version: String, cases: Vec<Case> }
    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Case { id: String, source: String, expected: Expected }
    #[derive(Debug, Deserialize)]
    #[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
    enum Expected {
        Success { stdout: Vec<String> },
        Error { phase: String, code: String },
    }

    #[test]
    fn json_conformance_suite() {
        let suite: Suite = serde_json::from_str(include_str!("../../../tests/conformance/genesis-0.json"))
            .expect("conformance fixture must be valid JSON");
        assert_eq!(suite.format_version, 1);
        assert_eq!(suite.language_version, "genesis-0");
        let mut ids = std::collections::HashSet::new();
        for case in suite.cases {
            assert!(ids.insert(case.id.clone()), "duplicate conformance id {}", case.id);
            let actual = run(&case.source);
            match (case.expected, actual) {
                (Expected::Success { stdout }, Ok(actual_stdout)) => assert_eq!(actual_stdout, stdout, "case {}", case.id),
                (Expected::Error { phase, code }, Err(error)) => {
                    assert_eq!(error.phase.as_str(), phase, "phase for {}", case.id);
                    assert_eq!(error.code, code, "code for {}", case.id);
                }
                (expected, actual) => panic!("case {} mismatch: expected {expected:?}, got {actual:?}", case.id),
            }
        }
    }

    #[test]
    fn division_truncates_toward_zero() {
        assert_eq!(run("sprout main() { echo((0 - 7) / 2); }").unwrap(), vec!["-3"]);
    }

    #[test]
    fn subtraction_is_left_associative() {
        assert_eq!(run("sprout main() { echo(20 - 5 - 3); }").unwrap(), vec!["12"]);
    }
}
