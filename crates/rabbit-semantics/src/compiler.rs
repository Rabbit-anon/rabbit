//! Compiler-owned typed semantic graph for the Genesis source subset.
//!
//! Source lowering constructs explicit CFG blocks, typed SSA values, and loop-carried phis.

use std::collections::{BTreeMap, BTreeSet};

use rabbit_syntax::{parse, Expr, LogicalOp, ParseError, Program as ParsedProgram, Statement, TypeName};
pub use rabbit_syntax::{BinaryOp, CompareOp, LogicalOp};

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
pub enum SemanticType { Int, Bool }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedValueKind {
    Integer(i64),
    Boolean(bool),
    Compare { op: CompareOp, left: ValueId, right: ValueId },
    Not { operand: ValueId },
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
    /// A statically checked Bool condition required for Branch.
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
                TypedValueKind::Integer(_) | TypedValueKind::Boolean(_) => {}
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
                TypedValueKind::Not { operand } => {
                    check_use(value.id, *operand, value.defining_block, index)?;
                    if self.values[definitions[operand]].ty != SemanticType::Bool || value.ty != SemanticType::Bool {
                        return Err(ValueGraphError::TypeMismatch { value: value.id, operand: *operand });
                    }
                }
                TypedValueKind::Compare { left, right, .. } => {
                    for operand in [*left, *right] {
                        check_use(value.id, operand, value.defining_block, index)?;
                        if self.values[definitions[&operand]].ty != SemanticType::Int {
                            return Err(ValueGraphError::TypeMismatch { value: value.id, operand });
                        }
                    }
                    if value.ty != SemanticType::Bool {
                        return Err(ValueGraphError::InvalidComparisonType(value.id));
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
                    if value.ty != SemanticType::Bool || value.defining_block != block.id && !dominance.dominates(value.defining_block, block.id) {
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
    InvalidComparisonType(ValueId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileError {
    Parse(ParseError),
    UndefinedName(String),
    InvalidGraph(ValueGraphError),
    TypeMismatch { expected: SemanticType, actual: SemanticType },
}

struct Compiler {
    next_node: u32,
    next_value: u32,
    next_block: u32,
    next_scope: u32,
    current_block: u32,
    value_types: BTreeMap<String, SemanticType>,
    binding_values: BTreeMap<String, ValueId>,
    blocks: Vec<TypedBasicBlock>,
    values: Vec<TypedValue>,
    statements: Vec<TypedStatement>,
}

impl Compiler {
    fn emit(&mut self, operation: Instruction, inputs: Vec<ValueId>, output: Option<ValueId>) {
        let id = SemanticNodeId(self.next_node);
        self.next_node += 1;
        let block = self.blocks.iter_mut().find(|block| block.id == self.current_block).expect("current block exists");
        block.operations.push(TypedOperation { id, operation, input_values: inputs, output_value: output });
    }

    fn define_value(&mut self, ty: SemanticType, kind: TypedValueKind) -> ValueId {
        let id = ValueId(self.next_value);
        self.next_value += 1;
        self.values.push(TypedValue { id, ty, defining_block: self.current_block, kind });
        id
    }

    fn define_phi(&mut self, ty: SemanticType, incoming: Vec<(u32, ValueId)>) -> ValueId {
        self.define_value(ty, TypedValueKind::Phi { incoming })
    }

    fn new_block(&mut self) -> u32 {
        let id = self.next_block;
        self.next_block += 1;
        self.blocks.push(TypedBasicBlock { id, operations: Vec::new(), branch_condition: None, terminator: Terminator::Return });
        id
    }

    fn switch_to(&mut self, block: u32) { self.current_block = block; }

    fn terminate(&mut self, terminator: Terminator, condition: Option<ValueId>) {
        let block = self.blocks.iter_mut().find(|block| block.id == self.current_block).expect("current block exists");
        block.terminator = terminator;
        block.branch_condition = condition;
    }

    fn type_of(&self, id: ValueId) -> SemanticType {
        self.values.iter().find(|value| value.id == id).expect("defined value").ty
    }

    fn expression(&mut self, expression: &Expr) -> Result<ValueId, CompileError> {
        match expression {
            Expr::Integer(value) => Ok(self.define_value(SemanticType::Int, TypedValueKind::Integer(*value))),
            Expr::Boolean(value) => Ok(self.define_value(SemanticType::Bool, TypedValueKind::Boolean(*value))),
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
                let left_ty = self.type_of(left_id);
                let right_ty = self.type_of(right_id);
                if left_ty != SemanticType::Int {
                    return Err(CompileError::TypeMismatch { expected: SemanticType::Int, actual: left_ty });
                }
                if right_ty != SemanticType::Int {
                    return Err(CompileError::TypeMismatch { expected: SemanticType::Int, actual: right_ty });
                }
                Ok(self.define_value(SemanticType::Int, TypedValueKind::Binary {
                    op: *op, left: left_id, right: right_id,
                }))
            }
            Expr::Not(operand) => {
                let operand_id = self.expression(operand)?;
                let actual = self.type_of(operand_id);
                if actual != SemanticType::Bool {
                    return Err(CompileError::TypeMismatch { expected: SemanticType::Bool, actual });
                }
                Ok(self.define_value(SemanticType::Bool, TypedValueKind::Not { operand: operand_id }))
            }
            Expr::Logical { op, left, right } => {
                let left_id = self.expression(left)?;
                let left_ty = self.type_of(left_id);
                if left_ty != SemanticType::Bool {
                    return Err(CompileError::TypeMismatch { expected: SemanticType::Bool, actual: left_ty });
                }
                let rhs_block = self.new_block();
                let short_block = self.new_block();
                let join_block = self.new_block();
                let (then_target, else_target) = match op {
                    LogicalOp::And => (rhs_block, short_block),
                    LogicalOp::Or => (short_block, rhs_block),
                };
                self.terminate(Terminator::Branch { then_target, else_target }, Some(left_id));

                self.switch_to(short_block);
                let short_value = self.define_value(SemanticType::Bool,
                    TypedValueKind::Boolean(matches!(op, LogicalOp::Or)));
                let short_predecessor = self.current_block;
                self.terminate(Terminator::Jump { target: join_block }, None);

                self.switch_to(rhs_block);
                let right_id = self.expression(right)?;
                let right_ty = self.type_of(right_id);
                if right_ty != SemanticType::Bool {
                    return Err(CompileError::TypeMismatch { expected: SemanticType::Bool, actual: right_ty });
                }
                let right_predecessor = self.current_block;
                self.terminate(Terminator::Jump { target: join_block }, None);

                self.switch_to(join_block);
                let incoming = match op {
                    LogicalOp::And => vec![(short_predecessor, short_value), (right_predecessor, right_id)],
                    LogicalOp::Or => vec![(short_predecessor, short_value), (right_predecessor, right_id)],
                };
                Ok(self.define_phi(SemanticType::Bool, incoming))
            }
            Expr::Compare { op, left, right } => {
                let left_id = self.expression(left)?;
                let right_id = self.expression(right)?;
                for ty in [self.type_of(left_id), self.type_of(right_id)] {
                    if ty != SemanticType::Int {
                        return Err(CompileError::TypeMismatch { expected: SemanticType::Int, actual: ty });
                    }
                }
                Ok(self.define_value(SemanticType::Bool, TypedValueKind::Compare {
                    op: *op, left: left_id, right: right_id,
                }))
            }
        }
    }

    fn compile_statements(&mut self, statements: &[Statement]) -> Result<(), CompileError> {
        for statement in statements {
            match statement {
                Statement::Binding { name, ty, value } => {
                    let value_id = self.expression(value)?;
                    let actual = self.type_of(value_id);
                    let expected = match ty { TypeName::Int => SemanticType::Int, TypeName::Bool => SemanticType::Bool };
                    if actual != expected {
                        return Err(CompileError::TypeMismatch { expected, actual });
                    }
                    self.emit(Instruction::Declare { name: name.clone(), kind: ValueKind::Copy, region: None },
                        vec![value_id], None);
                    self.value_types.insert(name.clone(), actual);
                    self.binding_values.insert(name.clone(), value_id);
                    self.statements.push(TypedStatement::Binding { block: self.current_block, name: name.clone(), value: value_id });
                }
                Statement::Output(value) => {
                    let value_id = self.expression(value)?;
                    let actual = self.type_of(value_id);
                    if actual != SemanticType::Int {
                        return Err(CompileError::TypeMismatch { expected: SemanticType::Int, actual });
                    }
                    self.statements.push(TypedStatement::Output { block: self.current_block, value: value_id });
                }
                Statement::If { condition, then_body, else_body } => {
                    let condition_id = self.expression(condition)?;
                    let actual = self.type_of(condition_id);
                    if actual != SemanticType::Bool {
                        return Err(CompileError::TypeMismatch { expected: SemanticType::Bool, actual });
                    }
                    let then_block = self.new_block();
                    let else_block = self.new_block();
                    let join_block = self.new_block();
                    self.terminate(Terminator::Branch { then_target: then_block, else_target: else_block }, Some(condition_id));

                    let outer_types = self.value_types.clone();
                    let outer_bindings = self.binding_values.clone();
                    self.switch_to(then_block);
                    self.compile_scoped_body(then_body, "if.then")?;
                    self.terminate(Terminator::Jump { target: join_block }, None);

                    self.value_types = outer_types.clone();
                    self.binding_values = outer_bindings.clone();
                    self.switch_to(else_block);
                    self.compile_scoped_body(else_body, "if.else")?;
                    self.terminate(Terminator::Jump { target: join_block }, None);

                    self.value_types = outer_types;
                    self.binding_values = outer_bindings;
                    self.switch_to(join_block);
                }
                Statement::ForRange { name, start, end, body } => {
                    let start_id = self.expression(start)?;
                    let end_id = self.expression(end)?;
                    for ty in [self.type_of(start_id), self.type_of(end_id)] {
                        if ty != SemanticType::Int {
                            return Err(CompileError::TypeMismatch { expected: SemanticType::Int, actual: ty });
                        }
                    }

                    let preheader = self.current_block;
                    let loop_scope = self.next_scope;
                    self.next_scope += 1;
                    self.emit(Instruction::EnterScope { name: format!("for.{name}.{loop_scope}") }, Vec::new(), None);
                    self.emit(Instruction::Declare { name: name.clone(), kind: ValueKind::Copy, region: None },
                        vec![start_id], None);

                    let header = self.new_block();
                    let body_block = self.new_block();
                    let latch = self.new_block();
                    let exit = self.new_block();
                    self.terminate(Terminator::Jump { target: header }, None);

                    self.switch_to(header);
                    let index_id = self.define_phi(SemanticType::Int, vec![(preheader, start_id)]);
                    let condition_id = self.define_value(SemanticType::Bool, TypedValueKind::Compare {
                        op: CompareOp::Less, left: index_id, right: end_id,
                    });
                    self.terminate(Terminator::Branch { then_target: body_block, else_target: exit }, Some(condition_id));

                    let outer_types = self.value_types.clone();
                    let outer_bindings = self.binding_values.clone();
                    self.value_types.insert(name.clone(), SemanticType::Int);
                    self.binding_values.insert(name.clone(), index_id);
                    self.statements.push(TypedStatement::Binding { block: header, name: name.clone(), value: index_id });

                    self.switch_to(body_block);
                    self.compile_scoped_body(body, &format!("for.body.{name}.{loop_scope}"))?;
                    self.terminate(Terminator::Jump { target: latch }, None);

                    self.switch_to(latch);
                    let one = self.define_value(SemanticType::Int, TypedValueKind::Integer(1));
                    let next = self.define_value(SemanticType::Int, TypedValueKind::Binary {
                        op: BinaryOp::Add, left: index_id, right: one,
                    });
                    self.terminate(Terminator::Jump { target: header }, None);
                    if let Some(phi) = self.values.iter_mut().find(|value| value.id == index_id) {
                        if let TypedValueKind::Phi { incoming } = &mut phi.kind { incoming.push((latch, next)); }
                    }

                    self.value_types = outer_types;
                    self.binding_values = outer_bindings;
                    self.switch_to(exit);
                    self.emit(Instruction::ExitScope { name: format!("for.{name}.{loop_scope}") }, Vec::new(), None);
                }
            }
        }
        Ok(())
    }

    fn compile_scoped_body(&mut self, statements: &[Statement], label: &str) -> Result<(), CompileError> {
        let saved_types = self.value_types.clone();
        let saved_bindings = self.binding_values.clone();
        let scope = self.next_scope;
        self.next_scope += 1;
        let scope_name = format!("{label}.{scope}");
        self.emit(Instruction::EnterScope { name: scope_name.clone() }, Vec::new(), None);
        self.compile_statements(statements)?;
        self.emit(Instruction::ExitScope { name: scope_name }, Vec::new(), None);
        self.value_types = saved_types;
        self.binding_values = saved_bindings;
        Ok(())
    }
}

pub fn compile_source(source: &str) -> Result<TypedSemanticGraph, CompileError> {
    let parsed = parse(source).map_err(CompileError::Parse)?;
    lower_parsed(&parsed)
}

fn lower_parsed(program: &ParsedProgram) -> Result<TypedSemanticGraph, CompileError> {
    let mut compiler = Compiler {
        next_node: 0, next_value: 0, next_block: 1, next_scope: 0, current_block: 0,
        value_types: BTreeMap::new(), binding_values: BTreeMap::new(),
        blocks: vec![TypedBasicBlock { id: 0, operations: Vec::new(), branch_condition: None, terminator: Terminator::Return }],
        values: Vec::new(), statements: Vec::new(),
    };
    compiler.emit(Instruction::EnterScope { name: program.name.clone() }, Vec::new(), None);
    compiler.compile_statements(&program.statements)?;
    compiler.emit(Instruction::ExitScope { name: program.name.clone() }, Vec::new(), None);

    let graph = TypedSemanticGraph {
        function_name: program.name.clone(), entry: 0, blocks: compiler.blocks,
        values: compiler.values, statements: compiler.statements, value_types: compiler.value_types,
    };
    graph.validate_values().map_err(CompileError::InvalidGraph)?;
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
                TypedValue { id: ValueId(100), ty: SemanticType::Bool, defining_block: 0, kind: TypedValueKind::Boolean(true) },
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
                TypedValue { id: ValueId(100), ty: SemanticType::Bool, defining_block: 0, kind: TypedValueKind::Boolean(true) },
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
                TypedValue { id: ValueId(100), ty: SemanticType::Bool, defining_block: 0, kind: TypedValueKind::Boolean(true) },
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
                TypedValue { id: ValueId(100), ty: SemanticType::Bool, defining_block: 0, kind: TypedValueKind::Boolean(true) },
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
                TypedValue { id: ValueId(100), ty: SemanticType::Bool, defining_block: 0, kind: TypedValueKind::Boolean(true) },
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
                TypedValue { id: ValueId(100), ty: SemanticType::Bool, defining_block: 0, kind: TypedValueKind::Boolean(true) },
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
