//! Reference evaluator for the compiler-owned Genesis typed semantic graph.
//! Parsing, name/type checking, and CFG semantic checks are performed by
//! rabbit-semantics; evaluation consumes that same graph without reparsing.

use rabbit_semantics::{
    compiler::{compile_and_check, CompileCheckError, CompileError, SemanticType, TypedSemanticGraph,
        TypedStatement, TypedValueKind, ValueId},
    Policy,
};
use std::collections::HashMap;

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
    fn type_error(code: &'static str, message: impl Into<String>) -> Self {
        Self { phase: Phase::Type, code, message: message.into(), byte_offset: None }
    }
    fn runtime_error(code: &'static str, message: impl Into<String>) -> Self {
        Self { phase: Phase::Runtime, code, message: message.into(), byte_offset: None }
    }
}

fn compile_error(error: CompileCheckError) -> Diagnostic {
    match error {
        CompileCheckError::Compile(CompileError::Parse(error)) => Diagnostic {
            phase: Phase::Parse, code: "ParseError", message: error.message,
            byte_offset: Some(error.offset),
        },
        CompileCheckError::Compile(CompileError::UndefinedName(name)) =>
            Diagnostic::type_error("UndefinedName", format!("name '{name}' is not defined before this use")),
        CompileCheckError::Compile(CompileError::TypeMismatch { expected, actual }) =>
            Diagnostic::type_error("TypeMismatch", format!("expected {expected:?}, found {actual:?}")),
        CompileCheckError::ValueGraph(error) =>
            Diagnostic::type_error("InvalidTypedGraph", format!("typed value graph is invalid: {error:?}")),
        CompileCheckError::Semantic(error) =>
            Diagnostic::type_error(error.code, error.message),
    }
}

/// Compile, validate, and evaluate one Genesis program using a single typed graph.
/// Returns one decimal string for each echo statement, in source order.
pub fn run(source: &str) -> Result<Vec<String>, Diagnostic> {
    let graph = compile_and_check(source, &Policy::default()).map_err(compile_error)?;
    evaluate_graph(&graph)
}

fn evaluate_graph(graph: &TypedSemanticGraph) -> Result<Vec<String>, Diagnostic> {
    let mut evaluated_values = HashMap::<ValueId, i64>::new();
    let mut output = Vec::new();
    for statement in &graph.statements {
        match statement {
            TypedStatement::Binding { name: _, value } => {
                let evaluated = evaluate_value(*value, graph, &mut evaluated_values)?;
                evaluated_values.insert(*value, evaluated);
            }
            TypedStatement::Output { value } =>
                output.push(evaluate_value(*value, graph, &mut evaluated_values)?.to_string()),
        }
    }
    Ok(output)
}

fn evaluate_value(
    id: ValueId, graph: &TypedSemanticGraph, cache: &mut HashMap<ValueId, i64>,
) -> Result<i64, Diagnostic> {
    let value = graph.values.iter().find(|value| value.id == id).ok_or_else(|| {
        Diagnostic::runtime_error("InvalidValueReference", format!("SSA value {} is missing", id.0))
    })?;
    if let Some(cached) = cache.get(&id) { return Ok(*cached); }
    if value.ty != SemanticType::Int {
        return Err(Diagnostic::runtime_error("UnsupportedType", "the Genesis evaluator supports Int only"));
    }
    let result = match &value.kind {
        TypedValueKind::Integer(number) => *number,
        TypedValueKind::ReadBinding { source, .. } => evaluate_value(*source, graph, cache)?,
        TypedValueKind::Binary { op, left, right } => {
            let lhs = evaluate_value(*left, graph, cache)?;
            let rhs = evaluate_value(*right, graph, cache)?;
            let result = match op {
                rabbit_semantics::compiler::BinaryOp::Add => lhs.checked_add(rhs),
                rabbit_semantics::compiler::BinaryOp::Subtract => lhs.checked_sub(rhs),
                rabbit_semantics::compiler::BinaryOp::Multiply => lhs.checked_mul(rhs),
                rabbit_semantics::compiler::BinaryOp::Divide if rhs == 0 =>
                    return Err(Diagnostic::runtime_error("DivisionByZero", "integer division by zero")),
                rabbit_semantics::compiler::BinaryOp::Divide => lhs.checked_div(rhs),
            };
            result.ok_or_else(|| Diagnostic::runtime_error("ArithmeticOverflow", "checked Int arithmetic overflowed"))?
        }
        TypedValueKind::Phi { .. } => return Err(Diagnostic::runtime_error(
            "UnsupportedControlFlow", "the Genesis source subset has no control-flow constructs",
        )),
    };
    cache.insert(id, result);
    Ok(result)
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

    #[test]
    fn evaluator_uses_compiler_owned_ssa_graph() {
        let graph = rabbit_semantics::compiler::compile_and_check(
            "sprout main() { seed n: Int = 8 * (3 + 1); echo(n - 2); }",
            &rabbit_semantics::Policy::default(),
        ).unwrap();
        assert!(graph.values.len() >= 6);
        assert_eq!(evaluate_graph(&graph).unwrap(), vec!["30"]);
    }
}
