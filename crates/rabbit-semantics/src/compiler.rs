//! Compiler-owned typed semantic graph for the existing Genesis source subset.
//!
//! The source grammar is intentionally unchanged. Lowering creates explicit SSA
//! value identities and typed definitions; CFG analysis consumes the same graph.

use std::collections::{BTreeMap, BTreeSet};

use rabbit_syntax::{parse, Expr, ParseError, Program as ParsedProgram, Statement};
pub use rabbit_syntax::BinaryOp;

use crate::cfg::{BasicBlock, ControlFlowDiagnostic, ControlFlowGraph, Terminator};
use crate::dataflow::check_dataflow;
use crate::dominance::{DominanceError, DominanceInfo};
use crate::{Instruction, Policy, ValueKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SemanticNodeId(pub u32);

/// An SSA value identity. IDs are unique within one TypedSemanticGraph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ValueId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemanticType { Int }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedValueKind {
    Integer(i64),
    ReadBinding { name: String, source: ValueId },
    Binary { op: BinaryOp, left: ValueId, right: ValueId },
    /// Explicit control-flow merge. Each predecessor contributes exactly one value.
    Phi { incoming: Vec<(u32, ValueId)> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedValue {
    pub id: ValueId,
    pub ty: SemanticType,
    pub defining_block: u32,
    pub kind: TypedValueKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedStatement {
    Binding { block: u32, name: String, value: ValueId },
    Output { block: u32, value: ValueId },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedOperation {
    pub id: SemanticNodeId,
    pub operation: Instruction,
    pub input_values: Vec<ValueId>,
    pub output_value: Option<ValueId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedBasicBlock {
    pub id: u32,
    pub operations: Vec<TypedOperation>,
    /// Typed integer predicate required for Branch: zero selects else; nonzero selects then.
    pub branch_condition: Option<ValueId>,
    pub terminator: Terminator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedSemanticGraph {
    pub function_name: String,
    pub entry: u32,
    pub blocks: Vec<TypedBasicBlock>,
    pub values: Vec<TypedValue>,
    pub statements: Vec<TypedStatement>,
    pub value_types: BTreeMap<String, SemanticType>,
}

impl TypedSemanticGraph {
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

    /// Validate graph structure, SSA definition/use dominance, operand types, and edge-specific phi inputs.
    pub fn validate_values(&self) -> Result<(), ValueGraphError> {
        let mut definitions = BTreeMap::new();
        for (index, value) in self.values.iter().enumerate() {
            if definitions.insert(value.id, index).is_some() {
                return Err(ValueGraphError::DuplicateValue(value.id));
            }
        }
        let dominance = DominanceInfo::compute(&self.control_flow_graph())
            .map_err(ValueGraphError::InvalidControlFlow)?;
        for value in &self.values {
            if !self.blocks.iter().any(|block| block.id == value.defining_block) {
                return Err(ValueGraphError::UnknownBlock { value: value.id, block: value.defining_block });
            }
        }
        let check_use = |user: ValueId, operand: ValueId, use_block: u32, use_index: usize|
            -> Result<(), ValueGraphError> {
            let Some(definition_index) = definitions.get(&operand).copied() else {
                return Err(ValueGraphError::UnknownValue { value: user, operand });
            };
            let definition = &self.values[definition_index];
            let available = if definition.defining_block == use_block {
                definition_index < use_index
            } else {
                dominance.dominates(definition.defining_block, use_block)
            };
            if !available {
                return Err(ValueGraphError::NonDominatingValue { value: user, operand });
            }
            Ok(())
        };

        for (index, value) in self.values.iter().enumerate() {
            if !dominance.is_reachable(value.defining_block)
                && matches!(&value.kind, TypedValueKind::Phi { .. }) {
                return Err(ValueGraphError::InvalidUnreachablePhi(value.id));
            }
            match &value.kind {
                TypedValueKind::Integer(_) => {}
                TypedValueKind::ReadBinding { source, .. } => {
                    check_use(value.id, *source, value.defining_block, index)?;
                    if self.values[definitions[source]].ty != value.ty {
                        return Err(ValueGraphError::TypeMismatch { value: value.id, operand: *source });
                    }
                }
                TypedValueKind::Binary { left, right, .. } => {
                    for operand in [*left, *right] {
                        check_use(value.id, operand, value.defining_block, index)?;
                        if self.values[definitions[&operand]].ty != value.ty {
                            return Err(ValueGraphError::TypeMismatch { value: value.id, operand });
                        }
                    }
                }
                TypedValueKind::Phi { incoming } => {
                    let expected = dominance.predecessors(value.defining_block);
                    let mut incoming_blocks = BTreeSet::new();
                    for (predecessor, operand) in incoming {
                        if !incoming_blocks.insert(*predecessor) {
                            return Err(ValueGraphError::DuplicatePhiPredecessor {
                                value: value.id, predecessor: *predecessor,
                            });
                        }
                        if !expected.contains(predecessor) {
                            return Err(ValueGraphError::InvalidPhiPredecessor {
                                value: value.id, predecessor: *predecessor,
                            });
                        }
                        let Some(definition_index) = definitions.get(operand).copied() else {
                            return Err(ValueGraphError::UnknownValue { value: value.id, operand: *operand });
                        };
                        let definition_block = self.values[definition_index].defining_block;
                        if !dominance.dominates(definition_block, *predecessor) {
                            return Err(ValueGraphError::PhiInputNotDefinedInPredecessor {
                                value: value.id, input: *operand, predecessor: *predecessor,
                            });
                        }
                        if self.values[definition_index].ty != value.ty {
                            return Err(ValueGraphError::TypeMismatch { value: value.id, operand: *operand });
                        }
                    }
                    if incoming_blocks != expected {
                        return Err(ValueGraphError::IncompletePhi { value: value.id });
                    }
                    if incoming.len() < 2 {
                        return Err(ValueGraphError::PhiNeedsMultipleInputs(value.id));
                    }
                }
            }
        }

        for statement in &self.statements {
            let (block, value) = match statement {
                TypedStatement::Binding { block, value, .. } | TypedStatement::Output { block, value } => (*block, *value),
            };
            if !self.blocks.iter().any(|candidate| candidate.id == block) {
                return Err(ValueGraphError::UnknownStatementBlock { value, block });
            }
            let Some(definition_index) = definitions.get(&value).copied() else {
                return Err(ValueGraphError::UnknownStatementValue(value));
            };
            let definition = &self.values[definition_index];
            if definition.defining_block != block && !dominance.dominates(definition.defining_block, block) {
                return Err(ValueGraphError::StatementValueNotAvailable { value, block });
            }
        }
        for block in &self.blocks {
            match (&block.terminator, block.branch_condition) {
                (Terminator::Branch { .. }, Some(condition)) => {
                    let Some(index) = definitions.get(&condition).copied() else {
                        return Err(ValueGraphError::UnknownBranchCondition { block: block.id, condition });
                    };
                    let value = &self.values[index];
                    if value.ty != SemanticType::Int || value.defining_block != block.id && !dominance.dominates(value.defining_block, block.id) {
                        return Err(ValueGraphError::InvalidBranchCondition { block: block.id, condition });
                    }
                }
                (Terminator::Branch { .. }, None) => return Err(ValueGraphError::MissingBranchCondition(block.id)),
                (_, Some(condition)) => return Err(ValueGraphError::UnexpectedBranchCondition { block: block.id, condition }),
                (_, None) => {}
            }
        }
        for block in &self.blocks {
            for operation in &block.operations {
                for value in &operation.input_values {
                    let Some(definition_index) = definitions.get(value).copied() else {
                        return Err(ValueGraphError::UnknownOperationValue {
                            operation: operation.id, value: *value,
                        });
                    };
                    if !dominance.dominates(self.values[definition_index].defining_block, block.id) {
                        return Err(ValueGraphError::NonDominatingOperationInput {
                            operation: operation.id, value: *value,
                        });
                    }
                }
                if let Some(output) = operation.output_value {
                    let Some(definition_index) = definitions.get(&output).copied() else {
                        return Err(ValueGraphError::UnknownOperationValue {
                            operation: operation.id, value: output,
                        });
                    };
                    if self.values[definition_index].defining_block != block.id {
                        return Err(ValueGraphError::OperationOutputBlockMismatch {
                            operation: operation.id, value: output,
                        });
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueGraphError {
    DuplicateValue(ValueId),
    UnknownValue { value: ValueId, operand: ValueId },
    NonDominatingValue { value: ValueId, operand: ValueId },
    TypeMismatch { value: ValueId, operand: ValueId },
    PhiNeedsMultipleInputs(ValueId),
    DuplicatePhiPredecessor { value: ValueId, predecessor: u32 },
    UnknownBlock { value: ValueId, block: u32 },
    InvalidPhiPredecessor { value: ValueId, predecessor: u32 },
    IncompletePhi { value: ValueId },
    PhiInputNotDefinedInPredecessor { value: ValueId, input: ValueId, predecessor: u32 },
    UnknownStatementValue(ValueId),
    UnknownStatementBlock { value: ValueId, block: u32 },
    StatementValueNotAvailable { value: ValueId, block: u32 },
    MissingBranchCondition(u32),
    UnexpectedBranchCondition { block: u32, condition: ValueId },
    UnknownBranchCondition { block: u32, condition: ValueId },
    InvalidBranchCondition { block: u32, condition: ValueId },
    UnknownOperationValue { operation: SemanticNodeId, value: ValueId },
    OperationOutputBlockMismatch { operation: SemanticNodeId, value: ValueId },
    NonDominatingOperationInput { operation: SemanticNodeId, value: ValueId },
    InvalidControlFlow(DominanceError),
    InvalidUnreachablePhi(ValueId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileError {
    Parse(ParseError),
    UndefinedName(String),
    TypeMismatch { expected: SemanticType, actual: SemanticType },
}

struct Compiler {
    next_node: u32,
    next_value: u32,
    value_types: BTreeMap<String, SemanticType>,
    binding_values: BTreeMap<String, ValueId>,
    operations: Vec<TypedOperation>,
    values: Vec<TypedValue>,
    statements: Vec<TypedStatement>,
}

impl Compiler {
    fn emit(&mut self, operation: Instruction, inputs: Vec<ValueId>, output: Option<ValueId>) {
        let id = SemanticNodeId(self.next_node);
        self.next_node += 1;
        self.operations.push(TypedOperation { id, operation, input_values: inputs, output_value: output });
    }

    fn define_value(&mut self, ty: SemanticType, kind: TypedValueKind) -> ValueId {
        let id = ValueId(self.next_value);
        self.next_value += 1;
        self.values.push(TypedValue { id, ty, defining_block: 0, kind });
        id
    }

    fn expression(&mut self, expression: &Expr) -> Result<ValueId, CompileError> {
        match expression {
            Expr::Integer(value) => Ok(self.define_value(SemanticType::Int, TypedValueKind::Integer(*value))),
            Expr::Name(name) => {
                let ty = self.value_types.get(name).copied()
                    .ok_or_else(|| CompileError::UndefinedName(name.clone()))?;
                let source = self.binding_values.get(name).copied()
                    .ok_or_else(|| CompileError::UndefinedName(name.clone()))?;
                let id = self.define_value(ty, TypedValueKind::ReadBinding { name: name.clone(), source });
                self.emit(Instruction::Use { name: name.clone() }, Vec::new(), Some(id));
                Ok(id)
            }
            Expr::Binary { op, left, right } => {
                let left_id = self.expression(left)?;
                let right_id = self.expression(right)?;
                let ty = self.values.iter().find(|v| v.id == left_id).expect("defined value").ty;
                let right_ty = self.values.iter().find(|v| v.id == right_id).expect("defined value").ty;
                if ty != SemanticType::Int || right_ty != SemanticType::Int {
                    return Err(CompileError::TypeMismatch { expected: SemanticType::Int, actual: right_ty });
                }
                Ok(self.define_value(SemanticType::Int, TypedValueKind::Binary {
                    op: *op, left: left_id, right: right_id,
                }))
            }
        }
    }
}

/// Compile the existing RABBIT source grammar into a typed SSA graph.
pub fn compile_source(source: &str) -> Result<TypedSemanticGraph, CompileError> {
    let parsed = parse(source).map_err(CompileError::Parse)?;
    lower_parsed(&parsed)
}

fn lower_parsed(program: &ParsedProgram) -> Result<TypedSemanticGraph, CompileError> {
    let mut compiler = Compiler {
        next_node: 0, next_value: 0, value_types: BTreeMap::new(),
        binding_values: BTreeMap::new(), operations: Vec::new(), values: Vec::new(), statements: Vec::new(),
    };

    compiler.emit(Instruction::EnterScope { name: program.name.clone() }, Vec::new(), None);

    for statement in &program.statements {
        match statement {
            Statement::Binding { name, value } => {
                let value_id = compiler.expression(value)?;
                let ty = compiler.values.iter().find(|v| v.id == value_id).expect("defined value").ty;
                compiler.emit(Instruction::Declare {
                    name: name.clone(), kind: ValueKind::Copy, region: None,
                }, vec![value_id], None);
                compiler.value_types.insert(name.clone(), ty);
                compiler.binding_values.insert(name.clone(), value_id);
                compiler.statements.push(TypedStatement::Binding { block: 0, name: name.clone(), value: value_id });
            }
            Statement::Output(value) => {
                let value_id = compiler.expression(value)?;
                compiler.statements.push(TypedStatement::Output { block: 0, value: value_id });
            }
        }
    }

    compiler.emit(Instruction::ExitScope { name: program.name.clone() }, Vec::new(), None);

    let graph = TypedSemanticGraph {
        function_name: program.name.clone(), entry: 0,
        blocks: vec![TypedBasicBlock { id: 0, operations: compiler.operations, branch_condition: None, terminator: Terminator::Return }],
        values: compiler.values, statements: compiler.statements, value_types: compiler.value_types,
    };
    graph.validate_values().expect("compiler must emit a valid typed value graph");
    Ok(graph)
}

/// Compile and check the typed graph; the checker consumes its CFG projection.
pub fn compile_and_check(
    source: &str, policy: &Policy,
) -> Result<TypedSemanticGraph, CompileCheckError> {
    let graph = compile_source(source).map_err(CompileCheckError::Compile)?;
    graph.validate_values().map_err(CompileCheckError::ValueGraph)?;
    check_dataflow(&graph.control_flow_graph(), policy).map_err(CompileCheckError::Semantic)?;
    Ok(graph)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileCheckError {
    Compile(CompileError),
    ValueGraph(ValueGraphError),
    Semantic(ControlFlowDiagnostic),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_unique_typed_ssa_values_for_expressions() {
        let graph = compile_and_check(
            "sprout main() { seed count: Int = 6 * (7 + 1); echo(count); }",
            &Policy::default(),
        ).unwrap();
        assert_eq!(graph.function_name, "main");
        assert_eq!(graph.value_types.get("count"), Some(&SemanticType::Int));
        assert!(matches!(&graph.blocks[0].operations.first().unwrap().operation,
            Instruction::EnterScope { name } if name == "main"));
        assert!(matches!(&graph.blocks[0].operations.last().unwrap().operation,
            Instruction::ExitScope { name } if name == "main"));
        assert_eq!(graph.values.len(), 6);
        assert_eq!(graph.values.iter().map(|v| v.id).collect::<BTreeSet<_>>().len(), graph.values.len());
        assert!(graph.values.iter().any(|v| matches!(&v.kind, TypedValueKind::ReadBinding { source, .. } if *source != v.id)));
        assert!(graph.validate_values().is_ok());
    }

    #[test]
    fn rejects_undefined_names_during_typed_lowering() {
        let error = compile_and_check("sprout main() { echo(missing); }", &Policy::default()).unwrap_err();
        assert!(matches!(error, CompileCheckError::Compile(CompileError::UndefinedName(_))));
    }

    fn phi_test_blocks() -> Vec<TypedBasicBlock> {
        vec![
            TypedBasicBlock { id: 0, operations: vec![], branch_condition: Some(ValueId(100)),
                terminator: Terminator::Branch { then_target: 1, else_target: 2 } },
            TypedBasicBlock { id: 1, operations: vec![], branch_condition: None, terminator: Terminator::Jump { target: 3 } },
            TypedBasicBlock { id: 2, operations: vec![], branch_condition: None, terminator: Terminator::Jump { target: 3 } },
            TypedBasicBlock { id: 3, operations: vec![], branch_condition: None, terminator: Terminator::Return },
        ]
    }

    #[test]
    fn validates_explicit_phi_merge_nodes_before_their_incoming_definitions() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(), entry: 0, blocks: phi_test_blocks(),
            values: vec![
                TypedValue { id: ValueId(100), ty: SemanticType::Int, defining_block: 0, kind: TypedValueKind::Integer(1) },
                TypedValue { id: ValueId(2), ty: SemanticType::Int, defining_block: 3,
                    kind: TypedValueKind::Phi { incoming: vec![(1, ValueId(0)), (2, ValueId(1))] } },
                TypedValue { id: ValueId(0), ty: SemanticType::Int, defining_block: 1, kind: TypedValueKind::Integer(1) },
                TypedValue { id: ValueId(1), ty: SemanticType::Int, defining_block: 2, kind: TypedValueKind::Integer(2) },
            ],
            statements: vec![], value_types: BTreeMap::new(),
        };
        assert_eq!(graph.validate_values(), Ok(()));
    }

    #[test]
    fn rejects_phi_with_duplicate_predecessor() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(), entry: 0, blocks: phi_test_blocks(),
            values: vec![
                TypedValue { id: ValueId(100), ty: SemanticType::Int, defining_block: 0, kind: TypedValueKind::Integer(1) },
                TypedValue { id: ValueId(0), ty: SemanticType::Int, defining_block: 1, kind: TypedValueKind::Integer(1) },
                TypedValue { id: ValueId(1), ty: SemanticType::Int, defining_block: 2, kind: TypedValueKind::Integer(2) },
                TypedValue { id: ValueId(2), ty: SemanticType::Int, defining_block: 3,
                    kind: TypedValueKind::Phi { incoming: vec![(1, ValueId(0)), (1, ValueId(1))] } },
            ],
            statements: vec![], value_types: BTreeMap::new(),
        };
        assert!(matches!(graph.validate_values(), Err(ValueGraphError::DuplicatePhiPredecessor { .. })));
    }

    #[test]
    fn rejects_phi_missing_a_predecessor_input() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(), entry: 0, blocks: phi_test_blocks(),
            values: vec![
                TypedValue { id: ValueId(100), ty: SemanticType::Int, defining_block: 0, kind: TypedValueKind::Integer(1) },
                TypedValue { id: ValueId(0), ty: SemanticType::Int, defining_block: 1, kind: TypedValueKind::Integer(1) },
                TypedValue { id: ValueId(1), ty: SemanticType::Int, defining_block: 3,
                    kind: TypedValueKind::Phi { incoming: vec![(1, ValueId(0))] } },
            ],
            statements: vec![], value_types: BTreeMap::new(),
        };
        assert!(matches!(graph.validate_values(), Err(ValueGraphError::IncompletePhi { .. })));
    }

    #[test]
    fn accepts_phi_inputs_from_a_common_dominator_on_each_incoming_edge() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(), entry: 0, blocks: phi_test_blocks(),
            values: vec![
                TypedValue { id: ValueId(100), ty: SemanticType::Int, defining_block: 0, kind: TypedValueKind::Integer(1) },
                TypedValue { id: ValueId(0), ty: SemanticType::Int, defining_block: 0,
                    kind: TypedValueKind::Integer(41) },
                TypedValue { id: ValueId(1), ty: SemanticType::Int, defining_block: 3,
                    kind: TypedValueKind::Phi { incoming: vec![(1, ValueId(0)), (2, ValueId(0))] } },
            ],
            statements: vec![], value_types: BTreeMap::new(),
        };
        assert_eq!(graph.validate_values(), Ok(()));
    }

    #[test]
    fn accepts_ordinary_use_from_a_dominating_block() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(), entry: 0,
            blocks: vec![
                TypedBasicBlock { id: 0, operations: vec![], branch_condition: Some(ValueId(100)),
                    terminator: Terminator::Branch { then_target: 1, else_target: 2 } },
                TypedBasicBlock { id: 1, operations: vec![], branch_condition: None, terminator: Terminator::Jump { target: 3 } },
                TypedBasicBlock { id: 2, operations: vec![], branch_condition: None, terminator: Terminator::Jump { target: 3 } },
                TypedBasicBlock { id: 3, operations: vec![], branch_condition: None, terminator: Terminator::Return },
            ],
            values: vec![
                TypedValue { id: ValueId(100), ty: SemanticType::Int, defining_block: 0, kind: TypedValueKind::Integer(1) },
                TypedValue { id: ValueId(0), ty: SemanticType::Int, defining_block: 0,
                    kind: TypedValueKind::Integer(7) },
                TypedValue { id: ValueId(1), ty: SemanticType::Int, defining_block: 1,
                    kind: TypedValueKind::Binary { op: BinaryOp::Add, left: ValueId(0), right: ValueId(0) } },
            ],
            statements: vec![], value_types: BTreeMap::new(),
        };
        assert_eq!(graph.validate_values(), Ok(()));
    }

    #[test]
    fn rejects_value_from_one_branch_used_in_the_other_branch() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(), entry: 0,
            blocks: vec![
                TypedBasicBlock { id: 0, operations: vec![], branch_condition: Some(ValueId(100)),
                    terminator: Terminator::Branch { then_target: 1, else_target: 2 } },
                TypedBasicBlock { id: 1, operations: vec![], branch_condition: None, terminator: Terminator::Jump { target: 3 } },
                TypedBasicBlock { id: 2, operations: vec![], branch_condition: None, terminator: Terminator::Jump { target: 3 } },
                TypedBasicBlock { id: 3, operations: vec![], branch_condition: None, terminator: Terminator::Return },
            ],
            values: vec![
                TypedValue { id: ValueId(100), ty: SemanticType::Int, defining_block: 0, kind: TypedValueKind::Integer(1) },
                TypedValue { id: ValueId(0), ty: SemanticType::Int, defining_block: 1,
                    kind: TypedValueKind::Integer(7) },
                TypedValue { id: ValueId(1), ty: SemanticType::Int, defining_block: 2,
                    kind: TypedValueKind::Binary { op: BinaryOp::Add, left: ValueId(0), right: ValueId(0) } },
            ],
            statements: vec![], value_types: BTreeMap::new(),
        };
        assert!(matches!(graph.validate_values(),
            Err(ValueGraphError::NonDominatingValue { value: ValueId(1), operand: ValueId(0) })));
    }

    #[test]
    fn rejects_malformed_cfg_before_value_validation() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(), entry: 0,
            blocks: vec![TypedBasicBlock { id: 0, operations: vec![], branch_condition: None,
                terminator: Terminator::Jump { target: 99 } }],
            values: vec![], statements: vec![], value_types: BTreeMap::new(),
        };
        assert!(matches!(graph.validate_values(),
            Err(ValueGraphError::InvalidControlFlow(DominanceError::MissingTarget { from: 0, target: 99 }))));
    }


    #[test]
    fn rejects_branch_without_typed_condition() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(), entry: 0,
            blocks: vec![
                TypedBasicBlock { id: 0, operations: vec![], branch_condition: None,
                    terminator: Terminator::Branch { then_target: 1, else_target: 2 } },
                TypedBasicBlock { id: 1, operations: vec![], branch_condition: None, terminator: Terminator::Return },
                TypedBasicBlock { id: 2, operations: vec![], branch_condition: None, terminator: Terminator::Return },
            ],
            values: vec![], statements: vec![], value_types: BTreeMap::new(),
        };
        assert_eq!(graph.validate_values(), Err(ValueGraphError::MissingBranchCondition(0)));
    }

    #[test]
    fn rejects_statement_assigned_to_unknown_block() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(), entry: 0,
            blocks: vec![TypedBasicBlock { id: 0, operations: vec![], branch_condition: None,
                terminator: Terminator::Return }],
            values: vec![TypedValue {
                id: ValueId(0), ty: SemanticType::Int, defining_block: 0,
                kind: TypedValueKind::Integer(7),
            }],
            statements: vec![TypedStatement::Output { block: 99, value: ValueId(0) }],
            value_types: BTreeMap::new(),
        };
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::UnknownStatementBlock { value: ValueId(0), block: 99 }),
        );
    }

    #[test]
    fn preserves_parser_errors() {
        let error = compile_and_check("sprout main() { seed x: Int = 1 }", &Policy::default()).unwrap_err();
        assert!(matches!(error, CompileCheckError::Compile(CompileError::Parse(_))));
    }
}
