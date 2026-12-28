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
    let mut no_branch_decisions = |_block: u32, _visit: usize| None;
    evaluate_graph_with_branch_decisions(graph, &mut no_branch_decisions)
}

/// Execute a typed CFG. The branch callback is an internal execution-driver seam:
/// Genesis source currently has no branch syntax, so only synthetic IR tests use it.
/// A future conditional terminator will supply the decision from its typed condition.
fn evaluate_graph_with_branch_decisions(
    graph: &TypedSemanticGraph,
    decide_branch: &mut impl FnMut(u32, usize) -> Option<bool>,
) -> Result<Vec<String>, Diagnostic> {
    graph.validate_values().map_err(|error| {
        Diagnostic::type_error("InvalidTypedGraph", format!("typed value graph is invalid: {error:?}"))
    })?;

    const MAX_BLOCK_STEPS: usize = 1_000_000;
    let blocks: HashMap<u32, _> = graph.blocks.iter().map(|block| (block.id, block)).collect();
    let mut cache = HashMap::<ValueId, i64>::new();
    let mut predecessors = HashMap::<u32, u32>::new();
    let mut branch_visits = HashMap::<u32, usize>::new();
    let mut output = Vec::new();
    let mut current = graph.entry;

    for _ in 0..MAX_BLOCK_STEPS {
        let block = blocks.get(&current).ok_or_else(|| {
            Diagnostic::runtime_error("InvalidControlFlow", format!("block {current} does not exist"))
        })?;

        // A block can execute repeatedly in a loop. Its SSA definitions therefore
        // need fresh dynamic values on every visit; definitions in other blocks remain.
        for value in graph.values.iter().filter(|value| value.defining_block == current) {
            cache.remove(&value.id);
        }
        // Phi nodes are evaluated at block entry, after recording the actual edge.
        // evaluate_value follows exactly one incoming edge and never evaluates siblings.
        for value in graph.values.iter().filter(|value| {
            value.defining_block == current && matches!(&value.kind, TypedValueKind::Phi { .. })
        }) {
            evaluate_value(value.id, graph, &mut cache, &predecessors)?;
        }

        // The current graph representation associates each statement with the block
        // that defines its value. This is sufficient for the present IR tests and the
        // single-block Genesis 0 compiler; future lowering should store statement blocks.
        for statement in &graph.statements {
            let value_id = match statement {
                TypedStatement::Binding { value, .. } | TypedStatement::Output { value } => *value,
            };
            let Some(value) = graph.values.iter().find(|value| value.id == value_id) else {
                return Err(Diagnostic::runtime_error(
                    "InvalidValueReference", format!("statement references missing SSA value {}", value_id.0),
                ));
            };
            if value.defining_block != current {
                continue;
            }
            match statement {
                TypedStatement::Binding { .. } => {
                    evaluate_value(value_id, graph, &mut cache, &predecessors)?;
                }
                TypedStatement::Output { .. } => {
                    output.push(evaluate_value(value_id, graph, &mut cache, &predecessors)?.to_string());
                }
            }
        }

        match &block.terminator {
            rabbit_semantics::cfg::Terminator::Return => return Ok(output),
            rabbit_semantics::cfg::Terminator::Jump { target } => {
                prepare_phi_edge(*target, current, graph, &mut cache, &mut predecessors)?;
                current = *target;
            }
            rabbit_semantics::cfg::Terminator::Branch { then_target, else_target } => {
                let visit = branch_visits.entry(current).or_insert(0);
                let visit_index = *visit;
                *visit += 1;
                let Some(take_then) = decide_branch(current, visit_index) else {
                    return Err(Diagnostic::runtime_error(
                        "MissingBranchDecision",
                        format!("no branch decision supplied for block {current} visit {visit_index}"),
                    ));
                };
                let target = if take_then { *then_target } else { *else_target };
                prepare_phi_edge(target, current, graph, &mut cache, &mut predecessors)?;
                current = target;
            }
        }
    }

    Err(Diagnostic::runtime_error(
        "ExecutionStepLimit",
        format!("execution exceeded the {MAX_BLOCK_STEPS}-block safety limit"),
    ))
}

/// Materialize only the phi operands selected by the edge being traversed.
/// This happens before entering the successor, while predecessor-defined values
/// (including loop-carried expressions) still belong to the current iteration.
fn prepare_phi_edge(
    target: u32,
    predecessor: u32,
    graph: &TypedSemanticGraph,
    cache: &mut HashMap<ValueId, i64>,
    predecessors: &mut HashMap<u32, u32>,
) -> Result<(), Diagnostic> {
    predecessors.insert(target, predecessor);
    let selected_inputs: Vec<(ValueId, ValueId)> = graph.values.iter()
        .filter(|value| value.defining_block == target)
        .filter_map(|value| match &value.kind {
            TypedValueKind::Phi { incoming } => Some((value.id, incoming.iter()
                .find(|(from, _)| *from == predecessor)
                .map(|(_, input)| *input))),
            _ => None,
        })
        .map(|(phi, input)| input.map(|input| (phi, input)).ok_or_else(|| {
            Diagnostic::runtime_error(
                "InvalidPhiEdge",
                format!("phi value {} has no input for predecessor block {predecessor}", phi.0),
            )
        }))
        .collect::<Result<_, _>>()?;

    for (_phi, input) in selected_inputs {
        evaluate_value(input, graph, cache, predecessors)?;
    }
    Ok(())
}

fn evaluate_value(
    id: ValueId,
    graph: &TypedSemanticGraph,
    cache: &mut HashMap<ValueId, i64>,
    predecessors: &HashMap<u32, u32>,
) -> Result<i64, Diagnostic> {
    let value = graph.values.iter().find(|value| value.id == id).ok_or_else(|| {
        Diagnostic::runtime_error("InvalidValueReference", format!("SSA value {} is missing", id.0))
    })?;
    if let Some(cached) = cache.get(&id) {
        return Ok(*cached);
    }
    if value.ty != SemanticType::Int {
        return Err(Diagnostic::runtime_error("UnsupportedType", "the Genesis evaluator supports Int only"));
    }
    let result = match &value.kind {
        TypedValueKind::Integer(number) => *number,
        TypedValueKind::ReadBinding { source, .. } => evaluate_value(*source, graph, cache, predecessors)?,
        TypedValueKind::Binary { op, left, right } => {
            let lhs = evaluate_value(*left, graph, cache, predecessors)?;
            let rhs = evaluate_value(*right, graph, cache, predecessors)?;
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
        TypedValueKind::Phi { incoming } => {
            let predecessor = predecessors.get(&value.defining_block).copied().ok_or_else(|| {
                Diagnostic::runtime_error(
                    "MissingPhiPredecessor",
                    format!("phi value {} entered without a predecessor for block {}", id.0, value.defining_block),
                )
            })?;
            let selected = incoming.iter().find(|(from, _)| *from == predecessor).map(|(_, input)| *input)
                .ok_or_else(|| Diagnostic::runtime_error(
                    "InvalidPhiEdge",
                    format!("phi value {} has no input for predecessor block {predecessor}", id.0),
                ))?;
            evaluate_value(selected, graph, cache, predecessors)?
        }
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

    fn test_value(id: u32, block: u32, kind: TypedValueKind) -> rabbit_semantics::compiler::TypedValue {
        rabbit_semantics::compiler::TypedValue {
            id: ValueId(id), ty: SemanticType::Int, defining_block: block, kind,
        }
    }

    fn test_block(id: u32, terminator: rabbit_semantics::cfg::Terminator) -> rabbit_semantics::compiler::TypedBasicBlock {
        rabbit_semantics::compiler::TypedBasicBlock { id, operations: vec![], terminator }
    }

    fn test_graph(
        entry: u32,
        blocks: Vec<rabbit_semantics::compiler::TypedBasicBlock>,
        values: Vec<rabbit_semantics::compiler::TypedValue>,
        statements: Vec<TypedStatement>,
    ) -> TypedSemanticGraph {
        TypedSemanticGraph {
            function_name: "cfg_test".into(), entry, blocks, values, statements,
            value_types: std::collections::BTreeMap::new(),
        }
    }

    #[test]
    fn executes_diamond_phi_from_the_taken_edge_only() {
        use rabbit_semantics::cfg::Terminator;
        let graph = test_graph(0, vec![
            test_block(0, Terminator::Branch { then_target: 1, else_target: 2 }),
            test_block(1, Terminator::Jump { target: 3 }),
            test_block(2, Terminator::Jump { target: 3 }),
            test_block(3, Terminator::Return),
        ], vec![
            test_value(0, 1, TypedValueKind::Integer(11)),
            test_value(1, 2, TypedValueKind::Integer(0)),
            test_value(2, 2, TypedValueKind::Integer(0)),
            test_value(3, 2, TypedValueKind::Binary {
                op: rabbit_semantics::compiler::BinaryOp::Divide, left: ValueId(1), right: ValueId(2),
            }),
            test_value(4, 3, TypedValueKind::Phi { incoming: vec![(1, ValueId(0)), (2, ValueId(3))] }),
        ], vec![TypedStatement::Output { value: ValueId(4) }]);
        let mut take_left = |block, _visit| (block == 0).then_some(true);
        assert_eq!(evaluate_graph_with_branch_decisions(&graph, &mut take_left).unwrap(), vec!["11"]);
        let mut take_right = |_block, _visit| Some(false);
        assert_eq!(
            evaluate_graph_with_branch_decisions(&graph, &mut take_right).unwrap_err().code,
            "DivisionByZero",
        );
    }

    #[test]
    fn executes_nested_branch_phi_using_the_immediate_predecessor() {
        use rabbit_semantics::cfg::Terminator;
        let graph = test_graph(0, vec![
            test_block(0, Terminator::Branch { then_target: 1, else_target: 2 }),
            test_block(1, Terminator::Branch { then_target: 3, else_target: 4 }),
            test_block(2, Terminator::Jump { target: 5 }),
            test_block(3, Terminator::Jump { target: 5 }),
            test_block(4, Terminator::Jump { target: 5 }),
            test_block(5, Terminator::Return),
        ], vec![
            test_value(0, 2, TypedValueKind::Integer(20)),
            test_value(1, 3, TypedValueKind::Integer(30)),
            test_value(2, 4, TypedValueKind::Integer(40)),
            test_value(3, 5, TypedValueKind::Phi {
                incoming: vec![(2, ValueId(0)), (3, ValueId(1)), (4, ValueId(2))],
            }),
        ], vec![TypedStatement::Output { value: ValueId(3) }]);
        let mut choose_nested_else = |block, _visit| match block {
            0 => Some(true),
            1 => Some(false),
            _ => None,
        };
        assert_eq!(
            evaluate_graph_with_branch_decisions(&graph, &mut choose_nested_else).unwrap(),
            vec!["40"],
        );
        let mut choose_outer_else = |block, _visit| (block == 0).then_some(false);
        assert_eq!(
            evaluate_graph_with_branch_decisions(&graph, &mut choose_outer_else).unwrap(),
            vec!["20"],
        );
    }

    #[test]
    fn executes_loop_carried_phi_with_fresh_values_on_each_iteration() {
        use rabbit_semantics::cfg::Terminator;
        let graph = test_graph(0, vec![
            test_block(0, Terminator::Jump { target: 1 }),
            test_block(1, Terminator::Branch { then_target: 2, else_target: 3 }),
            test_block(2, Terminator::Jump { target: 1 }),
            test_block(3, Terminator::Return),
        ], vec![
            test_value(0, 0, TypedValueKind::Integer(0)),
            test_value(1, 1, TypedValueKind::Phi { incoming: vec![(0, ValueId(0)), (2, ValueId(3))] }),
            test_value(2, 2, TypedValueKind::Integer(1)),
            test_value(3, 2, TypedValueKind::Binary {
                op: rabbit_semantics::compiler::BinaryOp::Add, left: ValueId(1), right: ValueId(2),
            }),
            test_value(4, 3, TypedValueKind::ReadBinding { name: "result".into(), source: ValueId(1) }),
        ], vec![TypedStatement::Output { value: ValueId(4) }]);
        let mut continue_twice = |block, visit| (block == 1).then_some(visit < 2);
        assert_eq!(
            evaluate_graph_with_branch_decisions(&graph, &mut continue_twice).unwrap(),
            vec!["2"],
        );
    }

    #[test]
    fn rejects_branch_execution_without_a_decision() {
        use rabbit_semantics::cfg::Terminator;
        let graph = test_graph(0, vec![
            test_block(0, Terminator::Branch { then_target: 1, else_target: 2 }),
            test_block(1, Terminator::Return),
            test_block(2, Terminator::Return),
        ], vec![], vec![]);
        let mut no_decision = |_block, _visit| None;
        assert_eq!(
            evaluate_graph_with_branch_decisions(&graph, &mut no_decision).unwrap_err().code,
            "MissingBranchDecision",
        );
    }

}
