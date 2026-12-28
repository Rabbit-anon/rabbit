//! Compiler-owned typed semantic graph for the currently supported Genesis source.
//!
//! The parser AST is lowered once into typed nodes. Semantic analysis consumes
//! this graph (through its CFG projection); it does not re-parse or independently
//! reinterpret source text. This module intentionally preserves the existing grammar.

use std::collections::BTreeMap;

use rabbit_syntax::{parse, Expr, ParseError, Program as ParsedProgram, Statement};

use crate::cfg::{BasicBlock, ControlFlowGraph, Terminator};
use crate::{Instruction, Policy, ValueKind};
use crate::dataflow::check_dataflow;
use crate::cfg::ControlFlowDiagnostic;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SemanticNodeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemanticType {
    Int,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedOperation {
    pub id: SemanticNodeId,
    pub operation: Instruction,
    /// Type of the expression/result represented by this operation, if any.
    pub result_type: Option<SemanticType>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedBasicBlock {
    pub id: u32,
    pub operations: Vec<TypedOperation>,
    pub terminator: Terminator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedSemanticGraph {
    pub function_name: String,
    pub entry: u32,
    pub blocks: Vec<TypedBasicBlock>,
    pub value_types: BTreeMap<String, SemanticType>,
}

impl TypedSemanticGraph {
    /// Project typed operations into the checker CFG without changing node order.
    pub fn control_flow_graph(&self) -> ControlFlowGraph {
        ControlFlowGraph {
            entry: self.entry,
            blocks: self.blocks.iter().map(|block| BasicBlock {
                id: block.id,
                instructions: block.operations.iter().map(|node| node.operation.clone()).collect(),
                terminator: block.terminator.clone(),
            }).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileError {
    Parse(ParseError),
    UndefinedName(String),
    TypeMismatch { expected: SemanticType, actual: SemanticType },
}

struct Compiler {
    next_node: u32,
    value_types: BTreeMap<String, SemanticType>,
    operations: Vec<TypedOperation>,
}

impl Compiler {
    fn emit(&mut self, operation: Instruction, result_type: Option<SemanticType>) {
        let id = SemanticNodeId(self.next_node);
        self.next_node += 1;
        self.operations.push(TypedOperation { id, operation, result_type });
    }

    fn expression(&mut self, expression: &Expr) -> Result<SemanticType, CompileError> {
        match expression {
            Expr::Integer(_) => Ok(SemanticType::Int),
            Expr::Name(name) => {
                let ty = self.value_types.get(name).copied()
                    .ok_or_else(|| CompileError::UndefinedName(name.clone()))?;
                self.emit(Instruction::Use { name: name.clone() }, Some(ty));
                Ok(ty)
            }
            Expr::Binary { left, right, .. } => {
                let left_type = self.expression(left)?;
                let right_type = self.expression(right)?;
                if left_type != SemanticType::Int || right_type != SemanticType::Int {
                    return Err(CompileError::TypeMismatch { expected: SemanticType::Int, actual: right_type });
                }
                Ok(SemanticType::Int)
            }
        }
    }
}

/// Compile the existing RABBIT source grammar into a compiler-owned typed graph.
pub fn compile_source(source: &str) -> Result<TypedSemanticGraph, CompileError> {
    let parsed = parse(source).map_err(CompileError::Parse)?;
    lower_parsed(&parsed)
}

fn lower_parsed(program: &ParsedProgram) -> Result<TypedSemanticGraph, CompileError> {
    let mut compiler = Compiler {
        next_node: 0,
        value_types: BTreeMap::new(),
        operations: Vec::new(),
    };

    for statement in &program.statements {
        match statement {
            Statement::Binding { name, value } => {
                let ty = compiler.expression(value)?;
                compiler.value_types.insert(name.clone(), ty);
                compiler.emit(Instruction::Declare {
                    name: name.clone(), kind: ValueKind::Copy, region: None,
                }, Some(ty));
            }
            Statement::Output(value) => {
                compiler.expression(value)?;
            }
        }
    }

    Ok(TypedSemanticGraph {
        function_name: program.name.clone(),
        entry: 0,
        blocks: vec![TypedBasicBlock {
            id: 0,
            operations: compiler.operations,
            terminator: Terminator::Return,
        }],
        value_types: compiler.value_types,
    })
}

/// The compiler's semantic entry point. The typed graph is the single input
/// to CFG dataflow; the source string is not reinterpreted by the checker.
pub fn compile_and_check(
    source: &str, policy: &Policy,
) -> Result<TypedSemanticGraph, CompileCheckError> {
    let graph = compile_source(source).map_err(CompileCheckError::Compile)?;
    check_dataflow(&graph.control_flow_graph(), policy).map_err(CompileCheckError::Semantic)?;
    Ok(graph)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileCheckError {
    Compile(CompileError),
    Semantic(ControlFlowDiagnostic),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_typed_graph_and_checks_it() {
        let graph = compile_and_check(
            "sprout main() { seed count: Int = 6 * (7 + 1); echo(count); }",
            &Policy::default(),
        ).unwrap();
        assert_eq!(graph.function_name, "main");
        assert_eq!(graph.value_types.get("count"), Some(&SemanticType::Int));
        assert!(graph.blocks[0].operations.iter().any(|n| n.result_type == Some(SemanticType::Int)));
    }

    #[test]
    fn rejects_undefined_names_during_typed_lowering() {
        let error = compile_and_check(
            "sprout main() { echo(missing); }", &Policy::default(),
        ).unwrap_err();
        assert!(matches!(error, CompileCheckError::Compile(CompileError::UndefinedName(_))));
    }

    #[test]
    fn preserves_parser_errors() {
        let error = compile_and_check(
            "sprout main() { seed x: Int = 1 }", &Policy::default(),
        ).unwrap_err();
        assert!(matches!(error, CompileCheckError::Compile(CompileError::Parse(_))));
    }
}
