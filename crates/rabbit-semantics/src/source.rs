//! Adapter from the currently supported RABBIT source AST into semantic IR.
//!
//! This deliberately lowers only the existing Genesis integer subset. The
//! resulting one-block CFG is checked by the same CFG and semantic pipeline
//! used for compiler-produced graphs. New control-flow syntax is not added here.

use rabbit_syntax::{parse, Expr, ParseError, Program as SourceProgram, Statement};

use crate::cfg::{check_control_flow, BasicBlock, ControlFlowDiagnostic, ControlFlowGraph, Terminator};
use crate::{Instruction, Policy, ValueKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceCheckError {
    Parse(ParseError),
    Semantic(ControlFlowDiagnostic),
}

/// Parse and semantically check a RABBIT Genesis source program.
///
/// The current grammar has no branches or loops, so source programs lower to
/// one basic block. When control-flow syntax is specified, its typed AST
/// lowering must produce the corresponding multi-block CFG instead.
pub fn check_source(source: &str, policy: &Policy) -> Result<(), SourceCheckError> {
    let parsed = parse(source).map_err(SourceCheckError::Parse)?;
    let graph = lower_source(&parsed);
    check_control_flow(&graph, policy).map_err(SourceCheckError::Semantic)
}

/// Lower the supported source AST into the semantic checker's CFG representation.
pub fn lower_source(program: &SourceProgram) -> ControlFlowGraph {
    let mut instructions = Vec::new();
    for statement in &program.statements {
        match statement {
            Statement::Binding { name, value } => {
                lower_expression(value, &mut instructions);
                instructions.push(Instruction::Declare {
                    name: name.clone(),
                    kind: ValueKind::Copy,
                    region: None,
                });
            }
            Statement::Output(value) => lower_expression(value, &mut instructions),
        }
    }

    ControlFlowGraph {
        entry: 0,
        blocks: vec![BasicBlock {
            id: 0,
            instructions,
            terminator: Terminator::Return,
        }],
    }
}

fn lower_expression(expression: &Expr, instructions: &mut Vec<Instruction>) {
    match expression {
        Expr::Integer(_) => {}
        Expr::Name(name) => instructions.push(Instruction::Use { name: name.clone() }),
        Expr::Binary { left, right, .. } => {
            lower_expression(left, instructions);
            lower_expression(right, instructions);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_supported_source_and_runs_semantic_checker() {
        let source = "sprout main() { seed count: Int = 6 * (7 + 1); echo(count); }";
        assert_eq!(check_source(source, &Policy::default()), Ok(()));
    }

    #[test]
    fn rejects_use_before_definition_in_source() {
        let source = "sprout main() { echo(missing); }";
        let error = check_source(source, &Policy::default()).unwrap_err();
        match error {
            SourceCheckError::Semantic(diagnostic) => assert_eq!(diagnostic.code, "UndefinedName"),
            other => panic!("expected semantic diagnostic, got {other:?}"),
        }
    }

    #[test]
    fn rejects_duplicate_source_binding() {
        let source = "sprout main() { seed x: Int = 1; seed x: Int = 2; }";
        let error = check_source(source, &Policy::default()).unwrap_err();
        match error {
            SourceCheckError::Semantic(diagnostic) => assert_eq!(diagnostic.code, "DuplicateBinding"),
            other => panic!("expected semantic diagnostic, got {other:?}"),
        }
    }

    #[test]
    fn preserves_parser_errors_as_parse_failures() {
        let error = check_source("sprout main() { seed x: Int = 1 }", &Policy::default()).unwrap_err();
        assert!(matches!(error, SourceCheckError::Parse(_)));
    }
}
