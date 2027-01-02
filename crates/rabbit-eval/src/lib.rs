//! Reference evaluator for the compiler-owned Genesis typed semantic graph.
//! Parsing, name/type checking, and CFG semantic checks are performed by
//! rabbit-semantics; evaluation consumes that same graph without reparsing.

use rabbit_semantics::compiler::SourceSpan;
use rabbit_semantics::{
    compiler::{
        compile_and_check, CompileCheckError, CompileError, TypedSemanticGraph, TypedStatement,
        TypedValueKind, ValueId,
    },
    Policy,
};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RuntimeValue {
    Int(i64),
    Bool(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Parse,
    Type,
    Runtime,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Parse => "parse",
            Self::Type => "type",
            Self::Runtime => "runtime",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub phase: Phase,
    pub code: &'static str,
    pub message: String,
    pub byte_offset: Option<usize>,
    pub source_span: Option<SourceSpan>,
}

impl Diagnostic {
    fn type_error(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            phase: Phase::Type,
            code,
            message: message.into(),
            byte_offset: None,
            source_span: None,
        }
    }
    fn type_error_at(
        code: &'static str,
        message: impl Into<String>,
        source_span: Option<SourceSpan>,
    ) -> Self {
        Self {
            phase: Phase::Type,
            code,
            message: message.into(),
            byte_offset: source_span.map(|span| span.start_byte),
            source_span,
        }
    }
    fn runtime_error(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            phase: Phase::Runtime,
            code,
            message: message.into(),
            byte_offset: None,
            source_span: None,
        }
    }
    fn runtime_error_at(
        code: &'static str,
        message: impl Into<String>,
        source_span: Option<SourceSpan>,
    ) -> Self {
        Self {
            phase: Phase::Runtime,
            code,
            message: message.into(),
            byte_offset: source_span.map(|span| span.start_byte),
            source_span,
        }
    }
}

fn compile_error(error: CompileCheckError) -> Diagnostic {
    match error {
        CompileCheckError::Compile(CompileError::AtSpan { span, error }) => {
            let mut diagnostic = compile_error(CompileCheckError::Compile(*error));
            diagnostic.byte_offset = Some(span.start_byte);
            diagnostic.source_span = Some(span);
            diagnostic
        }
        CompileCheckError::Compile(CompileError::Parse(error)) => Diagnostic {
            phase: Phase::Parse,
            code: "ParseError",
            message: error.message,
            byte_offset: Some(error.offset),
            source_span: Some(error.span),
        },
        CompileCheckError::Compile(CompileError::UndefinedName(name)) => Diagnostic::type_error(
            "UndefinedName",
            format!("name '{name}' is not defined before this use"),
        ),
        CompileCheckError::Compile(CompileError::InvalidGraph(error)) => Diagnostic::type_error(
            "InvalidTypedGraph",
            format!("compiler emitted an invalid graph: {error:?}"),
        ),
        CompileCheckError::Compile(CompileError::TypeMismatch { expected, actual }) => {
            Diagnostic::type_error(
                "TypeMismatch",
                format!("expected {expected:?}, found {actual:?}"),
            )
        }
        CompileCheckError::Compile(CompileError::AssignmentToImmutable(name)) => {
            Diagnostic::type_error(
                "AssignmentToImmutable",
                format!("binding '{name}' is immutable and cannot be assigned"),
            )
        }
        CompileCheckError::Compile(CompileError::DuplicateBinding(name)) => Diagnostic::type_error(
            "DuplicateBinding",
            format!("binding '{name}' is already declared in an enclosing or current scope"),
        ),
        CompileCheckError::Compile(CompileError::BreakOutsideLoop) => {
            Diagnostic::type_error("BreakOutsideLoop", "break must be inside a loop")
        }
        CompileCheckError::Compile(CompileError::ContinueOutsideLoop) => {
            Diagnostic::type_error("ContinueOutsideLoop", "continue must be inside a loop")
        }
        CompileCheckError::Compile(CompileError::UnreachableStatement) => Diagnostic::type_error(
            "UnreachableStatement",
            "statement is unreachable after break or continue",
        ),
        CompileCheckError::Compile(CompileError::ExpressionNestingExceeded) => {
            Diagnostic::type_error(
                "ExpressionNestingExceeded",
                "expression nesting depth exceeds the maximum allowed during lowering",
            )
        }
        CompileCheckError::ValueGraph(error) => Diagnostic::type_error(
            "InvalidTypedGraph",
            format!("typed value graph is invalid: {error:?}"),
        ),
        CompileCheckError::Semantic(error) => Diagnostic::type_error(error.code, error.message),
        CompileCheckError::SemanticAt { diagnostic, span } => {
            Diagnostic::type_error_at(diagnostic.code, diagnostic.message, span)
        }
    }
}

/// Compile, validate, and evaluate one Genesis program using a single typed graph.
/// Returns one formatted output line for each echo statement, in source order.
///
/// This collecting convenience API preserves its historical all-or-error result.
/// Use [`run_with_output`] when output emitted before a runtime failure must remain
/// observable.
pub fn run(source: &str) -> Result<Vec<String>, Diagnostic> {
    let graph = compile_and_check(source, &Policy::default()).map_err(compile_error)?;
    evaluate_graph(&graph)
}

/// Compile and evaluate a Genesis program, delivering each `echo` line immediately.
///
/// Lines emitted before a runtime error remain observable through `emit`; the
/// returned diagnostic still reports the failure. Parse and type errors occur
/// before execution and therefore emit no lines.
pub fn run_with_output<F>(source: &str, mut emit: F) -> Result<(), Diagnostic>
where
    F: FnMut(&str),
{
    let graph = compile_and_check(source, &Policy::default()).map_err(compile_error)?;
    evaluate_graph_with_emit(&graph, &mut emit)
}

/// Collect output for internal callers that require the historical evaluator result.
fn evaluate_graph(graph: &TypedSemanticGraph) -> Result<Vec<String>, Diagnostic> {
    let mut output = Vec::new();
    evaluate_graph_with_emit(graph, &mut |line| output.push(line.to_owned()))?;
    Ok(output)
}

/// Execute the typed CFG and deliver output as each echo statement is evaluated.
fn evaluate_graph_with_emit<F>(graph: &TypedSemanticGraph, emit: &mut F) -> Result<(), Diagnostic>
where
    F: FnMut(&str),
{
    evaluate_graph_with_step_limit_and_emit(graph, 1_000_000, emit)
}

/// Execute with a bounded number of block steps while collecting successful output.
#[cfg(test)]
fn evaluate_graph_with_step_limit(
    graph: &TypedSemanticGraph,
    max_block_steps: usize,
) -> Result<Vec<String>, Diagnostic> {
    let mut output = Vec::new();
    evaluate_graph_with_step_limit_and_emit(graph, max_block_steps, &mut |line| {
        output.push(line.to_owned())
    })?;
    Ok(output)
}

fn evaluate_graph_with_step_limit_and_emit<F>(
    graph: &TypedSemanticGraph,
    max_block_steps: usize,
    emit: &mut F,
) -> Result<(), Diagnostic>
where
    F: FnMut(&str),
{
    graph.validate_values().map_err(|error| {
        Diagnostic::type_error(
            "InvalidTypedGraph",
            format!("typed value graph is invalid: {error:?}"),
        )
    })?;

    let blocks: HashMap<u32, _> = graph.blocks.iter().map(|block| (block.id, block)).collect();
    let mut cache = HashMap::<ValueId, RuntimeValue>::new();
    let mut predecessors = HashMap::<u32, u32>::new();
    // Phi results are computed simultaneously on incoming edges. Keep them
    // separate from the cache because destination-block definitions are
    // invalidated when that block is entered again.
    let mut pending_phi_values = HashMap::<u32, HashMap<ValueId, RuntimeValue>>::new();
    let mut current = graph.entry;

    for _ in 0..max_block_steps {
        let block = blocks.get(&current).ok_or_else(|| {
            Diagnostic::runtime_error(
                "InvalidControlFlow",
                format!("block {current} does not exist"),
            )
        })?;

        // A block can execute repeatedly in a loop. Its SSA definitions therefore
        // need fresh dynamic values on every visit; definitions in other blocks remain.
        for value in graph
            .values
            .iter()
            .filter(|value| value.defining_block == current)
        {
            cache.remove(&value.id);
        }
        // Install the complete phi result set computed from the incoming edge.
        // This is simultaneous assignment: mutually-referential loop phis read
        // the predecessor iteration's values, not partially updated new values.
        if let Some(phi_values) = pending_phi_values.remove(&current) {
            cache.extend(phi_values);
        }
        // The entry block normally has no phis. Retain this path for a graph
        // whose entry is reached without a prepared incoming edge, so malformed
        // graphs still receive the existing MissingPhiPredecessor diagnostic.
        let uncached_phi_ids: Vec<_> = graph
            .values
            .iter()
            .filter(|value| {
                value.defining_block == current
                    && matches!(&value.kind, TypedValueKind::Phi { .. })
                    && !cache.contains_key(&value.id)
            })
            .map(|value| value.id)
            .collect();
        for value_id in uncached_phi_ids {
            evaluate_value(value_id, graph, &mut cache, &predecessors)?;
        }

        // The validated block-local positions, not vector insertion order,
        // define the execution order of source statements.
        let mut block_statements: Vec<_> = graph
            .statements
            .iter()
            .filter_map(|statement| {
                let (statement_block, position) = match statement {
                    TypedStatement::Binding {
                        block, position, ..
                    }
                    | TypedStatement::Assignment {
                        block, position, ..
                    }
                    | TypedStatement::Output {
                        block, position, ..
                    } => (*block, *position),
                };
                (statement_block == current).then_some((position, statement))
            })
            .collect();
        block_statements.sort_by_key(|(position, _)| *position);

        for (_, statement) in block_statements {
            let (value_id, statement_span) = match statement {
                TypedStatement::Binding {
                    value, source_span, ..
                }
                | TypedStatement::Assignment {
                    value, source_span, ..
                }
                | TypedStatement::Output {
                    value, source_span, ..
                } => (*value, *source_span),
            };
            if !graph.values.iter().any(|value| value.id == value_id) {
                return Err(Diagnostic::runtime_error_at(
                    "InvalidValueReference",
                    format!("statement references missing SSA value {}", value_id.0),
                    statement_span,
                ));
            }
            match statement {
                TypedStatement::Binding { .. } | TypedStatement::Assignment { .. } => {
                    evaluate_value(value_id, graph, &mut cache, &predecessors)?;
                }
                TypedStatement::Output { .. } => {
                    match evaluate_value(value_id, graph, &mut cache, &predecessors)? {
                        RuntimeValue::Int(value) => emit(&value.to_string()),
                        RuntimeValue::Bool(value) => emit(&value.to_string()),
                    }
                }
            }
        }

        match &block.terminator {
            rabbit_semantics::cfg::Terminator::Return => return Ok(()),
            rabbit_semantics::cfg::Terminator::Jump { target } => {
                prepare_phi_edge(
                    *target,
                    current,
                    graph,
                    &mut cache,
                    &mut predecessors,
                    &mut pending_phi_values,
                )?;
                current = *target;
            }
            rabbit_semantics::cfg::Terminator::Branch {
                then_target,
                else_target,
            } => {
                let condition = block.branch_condition.ok_or_else(|| {
                    Diagnostic::runtime_error_at(
                        "MissingBranchCondition",
                        format!("branch block {current} has no typed condition value"),
                        block.terminator_source_span,
                    )
                })?;
                let take_then = match evaluate_value(condition, graph, &mut cache, &predecessors)? {
                    RuntimeValue::Bool(value) => value,
                    RuntimeValue::Int(_) => {
                        return Err(Diagnostic::runtime_error_at(
                            "InvalidBranchCondition",
                            "branch condition did not evaluate to Bool",
                            graph
                                .values
                                .iter()
                                .find(|value| value.id == condition)
                                .and_then(|value| value.source_span),
                        ))
                    }
                };
                let target = if take_then {
                    *then_target
                } else {
                    *else_target
                };
                prepare_phi_edge(
                    target,
                    current,
                    graph,
                    &mut cache,
                    &mut predecessors,
                    &mut pending_phi_values,
                )?;
                current = target;
            }
        }
    }

    Err(Diagnostic::runtime_error_at(
        "ExecutionStepLimit",
        format!("execution exceeded the {max_block_steps}-block safety limit"),
        blocks
            .get(&current)
            .and_then(|block| block.terminator_source_span),
    ))
}

/// Materialize only the phi operands selected by the edge being traversed.
/// This happens before entering the successor, while predecessor-defined values
/// (including loop-carried expressions) still belong to the current iteration.
fn prepare_phi_edge(
    target: u32,
    predecessor: u32,
    graph: &TypedSemanticGraph,
    cache: &mut HashMap<ValueId, RuntimeValue>,
    predecessors: &mut HashMap<u32, u32>,
    pending_phi_values: &mut HashMap<u32, HashMap<ValueId, RuntimeValue>>,
) -> Result<(), Diagnostic> {
    predecessors.insert(target, predecessor);
    let selected_inputs: Vec<(ValueId, ValueId)> = graph
        .values
        .iter()
        .filter(|value| value.defining_block == target)
        .filter_map(|value| match &value.kind {
            TypedValueKind::Phi { incoming, .. } => Some((
                value.id,
                incoming
                    .iter()
                    .find(|(from, _)| *from == predecessor)
                    .map(|(_, input)| *input),
            )),
            _ => None,
        })
        .map(|(phi, input)| {
            input.map(|input| (phi, input)).ok_or_else(|| {
                Diagnostic::runtime_error_at(
                    "InvalidPhiEdge",
                    format!(
                        "phi value {} has no input for predecessor block {predecessor}",
                        phi.0
                    ),
                    graph
                        .values
                        .iter()
                        .find(|value| value.id == phi)
                        .and_then(|value| value.source_span),
                )
            })
        })
        .collect::<Result<_, _>>()?;

    // Resolve every selected operand against the predecessor's unchanged
    // runtime state before publishing any destination phi. Store the results
    // outside `cache`: the destination block's definitions are cleared on entry.
    let mut resolved_phi_values = HashMap::with_capacity(selected_inputs.len());
    for (phi, input) in selected_inputs {
        let result = evaluate_value(input, graph, cache, predecessors)?;
        resolved_phi_values.insert(phi, result);
    }
    pending_phi_values.insert(target, resolved_phi_values);
    Ok(())
}

fn evaluate_value(
    id: ValueId,
    graph: &TypedSemanticGraph,
    cache: &mut HashMap<ValueId, RuntimeValue>,
    predecessors: &HashMap<u32, u32>,
) -> Result<RuntimeValue, Diagnostic> {
    let value = graph
        .values
        .iter()
        .find(|value| value.id == id)
        .ok_or_else(|| {
            Diagnostic::runtime_error(
                "InvalidValueReference",
                format!("SSA value {} is missing", id.0),
            )
        })?;
    if let Some(cached) = cache.get(&id) {
        return Ok(*cached);
    }
    let result = match &value.kind {
        TypedValueKind::Integer(number) => RuntimeValue::Int(*number),
        TypedValueKind::Boolean(boolean) => RuntimeValue::Bool(*boolean),
        TypedValueKind::ReadBinding { source, .. } => {
            evaluate_value(*source, graph, cache, predecessors)?
        }
        TypedValueKind::Binary { op, left, right } => {
            let RuntimeValue::Int(lhs) = evaluate_value(*left, graph, cache, predecessors)? else {
                return Err(Diagnostic::runtime_error_at(
                    "InvalidOperandType",
                    "arithmetic operands must be Int",
                    value.source_span,
                ));
            };
            let RuntimeValue::Int(rhs) = evaluate_value(*right, graph, cache, predecessors)? else {
                return Err(Diagnostic::runtime_error_at(
                    "InvalidOperandType",
                    "arithmetic operands must be Int",
                    value.source_span,
                ));
            };
            let result = match op {
                rabbit_semantics::compiler::BinaryOp::Add => lhs.checked_add(rhs),
                rabbit_semantics::compiler::BinaryOp::Subtract => lhs.checked_sub(rhs),
                rabbit_semantics::compiler::BinaryOp::Multiply => lhs.checked_mul(rhs),
                rabbit_semantics::compiler::BinaryOp::Divide if rhs == 0 => {
                    return Err(Diagnostic::runtime_error_at(
                        "DivisionByZero",
                        "integer division by zero",
                        value.source_span,
                    ))
                }
                rabbit_semantics::compiler::BinaryOp::Divide => lhs.checked_div(rhs),
            };
            RuntimeValue::Int(result.ok_or_else(|| {
                Diagnostic::runtime_error_at(
                    "ArithmeticOverflow",
                    "checked Int arithmetic overflowed",
                    value.source_span,
                )
            })?)
        }
        TypedValueKind::Not { operand } => {
            let RuntimeValue::Bool(value) = evaluate_value(*operand, graph, cache, predecessors)?
            else {
                return Err(Diagnostic::runtime_error_at(
                    "InvalidOperandType",
                    "logical NOT operand must be Bool",
                    value.source_span,
                ));
            };
            RuntimeValue::Bool(!value)
        }
        TypedValueKind::Compare { op, left, right } => {
            let RuntimeValue::Int(lhs) = evaluate_value(*left, graph, cache, predecessors)? else {
                return Err(Diagnostic::runtime_error_at(
                    "InvalidOperandType",
                    "comparison operands must be Int",
                    value.source_span,
                ));
            };
            let RuntimeValue::Int(rhs) = evaluate_value(*right, graph, cache, predecessors)? else {
                return Err(Diagnostic::runtime_error_at(
                    "InvalidOperandType",
                    "comparison operands must be Int",
                    value.source_span,
                ));
            };
            let result = match op {
                rabbit_semantics::compiler::CompareOp::Equal => lhs == rhs,
                rabbit_semantics::compiler::CompareOp::NotEqual => lhs != rhs,
                rabbit_semantics::compiler::CompareOp::Less => lhs < rhs,
                rabbit_semantics::compiler::CompareOp::LessEqual => lhs <= rhs,
                rabbit_semantics::compiler::CompareOp::Greater => lhs > rhs,
                rabbit_semantics::compiler::CompareOp::GreaterEqual => lhs >= rhs,
            };
            RuntimeValue::Bool(result)
        }
        TypedValueKind::Phi { incoming, .. } => {
            let predecessor = predecessors
                .get(&value.defining_block)
                .copied()
                .ok_or_else(|| {
                    Diagnostic::runtime_error(
                        "MissingPhiPredecessor",
                        format!(
                            "phi value {} entered without a predecessor for block {}",
                            id.0, value.defining_block
                        ),
                    )
                })?;
            let selected = incoming
                .iter()
                .find(|(from, _)| *from == predecessor)
                .map(|(_, input)| *input)
                .ok_or_else(|| {
                    Diagnostic::runtime_error(
                        "InvalidPhiEdge",
                        format!(
                            "phi value {} has no input for predecessor block {predecessor}",
                            id.0
                        ),
                    )
                })?;
            evaluate_value(selected, graph, cache, predecessors)?
        }
    };
    cache.insert(id, result);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rabbit_semantics::compiler::{BindingId, BindingMutability, SemanticType, TypedBinding};
    use serde::Deserialize;

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Suite {
        format_version: u32,
        language_version: String,
        cases: Vec<Case>,
    }
    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Case {
        id: String,
        source: String,
        expected: Expected,
    }
    #[derive(Debug, Deserialize)]
    #[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
    enum Expected {
        Success { stdout: Vec<String> },
        Error { phase: String, code: String },
    }

    fn run_conformance_suite(json: &str, expected_version: &str) {
        let schema: serde_json::Value = serde_json::from_str(include_str!(
            "../../../tests/schema/conformance.schema.json"
        ))
        .expect("conformance schema must be valid JSON");
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft202012)
            .compile(&schema)
            .expect("conformance JSON Schema must compile");
        let instance: serde_json::Value =
            serde_json::from_str(json).expect("conformance fixture must be valid JSON");
        if let Err(errors) = validator.validate(&instance) {
            let messages: Vec<String> = errors.map(|error| error.to_string()).collect();
            panic!("conformance fixture violates JSON Schema: {messages:?}");
        }
        let suite: Suite =
            serde_json::from_str(json).expect("schema-valid conformance fixture must deserialize");
        assert_eq!(suite.format_version, 1);
        assert_eq!(suite.language_version, expected_version);
        assert!(
            !suite.language_version.is_empty(),
            "language_version must satisfy the schema"
        );
        assert!(
            !suite.cases.is_empty(),
            "conformance suites must contain at least one case"
        );
        let mut ids = std::collections::HashSet::new();
        for case in suite.cases {
            let mut chars = case.id.chars();
            let valid_id = matches!(chars.next(), Some(first) if first.is_ascii_uppercase())
                && chars.all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '-');
            assert!(
                valid_id,
                "conformance id does not match the schema pattern: {}",
                case.id
            );
            assert!(
                ids.insert(case.id.clone()),
                "duplicate conformance id {}",
                case.id
            );
            if let Expected::Error { phase, code } = &case.expected {
                assert!(
                    matches!(phase.as_str(), "parse" | "type" | "runtime"),
                    "invalid phase for {}",
                    case.id
                );
                assert!(
                    !code.is_empty(),
                    "error code must be non-empty for {}",
                    case.id
                );
            }
            let actual = run(&case.source);
            match (case.expected, actual) {
                (Expected::Success { stdout }, Ok(actual_stdout)) => {
                    assert_eq!(actual_stdout, stdout, "case {}", case.id)
                }
                (Expected::Error { phase, code }, Err(error)) => {
                    assert_eq!(error.phase.as_str(), phase, "phase for {}", case.id);
                    assert_eq!(error.code, code, "code for {}", case.id);
                }
                (expected, actual) => panic!(
                    "case {} mismatch: expected {expected:?}, got {actual:?}",
                    case.id
                ),
            }
        }
    }

    #[test]
    fn evaluates_mutually_dependent_loop_phis_from_a_predecessor_snapshot() {
        use rabbit_semantics::cfg::Terminator;
        use rabbit_semantics::compiler::{
            BlockPosition, SemanticType, TypedBasicBlock, TypedSemanticGraph, TypedValue,
            TypedValueKind, ValueId,
        };
        use std::collections::BTreeMap;

        // The loop header has two mutually dependent phis. The backedge swaps
        // their values. The first visit takes the backedge; the second exits.
        // A correct evaluator must read both old values simultaneously.
        let graph = TypedSemanticGraph {
            function_name: "mutually-dependent-loop-phis".into(),
            source_text: String::new(),
            entry: 0,
            blocks: vec![
                TypedBasicBlock {
                    id: 0,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Jump { target: 1 },
                },
                TypedBasicBlock {
                    id: 1,
                    operations: vec![],
                    branch_condition: Some(ValueId(4)),
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Branch {
                        then_target: 2,
                        else_target: 3,
                    },
                },
                TypedBasicBlock {
                    id: 2,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Jump { target: 1 },
                },
                TypedBasicBlock {
                    id: 3,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Return,
                },
            ],
            values: vec![
                TypedValue {
                    id: ValueId(0),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(0),
                },
                TypedValue {
                    id: ValueId(1),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(1),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(1),
                },
                TypedValue {
                    id: ValueId(2),
                    ty: SemanticType::Int,
                    defining_block: 1,
                    position: BlockPosition::entry(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Phi {
                        binding: None,
                        incoming: vec![(0, ValueId(0)), (2, ValueId(3))],
                    },
                },
                TypedValue {
                    id: ValueId(3),
                    ty: SemanticType::Int,
                    defining_block: 1,
                    position: BlockPosition::entry(1),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Phi {
                        binding: None,
                        incoming: vec![(0, ValueId(1)), (2, ValueId(2))],
                    },
                },
                TypedValue {
                    id: ValueId(4),
                    ty: SemanticType::Bool,
                    defining_block: 1,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Compare {
                        op: rabbit_semantics::compiler::CompareOp::Less,
                        left: ValueId(2),
                        right: ValueId(1),
                    },
                },
            ],
            statements: vec![
                TypedStatement::Output {
                    block: 3,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    value: ValueId(2),
                },
                TypedStatement::Output {
                    block: 3,
                    position: BlockPosition::body(1),
                    source_span: None,
                    source_derived: false,
                    value: ValueId(3),
                },
            ],
            bindings: vec![],
            value_types: BTreeMap::new(),
        };

        graph
            .validate_values()
            .expect("mutually dependent loop phis are valid SSA");
        assert_eq!(evaluate_graph(&graph).unwrap(), vec!["1", "0"]);
    }

    #[test]
    fn mutually_dependent_three_block_loop_phis_end_at_the_execution_limit() {
        use rabbit_semantics::cfg::Terminator;
        use rabbit_semantics::compiler::{
            BlockPosition, SemanticType, TypedBasicBlock, TypedSemanticGraph, TypedValue,
            TypedValueKind, ValueId,
        };
        use std::collections::BTreeMap;

        // Exact three-block loop shape: entry -> header -> latch -> header.
        // The two header phis depend on one another on the backedge. The
        // evaluator must keep iterating to its budget and return a diagnostic,
        // never recurse indefinitely while trying to resolve the phi cycle.
        let graph = TypedSemanticGraph {
            function_name: "three-block-mutually-dependent-phis".into(),
            source_text: String::new(),
            entry: 0,
            blocks: vec![
                TypedBasicBlock {
                    id: 0,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Jump { target: 1 },
                },
                TypedBasicBlock {
                    id: 1,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Jump { target: 2 },
                },
                TypedBasicBlock {
                    id: 2,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Jump { target: 1 },
                },
            ],
            values: vec![
                TypedValue {
                    id: ValueId(0),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(10),
                },
                TypedValue {
                    id: ValueId(1),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(1),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(20),
                },
                TypedValue {
                    id: ValueId(2),
                    ty: SemanticType::Int,
                    defining_block: 1,
                    position: BlockPosition::entry(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Phi {
                        binding: None,
                        incoming: vec![(0, ValueId(0)), (2, ValueId(3))],
                    },
                },
                TypedValue {
                    id: ValueId(3),
                    ty: SemanticType::Int,
                    defining_block: 1,
                    position: BlockPosition::entry(1),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Phi {
                        binding: None,
                        incoming: vec![(0, ValueId(1)), (2, ValueId(2))],
                    },
                },
            ],
            statements: vec![],
            bindings: vec![],
            value_types: BTreeMap::new(),
        };

        graph
            .validate_values()
            .expect("the three-block phi cycle is valid SSA");
        let error = evaluate_graph_with_step_limit(&graph, 8).unwrap_err();
        assert_eq!(error.phase, Phase::Runtime);
        assert_eq!(error.code, "ExecutionStepLimit");
    }

    #[test]
    fn genesis_0_json_conformance_suite() {
        run_conformance_suite(
            include_str!("../../../tests/conformance/genesis-0.json"),
            "genesis-0",
        );
    }

    #[test]
    fn genesis_1_json_conformance_suite() {
        run_conformance_suite(
            include_str!("../../../tests/conformance/genesis-1.json"),
            "genesis-1",
        );
    }

    #[test]
    fn conformance_schema_declares_the_enforced_fixture_contract() {
        let schema: serde_json::Value = serde_json::from_str(include_str!(
            "../../../tests/schema/conformance.schema.json"
        ))
        .expect("conformance schema must be valid JSON");
        assert_eq!(schema["properties"]["format_version"]["const"], 1);
        assert_eq!(schema["properties"]["cases"]["minItems"], 1);
        assert_eq!(
            schema["properties"]["cases"]["items"]["properties"]["id"]["pattern"],
            "^[A-Z][A-Z0-9-]+$",
        );
        assert_eq!(schema["additionalProperties"], false);
    }

    #[test]
    fn evaluates_boolean_not_and_short_circuit_and_or() {
        assert_eq!(
            run("genesis 1; sprout main() { if !false { echo(1); } }").unwrap(),
            vec!["1"]
        );
        assert_eq!(
            run("genesis 1; sprout main() { if true && true { echo(2); } }").unwrap(),
            vec!["2"]
        );
        assert_eq!(
            run("genesis 1; sprout main() { if false || true { echo(3); } }").unwrap(),
            vec!["3"]
        );
    }

    #[test]
    fn short_circuit_skips_division_by_zero_in_both_directions() {
        assert_eq!(run("genesis 1; sprout main() { if false && (1 / 0 == 0) { echo(1); } else { echo(2); } }").unwrap(), vec!["2"]);
        assert_eq!(run("genesis 1; sprout main() { if true || (1 / 0 == 0) { echo(3); } else { echo(4); } }").unwrap(), vec!["3"]);
    }

    #[test]
    fn evaluates_boolean_precedence_and_nested_short_circuit() {
        assert_eq!(run("genesis 1; sprout main() { if true || false && false { echo(5); } else { echo(0); } }").unwrap(), vec!["5"]);
        assert_eq!(
            run("genesis 1; sprout main() { if !(true && false) && (false || true) { echo(6); } }")
                .unwrap(),
            vec!["6"]
        );
    }

    #[test]
    fn rejects_non_boolean_logical_operands() {
        assert_eq!(
            run("genesis 1; sprout main() { if 1 && true { echo(1); } }")
                .unwrap_err()
                .code,
            "TypeMismatch"
        );
        assert_eq!(
            run("genesis 1; sprout main() { if true || 1 { echo(1); } }")
                .unwrap_err()
                .code,
            "TypeMismatch"
        );
        assert_eq!(
            run("genesis 1; sprout main() { if !1 { echo(1); } }")
                .unwrap_err()
                .code,
            "TypeMismatch"
        );
    }

    #[test]
    fn executes_mutable_assignments_as_new_ssa_versions() {
        let source = "genesis 1; sprout main() {
            let mut count: Int = 1;
            seed snapshot: Int = count;
            count = count + 1;
            echo(snapshot);
            echo(count);
        }";
        assert_eq!(run(source).unwrap(), vec!["1", "2"]);
    }

    #[test]
    fn rejects_assignment_to_immutable_unknown_or_wrongly_typed_bindings() {
        let immutable =
            run("genesis 1; sprout main() { seed count: Int = 1; count = 2; }").unwrap_err();
        assert_eq!(immutable.code, "AssignmentToImmutable");
        let unknown = run("genesis 1; sprout main() { missing = 2; }").unwrap_err();
        assert_eq!(unknown.code, "UndefinedName");
        let mismatch =
            run("genesis 1; sprout main() { let mut count: Int = 1; count = true; }").unwrap_err();
        assert_eq!(mismatch.code, "TypeMismatch");
    }

    #[test]
    fn mutable_assignment_rhs_is_evaluated_at_the_assignment_statement() {
        let error =
            run("genesis 1; sprout main() { let mut count: Int = 1; count = 1 / 0; }").unwrap_err();
        assert_eq!(error.phase, Phase::Runtime);
        assert_eq!(error.code, "DivisionByZero");
    }

    #[test]
    fn merges_mutable_versions_across_if_branches() {
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut count: Int = 0;
            if true { count = 10; } else { count = 20; }
            echo(count);
        }")
            .unwrap(),
            vec!["10"]
        );
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut count: Int = 3;
            if false { count = 10; }
            echo(count);
        }")
            .unwrap(),
            vec!["3"]
        );
    }

    #[test]
    fn carries_mutable_ssa_versions_across_range_loop_iterations() {
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut count: Int = 0;
            for i in 0..3 { count = count + 1; }
            echo(count);
        }")
            .unwrap(),
            vec!["3"]
        );
    }

    #[test]
    fn preserves_mutable_values_across_range_loops_without_assignment() {
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut count: Int = 7;
            for i in 0..2 { echo(count); }
            echo(count);
        }")
            .unwrap(),
            vec!["7", "7", "7"]
        );
    }

    #[test]
    fn carries_conditional_mutable_updates_across_range_loop_iterations() {
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut count: Int = 0;
            for i in 0..3 { if i == 1 { count = count + 10; } }
            echo(count);
        }")
            .unwrap(),
            vec!["10"]
        );
    }

    #[test]
    fn rejects_assignment_to_binding_after_its_scope_ends() {
        let error = run("genesis 1; sprout main() {
            if true { let mut local: Int = 1; }
            local = 2;
        }")
        .unwrap_err();
        assert_eq!(error.code, "UndefinedName");
    }

    #[test]
    fn merges_mutable_assignments_inside_range_loop_branches() {
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut count: Int = 0;
            for i in 0..3 {
                if i == 1 { count = count + 10; } else { count = count + 1; }
            }
            echo(count);
        }")
            .unwrap(),
            vec!["12"]
        );
    }

    #[test]
    fn executes_while_with_mutable_loop_carried_values() {
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut count: Int = 0;
            while count < 3 {
                echo(count);
                count = count + 1;
            }
            echo(count);
        }")
            .unwrap(),
            vec!["0", "1", "2", "3"]
        );
    }

    #[test]
    fn while_condition_can_skip_the_body_and_short_circuit() {
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut count: Int = 3;
            while count < 3 { count = count + 1; }
            echo(count);
        }")
            .unwrap(),
            vec!["3"]
        );
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut count: Int = 0;
            while count < 1 { count = count + 1; }
            echo(count);
        }")
            .unwrap(),
            vec!["1"]
        );
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut count: Int = 0;
            while count < 3 && true { count = count + 1; }
            echo(count);
        }")
            .unwrap(),
            vec!["3"]
        );
    }

    #[test]
    fn merges_mutable_values_across_nested_while_branches() {
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut count: Int = 0;
            let mut total: Int = 0;
            while count < 3 {
                if count == 1 { total = total + 10; } else { total = total + 1; }
                count = count + 1;
            }
            echo(total);
        }")
            .unwrap(),
            vec!["12"]
        );
    }

    #[test]
    fn unconditional_loop_never_falls_through_to_following_statements() {
        let source = "genesis 1; sprout main() { loop {} echo(9); }";
        let error = run(source).unwrap_err();
        let start = source.find("loop {}").unwrap();
        assert_eq!(error.phase, Phase::Runtime);
        assert_eq!(error.code, "ExecutionStepLimit");
        assert_eq!(
            error.source_span,
            Some(SourceSpan::new(start, start + "loop {}".len()))
        );
    }

    #[test]
    fn break_outside_loop_diagnostic_retains_statement_span() {
        let source = "genesis 1; sprout main() { break; }";
        let error = run(source).unwrap_err();
        let start = source.find("break;").unwrap();
        assert_eq!(error.code, "BreakOutsideLoop");
        assert_eq!(
            error.source_span,
            Some(SourceSpan::new(start, start + "break;".len()))
        );
    }

    #[test]
    fn rejects_break_and_continue_outside_loops() {
        assert_eq!(
            run("genesis 1; sprout main() { break; }").unwrap_err().code,
            "BreakOutsideLoop"
        );
        assert_eq!(
            run("genesis 1; sprout main() { continue; }")
                .unwrap_err()
                .code,
            "ContinueOutsideLoop"
        );
    }

    #[test]
    fn accepts_single_input_phi_when_loop_has_no_backedge() {
        let for_break = "genesis 1; sprout main() { for i in 0..3 { echo(i); break; } }";
        assert_eq!(run(for_break).unwrap(), vec!["0"]);

        let unconditional_break =
            "genesis 1; sprout main() { let mut x: Int = 0; loop { x = 1; break; } echo(x); }";
        assert_eq!(run(unconditional_break).unwrap(), vec!["1"]);
    }

    #[test]
    fn break_exits_for_while_and_unconditional_loops() {
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut count: Int = 0;
            for i in 0..5 { if i == 3 { break; } count = count + 1; }
            echo(count);
        }")
            .unwrap(),
            vec!["3"]
        );
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut count: Int = 0;
            while true { count = count + 1; if count == 3 { break; } }
            echo(count);
        }")
            .unwrap(),
            vec!["3"]
        );
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut count: Int = 0;
            loop { count = count + 1; if count == 3 { break; } }
            echo(count);
        }")
            .unwrap(),
            vec!["3"]
        );
    }

    #[test]
    fn continue_targets_the_correct_loop_latch_or_header() {
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut total: Int = 0;
            for i in 0..5 { if i == 2 { continue; } total = total + 1; }
            echo(total);
        }")
            .unwrap(),
            vec!["4"]
        );
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut count: Int = 0;
            let mut total: Int = 0;
            while count < 5 {
                count = count + 1;
                if count == 2 { continue; }
                total = total + count;
            }
            echo(total);
        }")
            .unwrap(),
            vec!["13"]
        );
    }

    #[test]
    fn nested_loop_control_targets_only_the_innermost_loop() {
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut total: Int = 0;
            for i in 0..3 {
                for j in 0..3 {
                    if j == 1 { break; }
                    total = total + 1;
                }
                total = total + 10;
            }
            echo(total);
        }")
            .unwrap(),
            vec!["33"]
        );
    }

    #[test]
    fn merges_mutable_values_across_break_and_continue_edges() {
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut total: Int = 0;
            for i in 0..3 {
                if i == 1 { total = total + 10; break; }
                total = total + 1;
            }
            echo(total);
        }")
            .unwrap(),
            vec!["11"]
        );
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut total: Int = 0;
            for i in 0..4 {
                if i == 1 { total = total + 10; continue; }
                total = total + 1;
            }
            echo(total);
        }")
            .unwrap(),
            vec!["13"]
        );
    }

    #[test]
    fn nested_continue_targets_only_the_inner_loop() {
        assert_eq!(
            run("genesis 1; sprout main() {
            let mut total: Int = 0;
            for i in 0..2 {
                for j in 0..3 {
                    if j == 1 { continue; }
                    total = total + 1;
                }
                total = total + 10;
            }
            echo(total);
        }")
            .unwrap(),
            vec!["24"]
        );
    }

    #[test]
    fn handles_if_branches_that_both_transfer_loop_control() {
        assert_eq!(
            run("genesis 1; sprout main() {
            loop {
                if true { break; } else { continue; }
            }
            echo(5);
        }")
            .unwrap(),
            vec!["5"]
        );
    }

    #[test]
    fn rejects_statements_after_unconditional_break_or_continue() {
        let break_error = run("genesis 1; sprout main() { loop { break; echo(1); } }").unwrap_err();
        assert_eq!(break_error.code, "UnreachableStatement");
        let continue_error =
            run("genesis 1; sprout main() { loop { continue; echo(1); } }").unwrap_err();
        assert_eq!(continue_error.code, "UnreachableStatement");
    }

    #[test]
    fn division_truncates_toward_zero() {
        assert_eq!(
            run("sprout main() { echo((0 - 7) / 2); }").unwrap(),
            vec!["-3"]
        );
    }

    #[test]
    fn subtraction_is_left_associative() {
        assert_eq!(
            run("sprout main() { echo(20 - 5 - 3); }").unwrap(),
            vec!["12"]
        );
    }

    #[test]
    fn executes_source_if_and_else_with_strict_boolean_conditions() {
        assert_eq!(
            run("genesis 1; sprout main() { if 2 < 3 { echo(7); } else { echo(9); } }").unwrap(),
            vec!["7"]
        );
        assert_eq!(
            run("genesis 1; sprout main() { if 2 > 3 { echo(7); } else { echo(9); } }").unwrap(),
            vec!["9"]
        );
    }

    #[test]
    fn executes_source_range_loop_and_loop_carried_phi() {
        assert_eq!(
            run("genesis 1; sprout main() { for i in 0..4 { echo(i); } }").unwrap(),
            vec!["0", "1", "2", "3"]
        );
    }

    #[test]
    fn executes_nested_if_inside_range_loop() {
        assert_eq!(run("genesis 1; sprout main() { for i in 0..4 { if i < 2 { echo(i); } else { echo(8); } } }").unwrap(),
            vec!["0", "1", "8", "8"]);
    }

    #[test]
    fn executes_if_using_a_typed_bool_binding() {
        assert_eq!(
            run("genesis 1; sprout main() { seed ready: Bool = true; if ready { echo(5); } }")
                .unwrap(),
            vec!["5"]
        );
    }

    #[test]
    fn empty_and_descending_ranges_execute_zero_iterations() {
        assert_eq!(run("genesis 1; sprout main() { for i in 4..4 { echo(i); } for j in 5..2 { echo(j); } echo(9); }").unwrap(), vec!["9"]);
    }

    #[test]
    fn range_body_scope_is_recreated_and_loop_name_does_not_escape() {
        assert_eq!(run("genesis 1; sprout main() { for i in 0..2 { seed next: Int = i + 1; echo(next); } }").unwrap(), vec!["1", "2"]);
        assert_eq!(
            run("genesis 1; sprout main() { for i in 0..1 { echo(i); } echo(i); }")
                .unwrap_err()
                .code,
            "UndefinedName"
        );
    }

    #[test]
    fn branch_local_bindings_do_not_escape_the_arm() {
        assert_eq!(run("genesis 1; sprout main() { if true { seed local: Int = 4; echo(local); } echo(local); }").unwrap_err().code, "UndefinedName");
    }

    #[test]
    fn supports_all_integer_comparison_operators() {
        let source = "genesis 1; sprout main() {
            if 2 == 2 { echo(1); }
            if 2 != 2 { echo(0); } else { echo(2); }
            if 2 <= 2 { echo(3); }
            if 2 >= 2 { echo(4); }
            if 3 > 2 { echo(5); }
            if 1 < 2 { echo(6); }
        }";
        assert_eq!(run(source).unwrap(), vec!["1", "2", "3", "4", "5", "6"]);
    }

    #[test]
    fn rejects_shadowing_with_duplicate_binding_diagnostics() {
        let cases = [
            // Immutable outer bindings must not be shadowed by a range variable.
            "genesis 1; sprout main() { seed index: Int = 9; for index in 0..2 { echo(index); } }",
            // Mutable outer bindings previously corrupted loop-carried phi metadata.
            "genesis 1; sprout main() { let mut index: Int = 9; for index in 0..2 { echo(index); } }",
            // Nested declarations must be rejected before they overwrite outer binding metadata.
            "genesis 1; sprout main() { let mut value: Int = 1; while value < 2 { seed value: Bool = true; } }",
            "genesis 1; sprout main() { let mut value: Int = 1; if true { seed value: Bool = true; value = 2; } }",
            // Duplicate declarations in the same scope use the same diagnostic.
            "genesis 1; sprout main() { seed value: Int = 1; seed value: Int = 2; }",
        ];
        for source in cases {
            let error = run(source).unwrap_err();
            assert_eq!(error.phase, Phase::Type);
            assert_eq!(
                error.code, "DuplicateBinding",
                "wrong diagnostic for: {source}"
            );
        }
    }

    #[test]
    fn rejects_integer_as_if_condition() {
        let error = run("genesis 1; sprout main() { if 1 { echo(1); } }").unwrap_err();
        assert_eq!(error.code, "TypeMismatch");
    }

    #[test]
    fn outputs_booleans_as_lowercase_ascii_and_mixes_int_output() {
        assert_eq!(run("genesis 1; sprout main() { echo(7); echo(true); echo(8); echo(false); echo(!false); echo(1 < 2); }").unwrap(),
            vec!["7", "true", "8", "false", "true", "true"]);
    }

    #[test]
    fn rejects_non_int_output_in_genesis_zero() {
        let error = run("sprout main() { echo(true); }").unwrap_err();
        assert_eq!(error.phase, Phase::Type);
        assert_eq!(error.code, "UndefinedName");
    }

    #[test]
    fn evaluator_uses_compiler_owned_ssa_graph() {
        let graph = rabbit_semantics::compiler::compile_and_check(
            "sprout main() { seed n: Int = 8 * (3 + 1); echo(n - 2); }",
            &rabbit_semantics::Policy::default(),
        )
        .unwrap();
        assert!(graph.values.len() >= 6);
        assert_eq!(evaluate_graph(&graph).unwrap(), vec!["30"]);
    }

    #[test]
    fn compiler_diagnostics_retain_the_failing_expression_span() {
        let source = "sprout main() { echo(missing); }";
        let diagnostic = run(source).unwrap_err();
        let start = source.find("missing").unwrap();
        assert_eq!(diagnostic.code, "UndefinedName");
        assert_eq!(
            diagnostic.source_span,
            Some(SourceSpan::new(start, start + "missing".len()))
        );
        assert_eq!(diagnostic.byte_offset, Some(start));
    }

    #[test]
    fn type_mismatch_diagnostic_highlights_the_invalid_binary_operand() {
        let source = "genesis 1; sprout main() { echo(1 + true); }";
        let diagnostic = run(source).unwrap_err();
        let start = source.find("true").unwrap();
        assert_eq!(diagnostic.code, "TypeMismatch");
        assert_eq!(
            diagnostic.source_span,
            Some(SourceSpan::new(start, start + "true".len()))
        );
    }

    #[test]
    fn type_mismatch_diagnostic_highlights_invalid_left_logical_operand() {
        let source = "genesis 1; sprout main() { if 1 && true { echo(1); } }";
        let diagnostic = run(source).unwrap_err();
        let start = source.find("if 1").unwrap() + "if ".len();
        assert_eq!(diagnostic.code, "TypeMismatch");
        assert_eq!(
            diagnostic.source_span,
            Some(SourceSpan::new(start, start + 1))
        );
    }

    #[test]
    fn type_mismatch_diagnostic_highlights_invalid_comparison_operand() {
        let source = "genesis 1; sprout main() { if true < 1 { echo(1); } }";
        let diagnostic = run(source).unwrap_err();
        let start = source.find("true").unwrap();
        assert_eq!(diagnostic.code, "TypeMismatch");
        assert_eq!(
            diagnostic.source_span,
            Some(SourceSpan::new(start, start + "true".len()))
        );
    }

    #[test]
    fn undefined_assignment_target_diagnostic_highlights_only_the_identifier() {
        let source = "genesis 1; sprout main() { missing = 2; }";
        let diagnostic = run(source).unwrap_err();
        let start = source.find("missing").unwrap();
        assert_eq!(diagnostic.code, "UndefinedName");
        assert_eq!(
            diagnostic.source_span,
            Some(SourceSpan::new(start, start + "missing".len()))
        );
    }

    #[test]
    fn binding_initializer_type_mismatch_highlights_the_initializer_expression() {
        let source = "genesis 1; sprout main() { seed count: Int = true; }";
        let diagnostic = run(source).unwrap_err();
        let start = source.find("true").unwrap();
        assert_eq!(diagnostic.code, "TypeMismatch");
        assert_eq!(
            diagnostic.source_span,
            Some(SourceSpan::new(start, start + "true".len()))
        );
    }

    #[test]
    fn assignment_type_mismatch_highlights_the_rhs_expression() {
        let source = "genesis 1; sprout main() { let mut count: Int = 1; count = true; }";
        let diagnostic = run(source).unwrap_err();
        let start = source.rfind("true").unwrap();
        assert_eq!(diagnostic.code, "TypeMismatch");
        assert_eq!(
            diagnostic.source_span,
            Some(SourceSpan::new(start, start + "true".len()))
        );
    }

    #[test]
    fn condition_type_mismatch_highlights_the_condition_expression() {
        let source = "genesis 1; sprout main() { if 1 { echo(1); } }";
        let diagnostic = run(source).unwrap_err();
        let start = source.find("if 1").unwrap() + "if ".len();
        assert_eq!(diagnostic.code, "TypeMismatch");
        assert_eq!(
            diagnostic.source_span,
            Some(SourceSpan::new(start, start + 1))
        );
    }

    #[test]
    fn runtime_error_keeps_output_emitted_before_the_failure_observable() {
        let source = "sprout main() { echo(11); echo(1 / 0); echo(22); }";
        let mut emitted = Vec::new();
        let diagnostic = run_with_output(source, |line| emitted.push(line.to_owned())).unwrap_err();

        assert_eq!(emitted, vec!["11"]);
        assert_eq!(diagnostic.phase, Phase::Runtime);
        assert_eq!(diagnostic.code, "DivisionByZero");
    }

    #[test]
    fn runtime_division_by_zero_retains_the_expression_span() {
        let source = "sprout main() { echo(1 / 0); }";
        let diagnostic = run(source).unwrap_err();
        let start = source.find("1 / 0").unwrap();
        assert_eq!(diagnostic.code, "DivisionByZero");
        assert_eq!(
            diagnostic.source_span,
            Some(SourceSpan::new(start, start + "1 / 0".len()))
        );
    }

    #[test]
    fn runtime_overflow_retains_the_expression_span() {
        let expression = "9223372036854775807 + 1";
        let source = format!("sprout main() {{ echo({expression}); }}");
        let diagnostic = run(&source).unwrap_err();
        let start = source.find(expression).unwrap();
        assert_eq!(diagnostic.code, "ArithmeticOverflow");
        assert_eq!(
            diagnostic.source_span,
            Some(SourceSpan::new(start, start + expression.len()))
        );
    }

    #[test]
    fn malformed_arithmetic_right_operand_diagnostic_retains_expression_span() {
        let mut graph = rabbit_semantics::compiler::compile_and_check(
            "genesis 1; sprout main() { echo(1 + 2); }",
            &rabbit_semantics::Policy::default(),
        )
        .unwrap();
        let (right, expression_span) = graph
            .values
            .iter()
            .find_map(|value| match &value.kind {
                TypedValueKind::Binary { right, .. } => Some((*right, value.source_span)),
                _ => None,
            })
            .unwrap();
        let right_value = graph
            .values
            .iter_mut()
            .find(|value| value.id == right)
            .unwrap();
        right_value.ty = SemanticType::Bool;
        right_value.kind = TypedValueKind::Boolean(true);
        let value_id = graph
            .values
            .iter()
            .find(|value| matches!(&value.kind, TypedValueKind::Binary { .. }))
            .unwrap()
            .id;
        let diagnostic =
            evaluate_value(value_id, &graph, &mut HashMap::new(), &HashMap::new()).unwrap_err();
        assert_eq!(diagnostic.code, "InvalidOperandType");
        assert_eq!(diagnostic.source_span, expression_span);
    }

    #[test]
    fn malformed_comparison_right_operand_diagnostic_retains_expression_span() {
        let mut graph = rabbit_semantics::compiler::compile_and_check(
            "genesis 1; sprout main() { echo(1 < 2); }",
            &rabbit_semantics::Policy::default(),
        )
        .unwrap();
        let (right, expression_span) = graph
            .values
            .iter()
            .find_map(|value| match &value.kind {
                TypedValueKind::Compare { right, .. } => Some((*right, value.source_span)),
                _ => None,
            })
            .unwrap();
        let right_value = graph
            .values
            .iter_mut()
            .find(|value| value.id == right)
            .unwrap();
        right_value.ty = SemanticType::Bool;
        right_value.kind = TypedValueKind::Boolean(true);
        let value_id = graph
            .values
            .iter()
            .find(|value| matches!(&value.kind, TypedValueKind::Compare { .. }))
            .unwrap()
            .id;
        let diagnostic =
            evaluate_value(value_id, &graph, &mut HashMap::new(), &HashMap::new()).unwrap_err();
        assert_eq!(diagnostic.code, "InvalidOperandType");
        assert_eq!(diagnostic.source_span, expression_span);
    }

    #[test]
    fn parser_diagnostics_retain_unicode_safe_spans() {
        let source = "sprout main() { echo(1); é }";
        let diagnostic = run(source).unwrap_err();
        let start = source.find("é").unwrap();
        assert_eq!(diagnostic.phase, Phase::Parse);
        assert_eq!(
            diagnostic.source_span,
            Some(SourceSpan::new(start, start + "é".len()))
        );
    }

    #[test]
    fn statement_vector_order_does_not_change_position_order_execution() {
        let mut graph = rabbit_semantics::compiler::compile_and_check(
            "sprout main() { echo(1); echo(2); }",
            &rabbit_semantics::Policy::default(),
        )
        .unwrap();
        graph.statements.reverse();
        assert_eq!(evaluate_graph(&graph).unwrap(), vec!["1", "2"]);
    }

    fn test_value(
        id: u32,
        block: u32,
        kind: TypedValueKind,
    ) -> rabbit_semantics::compiler::TypedValue {
        rabbit_semantics::compiler::TypedValue {
            id: ValueId(id),
            ty: if matches!(
                &kind,
                TypedValueKind::Boolean(_) | TypedValueKind::Compare { .. }
            ) {
                SemanticType::Bool
            } else {
                SemanticType::Int
            },
            defining_block: block,
            position: rabbit_semantics::compiler::BlockPosition::body(0),
            source_span: None,
            source_derived: false,
            kind,
        }
    }

    fn test_block(
        id: u32,
        terminator: rabbit_semantics::cfg::Terminator,
    ) -> rabbit_semantics::compiler::TypedBasicBlock {
        rabbit_semantics::compiler::TypedBasicBlock {
            id,
            operations: vec![],
            branch_condition: None,
            terminator_source_span: None,
            terminator_source_derived: false,
            terminator,
        }
    }

    fn test_branch_block(
        id: u32,
        condition: ValueId,
        then_target: u32,
        else_target: u32,
    ) -> rabbit_semantics::compiler::TypedBasicBlock {
        rabbit_semantics::compiler::TypedBasicBlock {
            id,
            operations: vec![],
            branch_condition: Some(condition),
            terminator_source_span: None,
            terminator_source_derived: false,
            terminator: rabbit_semantics::cfg::Terminator::Branch {
                then_target,
                else_target,
            },
        }
    }

    fn test_graph(
        entry: u32,
        blocks: Vec<rabbit_semantics::compiler::TypedBasicBlock>,
        mut values: Vec<rabbit_semantics::compiler::TypedValue>,
        mut statements: Vec<TypedStatement>,
    ) -> TypedSemanticGraph {
        use rabbit_semantics::compiler::{BlockPosition, PositionPhase};
        let mut next_positions = std::collections::BTreeMap::<(u32, PositionPhase), u32>::new();
        for value in &mut values {
            let phase = if matches!(&value.kind, TypedValueKind::Phi { .. }) {
                PositionPhase::Entry
            } else {
                PositionPhase::Body
            };
            let ordinal = next_positions
                .entry((value.defining_block, phase))
                .or_insert(0);
            value.position = BlockPosition {
                phase,
                ordinal: *ordinal,
            };
            *ordinal += 1;
        }
        for statement in &mut statements {
            let (block, position) = match statement {
                TypedStatement::Binding {
                    block, position, ..
                }
                | TypedStatement::Assignment {
                    block, position, ..
                }
                | TypedStatement::Output {
                    block, position, ..
                } => (*block, position),
            };
            let ordinal = next_positions
                .entry((block, PositionPhase::Body))
                .or_insert(0);
            *position = BlockPosition::body(*ordinal);
            *ordinal += 1;
        }
        TypedSemanticGraph {
            function_name: "cfg_test".into(),
            source_text: String::new(),
            entry,
            blocks,
            values,
            statements,
            bindings: vec![TypedBinding {
                id: BindingId(0),
                name: "result".into(),
                ty: SemanticType::Int,
                mutability: BindingMutability::Immutable,
            }],
            value_types: std::collections::BTreeMap::new(),
        }
    }

    #[test]
    fn executes_diamond_phi_from_the_taken_edge_only() {
        use rabbit_semantics::cfg::Terminator;
        let graph = test_graph(
            0,
            vec![
                test_branch_block(0, ValueId(10), 1, 2),
                test_block(1, Terminator::Jump { target: 3 }),
                test_block(2, Terminator::Jump { target: 3 }),
                test_block(3, Terminator::Return),
            ],
            vec![
                test_value(10, 0, TypedValueKind::Boolean(true)),
                test_value(0, 1, TypedValueKind::Integer(11)),
                test_value(1, 2, TypedValueKind::Integer(0)),
                test_value(2, 2, TypedValueKind::Integer(0)),
                test_value(
                    3,
                    2,
                    TypedValueKind::Binary {
                        op: rabbit_semantics::compiler::BinaryOp::Divide,
                        left: ValueId(1),
                        right: ValueId(2),
                    },
                ),
                test_value(
                    4,
                    3,
                    TypedValueKind::Phi {
                        binding: None,
                        incoming: vec![(1, ValueId(0)), (2, ValueId(3))],
                    },
                ),
            ],
            vec![
                TypedStatement::Output {
                    block: 1,
                    position: rabbit_semantics::compiler::BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    value: ValueId(0),
                },
                TypedStatement::Output {
                    block: 2,
                    position: rabbit_semantics::compiler::BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    value: ValueId(3),
                },
                TypedStatement::Output {
                    block: 3,
                    position: rabbit_semantics::compiler::BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    value: ValueId(4),
                },
            ],
        );
        assert_eq!(evaluate_graph(&graph).unwrap(), vec!["11", "11"]);
    }

    #[test]
    fn executes_nested_branch_phi_using_the_immediate_predecessor() {
        use rabbit_semantics::cfg::Terminator;
        let graph = test_graph(
            0,
            vec![
                test_branch_block(0, ValueId(10), 1, 2),
                test_branch_block(1, ValueId(11), 3, 4),
                test_block(2, Terminator::Jump { target: 5 }),
                test_block(3, Terminator::Jump { target: 5 }),
                test_block(4, Terminator::Jump { target: 5 }),
                test_block(5, Terminator::Return),
            ],
            vec![
                test_value(10, 0, TypedValueKind::Boolean(true)),
                test_value(11, 1, TypedValueKind::Boolean(false)),
                test_value(0, 2, TypedValueKind::Integer(20)),
                test_value(1, 3, TypedValueKind::Integer(30)),
                test_value(2, 4, TypedValueKind::Integer(40)),
                test_value(
                    3,
                    5,
                    TypedValueKind::Phi {
                        binding: None,
                        incoming: vec![(2, ValueId(0)), (3, ValueId(1)), (4, ValueId(2))],
                    },
                ),
            ],
            vec![TypedStatement::Output {
                block: 5,
                position: rabbit_semantics::compiler::BlockPosition::body(0),
                source_span: None,
                source_derived: false,
                value: ValueId(3),
            }],
        );
        assert_eq!(evaluate_graph(&graph).unwrap(), vec!["40"]);
    }

    #[test]
    fn branch_condition_selects_else_edge_when_zero() {
        use rabbit_semantics::cfg::Terminator;
        let graph = test_graph(
            0,
            vec![
                test_branch_block(0, ValueId(10), 1, 2),
                test_block(1, Terminator::Return),
                test_block(2, Terminator::Return),
            ],
            vec![
                test_value(10, 0, TypedValueKind::Boolean(false)),
                test_value(11, 1, TypedValueKind::Integer(11)),
                test_value(12, 2, TypedValueKind::Integer(22)),
            ],
            vec![
                TypedStatement::Output {
                    block: 1,
                    position: rabbit_semantics::compiler::BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    value: ValueId(11),
                },
                TypedStatement::Output {
                    block: 2,
                    position: rabbit_semantics::compiler::BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    value: ValueId(12),
                },
            ],
        );
        assert_eq!(evaluate_graph(&graph).unwrap(), vec!["22"]);
    }

    #[test]
    fn executes_loop_carried_phi_with_fresh_values_on_each_iteration() {
        use rabbit_semantics::cfg::Terminator;
        let mut graph = test_graph(
            0,
            vec![
                test_block(0, Terminator::Jump { target: 1 }),
                test_branch_block(1, ValueId(6), 2, 3),
                test_block(2, Terminator::Jump { target: 1 }),
                test_block(3, Terminator::Return),
            ],
            vec![
                test_value(0, 0, TypedValueKind::Integer(1)),
                test_value(
                    1,
                    1,
                    TypedValueKind::Phi {
                        binding: Some(BindingId(0)),
                        incoming: vec![(0, ValueId(0)), (2, ValueId(3))],
                    },
                ),
                test_value(5, 1, TypedValueKind::Integer(0)),
                test_value(
                    6,
                    1,
                    TypedValueKind::Compare {
                        op: rabbit_semantics::compiler::CompareOp::Greater,
                        left: ValueId(1),
                        right: ValueId(5),
                    },
                ),
                test_value(2, 2, TypedValueKind::Integer(1)),
                test_value(
                    3,
                    2,
                    TypedValueKind::Binary {
                        op: rabbit_semantics::compiler::BinaryOp::Subtract,
                        left: ValueId(1),
                        right: ValueId(2),
                    },
                ),
                test_value(
                    4,
                    3,
                    TypedValueKind::ReadBinding {
                        name: "result".into(),
                        binding: BindingId(0),
                        source: ValueId(1),
                    },
                ),
            ],
            vec![TypedStatement::Output {
                block: 3,
                position: rabbit_semantics::compiler::BlockPosition::body(0),
                source_span: None,
                source_derived: false,
                value: ValueId(4),
            }],
        );
        // Model the binding's initial definition so the Use validator can
        // independently verify that ValueId(1) is its reaching SSA version.
        graph.statements.push(TypedStatement::Binding {
            block: 0,
            position: rabbit_semantics::compiler::BlockPosition::body(1),
            source_span: None,
            source_derived: false,
            name: "result".into(),
            binding: BindingId(0),
            value: ValueId(0),
        });
        // The loop-carried phi is the current SSA version of this mutable
        // binding. Model the backedge update as an assignment so the validator
        // can verify both incoming versions independently.
        graph.bindings[0].mutability = BindingMutability::Mutable;
        graph.statements.push(TypedStatement::Assignment {
            block: 2,
            position: rabbit_semantics::compiler::BlockPosition::body(2),
            source_span: None,
            source_derived: false,
            name: "result".into(),
            binding: BindingId(0),
            value: ValueId(3),
        });
        // Keep the test graph faithful to the IR contract: Use precedes the
        // ReadBinding output and explicitly names its reaching SSA source.
        graph
            .values
            .iter_mut()
            .find(|value| value.id == ValueId(4))
            .unwrap()
            .position = rabbit_semantics::compiler::BlockPosition::body(1);
        if let TypedStatement::Output { position, .. } = &mut graph.statements[0] {
            *position = rabbit_semantics::compiler::BlockPosition::body(2);
        }
        graph.blocks[3]
            .operations
            .push(rabbit_semantics::compiler::TypedOperation {
                id: rabbit_semantics::compiler::SemanticNodeId(0),
                block: 3,
                position: rabbit_semantics::compiler::BlockPosition::body(0),
                source_span: None,
                source_derived: false,
                operation: rabbit_semantics::Instruction::Use {
                    name: "result".into(),
                },
                input_values: vec![ValueId(1)],
                output_value: Some(ValueId(4)),
            });
        assert_eq!(evaluate_graph(&graph).unwrap(), vec!["0"]);
    }

    #[test]
    fn generated_nested_loop_programs_match_independent_reference_model() {
        // A fixed-seed generator keeps failures reproducible without adding a
        // runtime or test dependency. Each case exercises loop-carried values,
        // nested CFGs, and both sides of branch merges.
        let mut state = 0x6d2b_79f5_u32;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        };

        for case_index in 0..128 {
            let outer_start = (next() % 3) as i64;
            let outer_end = outer_start + 1 + (next() % 4) as i64;
            let inner_start = (next() % 3) as i64;
            let inner_end = inner_start + 1 + (next() % 4) as i64;
            let outer_threshold = outer_start + (next() % (outer_end - outer_start) as u32) as i64;
            let inner_threshold = inner_start + (next() % (inner_end - inner_start) as u32) as i64;
            let initial = (next() % 31) as i64;
            let multiplier = 1 + (next() % 5) as i64;
            let offset = (next() % 7) as i64;
            let outer_bonus = 1 + (next() % 9) as i64;
            let outer_penalty = 1 + (next() % 9) as i64;
            let inner_bonus = 1 + (next() % 9) as i64;
            let inner_penalty = 1 + (next() % 9) as i64;

            let source = format!(
                "genesis 1; sprout main() {{
                    let mut total: Int = {initial};
                    for i in {outer_start}..{outer_end} {{
                        for j in {inner_start}..{inner_end} {{
                            total = total + (i * {multiplier} + j + {offset});
                            if i < {outer_threshold} {{
                                total = total + {outer_bonus};
                            }} else {{
                                total = total - {outer_penalty};
                            }}
                            if j > {inner_threshold} {{
                                total = total + {inner_bonus};
                            }} else {{
                                total = total - {inner_penalty};
                            }}
                        }}
                    }}
                    echo(total);
                }}"
            );

            // This model deliberately does not use the compiler graph or
            // evaluator. It executes the generated structured program directly.
            let mut expected = initial;
            for i in outer_start..outer_end {
                for j in inner_start..inner_end {
                    expected += i * multiplier + j + offset;
                    if i < outer_threshold {
                        expected += outer_bonus;
                    } else {
                        expected -= outer_penalty;
                    }
                    if j > inner_threshold {
                        expected += inner_bonus;
                    } else {
                        expected -= inner_penalty;
                    }
                }
            }

            let graph = rabbit_semantics::compiler::compile_and_check(
                &source,
                &rabbit_semantics::Policy::default(),
            )
            .unwrap_or_else(|error| {
                panic!("generated case {case_index} failed compilation: {error:?}")
            });
            graph.validate_values().unwrap_or_else(|error| {
                panic!("generated case {case_index} produced invalid SSA/phi graph: {error:?}")
            });
            assert!(
                graph
                    .values
                    .iter()
                    .any(|value| matches!(&value.kind, TypedValueKind::Phi { .. })),
                "generated case {case_index} did not exercise a phi node"
            );

            let actual = evaluate_graph(&graph).unwrap_or_else(|error| {
                panic!("generated case {case_index} failed evaluation: {error:?}")
            });
            assert_eq!(
                actual,
                vec![expected.to_string()],
                "generated case {case_index} diverged from the independent model; source:\n{source}"
            );
        }
    }

    #[test]
    fn nested_undefined_name_diagnostic_highlights_the_identifier_only() {
        let source = "genesis 1; sprout main() { echo((1 + missing) * 2); }";
        let diagnostic = run(source).unwrap_err();
        let start = source.find("missing").unwrap();
        assert_eq!(diagnostic.code, "UndefinedName");
        assert_eq!(
            diagnostic.source_span,
            Some(SourceSpan::new(start, start + "missing".len()))
        );
    }

    #[test]
    fn nested_type_mismatch_diagnostic_highlights_the_invalid_leaf_expression() {
        let source = "genesis 1; sprout main() { echo(1 + (2 * true)); }";
        let diagnostic = run(source).unwrap_err();
        let start = source.find("true").unwrap();
        assert_eq!(diagnostic.code, "TypeMismatch");
        assert_eq!(
            diagnostic.source_span,
            Some(SourceSpan::new(start, start + "true".len()))
        );
    }

    #[test]
    fn assignment_type_mismatch_diagnostic_highlights_the_invalid_value() {
        let source = "genesis 1; sprout main() { let mut count: Int = 1; count = true; }";
        let diagnostic = run(source).unwrap_err();
        let start = source.find("true").unwrap();
        assert_eq!(diagnostic.code, "TypeMismatch");
        assert_eq!(
            diagnostic.source_span,
            Some(SourceSpan::new(start, start + "true".len()))
        );
    }

    #[test]
    fn immutable_assignment_diagnostic_highlights_the_target_identifier() {
        let source = "genesis 1; sprout main() { seed count: Int = 1; count = 2; }";
        let diagnostic = run(source).unwrap_err();
        let start = source.rfind("count").unwrap();
        assert_eq!(diagnostic.code, "AssignmentToImmutable");
        assert_eq!(
            diagnostic.source_span,
            Some(SourceSpan::new(start, start + "count".len()))
        );
    }

    #[test]
    fn unicode_parse_diagnostic_maps_byte_span_to_utf16_range() {
        use rabbit_syntax::source_map::{SourceMap, SourcePosition};

        let source = "sprout main() { echo(1); }\n😀";
        let diagnostic = run(source).unwrap_err();
        let span = diagnostic
            .source_span
            .expect("parse diagnostic should retain its span");
        let map = SourceMap::new(source);

        assert_eq!(diagnostic.code, "ParseError");
        assert_eq!(span.end_byte - span.start_byte, "😀".len());
        assert_eq!(
            map.range(span),
            (
                SourcePosition {
                    line: 1,
                    character: 0
                },
                SourcePosition {
                    line: 1,
                    character: 2
                },
            )
        );
    }

    #[test]
    fn parser_diagnostics_preserve_unexpected_token_and_eof_spans() {
        let cases = [
            ("genesis 1; sprout main() { echo((1 + 2); }", Some(";")),
            ("genesis 1; sprout main() { if true { echo(1); }", None),
            (
                "sprout main() { seed value: Int = 9223372036854775808; }",
                Some("9223372036854775808"),
            ),
        ];

        for (source, marker) in cases {
            let diagnostic = run(source).expect_err("malformed source must produce a diagnostic");
            assert_eq!(diagnostic.code, "ParseError");
            let expected = marker.map_or(SourceSpan::new(source.len(), source.len()), |token| {
                let start = source.rfind(token).unwrap();
                SourceSpan::new(start, start + token.len())
            });
            assert_eq!(
                diagnostic.source_span,
                Some(expected),
                "wrong propagated span for: {source}"
            );
        }
    }
}
