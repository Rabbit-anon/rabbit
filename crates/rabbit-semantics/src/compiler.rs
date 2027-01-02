//! Compiler-owned typed semantic graph for the Genesis source subset.
//!
//! Source lowering constructs explicit CFG blocks, typed SSA values, and loop-carried phis.

use std::collections::{BTreeMap, BTreeSet};

pub use rabbit_syntax::SourceSpan;
use rabbit_syntax::{parse, Expr, ParseError, Program as ParsedProgram, Statement, TypeName};
pub use rabbit_syntax::{BinaryOp, CompareOp, LogicalOp};

/// Maximum recursive depth when lowering expressions into the typed SSA graph.
///
/// Left-deep expression chains (e.g. `1 + 2 + 3 + ... + N`) lower through a
/// recursive call per operator, so this bound keeps lowering stack-bounded and
/// turns excessive nesting into a diagnostic instead of a stack overflow.
const MAX_LOWERING_NESTING: usize = 128;

use crate::cfg::{BasicBlock, ControlFlowDiagnostic, ControlFlowGraph, Terminator};
use crate::dataflow::check_dataflow;
use crate::dominance::{DominanceError, DominanceInfo};
use crate::{Instruction, Policy, ValueKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SemanticNodeId(pub u32);

/// An SSA value identity. IDs are unique within one TypedSemanticGraph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ValueId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BindingId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingMutability {
    Immutable,
    Mutable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedBinding {
    pub id: BindingId,
    pub name: String,
    pub ty: SemanticType,
    pub mutability: BindingMutability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PositionPhase {
    Entry,
    Body,
}

/// Explicit position in a basic block's unified entity-ordering domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockPosition {
    pub phase: PositionPhase,
    pub ordinal: u32,
}

impl BlockPosition {
    pub const fn entry(ordinal: u32) -> Self {
        Self {
            phase: PositionPhase::Entry,
            ordinal,
        }
    }
    pub const fn body(ordinal: u32) -> Self {
        Self {
            phase: PositionPhase::Body,
            ordinal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemanticType {
    Int,
    Bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedValueKind {
    Integer(i64),
    Boolean(bool),
    Compare {
        op: CompareOp,
        left: ValueId,
        right: ValueId,
    },
    Not {
        operand: ValueId,
    },
    ReadBinding {
        name: String,
        binding: BindingId,
        source: ValueId,
    },
    Binary {
        op: BinaryOp,
        left: ValueId,
        right: ValueId,
    },
    /// Explicit control-flow merge. Each predecessor contributes exactly one value.
    Phi {
        binding: Option<BindingId>,
        incoming: Vec<(u32, ValueId)>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedValue {
    pub id: ValueId,
    pub ty: SemanticType,
    pub defining_block: u32,
    pub position: BlockPosition,
    pub source_span: Option<SourceSpan>,
    pub source_derived: bool,
    pub kind: TypedValueKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedStatement {
    Binding {
        block: u32,
        position: BlockPosition,
        source_span: Option<SourceSpan>,
        source_derived: bool,
        name: String,
        binding: BindingId,
        value: ValueId,
    },
    Assignment {
        block: u32,
        position: BlockPosition,
        source_span: Option<SourceSpan>,
        source_derived: bool,
        name: String,
        binding: BindingId,
        value: ValueId,
    },
    Output {
        block: u32,
        position: BlockPosition,
        source_span: Option<SourceSpan>,
        source_derived: bool,
        value: ValueId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedOperation {
    pub id: SemanticNodeId,
    pub block: u32,
    pub position: BlockPosition,
    pub source_span: Option<SourceSpan>,
    pub source_derived: bool,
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
    pub terminator_source_span: Option<SourceSpan>,
    pub terminator_source_derived: bool,
    pub terminator: Terminator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedSemanticGraph {
    pub function_name: String,
    pub source_text: String,
    pub entry: u32,
    pub blocks: Vec<TypedBasicBlock>,
    pub values: Vec<TypedValue>,
    pub statements: Vec<TypedStatement>,
    pub bindings: Vec<TypedBinding>,
    pub value_types: BTreeMap<String, SemanticType>,
}

fn statement_source_span(statement: &TypedStatement) -> Option<SourceSpan> {
    match statement {
        TypedStatement::Binding { source_span, .. }
        | TypedStatement::Assignment { source_span, .. }
        | TypedStatement::Output { source_span, .. } => *source_span,
    }
}

fn statement_source_derived(statement: &TypedStatement) -> bool {
    match statement {
        TypedStatement::Binding { source_derived, .. }
        | TypedStatement::Assignment { source_derived, .. }
        | TypedStatement::Output { source_derived, .. } => *source_derived,
    }
}

impl TypedSemanticGraph {
    fn binding_version_at_point(
        &self,
        binding: BindingId,
        block: u32,
        position: Option<BlockPosition>,
        dominance: &DominanceInfo,
        visiting: &mut BTreeSet<u32>,
    ) -> Option<ValueId> {
        if !visiting.insert(block) {
            return self.values.iter().find_map(|value| match &value.kind {
                TypedValueKind::Phi {
                    binding: Some(phi_binding),
                    ..
                } if *phi_binding == binding && value.defining_block == block => Some(value.id),
                _ => None,
            });
        }
        let result = (|| {
            let local_definition = self
                .statements
                .iter()
                .filter_map(|statement| {
                    let (statement_block, statement_position, statement_binding, value) =
                        match statement {
                            TypedStatement::Binding {
                                block,
                                position,
                                binding,
                                value,
                                ..
                            }
                            | TypedStatement::Assignment {
                                block,
                                position,
                                binding,
                                value,
                                ..
                            } => (*block, *position, *binding, *value),
                            TypedStatement::Output { .. } => return None,
                        };
                    (statement_block == block
                        && statement_binding == binding
                        && position.is_none_or(|limit| statement_position < limit))
                    .then_some((statement_position, value))
                })
                .max_by_key(|(statement_position, _)| *statement_position)
                .map(|(_, value)| value);
            if local_definition.is_some() {
                return local_definition;
            }

            if let Some(phi) = self.values.iter().find(|value| {
                value.defining_block == block
                    && matches!(&value.kind, TypedValueKind::Phi { binding: Some(phi_binding), .. } if *phi_binding == binding)
            }) {
                return Some(phi.id);
            }

            let predecessors: Vec<u32> = dominance
                .predecessors(block)
                .into_iter()
                .filter(|predecessor| dominance.dominates(self.entry, *predecessor))
                .collect();
            if predecessors.is_empty() {
                return None;
            }
            let mut common_version = None;
            for predecessor in predecessors {
                let version =
                    self.binding_version_at_point(binding, predecessor, None, dominance, visiting)?;
                if common_version.is_some_and(|known| known != version) {
                    return None;
                }
                common_version = Some(version);
            }
            common_version
        })();
        visiting.remove(&block);
        result
    }

    fn current_binding_version(
        &self,
        binding: BindingId,
        use_block: u32,
        use_position: BlockPosition,
        dominance: &DominanceInfo,
    ) -> Option<ValueId> {
        let mut candidates = Vec::<(u32, BlockPosition, ValueId)>::new();
        for statement in &self.statements {
            let (block, position, statement_binding, value) = match statement {
                TypedStatement::Binding {
                    block,
                    position,
                    binding,
                    value,
                    ..
                }
                | TypedStatement::Assignment {
                    block,
                    position,
                    binding,
                    value,
                    ..
                } => (*block, *position, *binding, *value),
                TypedStatement::Output { .. } => continue,
            };
            if statement_binding != binding {
                continue;
            }
            if block == use_block {
                if position < use_position {
                    candidates.push((block, position, value));
                }
            } else if dominance.dominates(block, use_block) {
                candidates.push((block, position, value));
            }
        }
        for value in &self.values {
            if let TypedValueKind::Phi {
                binding: Some(phi_binding),
                ..
            } = &value.kind
            {
                if *phi_binding != binding {
                    continue;
                }
                let block = value.defining_block;
                if block == use_block || dominance.dominates(block, use_block) {
                    candidates.push((block, value.position, value.id));
                }
            }
        }
        candidates.sort_by(|left, right| {
            if left.0 == right.0 {
                left.1.cmp(&right.1)
            } else if dominance.dominates(left.0, right.0) {
                std::cmp::Ordering::Less
            } else if dominance.dominates(right.0, left.0) {
                std::cmp::Ordering::Greater
            } else {
                left.0.cmp(&right.0)
            }
        });
        candidates.last().map(|(_, _, value)| *value)
    }

    fn phi_input_matches_binding_version(
        &self,
        binding: BindingId,
        expected: ValueId,
        actual: ValueId,
    ) -> bool {
        if expected == actual {
            return true;
        }
        self.values
            .iter()
            .find(|value| value.id == actual)
            .is_some_and(|value| {
                matches!(&value.kind, TypedValueKind::ReadBinding {
                binding: read_binding, source, ..
            } if *read_binding == binding && *source == expected)
            })
    }

    pub fn control_flow_graph(&self) -> ControlFlowGraph {
        ControlFlowGraph {
            entry: self.entry,
            blocks: self
                .blocks
                .iter()
                .map(|block| {
                    let mut operations: Vec<_> = block.operations.iter().collect();
                    operations.sort_by_key(|operation| operation.position);
                    BasicBlock {
                        id: block.id,
                        instructions: operations
                            .into_iter()
                            .map(|node| node.operation.clone())
                            .collect(),
                        terminator: block.terminator.clone(),
                    }
                })
                .collect(),
        }
    }

    /// Validate graph structure, SSA definition/use dominance, operand types, and edge-specific phi inputs.
    pub fn validate_values(&self) -> Result<(), ValueGraphError> {
        let mut binding_definitions = BTreeMap::new();
        for (index, binding) in self.bindings.iter().enumerate() {
            if binding_definitions.insert(binding.id, index).is_some() {
                return Err(ValueGraphError::DuplicateBinding(binding.id));
            }
        }
        let mut definitions = BTreeMap::new();
        for (index, value) in self.values.iter().enumerate() {
            if definitions.insert(value.id, index).is_some() {
                return Err(ValueGraphError::DuplicateValue(value.id));
            }
        }
        let dominance = DominanceInfo::compute(&self.control_flow_graph())
            .map_err(ValueGraphError::InvalidControlFlow)?;
        let mut occupied_positions = BTreeMap::<u32, BTreeSet<BlockPosition>>::new();
        let mut reserve_position = |block: u32, position: BlockPosition| {
            occupied_positions
                .entry(block)
                .or_default()
                .insert(position)
        };
        let valid_source_span = |span: SourceSpan| span.is_valid_for(&self.source_text);
        for value in &self.values {
            if !self
                .blocks
                .iter()
                .any(|block| block.id == value.defining_block)
            {
                return Err(ValueGraphError::UnknownBlock {
                    value: value.id,
                    block: value.defining_block,
                });
            }
            match (value.source_derived, value.source_span) {
                (true, None) => return Err(ValueGraphError::MissingValueSourceSpan(value.id)),
                (false, Some(_)) => return Err(ValueGraphError::InvalidValueSourceSpan(value.id)),
                (true, Some(span)) if !valid_source_span(span) => {
                    return Err(ValueGraphError::InvalidValueSourceSpan(value.id))
                }
                _ => {}
            }
            let expected_phase = if matches!(&value.kind, TypedValueKind::Phi { .. }) {
                PositionPhase::Entry
            } else {
                PositionPhase::Body
            };
            if value.position.phase != expected_phase {
                return Err(ValueGraphError::InvalidValuePosition(value.id));
            }
            if !reserve_position(value.defining_block, value.position) {
                return Err(ValueGraphError::DuplicatePosition {
                    block: value.defining_block,
                    position: value.position,
                });
            }
        }
        let check_use = |user: ValueId,
                         operand: ValueId,
                         use_block: u32,
                         use_position: BlockPosition|
         -> Result<(), ValueGraphError> {
            let Some(definition_index) = definitions.get(&operand).copied() else {
                return Err(ValueGraphError::UnknownValue {
                    value: user,
                    operand,
                });
            };
            let definition = &self.values[definition_index];
            let available = if definition.defining_block == use_block {
                definition.position < use_position
            } else {
                dominance.dominates(definition.defining_block, use_block)
            };
            if !available {
                return Err(ValueGraphError::NonDominatingValue {
                    value: user,
                    operand,
                });
            }
            Ok(())
        };

        for value in &self.values {
            if value.defining_block == self.entry
                && matches!(&value.kind, TypedValueKind::Phi { .. })
            {
                // The evaluator starts at entry without traversing a CFG edge.
                // This IR has no synthetic initial predecessor, so an entry phi
                // cannot select a well-defined initial input.
                return Err(ValueGraphError::PhiInEntryBlock(value.id));
            }
            if !dominance.is_reachable(value.defining_block)
                && matches!(&value.kind, TypedValueKind::Phi { .. })
            {
                return Err(ValueGraphError::InvalidUnreachablePhi(value.id));
            }
            match &value.kind {
                TypedValueKind::Integer(_) => {
                    if value.ty != SemanticType::Int {
                        return Err(ValueGraphError::ValueTypeMismatch {
                            value: value.id,
                            expected: SemanticType::Int,
                            actual: value.ty,
                        });
                    }
                }
                TypedValueKind::Boolean(_) => {
                    if value.ty != SemanticType::Bool {
                        return Err(ValueGraphError::ValueTypeMismatch {
                            value: value.id,
                            expected: SemanticType::Bool,
                            actual: value.ty,
                        });
                    }
                }
                TypedValueKind::ReadBinding {
                    name,
                    binding,
                    source,
                } => {
                    check_use(value.id, *source, value.defining_block, value.position)?;
                    if self.values[definitions[source]].ty != value.ty {
                        return Err(ValueGraphError::TypeMismatch {
                            value: value.id,
                            operand: *source,
                        });
                    }
                    let Some(binding_index) = binding_definitions.get(binding).copied() else {
                        return Err(ValueGraphError::UnknownBinding(*binding));
                    };
                    if self.bindings[binding_index].name != *name {
                        return Err(ValueGraphError::BindingStatementMismatch(*binding));
                    }
                    if self.bindings[binding_index].ty != value.ty {
                        return Err(ValueGraphError::BindingTypeMismatch(*binding));
                    }
                }
                TypedValueKind::Binary { left, right, .. } => {
                    if value.ty != SemanticType::Int {
                        return Err(ValueGraphError::ValueTypeMismatch {
                            value: value.id,
                            expected: SemanticType::Int,
                            actual: value.ty,
                        });
                    }
                    for operand in [*left, *right] {
                        check_use(value.id, operand, value.defining_block, value.position)?;
                        if self.values[definitions[&operand]].ty != value.ty {
                            return Err(ValueGraphError::TypeMismatch {
                                value: value.id,
                                operand,
                            });
                        }
                    }
                }
                TypedValueKind::Not { operand } => {
                    check_use(value.id, *operand, value.defining_block, value.position)?;
                    if self.values[definitions[operand]].ty != SemanticType::Bool
                        || value.ty != SemanticType::Bool
                    {
                        return Err(ValueGraphError::TypeMismatch {
                            value: value.id,
                            operand: *operand,
                        });
                    }
                }
                TypedValueKind::Compare { left, right, .. } => {
                    for operand in [*left, *right] {
                        check_use(value.id, operand, value.defining_block, value.position)?;
                        if self.values[definitions[&operand]].ty != SemanticType::Int {
                            return Err(ValueGraphError::TypeMismatch {
                                value: value.id,
                                operand,
                            });
                        }
                    }
                    if value.ty != SemanticType::Bool {
                        return Err(ValueGraphError::InvalidComparisonType(value.id));
                    }
                }
                TypedValueKind::Phi { incoming, .. } => {
                    let expected = dominance.predecessors(value.defining_block);
                    let mut incoming_blocks = BTreeSet::new();
                    for (predecessor, operand) in incoming {
                        if !incoming_blocks.insert(*predecessor) {
                            return Err(ValueGraphError::DuplicatePhiPredecessor {
                                value: value.id,
                                predecessor: *predecessor,
                            });
                        }
                        if !expected.contains(predecessor) {
                            return Err(ValueGraphError::InvalidPhiPredecessor {
                                value: value.id,
                                predecessor: *predecessor,
                            });
                        }
                        let Some(definition_index) = definitions.get(operand).copied() else {
                            return Err(ValueGraphError::UnknownValue {
                                value: value.id,
                                operand: *operand,
                            });
                        };
                        let definition_block = self.values[definition_index].defining_block;
                        if !dominance.dominates(definition_block, *predecessor) {
                            return Err(ValueGraphError::PhiInputNotDefinedInPredecessor {
                                value: value.id,
                                input: *operand,
                                predecessor: *predecessor,
                            });
                        }
                        if self.values[definition_index].ty != value.ty {
                            return Err(ValueGraphError::TypeMismatch {
                                value: value.id,
                                operand: *operand,
                            });
                        }
                    }
                    if incoming_blocks != expected {
                        return Err(ValueGraphError::IncompletePhi { value: value.id });
                    }
                    if incoming.is_empty() {
                        return Err(ValueGraphError::PhiNeedsMultipleInputs(value.id));
                    }
                }
            }
        }

        for statement in &self.statements {
            let (block, position, value) = match statement {
                TypedStatement::Binding {
                    block,
                    position,
                    value,
                    ..
                }
                | TypedStatement::Assignment {
                    block,
                    position,
                    value,
                    ..
                }
                | TypedStatement::Output {
                    block,
                    position,
                    value,
                    ..
                } => (*block, *position, *value),
            };
            match (
                statement_source_derived(statement),
                statement_source_span(statement),
            ) {
                (true, None) => {
                    return Err(ValueGraphError::MissingStatementSourceSpan { block, position })
                }
                (false, Some(_)) => {
                    return Err(ValueGraphError::InvalidStatementSourceSpan { block, position })
                }
                (true, Some(span)) if !valid_source_span(span) => {
                    return Err(ValueGraphError::InvalidStatementSourceSpan { block, position })
                }
                _ => {}
            }
            if position.phase != PositionPhase::Body {
                return Err(ValueGraphError::InvalidStatementPosition(position));
            }
            if !reserve_position(block, position) {
                return Err(ValueGraphError::DuplicatePosition { block, position });
            }
            if !self.blocks.iter().any(|candidate| candidate.id == block) {
                return Err(ValueGraphError::UnknownStatementBlock { value, block });
            }
            let Some(definition_index) = definitions.get(&value).copied() else {
                return Err(ValueGraphError::UnknownStatementValue(value));
            };
            let definition = &self.values[definition_index];
            let available = if definition.defining_block == block {
                definition.position < position
            } else {
                dominance.dominates(definition.defining_block, block)
            };
            if !available {
                return Err(ValueGraphError::StatementValueNotAvailable { value, block });
            }
            match statement {
                TypedStatement::Binding { name, binding, .. } => {
                    let Some(binding_index) = binding_definitions.get(binding).copied() else {
                        return Err(ValueGraphError::UnknownBinding(*binding));
                    };
                    let metadata = &self.bindings[binding_index];
                    if metadata.name != *name || metadata.ty != definition.ty {
                        return Err(ValueGraphError::BindingStatementMismatch(*binding));
                    }
                }
                TypedStatement::Assignment { name, binding, .. } => {
                    let Some(binding_index) = binding_definitions.get(binding).copied() else {
                        return Err(ValueGraphError::UnknownBinding(*binding));
                    };
                    let metadata = &self.bindings[binding_index];
                    if metadata.name != *name || metadata.ty != definition.ty {
                        return Err(ValueGraphError::BindingStatementMismatch(*binding));
                    }
                    if metadata.mutability != BindingMutability::Mutable {
                        return Err(ValueGraphError::AssignmentToImmutableBinding(*binding));
                    }
                }
                TypedStatement::Output { .. } => {}
            }
        }
        for value in &self.values {
            let TypedValueKind::Phi {
                binding: Some(binding),
                incoming,
            } = &value.kind
            else {
                continue;
            };
            for (predecessor, actual) in incoming {
                let expected = self.binding_version_at_point(
                    *binding,
                    *predecessor,
                    None,
                    &dominance,
                    &mut BTreeSet::new(),
                );
                if !expected.is_some_and(|expected| {
                    self.phi_input_matches_binding_version(*binding, expected, *actual)
                }) {
                    return Err(ValueGraphError::PhiBindingInputMismatch {
                        phi: value.id,
                        binding: *binding,
                        predecessor: *predecessor,
                        expected,
                        actual: *actual,
                    });
                }
            }
        }

        for block in &self.blocks {
            match (
                block.terminator_source_derived,
                block.terminator_source_span,
            ) {
                (true, None) => return Err(ValueGraphError::MissingTerminatorSourceSpan(block.id)),
                (false, Some(_)) => {
                    return Err(ValueGraphError::InvalidTerminatorSourceSpan(block.id))
                }
                (true, Some(span)) if !valid_source_span(span) => {
                    return Err(ValueGraphError::InvalidTerminatorSourceSpan(block.id))
                }
                _ => {}
            }
            match (&block.terminator, block.branch_condition) {
                (Terminator::Branch { .. }, Some(condition)) => {
                    let Some(index) = definitions.get(&condition).copied() else {
                        return Err(ValueGraphError::UnknownBranchCondition {
                            block: block.id,
                            condition,
                        });
                    };
                    let value = &self.values[index];
                    if value.ty != SemanticType::Bool
                        || value.defining_block != block.id
                            && !dominance.dominates(value.defining_block, block.id)
                    {
                        return Err(ValueGraphError::InvalidBranchCondition {
                            block: block.id,
                            condition,
                        });
                    }
                }
                (Terminator::Branch { .. }, None) => {
                    return Err(ValueGraphError::MissingBranchCondition(block.id))
                }
                (_, Some(condition)) => {
                    return Err(ValueGraphError::UnexpectedBranchCondition {
                        block: block.id,
                        condition,
                    })
                }
                (_, None) => {}
            }
        }
        // Every ReadBinding must be represented by exactly one Use operation.
        // Checking only Use -> ReadBinding permits a malformed graph to omit the
        // operation and thereby bypass current-SSA-version validation.
        let mut read_use_counts = BTreeMap::<ValueId, usize>::new();
        for block in &self.blocks {
            for operation in &block.operations {
                if matches!(&operation.operation, Instruction::Use { .. }) {
                    if let Some(output) = operation.output_value {
                        *read_use_counts.entry(output).or_default() += 1;
                    }
                }
            }
        }
        for value in &self.values {
            if matches!(&value.kind, TypedValueKind::ReadBinding { .. }) {
                match read_use_counts.get(&value.id).copied().unwrap_or(0) {
                    0 => return Err(ValueGraphError::ReadBindingWithoutUse(value.id)),
                    1 => {}
                    _ => return Err(ValueGraphError::DuplicateReadBindingUse(value.id)),
                }
            }
        }

        let mut operation_ids = BTreeSet::new();
        for block in &self.blocks {
            for operation in &block.operations {
                if !operation_ids.insert(operation.id) {
                    return Err(ValueGraphError::DuplicateOperation(operation.id));
                }
                if operation.block != block.id {
                    return Err(ValueGraphError::UnknownOperationBlock {
                        operation: operation.id,
                        block: operation.block,
                    });
                }
                match (operation.source_derived, operation.source_span) {
                    (true, None) => {
                        return Err(ValueGraphError::MissingOperationSourceSpan(operation.id))
                    }
                    (false, Some(_)) => {
                        return Err(ValueGraphError::InvalidOperationSourceSpan(operation.id))
                    }
                    (true, Some(span)) if !valid_source_span(span) => {
                        return Err(ValueGraphError::InvalidOperationSourceSpan(operation.id))
                    }
                    _ => {}
                }
                if operation.position.phase != PositionPhase::Body {
                    return Err(ValueGraphError::InvalidOperationPosition(operation.id));
                }
                if !reserve_position(block.id, operation.position) {
                    return Err(ValueGraphError::DuplicatePosition {
                        block: block.id,
                        position: operation.position,
                    });
                }
                let (expected_inputs, expects_output) = match &operation.operation {
                    Instruction::Declare { .. } => (1, false),
                    Instruction::Use { .. } => (1, true),
                    Instruction::EnterScope { .. }
                    | Instruction::ExitScope { .. }
                    | Instruction::EnterRegion { .. }
                    | Instruction::ExitRegion { .. }
                    | Instruction::Move { .. }
                    | Instruction::Borrow { .. }
                    | Instruction::EndBorrow { .. }
                    | Instruction::CopyOut { .. }
                    | Instruction::Perform { .. } => (0, false),
                };
                if operation.input_values.len() != expected_inputs {
                    return Err(ValueGraphError::OperationInputCountMismatch {
                        operation: operation.id,
                        expected: expected_inputs,
                        actual: operation.input_values.len(),
                    });
                }
                if operation.output_value.is_some() != expects_output {
                    return Err(ValueGraphError::OperationOutputMismatch(operation.id));
                }
                for value in &operation.input_values {
                    let Some(definition_index) = definitions.get(value).copied() else {
                        return Err(ValueGraphError::UnknownOperationValue {
                            operation: operation.id,
                            value: *value,
                        });
                    };
                    let definition = &self.values[definition_index];
                    let available = if definition.defining_block == block.id {
                        definition.position < operation.position
                    } else {
                        dominance.dominates(definition.defining_block, block.id)
                    };
                    if !available {
                        return Err(ValueGraphError::OperationInputNotAvailable {
                            operation: operation.id,
                            value: *value,
                        });
                    }
                }
                if let Instruction::Declare { name, .. } = &operation.operation {
                    let input = operation.input_values[0];
                    let input_index = definitions[&input];
                    let mut matched_binding = false;
                    for statement in &self.statements {
                        let TypedStatement::Binding {
                            block: statement_block,
                            source_span: statement_span,
                            name: statement_name,
                            binding,
                            value,
                            ..
                        } = statement
                        else {
                            continue;
                        };
                        if statement_name != name || *statement_span != operation.source_span {
                            continue;
                        }
                        let Some(binding_index) = binding_definitions.get(binding).copied() else {
                            return Err(ValueGraphError::OperationBindingMismatch(operation.id));
                        };
                        let metadata = &self.bindings[binding_index];
                        if metadata.name != *name || metadata.ty != self.values[input_index].ty {
                            return Err(ValueGraphError::OperationBindingMismatch(operation.id));
                        }
                        if *statement_block == block.id {
                            if *value != input {
                                return Err(ValueGraphError::OperationBindingMismatch(
                                    operation.id,
                                ));
                            }
                            matched_binding = true;
                        } else if dominance.dominates(block.id, *statement_block) {
                            matched_binding = true;
                        }
                    }
                    if !matched_binding {
                        return Err(ValueGraphError::OperationBindingMismatch(operation.id));
                    }
                }
                if let Some(output) = operation.output_value {
                    let Some(definition_index) = definitions.get(&output).copied() else {
                        return Err(ValueGraphError::UnknownOperationValue {
                            operation: operation.id,
                            value: output,
                        });
                    };
                    let definition = &self.values[definition_index];
                    if definition.defining_block != block.id {
                        return Err(ValueGraphError::OperationOutputBlockMismatch {
                            operation: operation.id,
                            value: output,
                        });
                    }
                    if definition.position <= operation.position {
                        return Err(ValueGraphError::OperationOutputNotAfterOperation {
                            operation: operation.id,
                            value: output,
                        });
                    }
                    if let Instruction::Use { name } = &operation.operation {
                        let TypedValueKind::ReadBinding {
                            name: value_name,
                            binding,
                            source,
                        } = &definition.kind
                        else {
                            return Err(ValueGraphError::OperationOutputMismatch(operation.id));
                        };
                        if value_name != name
                            || definition.source_span != operation.source_span
                            || definition.source_derived != operation.source_derived
                        {
                            return Err(ValueGraphError::OperationOutputMismatch(operation.id));
                        }
                        let Some(binding_index) = binding_definitions.get(binding).copied() else {
                            return Err(ValueGraphError::UnknownBinding(*binding));
                        };
                        if self.bindings[binding_index].name != *name {
                            return Err(ValueGraphError::BindingStatementMismatch(*binding));
                        }
                        let operation_input = operation.input_values[0];
                        if operation_input != *source {
                            return Err(ValueGraphError::OperationUseSourceMismatch {
                                operation: operation.id,
                                binding: *binding,
                                expected: *source,
                                actual: operation_input,
                            });
                        }
                        let expected = self
                            .current_binding_version(
                                *binding,
                                block.id,
                                operation.position,
                                &dominance,
                            )
                            .ok_or(ValueGraphError::OperationBindingMismatch(operation.id))?;
                        if expected != *source {
                            return Err(ValueGraphError::OperationUseSourceMismatch {
                                operation: operation.id,
                                binding: *binding,
                                expected,
                                actual: *source,
                            });
                        }
                    }
                }
            }
        }
        for block in &self.blocks {
            for phase in [PositionPhase::Entry, PositionPhase::Body] {
                let ordinals: BTreeSet<u32> = occupied_positions
                    .get(&block.id)
                    .into_iter()
                    .flat_map(|positions| positions.iter())
                    .filter(|position| position.phase == phase)
                    .map(|position| position.ordinal)
                    .collect();
                if ordinals.iter().copied().ne(0..ordinals.len() as u32) {
                    return Err(ValueGraphError::NonDensePositions {
                        block: block.id,
                        phase,
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueGraphError {
    DuplicateValue(ValueId),
    MissingValueSourceSpan(ValueId),
    InvalidValueSourceSpan(ValueId),
    MissingStatementSourceSpan {
        block: u32,
        position: BlockPosition,
    },
    InvalidStatementSourceSpan {
        block: u32,
        position: BlockPosition,
    },
    MissingOperationSourceSpan(SemanticNodeId),
    InvalidOperationSourceSpan(SemanticNodeId),
    MissingTerminatorSourceSpan(u32),
    InvalidTerminatorSourceSpan(u32),
    DuplicateOperation(SemanticNodeId),
    DuplicatePosition {
        block: u32,
        position: BlockPosition,
    },
    NonDensePositions {
        block: u32,
        phase: PositionPhase,
    },
    InvalidValuePosition(ValueId),
    InvalidStatementPosition(BlockPosition),
    InvalidOperationPosition(SemanticNodeId),
    UnknownOperationBlock {
        operation: SemanticNodeId,
        block: u32,
    },
    OperationInputCountMismatch {
        operation: SemanticNodeId,
        expected: usize,
        actual: usize,
    },
    OperationOutputMismatch(SemanticNodeId),
    OperationBindingMismatch(SemanticNodeId),
    OperationInputNotAvailable {
        operation: SemanticNodeId,
        value: ValueId,
    },
    OperationOutputNotAfterOperation {
        operation: SemanticNodeId,
        value: ValueId,
    },
    OperationUseSourceMismatch {
        operation: SemanticNodeId,
        binding: BindingId,
        expected: ValueId,
        actual: ValueId,
    },
    ReadBindingWithoutUse(ValueId),
    DuplicateReadBindingUse(ValueId),
    PhiBindingInputMismatch {
        phi: ValueId,
        binding: BindingId,
        predecessor: u32,
        expected: Option<ValueId>,
        actual: ValueId,
    },
    DuplicateBinding(BindingId),
    UnknownBinding(BindingId),
    BindingTypeMismatch(BindingId),
    BindingStatementMismatch(BindingId),
    AssignmentToImmutableBinding(BindingId),
    UnknownValue {
        value: ValueId,
        operand: ValueId,
    },
    NonDominatingValue {
        value: ValueId,
        operand: ValueId,
    },
    TypeMismatch {
        value: ValueId,
        operand: ValueId,
    },
    ValueTypeMismatch {
        value: ValueId,
        expected: SemanticType,
        actual: SemanticType,
    },
    PhiNeedsMultipleInputs(ValueId),
    DuplicatePhiPredecessor {
        value: ValueId,
        predecessor: u32,
    },
    UnknownBlock {
        value: ValueId,
        block: u32,
    },
    InvalidPhiPredecessor {
        value: ValueId,
        predecessor: u32,
    },
    IncompletePhi {
        value: ValueId,
    },
    PhiInputNotDefinedInPredecessor {
        value: ValueId,
        input: ValueId,
        predecessor: u32,
    },
    UnknownStatementValue(ValueId),
    UnknownStatementBlock {
        value: ValueId,
        block: u32,
    },
    StatementValueNotAvailable {
        value: ValueId,
        block: u32,
    },
    MissingBranchCondition(u32),
    UnexpectedBranchCondition {
        block: u32,
        condition: ValueId,
    },
    UnknownBranchCondition {
        block: u32,
        condition: ValueId,
    },
    InvalidBranchCondition {
        block: u32,
        condition: ValueId,
    },
    UnknownOperationValue {
        operation: SemanticNodeId,
        value: ValueId,
    },
    OperationOutputBlockMismatch {
        operation: SemanticNodeId,
        value: ValueId,
    },
    NonDominatingOperationInput {
        operation: SemanticNodeId,
        value: ValueId,
    },
    InvalidControlFlow(DominanceError),
    InvalidUnreachablePhi(ValueId),
    PhiInEntryBlock(ValueId),
    InvalidComparisonType(ValueId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileError {
    Parse(ParseError),
    UndefinedName(String),
    InvalidGraph(ValueGraphError),
    TypeMismatch {
        expected: SemanticType,
        actual: SemanticType,
    },
    AssignmentToImmutable(String),
    DuplicateBinding(String),
    BreakOutsideLoop,
    ContinueOutsideLoop,
    UnreachableStatement,
    ExpressionNestingExceeded,
    AtSpan {
        span: SourceSpan,
        error: Box<CompileError>,
    },
}

#[derive(Debug, Clone)]
struct LoopContext {
    break_target: u32,
    continue_target: u32,
    break_scope_depth: usize,
    continue_scope_depth: usize,
    break_edges: Vec<(u32, BTreeMap<String, ValueId>)>,
    continue_edges: Vec<(u32, BTreeMap<String, ValueId>)>,
}

struct Compiler {
    next_node: u32,
    next_value: u32,
    next_block: u32,
    next_scope: u32,
    next_binding: u32,
    expression_nesting_depth: usize,
    body_positions: BTreeMap<u32, u32>,
    entry_positions: BTreeMap<u32, u32>,
    current_expression_span: Option<SourceSpan>,
    current_statement_span: Option<SourceSpan>,
    language_version: u32,
    current_block: u32,
    current_terminated: bool,
    scope_stack: Vec<String>,
    loop_stack: Vec<LoopContext>,
    value_types: BTreeMap<String, SemanticType>,
    binding_values: BTreeMap<String, ValueId>,
    binding_ids: BTreeMap<String, BindingId>,
    binding_scopes: BTreeMap<String, String>,
    binding_mutability: BTreeMap<String, BindingMutability>,
    bindings: Vec<TypedBinding>,
    blocks: Vec<TypedBasicBlock>,
    values: Vec<TypedValue>,
    statements: Vec<TypedStatement>,
}

impl CompileError {
    fn with_span(self, span: SourceSpan) -> Self {
        match self {
            CompileError::AtSpan { .. } => self,
            error => CompileError::AtSpan {
                span,
                error: Box::new(error),
            },
        }
    }
}

fn type_mismatch_for_expression(
    expected: SemanticType,
    actual: SemanticType,
    expression: &Expr,
) -> CompileError {
    let error = CompileError::TypeMismatch { expected, actual };
    match expression {
        Expr::Located { span, .. } => error.with_span(*span),
        _ => error,
    }
}

impl Compiler {
    fn allocate_position(&mut self, block: u32, phase: PositionPhase) -> BlockPosition {
        let counters = match phase {
            PositionPhase::Entry => &mut self.entry_positions,
            PositionPhase::Body => &mut self.body_positions,
        };
        let ordinal = counters.entry(block).or_insert(0);
        let position = BlockPosition {
            phase,
            ordinal: *ordinal,
        };
        *ordinal += 1;
        position
    }

    fn emit(&mut self, operation: Instruction, inputs: Vec<ValueId>, output: Option<ValueId>) {
        let id = SemanticNodeId(self.next_node);
        self.next_node += 1;
        let block_id = self.current_block;
        let position = self.allocate_position(block_id, PositionPhase::Body);
        let block = self
            .blocks
            .iter_mut()
            .find(|block| block.id == block_id)
            .expect("current block exists");
        let source_span = match &operation {
            Instruction::Declare { .. } => self.current_statement_span,
            Instruction::Use { .. } => self.current_expression_span,
            _ => None,
        };
        let source_derived = matches!(&operation, Instruction::Declare { .. })
            || matches!(&operation, Instruction::Use { .. })
                && self.current_expression_span.is_some();
        block.operations.push(TypedOperation {
            id,
            block: block_id,
            position,
            source_span,
            source_derived,
            operation,
            input_values: inputs,
            output_value: output,
        });
    }

    fn define_value(&mut self, ty: SemanticType, kind: TypedValueKind) -> ValueId {
        let id = ValueId(self.next_value);
        self.next_value += 1;
        let phase = if matches!(&kind, TypedValueKind::Phi { .. }) {
            PositionPhase::Entry
        } else {
            PositionPhase::Body
        };
        let position = self.allocate_position(self.current_block, phase);
        let source_span = if phase == PositionPhase::Entry {
            None
        } else {
            self.current_expression_span
        };
        self.values.push(TypedValue {
            id,
            ty,
            defining_block: self.current_block,
            position,
            source_span,
            source_derived: source_span.is_some(),
            kind,
        });
        id
    }

    fn define_synthetic_value(&mut self, ty: SemanticType, kind: TypedValueKind) -> ValueId {
        let previous = self.current_expression_span;
        self.current_expression_span = None;
        let value = self.define_value(ty, kind);
        self.current_expression_span = previous;
        value
    }

    fn define_value_after_operation(
        &mut self,
        ty: SemanticType,
        kind: TypedValueKind,
        operation: Instruction,
        inputs: Vec<ValueId>,
    ) -> ValueId {
        let id = ValueId(self.next_value);
        self.next_value += 1;
        self.emit(operation, inputs, Some(id));
        let position = self.allocate_position(self.current_block, PositionPhase::Body);
        self.values.push(TypedValue {
            id,
            ty,
            defining_block: self.current_block,
            position,
            source_span: self.current_expression_span,
            source_derived: self.current_expression_span.is_some(),
            kind,
        });
        id
    }

    fn define_phi(&mut self, ty: SemanticType, incoming: Vec<(u32, ValueId)>) -> ValueId {
        self.define_value(
            ty,
            TypedValueKind::Phi {
                binding: None,
                incoming,
            },
        )
    }

    fn define_binding_phi(
        &mut self,
        ty: SemanticType,
        incoming: Vec<(u32, ValueId)>,
        binding: BindingId,
    ) -> ValueId {
        self.define_value(
            ty,
            TypedValueKind::Phi {
                binding: Some(binding),
                incoming,
            },
        )
    }

    fn is_shadowing_binding(&self, name: &str) -> bool {
        self.binding_scopes
            .get(name)
            .is_some_and(|declared_scope| self.scope_stack.last() != Some(declared_scope))
    }

    fn declare_binding(
        &mut self,
        name: &str,
        ty: SemanticType,
        mutability: BindingMutability,
    ) -> BindingId {
        let id = BindingId(self.next_binding);
        self.next_binding += 1;
        self.bindings.push(TypedBinding {
            id,
            name: name.to_owned(),
            ty,
            mutability,
        });
        self.binding_ids.insert(name.to_owned(), id);
        if let Some(scope) = self.scope_stack.last() {
            self.binding_scopes.insert(name.to_owned(), scope.clone());
        }
        self.binding_mutability.insert(name.to_owned(), mutability);
        id
    }

    fn new_block(&mut self) -> u32 {
        let id = self.next_block;
        self.next_block += 1;
        self.blocks.push(TypedBasicBlock {
            id,
            operations: Vec::new(),
            branch_condition: None,
            terminator_source_span: None,
            terminator_source_derived: false,
            terminator: Terminator::Return,
        });
        id
    }

    fn switch_to(&mut self, block: u32) {
        self.current_block = block;
    }

    fn terminate(&mut self, terminator: Terminator, condition: Option<ValueId>) {
        let source_span = self.current_expression_span.or(self.current_statement_span);
        let block = self
            .blocks
            .iter_mut()
            .find(|block| block.id == self.current_block)
            .expect("current block exists");
        block.terminator = terminator;
        block.branch_condition = condition;
        block.terminator_source_span = source_span;
        block.terminator_source_derived = source_span.is_some();
    }

    fn type_of(&self, id: ValueId) -> SemanticType {
        self.values
            .iter()
            .find(|value| value.id == id)
            .expect("defined value")
            .ty
    }

    fn expression(&mut self, expression: &Expr) -> Result<ValueId, CompileError> {
        if self.expression_nesting_depth >= MAX_LOWERING_NESTING {
            return Err(CompileError::ExpressionNestingExceeded);
        }
        self.expression_nesting_depth += 1;
        let result = self.lower_expression(expression);
        self.expression_nesting_depth -= 1;
        result
    }

    fn lower_expression(&mut self, expression: &Expr) -> Result<ValueId, CompileError> {
        if let Expr::Located { span, expression } = expression {
            let previous = self.current_expression_span;
            self.current_expression_span = Some(*span);
            let result = self.expression(expression);
            self.current_expression_span = previous;
            return result.map_err(|error| error.with_span(*span));
        }
        match expression {
            Expr::Located { .. } => {
                unreachable!("located expressions are unwrapped before lowering")
            }
            Expr::Integer(value) => {
                Ok(self.define_value(SemanticType::Int, TypedValueKind::Integer(*value)))
            }
            Expr::Boolean(value) => {
                Ok(self.define_value(SemanticType::Bool, TypedValueKind::Boolean(*value)))
            }
            Expr::Name(name) => {
                let ty = self
                    .value_types
                    .get(name)
                    .copied()
                    .ok_or_else(|| CompileError::UndefinedName(name.clone()))?;
                let source = self
                    .binding_values
                    .get(name)
                    .copied()
                    .ok_or_else(|| CompileError::UndefinedName(name.clone()))?;
                let binding = self
                    .binding_ids
                    .get(name)
                    .copied()
                    .ok_or_else(|| CompileError::UndefinedName(name.clone()))?;
                Ok(self.define_value_after_operation(
                    ty,
                    TypedValueKind::ReadBinding {
                        name: name.clone(),
                        binding,
                        source,
                    },
                    Instruction::Use { name: name.clone() },
                    vec![source],
                ))
            }
            Expr::Binary { op, left, right } => {
                let left_id = self.expression(left)?;
                let right_id = self.expression(right)?;
                let left_ty = self.type_of(left_id);
                let right_ty = self.type_of(right_id);
                if left_ty != SemanticType::Int {
                    return Err(type_mismatch_for_expression(
                        SemanticType::Int,
                        left_ty,
                        left,
                    ));
                }
                if right_ty != SemanticType::Int {
                    return Err(type_mismatch_for_expression(
                        SemanticType::Int,
                        right_ty,
                        right,
                    ));
                }
                Ok(self.define_value(
                    SemanticType::Int,
                    TypedValueKind::Binary {
                        op: *op,
                        left: left_id,
                        right: right_id,
                    },
                ))
            }
            Expr::Not(operand) => {
                let operand_id = self.expression(operand)?;
                let actual = self.type_of(operand_id);
                if actual != SemanticType::Bool {
                    return Err(type_mismatch_for_expression(
                        SemanticType::Bool,
                        actual,
                        operand,
                    ));
                }
                Ok(self.define_value(
                    SemanticType::Bool,
                    TypedValueKind::Not {
                        operand: operand_id,
                    },
                ))
            }
            Expr::Logical { op, left, right } => {
                let left_id = self.expression(left)?;
                let left_ty = self.type_of(left_id);
                if left_ty != SemanticType::Bool {
                    return Err(type_mismatch_for_expression(
                        SemanticType::Bool,
                        left_ty,
                        left,
                    ));
                }
                let rhs_block = self.new_block();
                let short_block = self.new_block();
                let join_block = self.new_block();
                let (then_target, else_target) = match op {
                    LogicalOp::And => (rhs_block, short_block),
                    LogicalOp::Or => (short_block, rhs_block),
                };
                self.terminate(
                    Terminator::Branch {
                        then_target,
                        else_target,
                    },
                    Some(left_id),
                );

                self.switch_to(short_block);
                let short_value = self.define_synthetic_value(
                    SemanticType::Bool,
                    TypedValueKind::Boolean(matches!(op, LogicalOp::Or)),
                );
                let short_predecessor = self.current_block;
                self.terminate(Terminator::Jump { target: join_block }, None);

                self.switch_to(rhs_block);
                let right_id = self.expression(right)?;
                let right_ty = self.type_of(right_id);
                if right_ty != SemanticType::Bool {
                    return Err(type_mismatch_for_expression(
                        SemanticType::Bool,
                        right_ty,
                        right,
                    ));
                }
                let right_predecessor = self.current_block;
                self.terminate(Terminator::Jump { target: join_block }, None);

                self.switch_to(join_block);
                let incoming = match op {
                    LogicalOp::And => vec![
                        (short_predecessor, short_value),
                        (right_predecessor, right_id),
                    ],
                    LogicalOp::Or => vec![
                        (short_predecessor, short_value),
                        (right_predecessor, right_id),
                    ],
                };
                Ok(self.define_phi(SemanticType::Bool, incoming))
            }
            Expr::Compare { op, left, right } => {
                let left_id = self.expression(left)?;
                let right_id = self.expression(right)?;
                let left_ty = self.type_of(left_id);
                if left_ty != SemanticType::Int {
                    return Err(type_mismatch_for_expression(
                        SemanticType::Int,
                        left_ty,
                        left,
                    ));
                }
                let right_ty = self.type_of(right_id);
                if right_ty != SemanticType::Int {
                    return Err(type_mismatch_for_expression(
                        SemanticType::Int,
                        right_ty,
                        right,
                    ));
                }
                Ok(self.define_value(
                    SemanticType::Bool,
                    TypedValueKind::Compare {
                        op: *op,
                        left: left_id,
                        right: right_id,
                    },
                ))
            }
        }
    }

    fn compile_statements(&mut self, statements: &[Statement]) -> Result<(), CompileError> {
        for statement in statements {
            let (statement, span) = match statement {
                Statement::Located { span, statement } => (statement.as_ref(), Some(*span)),
                statement => (statement, None),
            };
            let previous = self.current_statement_span;
            self.current_statement_span = span;
            let result = (|| -> Result<(), CompileError> {
                if self.current_terminated {
                    return Err(CompileError::UnreachableStatement);
                }
                match statement {
                    Statement::Located { .. } => {
                        unreachable!("located statements are unwrapped before lowering")
                    }
                    Statement::Binding {
                        name,
                        ty,
                        value,
                        mutable,
                    } => {
                        if self.is_shadowing_binding(name) {
                            return Err(CompileError::DuplicateBinding(name.clone()));
                        }
                        let value_id = self.expression(value)?;
                        let actual = self.type_of(value_id);
                        let expected = match ty {
                            TypeName::Int => SemanticType::Int,
                            TypeName::Bool => SemanticType::Bool,
                        };
                        if actual != expected {
                            return Err(type_mismatch_for_expression(expected, actual, value));
                        }
                        self.emit(
                            Instruction::Declare {
                                name: name.clone(),
                                kind: ValueKind::Copy,
                                region: None,
                            },
                            vec![value_id],
                            None,
                        );
                        self.value_types.insert(name.clone(), actual);
                        self.binding_values.insert(name.clone(), value_id);
                        let mutability = if *mutable {
                            BindingMutability::Mutable
                        } else {
                            BindingMutability::Immutable
                        };
                        let binding = self.declare_binding(name, actual, mutability);
                        let position =
                            self.allocate_position(self.current_block, PositionPhase::Body);
                        self.statements.push(TypedStatement::Binding {
                            block: self.current_block,
                            position,
                            source_span: self.current_statement_span,
                            source_derived: true,
                            name: name.clone(),
                            binding,
                            value: value_id,
                        });
                    }
                    Statement::Assignment {
                        name,
                        target_span,
                        value,
                    } => {
                        let binding = self.binding_ids.get(name).copied().ok_or_else(|| {
                            CompileError::UndefinedName(name.clone()).with_span(*target_span)
                        })?;
                        if self.binding_mutability.get(name) != Some(&BindingMutability::Mutable) {
                            return Err(CompileError::AssignmentToImmutable(name.clone())
                                .with_span(*target_span));
                        }
                        let expected = *self
                            .value_types
                            .get(name)
                            .ok_or_else(|| CompileError::UndefinedName(name.clone()))?;
                        let value_id = self.expression(value)?;
                        let actual = self.type_of(value_id);
                        if actual != expected {
                            return Err(type_mismatch_for_expression(expected, actual, value));
                        }
                        let position =
                            self.allocate_position(self.current_block, PositionPhase::Body);
                        self.statements.push(TypedStatement::Assignment {
                            block: self.current_block,
                            position,
                            source_span: self.current_statement_span,
                            source_derived: true,
                            name: name.clone(),
                            binding,
                            value: value_id,
                        });
                        self.binding_values.insert(name.clone(), value_id);
                    }
                    Statement::Output(value) => {
                        let value_id = self.expression(value)?;
                        let actual = self.type_of(value_id);
                        let output_supported = actual == SemanticType::Int
                            || (self.language_version >= 1 && actual == SemanticType::Bool);
                        if !output_supported {
                            return Err(type_mismatch_for_expression(
                                SemanticType::Int,
                                actual,
                                value,
                            ));
                        }
                        let position =
                            self.allocate_position(self.current_block, PositionPhase::Body);
                        self.statements.push(TypedStatement::Output {
                            block: self.current_block,
                            position,
                            source_span: self.current_statement_span,
                            source_derived: true,
                            value: value_id,
                        });
                    }
                    Statement::If {
                        condition,
                        then_body,
                        else_body,
                    } => {
                        let condition_id = self.expression(condition)?;
                        let actual = self.type_of(condition_id);
                        if actual != SemanticType::Bool {
                            return Err(type_mismatch_for_expression(
                                SemanticType::Bool,
                                actual,
                                condition,
                            ));
                        }
                        let then_block = self.new_block();
                        let else_block = self.new_block();
                        let join_block = self.new_block();
                        self.terminate(
                            Terminator::Branch {
                                then_target: then_block,
                                else_target: else_block,
                            },
                            Some(condition_id),
                        );

                        let outer_types = self.value_types.clone();
                        let outer_bindings = self.binding_values.clone();
                        let outer_ids = self.binding_ids.clone();
                        let outer_mutability = self.binding_mutability.clone();

                        self.current_terminated = false;
                        self.switch_to(then_block);
                        self.compile_scoped_body(then_body, "if.then")?;
                        let then_terminated = self.current_terminated;
                        let then_bindings = self.binding_values.clone();
                        let then_predecessor = self.current_block;
                        if !then_terminated {
                            self.terminate(Terminator::Jump { target: join_block }, None);
                        }

                        self.value_types = outer_types.clone();
                        self.binding_values = outer_bindings.clone();
                        self.binding_ids = outer_ids.clone();
                        self.binding_mutability = outer_mutability.clone();
                        self.current_terminated = false;
                        self.switch_to(else_block);
                        self.compile_scoped_body(else_body, "if.else")?;
                        let else_terminated = self.current_terminated;
                        let else_bindings = self.binding_values.clone();
                        let else_predecessor = self.current_block;
                        if !else_terminated {
                            self.terminate(Terminator::Jump { target: join_block }, None);
                        }

                        self.value_types = outer_types;
                        self.binding_values = outer_bindings;
                        self.binding_ids = outer_ids;
                        self.binding_mutability = outer_mutability;
                        self.switch_to(join_block);
                        match (!then_terminated, !else_terminated) {
                            (true, true) => {
                                self.current_terminated = false;
                                let mutable_names: Vec<String> = self
                                    .binding_mutability
                                    .iter()
                                    .filter(|(_, mutability)| {
                                        **mutability == BindingMutability::Mutable
                                    })
                                    .map(|(name, _)| name.clone())
                                    .collect();
                                for name in mutable_names {
                                    let before =
                                        self.binding_values.get(&name).copied().ok_or_else(
                                            || CompileError::UndefinedName(name.clone()),
                                        )?;
                                    let then_value =
                                        then_bindings.get(&name).copied().unwrap_or(before);
                                    let else_value =
                                        else_bindings.get(&name).copied().unwrap_or(before);
                                    if then_value != else_value {
                                        let ty = self.value_types[&name];
                                        let binding = self.binding_ids[&name];
                                        let merged = self.define_binding_phi(
                                            ty,
                                            vec![
                                                (then_predecessor, then_value),
                                                (else_predecessor, else_value),
                                            ],
                                            binding,
                                        );
                                        self.binding_values.insert(name, merged);
                                    }
                                }
                            }
                            (true, false) => {
                                self.current_terminated = false;
                                self.binding_values = then_bindings;
                            }
                            (false, true) => {
                                self.current_terminated = false;
                                self.binding_values = else_bindings;
                            }
                            (false, false) => {
                                self.current_terminated = true;
                            }
                        }
                    }
                    Statement::ForRange {
                        name,
                        start,
                        end,
                        body,
                    } => {
                        if self.binding_ids.contains_key(name) {
                            return Err(CompileError::DuplicateBinding(name.clone()));
                        }
                        let start_id = self.expression(start)?;
                        let end_id = self.expression(end)?;
                        let start_type = self.type_of(start_id);
                        if start_type != SemanticType::Int {
                            return Err(type_mismatch_for_expression(
                                SemanticType::Int,
                                start_type,
                                start,
                            ));
                        }
                        let end_type = self.type_of(end_id);
                        if end_type != SemanticType::Int {
                            return Err(type_mismatch_for_expression(
                                SemanticType::Int,
                                end_type,
                                end,
                            ));
                        }

                        let preheader = self.current_block;
                        if self.binding_ids.contains_key(name) {
                            return Err(CompileError::DuplicateBinding(name.clone()));
                        }
                        let outer_binding_scopes = self.binding_scopes.clone();
                        let loop_scope = self.next_scope;
                        self.next_scope += 1;
                        let for_scope_name = format!("for.{name}.{loop_scope}");
                        self.emit(
                            Instruction::EnterScope {
                                name: for_scope_name.clone(),
                            },
                            Vec::new(),
                            None,
                        );
                        self.scope_stack.push(for_scope_name.clone());
                        self.emit(
                            Instruction::Declare {
                                name: name.clone(),
                                kind: ValueKind::Copy,
                                region: None,
                            },
                            vec![start_id],
                            None,
                        );

                        let header = self.new_block();
                        let body_block = self.new_block();
                        let latch = self.new_block();
                        let exit = self.new_block();
                        self.terminate(Terminator::Jump { target: header }, None);

                        self.switch_to(header);
                        let outer_types = self.value_types.clone();
                        let outer_bindings = self.binding_values.clone();
                        let outer_ids = self.binding_ids.clone();
                        let outer_mutability = self.binding_mutability.clone();

                        let index_id =
                            self.define_phi(SemanticType::Int, vec![(preheader, start_id)]);
                        let mut loop_binding_phis = BTreeMap::new();
                        for (binding_name, mutability) in &outer_mutability {
                            if *mutability != BindingMutability::Mutable {
                                continue;
                            }
                            let initial = outer_bindings[binding_name];
                            let ty = outer_types[binding_name];
                            let phi = self.define_binding_phi(
                                ty,
                                vec![(preheader, initial)],
                                outer_ids[binding_name],
                            );
                            loop_binding_phis.insert(binding_name.clone(), phi);
                            self.binding_values.insert(binding_name.clone(), phi);
                        }

                        let condition_id = self.define_value(
                            SemanticType::Bool,
                            TypedValueKind::Compare {
                                op: CompareOp::Less,
                                left: index_id,
                                right: end_id,
                            },
                        );
                        self.terminate(
                            Terminator::Branch {
                                then_target: body_block,
                                else_target: exit,
                            },
                            Some(condition_id),
                        );

                        self.value_types.insert(name.clone(), SemanticType::Int);
                        self.binding_values.insert(name.clone(), index_id);
                        let loop_binding = self.declare_binding(
                            name,
                            SemanticType::Int,
                            BindingMutability::Immutable,
                        );
                        let position = self.allocate_position(header, PositionPhase::Body);
                        self.statements.push(TypedStatement::Binding {
                            block: header,
                            position,
                            source_span: self.current_statement_span,
                            source_derived: true,
                            name: name.clone(),
                            binding: loop_binding,
                            value: index_id,
                        });

                        let loop_scope_depth = self.scope_stack.len();
                        self.loop_stack.push(LoopContext {
                            break_target: exit,
                            continue_target: latch,
                            break_scope_depth: loop_scope_depth,
                            continue_scope_depth: loop_scope_depth,
                            break_edges: Vec::new(),
                            continue_edges: Vec::new(),
                        });
                        self.current_terminated = false;
                        self.switch_to(body_block);
                        self.compile_scoped_body(body, &format!("for.body.{name}.{loop_scope}"))?;
                        let body_terminated = self.current_terminated;
                        let body_bindings = self.binding_values.clone();
                        let mut backedge_edges = Vec::new();
                        if !body_terminated {
                            let predecessor = self.current_block;
                            self.terminate(Terminator::Jump { target: latch }, None);
                            backedge_edges.push((predecessor, body_bindings));
                        }
                        let loop_context = self.loop_stack.pop().expect("for loop context exists");
                        backedge_edges.extend(loop_context.continue_edges);

                        if !backedge_edges.is_empty() {
                            self.switch_to(latch);
                            let one =
                                self.define_value(SemanticType::Int, TypedValueKind::Integer(1));
                            let next = self.define_value(
                                SemanticType::Int,
                                TypedValueKind::Binary {
                                    op: BinaryOp::Add,
                                    left: index_id,
                                    right: one,
                                },
                            );
                            self.add_loop_backedge_edges(
                                &loop_binding_phis,
                                &backedge_edges,
                                &outer_ids,
                                &outer_types,
                                latch,
                            );
                            self.terminate(Terminator::Jump { target: header }, None);
                            if let Some(phi) =
                                self.values.iter_mut().find(|value| value.id == index_id)
                            {
                                if let TypedValueKind::Phi { incoming, .. } = &mut phi.kind {
                                    incoming.push((latch, next));
                                }
                            }
                        }

                        self.value_types = outer_types.clone();
                        self.binding_values = outer_bindings;
                        self.binding_ids = outer_ids;
                        self.binding_scopes = outer_binding_scopes;
                        self.binding_mutability = outer_mutability;
                        for (binding_name, phi) in &loop_binding_phis {
                            self.binding_values.insert(binding_name.clone(), *phi);
                        }
                        self.switch_to(exit);
                        self.merge_loop_exit_values(
                            &loop_binding_phis,
                            header,
                            &loop_context.break_edges,
                            &outer_types,
                        );
                        self.emit(
                            Instruction::ExitScope {
                                name: for_scope_name,
                            },
                            Vec::new(),
                            None,
                        );
                        self.scope_stack.pop();
                        self.current_terminated = false;
                    }
                    Statement::While { condition, body } => {
                        let preheader = self.current_block;
                        let header = self.new_block();
                        let body_block = self.new_block();
                        let latch = self.new_block();
                        let exit = self.new_block();
                        self.terminate(Terminator::Jump { target: header }, None);

                        self.switch_to(header);
                        let outer_types = self.value_types.clone();
                        let outer_bindings = self.binding_values.clone();
                        let outer_ids = self.binding_ids.clone();
                        let outer_mutability = self.binding_mutability.clone();
                        let mut loop_binding_phis = BTreeMap::new();
                        for (binding_name, mutability) in &outer_mutability {
                            if *mutability != BindingMutability::Mutable {
                                continue;
                            }
                            let initial = outer_bindings[binding_name];
                            let ty = outer_types[binding_name];
                            let phi = self.define_binding_phi(
                                ty,
                                vec![(preheader, initial)],
                                outer_ids[binding_name],
                            );
                            loop_binding_phis.insert(binding_name.clone(), phi);
                            self.binding_values.insert(binding_name.clone(), phi);
                        }

                        // The condition is lowered at the header and reevaluated once
                        // on every loop test, including the initial test.
                        let condition_id = self.expression(condition)?;
                        let actual = self.type_of(condition_id);
                        if actual != SemanticType::Bool {
                            return Err(type_mismatch_for_expression(
                                SemanticType::Bool,
                                actual,
                                condition,
                            ));
                        }
                        let condition_predecessor = self.current_block;
                        self.terminate(
                            Terminator::Branch {
                                then_target: body_block,
                                else_target: exit,
                            },
                            Some(condition_id),
                        );

                        let loop_scope_depth = self.scope_stack.len();
                        self.loop_stack.push(LoopContext {
                            break_target: exit,
                            continue_target: latch,
                            break_scope_depth: loop_scope_depth,
                            continue_scope_depth: loop_scope_depth,
                            break_edges: Vec::new(),
                            continue_edges: Vec::new(),
                        });
                        self.current_terminated = false;
                        self.switch_to(body_block);
                        self.compile_scoped_body(body, "while.body")?;
                        let body_terminated = self.current_terminated;
                        let body_bindings = self.binding_values.clone();
                        let mut backedge_edges = Vec::new();
                        if !body_terminated {
                            let predecessor = self.current_block;
                            self.terminate(Terminator::Jump { target: latch }, None);
                            backedge_edges.push((predecessor, body_bindings));
                        }
                        let loop_context =
                            self.loop_stack.pop().expect("while loop context exists");
                        backedge_edges.extend(loop_context.continue_edges);

                        if !backedge_edges.is_empty() {
                            self.switch_to(latch);
                            self.add_loop_backedge_edges(
                                &loop_binding_phis,
                                &backedge_edges,
                                &outer_ids,
                                &outer_types,
                                latch,
                            );
                            self.terminate(Terminator::Jump { target: header }, None);
                        }

                        self.value_types = outer_types.clone();
                        self.binding_values = outer_bindings;
                        self.binding_ids = outer_ids;
                        self.binding_mutability = outer_mutability;
                        for (binding_name, phi) in &loop_binding_phis {
                            self.binding_values.insert(binding_name.clone(), *phi);
                        }
                        self.switch_to(exit);
                        self.merge_loop_exit_values(
                            &loop_binding_phis,
                            condition_predecessor,
                            &loop_context.break_edges,
                            &outer_types,
                        );
                        self.current_terminated = false;
                    }
                    Statement::Loop { body } => {
                        let preheader = self.current_block;
                        let header = self.new_block();
                        let body_block = self.new_block();
                        let latch = self.new_block();
                        let exit = self.new_block();
                        self.terminate(Terminator::Jump { target: header }, None);

                        self.switch_to(header);
                        let outer_types = self.value_types.clone();
                        let outer_bindings = self.binding_values.clone();
                        let outer_ids = self.binding_ids.clone();
                        let outer_mutability = self.binding_mutability.clone();
                        let mut loop_binding_phis = BTreeMap::new();
                        for (binding_name, mutability) in &outer_mutability {
                            if *mutability != BindingMutability::Mutable {
                                continue;
                            }
                            let initial = outer_bindings[binding_name];
                            let ty = outer_types[binding_name];
                            let phi = self.define_binding_phi(
                                ty,
                                vec![(preheader, initial)],
                                outer_ids[binding_name],
                            );
                            loop_binding_phis.insert(binding_name.clone(), phi);
                            self.binding_values.insert(binding_name.clone(), phi);
                        }

                        // The constant-true edge models an unconditional loop. A
                        // break statement adds the only executable route to its exit.
                        let always_true =
                            self.define_value(SemanticType::Bool, TypedValueKind::Boolean(true));
                        self.terminate(
                            Terminator::Branch {
                                then_target: body_block,
                                else_target: exit,
                            },
                            Some(always_true),
                        );

                        let loop_scope_depth = self.scope_stack.len();
                        self.loop_stack.push(LoopContext {
                            break_target: exit,
                            continue_target: latch,
                            break_scope_depth: loop_scope_depth,
                            continue_scope_depth: loop_scope_depth,
                            break_edges: Vec::new(),
                            continue_edges: Vec::new(),
                        });
                        self.current_terminated = false;
                        self.switch_to(body_block);
                        self.compile_scoped_body(body, "loop.body")?;
                        let body_terminated = self.current_terminated;
                        let body_bindings = self.binding_values.clone();
                        let mut backedge_edges = Vec::new();
                        if !body_terminated {
                            let predecessor = self.current_block;
                            self.terminate(Terminator::Jump { target: latch }, None);
                            backedge_edges.push((predecessor, body_bindings));
                        }
                        let loop_context = self.loop_stack.pop().expect("loop context exists");
                        backedge_edges.extend(loop_context.continue_edges);

                        if !backedge_edges.is_empty() {
                            self.switch_to(latch);
                            self.add_loop_backedge_edges(
                                &loop_binding_phis,
                                &backedge_edges,
                                &outer_ids,
                                &outer_types,
                                latch,
                            );
                            self.terminate(Terminator::Jump { target: header }, None);
                        }

                        self.value_types = outer_types.clone();
                        self.binding_values = outer_bindings;
                        self.binding_ids = outer_ids;
                        self.binding_mutability = outer_mutability;
                        for (binding_name, phi) in &loop_binding_phis {
                            self.binding_values.insert(binding_name.clone(), *phi);
                        }
                        self.switch_to(exit);
                        self.merge_loop_exit_values(
                            &loop_binding_phis,
                            header,
                            &loop_context.break_edges,
                            &outer_types,
                        );
                        self.current_terminated = false;
                    }
                    Statement::Break => self.emit_loop_control(true)?,
                    Statement::Continue => self.emit_loop_control(false)?,
                }
                Ok(())
            })();
            self.current_statement_span = previous;
            if let Err(error) = result {
                return Err(match span {
                    Some(span) => error.with_span(span),
                    None => error,
                });
            }
        }
        Ok(())
    }

    fn emit_loop_control(&mut self, is_break: bool) -> Result<(), CompileError> {
        let predecessor = self.current_block;
        let state = self.binding_values.clone();
        let (target, scope_depth) = {
            let Some(context) = self.loop_stack.last_mut() else {
                return Err(if is_break {
                    CompileError::BreakOutsideLoop
                } else {
                    CompileError::ContinueOutsideLoop
                });
            };
            if is_break {
                context.break_edges.push((predecessor, state));
                (context.break_target, context.break_scope_depth)
            } else {
                context.continue_edges.push((predecessor, state));
                (context.continue_target, context.continue_scope_depth)
            }
        };
        let scopes: Vec<String> = self
            .scope_stack
            .iter()
            .skip(scope_depth)
            .rev()
            .cloned()
            .collect();
        for scope in scopes {
            self.emit(Instruction::ExitScope { name: scope }, Vec::new(), None);
        }
        self.terminate(Terminator::Jump { target }, None);
        self.current_terminated = true;
        Ok(())
    }

    fn add_loop_backedge_edges(
        &mut self,
        loop_binding_phis: &BTreeMap<String, ValueId>,
        edges: &[(u32, BTreeMap<String, ValueId>)],
        binding_ids: &BTreeMap<String, BindingId>,
        binding_types: &BTreeMap<String, SemanticType>,
        latch: u32,
    ) {
        if edges.is_empty() {
            return;
        }
        for (binding_name, phi_id) in loop_binding_phis {
            let incoming: Vec<(u32, ValueId)> = edges
                .iter()
                .map(|(predecessor, values)| {
                    (
                        *predecessor,
                        values.get(binding_name).copied().unwrap_or(*phi_id),
                    )
                })
                .collect();
            let backedge_value = if incoming.len() == 1 && incoming[0].1 == *phi_id {
                // Preserve the previous iteration's value outside the header cache.
                let binding = binding_ids[binding_name];
                self.define_value_after_operation(
                    binding_types[binding_name],
                    TypedValueKind::ReadBinding {
                        name: binding_name.clone(),
                        binding,
                        source: *phi_id,
                    },
                    Instruction::Use {
                        name: binding_name.clone(),
                    },
                    vec![*phi_id],
                )
            } else if incoming.len() == 1 {
                incoming[0].1
            } else {
                self.define_binding_phi(
                    binding_types[binding_name],
                    incoming,
                    binding_ids[binding_name],
                )
            };
            if let Some(phi) = self.values.iter_mut().find(|value| value.id == *phi_id) {
                if let TypedValueKind::Phi { incoming, .. } = &mut phi.kind {
                    incoming.push((latch, backedge_value));
                }
            }
        }
    }

    fn merge_loop_exit_values(
        &mut self,
        loop_binding_phis: &BTreeMap<String, ValueId>,
        condition_predecessor: u32,
        break_edges: &[(u32, BTreeMap<String, ValueId>)],
        binding_types: &BTreeMap<String, SemanticType>,
    ) {
        if break_edges.is_empty() {
            return;
        }
        for (binding_name, header_phi) in loop_binding_phis {
            let mut incoming = vec![(condition_predecessor, *header_phi)];
            incoming.extend(break_edges.iter().map(|(predecessor, values)| {
                (
                    *predecessor,
                    values.get(binding_name).copied().unwrap_or(*header_phi),
                )
            }));
            let exit_phi = self.define_binding_phi(
                binding_types[binding_name],
                incoming,
                self.binding_ids[binding_name],
            );
            self.binding_values.insert(binding_name.clone(), exit_phi);
        }
    }

    fn compile_scoped_body(
        &mut self,
        statements: &[Statement],
        label: &str,
    ) -> Result<(), CompileError> {
        let saved_types = self.value_types.clone();
        let saved_bindings = self.binding_values.clone();
        let saved_ids = self.binding_ids.clone();
        let saved_binding_scopes = self.binding_scopes.clone();
        let saved_mutability = self.binding_mutability.clone();
        let saved_scopes = self.scope_stack.clone();
        let scope = self.next_scope;
        self.next_scope += 1;
        let scope_name = format!("{label}.{scope}");
        self.emit(
            Instruction::EnterScope {
                name: scope_name.clone(),
            },
            Vec::new(),
            None,
        );
        self.scope_stack.push(scope_name.clone());
        self.current_terminated = false;
        self.compile_statements(statements)?;
        let body_terminated = self.current_terminated;
        if !body_terminated {
            self.emit(
                Instruction::ExitScope { name: scope_name },
                Vec::new(),
                None,
            );
        }
        let updated_bindings = self.binding_values.clone();
        self.value_types = saved_types;
        self.binding_values = saved_bindings;
        self.binding_ids = saved_ids;
        self.binding_scopes = saved_binding_scopes;
        self.binding_mutability = saved_mutability;
        self.scope_stack = saved_scopes;
        for (name, mutability) in &self.binding_mutability {
            if *mutability == BindingMutability::Mutable {
                if let Some(value) = updated_bindings.get(name) {
                    self.binding_values.insert(name.clone(), *value);
                }
            }
        }
        self.current_terminated = body_terminated;
        Ok(())
    }
}

pub fn compile_source(source: &str) -> Result<TypedSemanticGraph, CompileError> {
    let parsed = parse(source).map_err(CompileError::Parse)?;
    lower_parsed(&parsed, source)
}

fn lower_parsed(program: &ParsedProgram, source: &str) -> Result<TypedSemanticGraph, CompileError> {
    let mut compiler = Compiler {
        next_node: 0,
        next_value: 0,
        next_block: 1,
        next_scope: 0,
        next_binding: 0,
        expression_nesting_depth: 0,
        body_positions: BTreeMap::new(),
        entry_positions: BTreeMap::new(),
        current_expression_span: None,
        current_statement_span: None,
        language_version: program.language_version,
        current_block: 0,
        current_terminated: false,
        scope_stack: Vec::new(),
        loop_stack: Vec::new(),
        value_types: BTreeMap::new(),
        binding_values: BTreeMap::new(),
        binding_ids: BTreeMap::new(),
        binding_scopes: BTreeMap::new(),
        binding_mutability: BTreeMap::new(),
        bindings: Vec::new(),
        blocks: vec![TypedBasicBlock {
            id: 0,
            operations: Vec::new(),
            branch_condition: None,
            terminator_source_span: None,
            terminator_source_derived: false,
            terminator: Terminator::Return,
        }],
        values: Vec::new(),
        statements: Vec::new(),
    };
    compiler.emit(
        Instruction::EnterScope {
            name: program.name.clone(),
        },
        Vec::new(),
        None,
    );
    compiler.scope_stack.push(program.name.clone());
    compiler.compile_statements(&program.statements)?;
    if !compiler.current_terminated {
        compiler.emit(
            Instruction::ExitScope {
                name: program.name.clone(),
            },
            Vec::new(),
            None,
        );
    }
    compiler.scope_stack.pop();

    let graph = TypedSemanticGraph {
        function_name: program.name.clone(),
        source_text: source.to_owned(),
        entry: 0,
        blocks: compiler.blocks,
        values: compiler.values,
        statements: compiler.statements,
        bindings: compiler.bindings,
        value_types: compiler.value_types,
    };
    graph
        .validate_values()
        .map_err(CompileError::InvalidGraph)?;
    Ok(graph)
}

/// Compile and check the typed graph; the checker consumes its CFG projection.
pub fn compile_and_check(
    source: &str,
    policy: &Policy,
) -> Result<TypedSemanticGraph, CompileCheckError> {
    let graph = compile_source(source).map_err(CompileCheckError::Compile)?;
    graph
        .validate_values()
        .map_err(CompileCheckError::ValueGraph)?;
    let cfg = graph.control_flow_graph();
    if let Err(diagnostic) = check_dataflow(&cfg, policy) {
        let span = diagnostic.block.and_then(|block_id| {
            let block = graph.blocks.iter().find(|block| block.id == block_id)?;
            diagnostic
                .semantic
                .as_ref()
                .and_then(|semantic| {
                    let mut operations: Vec<_> = block.operations.iter().collect();
                    operations.sort_by_key(|operation| operation.position);
                    operations
                        .get(semantic.instruction_index)
                        .and_then(|operation| operation.source_span)
                })
                .or(block.terminator_source_span)
        });
        return Err(CompileCheckError::SemanticAt { diagnostic, span });
    }
    Ok(graph)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileCheckError {
    Compile(CompileError),
    ValueGraph(ValueGraphError),
    Semantic(ControlFlowDiagnostic),
    SemanticAt {
        diagnostic: ControlFlowDiagnostic,
        span: Option<SourceSpan>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_unique_typed_ssa_values_for_expressions() {
        let graph = compile_and_check(
            "sprout main() { seed count: Int = 6 * (7 + 1); echo(count); }",
            &Policy::default(),
        )
        .unwrap();
        assert_eq!(graph.function_name, "main");
        assert_eq!(graph.value_types.get("count"), Some(&SemanticType::Int));
        assert!(
            matches!(&graph.blocks[0].operations.first().unwrap().operation,
            Instruction::EnterScope { name } if name == "main")
        );
        assert!(
            matches!(&graph.blocks[0].operations.last().unwrap().operation,
            Instruction::ExitScope { name } if name == "main")
        );
        assert_eq!(graph.values.len(), 6);
        assert_eq!(
            graph
                .values
                .iter()
                .map(|v| v.id)
                .collect::<BTreeSet<_>>()
                .len(),
            graph.values.len()
        );
        assert!(graph.values.iter().any(
            |v| matches!(&v.kind, TypedValueKind::ReadBinding { source, .. } if *source != v.id)
        ));
        assert!(graph.validate_values().is_ok());
    }

    #[test]
    fn records_stable_binding_identity_and_mutability_in_typed_ir() {
        let graph = compile_and_check(
            "genesis 1; sprout main() { let mut count: Int = 1; count = count + 1; echo(count); }",
            &Policy::default(),
        )
        .unwrap();
        assert_eq!(graph.bindings.len(), 1);
        let binding = &graph.bindings[0];
        assert_eq!(binding.name, "count");
        assert_eq!(binding.ty, SemanticType::Int);
        assert_eq!(binding.mutability, BindingMutability::Mutable);
        assert!(graph.statements.iter().any(|statement| matches!(
            statement,
            TypedStatement::Assignment { binding: assigned, .. } if *assigned == binding.id
        )));
        assert!(graph.values.iter().any(|value| matches!(
            &value.kind,
            TypedValueKind::ReadBinding { binding: read, .. } if *read == binding.id
        )));
    }

    #[test]
    fn rejects_assignment_to_immutable_binding_during_lowering() {
        let error = compile_source("genesis 1; sprout main() { seed count: Int = 1; count = 2; }")
            .unwrap_err();
        assert!(matches!(error, CompileError::AtSpan { error, .. }
            if matches!(error.as_ref(), CompileError::AssignmentToImmutable(name) if name == "count")));
    }

    #[test]
    fn rejects_undefined_names_during_typed_lowering() {
        let error =
            compile_and_check("sprout main() { echo(missing); }", &Policy::default()).unwrap_err();
        assert!(
            matches!(error, CompileCheckError::Compile(CompileError::AtSpan { error, .. })
            if matches!(error.as_ref(), CompileError::UndefinedName(_)))
        );
    }

    fn phi_test_blocks() -> Vec<TypedBasicBlock> {
        vec![
            TypedBasicBlock {
                id: 0,
                operations: vec![],
                branch_condition: Some(ValueId(100)),
                terminator_source_span: None,
                terminator_source_derived: false,
                terminator: Terminator::Branch {
                    then_target: 1,
                    else_target: 2,
                },
            },
            TypedBasicBlock {
                id: 1,
                operations: vec![],
                branch_condition: None,
                terminator_source_span: None,
                terminator_source_derived: false,
                terminator: Terminator::Jump { target: 3 },
            },
            TypedBasicBlock {
                id: 2,
                operations: vec![],
                branch_condition: None,
                terminator_source_span: None,
                terminator_source_derived: false,
                terminator: Terminator::Jump { target: 3 },
            },
            TypedBasicBlock {
                id: 3,
                operations: vec![],
                branch_condition: None,
                terminator_source_span: None,
                terminator_source_derived: false,
                terminator: Terminator::Return,
            },
        ]
    }

    #[test]
    fn validates_explicit_phi_merge_nodes_before_their_incoming_definitions() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(),
            source_text: String::new(),
            entry: 0,
            blocks: phi_test_blocks(),
            values: vec![
                TypedValue {
                    id: ValueId(100),
                    ty: SemanticType::Bool,
                    defining_block: 0,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Boolean(true),
                },
                TypedValue {
                    id: ValueId(2),
                    ty: SemanticType::Int,
                    defining_block: 3,
                    position: BlockPosition::entry(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Phi {
                        binding: None,
                        incoming: vec![(1, ValueId(0)), (2, ValueId(1))],
                    },
                },
                TypedValue {
                    id: ValueId(0),
                    ty: SemanticType::Int,
                    defining_block: 1,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(1),
                },
                TypedValue {
                    id: ValueId(1),
                    ty: SemanticType::Int,
                    defining_block: 2,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(2),
                },
            ],
            statements: vec![],
            bindings: vec![],
            value_types: BTreeMap::new(),
        };
        assert_eq!(graph.validate_values(), Ok(()));
    }

    #[test]
    fn rejects_phi_with_duplicate_predecessor() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(),
            source_text: String::new(),
            entry: 0,
            blocks: phi_test_blocks(),
            values: vec![
                TypedValue {
                    id: ValueId(100),
                    ty: SemanticType::Bool,
                    defining_block: 0,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Boolean(true),
                },
                TypedValue {
                    id: ValueId(0),
                    ty: SemanticType::Int,
                    defining_block: 1,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(1),
                },
                TypedValue {
                    id: ValueId(1),
                    ty: SemanticType::Int,
                    defining_block: 2,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(2),
                },
                TypedValue {
                    id: ValueId(2),
                    ty: SemanticType::Int,
                    defining_block: 3,
                    position: BlockPosition::entry(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Phi {
                        binding: None,
                        incoming: vec![(1, ValueId(0)), (1, ValueId(1))],
                    },
                },
            ],
            statements: vec![],
            bindings: vec![],
            value_types: BTreeMap::new(),
        };
        assert!(matches!(
            graph.validate_values(),
            Err(ValueGraphError::DuplicatePhiPredecessor { .. })
        ));
    }

    #[test]
    fn rejects_phi_missing_a_predecessor_input() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(),
            source_text: String::new(),
            entry: 0,
            blocks: phi_test_blocks(),
            values: vec![
                TypedValue {
                    id: ValueId(100),
                    ty: SemanticType::Bool,
                    defining_block: 0,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Boolean(true),
                },
                TypedValue {
                    id: ValueId(0),
                    ty: SemanticType::Int,
                    defining_block: 1,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(1),
                },
                TypedValue {
                    id: ValueId(1),
                    ty: SemanticType::Int,
                    defining_block: 3,
                    position: BlockPosition::entry(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Phi {
                        binding: None,
                        incoming: vec![(1, ValueId(0))],
                    },
                },
            ],
            statements: vec![],
            bindings: vec![],
            value_types: BTreeMap::new(),
        };
        assert!(matches!(
            graph.validate_values(),
            Err(ValueGraphError::IncompletePhi { .. })
        ));
    }

    #[test]
    fn rejects_phi_with_no_predecessor_inputs() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(),
            source_text: String::new(),
            entry: 0,
            blocks: vec![
                TypedBasicBlock {
                    id: 0,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Return,
                },
                TypedBasicBlock {
                    id: 1,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Return,
                },
            ],
            values: vec![TypedValue {
                id: ValueId(0),
                ty: SemanticType::Int,
                defining_block: 1,
                position: BlockPosition::entry(0),
                source_span: None,
                source_derived: false,
                kind: TypedValueKind::Phi {
                    binding: None,
                    incoming: vec![],
                },
            }],
            statements: vec![],
            bindings: vec![],
            value_types: BTreeMap::new(),
        };
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::InvalidUnreachablePhi(ValueId(0))),
        );
    }

    #[test]
    fn accepts_phi_inputs_from_a_common_dominator_on_each_incoming_edge() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(),
            source_text: String::new(),
            entry: 0,
            blocks: phi_test_blocks(),
            values: vec![
                TypedValue {
                    id: ValueId(100),
                    ty: SemanticType::Bool,
                    defining_block: 0,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Boolean(true),
                },
                TypedValue {
                    id: ValueId(0),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(1),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(41),
                },
                TypedValue {
                    id: ValueId(1),
                    ty: SemanticType::Int,
                    defining_block: 3,
                    position: BlockPosition::entry(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Phi {
                        binding: None,
                        incoming: vec![(1, ValueId(0)), (2, ValueId(0))],
                    },
                },
            ],
            statements: vec![],
            bindings: vec![],
            value_types: BTreeMap::new(),
        };
        assert_eq!(graph.validate_values(), Ok(()));
    }

    #[test]
    fn accepts_ordinary_use_from_a_dominating_block() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(),
            source_text: String::new(),
            entry: 0,
            blocks: vec![
                TypedBasicBlock {
                    id: 0,
                    operations: vec![],
                    branch_condition: Some(ValueId(100)),
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Branch {
                        then_target: 1,
                        else_target: 2,
                    },
                },
                TypedBasicBlock {
                    id: 1,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Jump { target: 3 },
                },
                TypedBasicBlock {
                    id: 2,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Jump { target: 3 },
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
                    id: ValueId(100),
                    ty: SemanticType::Bool,
                    defining_block: 0,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Boolean(true),
                },
                TypedValue {
                    id: ValueId(0),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(1),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(7),
                },
                TypedValue {
                    id: ValueId(1),
                    ty: SemanticType::Int,
                    defining_block: 1,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Binary {
                        op: BinaryOp::Add,
                        left: ValueId(0),
                        right: ValueId(0),
                    },
                },
            ],
            statements: vec![],
            bindings: vec![],
            value_types: BTreeMap::new(),
        };
        assert_eq!(graph.validate_values(), Ok(()));
    }

    #[test]
    fn rejects_value_from_one_branch_used_in_the_other_branch() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(),
            source_text: String::new(),
            entry: 0,
            blocks: vec![
                TypedBasicBlock {
                    id: 0,
                    operations: vec![],
                    branch_condition: Some(ValueId(100)),
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Branch {
                        then_target: 1,
                        else_target: 2,
                    },
                },
                TypedBasicBlock {
                    id: 1,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Jump { target: 3 },
                },
                TypedBasicBlock {
                    id: 2,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Jump { target: 3 },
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
                    id: ValueId(100),
                    ty: SemanticType::Bool,
                    defining_block: 0,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Boolean(true),
                },
                TypedValue {
                    id: ValueId(0),
                    ty: SemanticType::Int,
                    defining_block: 1,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(7),
                },
                TypedValue {
                    id: ValueId(1),
                    ty: SemanticType::Int,
                    defining_block: 2,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Binary {
                        op: BinaryOp::Add,
                        left: ValueId(0),
                        right: ValueId(0),
                    },
                },
            ],
            statements: vec![],
            bindings: vec![],
            value_types: BTreeMap::new(),
        };
        assert!(matches!(
            graph.validate_values(),
            Err(ValueGraphError::NonDominatingValue {
                value: ValueId(1),
                operand: ValueId(0)
            })
        ));
    }

    #[test]
    fn rejects_malformed_cfg_before_value_validation() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(),
            source_text: String::new(),
            entry: 0,
            blocks: vec![TypedBasicBlock {
                id: 0,
                operations: vec![],
                branch_condition: None,
                terminator_source_span: None,
                terminator_source_derived: false,
                terminator: Terminator::Jump { target: 99 },
            }],
            values: vec![],
            statements: vec![],
            bindings: vec![],
            value_types: BTreeMap::new(),
        };
        assert!(matches!(
            graph.validate_values(),
            Err(ValueGraphError::InvalidControlFlow(
                DominanceError::MissingTarget {
                    from: 0,
                    target: 99
                }
            ))
        ));
    }

    #[test]
    fn rejects_branch_without_typed_condition() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(),
            source_text: String::new(),
            entry: 0,
            blocks: vec![
                TypedBasicBlock {
                    id: 0,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Branch {
                        then_target: 1,
                        else_target: 2,
                    },
                },
                TypedBasicBlock {
                    id: 1,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Return,
                },
                TypedBasicBlock {
                    id: 2,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Return,
                },
            ],
            values: vec![],
            statements: vec![],
            bindings: vec![],
            value_types: BTreeMap::new(),
        };
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::MissingBranchCondition(0))
        );
    }

    #[test]
    fn rejects_statement_assigned_to_unknown_block() {
        let graph = TypedSemanticGraph {
            function_name: "test".into(),
            source_text: String::new(),
            entry: 0,
            blocks: vec![TypedBasicBlock {
                id: 0,
                operations: vec![],
                branch_condition: None,
                terminator_source_span: None,
                terminator_source_derived: false,
                terminator: Terminator::Return,
            }],
            values: vec![TypedValue {
                id: ValueId(0),
                ty: SemanticType::Int,
                defining_block: 0,
                position: BlockPosition::body(0),
                source_span: None,
                source_derived: false,
                kind: TypedValueKind::Integer(7),
            }],
            statements: vec![TypedStatement::Output {
                block: 99,
                position: BlockPosition::body(0),
                source_span: None,
                source_derived: false,
                value: ValueId(0),
            }],
            bindings: vec![],
            value_types: BTreeMap::new(),
        };
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::UnknownStatementBlock {
                value: ValueId(0),
                block: 99
            }),
        );
    }

    fn simple_positioned_graph() -> TypedSemanticGraph {
        TypedSemanticGraph {
            function_name: "positions".into(),
            source_text: String::new(),
            entry: 0,
            blocks: vec![TypedBasicBlock {
                id: 0,
                operations: vec![],
                branch_condition: None,
                terminator_source_span: None,
                terminator_source_derived: false,
                terminator: Terminator::Return,
            }],
            values: vec![
                TypedValue {
                    id: ValueId(0),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(4),
                },
                TypedValue {
                    id: ValueId(1),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(1),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Binary {
                        op: BinaryOp::Add,
                        left: ValueId(0),
                        right: ValueId(0),
                    },
                },
            ],
            statements: vec![TypedStatement::Output {
                block: 0,
                position: BlockPosition::body(2),
                source_span: None,
                source_derived: false,
                value: ValueId(1),
            }],
            bindings: vec![],
            value_types: BTreeMap::new(),
        }
    }

    #[test]
    fn rejects_duplicate_positions_across_typed_values() {
        let mut graph = simple_positioned_graph();
        graph.values[1].position = BlockPosition::body(0);
        assert!(matches!(
            graph.validate_values(),
            Err(ValueGraphError::DuplicatePosition {
                block: 0,
                position: BlockPosition {
                    phase: PositionPhase::Body,
                    ordinal: 0
                }
            })
        ));
    }

    #[test]
    fn rejects_value_and_statement_position_collision() {
        let mut graph = simple_positioned_graph();
        graph.statements[0] = TypedStatement::Output {
            block: 0,
            position: BlockPosition::body(1),
            source_span: None,
            source_derived: false,
            value: ValueId(1),
        };
        assert!(matches!(
            graph.validate_values(),
            Err(ValueGraphError::DuplicatePosition { block: 0, .. })
        ));
    }

    #[test]
    fn rejects_non_dense_block_positions() {
        let mut graph = simple_positioned_graph();
        graph.statements[0] = TypedStatement::Output {
            block: 0,
            position: BlockPosition::body(4),
            source_span: None,
            source_derived: false,
            value: ValueId(1),
        };
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::NonDensePositions {
                block: 0,
                phase: PositionPhase::Body,
            })
        );
    }

    #[test]
    fn rejects_same_block_use_when_definition_position_is_later() {
        let mut graph = simple_positioned_graph();
        graph.values[0].position = BlockPosition::body(2);
        graph.values[1].position = BlockPosition::body(1);
        graph.statements[0] = TypedStatement::Output {
            block: 0,
            position: BlockPosition::body(3),
            source_span: None,
            source_derived: false,
            value: ValueId(1),
        };
        assert!(matches!(
            graph.validate_values(),
            Err(ValueGraphError::NonDominatingValue {
                value: ValueId(1),
                operand: ValueId(0)
            })
        ));
    }

    #[test]
    fn rejects_statement_reference_to_a_later_same_block_definition() {
        let mut graph = simple_positioned_graph();
        graph.values[1].position = BlockPosition::body(2);
        graph.statements[0] = TypedStatement::Output {
            block: 0,
            position: BlockPosition::body(1),
            source_span: None,
            source_derived: false,
            value: ValueId(1),
        };
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::StatementValueNotAvailable {
                value: ValueId(1),
                block: 0,
            })
        );
    }

    #[test]
    fn rejects_phi_not_positioned_at_block_entry() {
        let mut graph = simple_positioned_graph();
        graph.values[0].kind = TypedValueKind::Phi {
            binding: None,
            incoming: vec![],
        };
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::InvalidValuePosition(ValueId(0)))
        );
    }

    #[test]
    fn rejects_reversed_source_spans() {
        let mut graph = simple_positioned_graph();
        graph.source_text = "abcdef".into();
        graph.values[0].source_derived = true;
        graph.values[0].source_span = Some(SourceSpan::new(5, 2));
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::InvalidValueSourceSpan(ValueId(0)))
        );
    }

    #[test]
    fn graph_value_vector_order_does_not_define_ssa_order() {
        let mut graph = simple_positioned_graph();
        graph.values.reverse();
        assert_eq!(graph.validate_values(), Ok(()));
    }

    #[test]
    fn rejects_non_phi_value_in_entry_position() {
        let mut graph = simple_positioned_graph();
        graph.values[0].position = BlockPosition::entry(0);
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::InvalidValuePosition(ValueId(0)))
        );
    }

    #[test]
    fn operation_vector_order_does_not_define_semantic_instruction_order() {
        let mut graph = simple_positioned_graph();
        graph.blocks[0].operations = vec![
            TypedOperation {
                id: SemanticNodeId(21),
                block: 0,
                position: BlockPosition::body(4),
                source_span: None,
                source_derived: false,
                operation: Instruction::ExitScope {
                    name: "scope".into(),
                },
                input_values: vec![],
                output_value: None,
            },
            TypedOperation {
                id: SemanticNodeId(20),
                block: 0,
                position: BlockPosition::body(3),
                source_span: None,
                source_derived: false,
                operation: Instruction::EnterScope {
                    name: "scope".into(),
                },
                input_values: vec![],
                output_value: None,
            },
        ];
        assert_eq!(graph.validate_values(), Ok(()));
        let cfg = graph.control_flow_graph();
        let instructions = &cfg.blocks[0].instructions;
        assert!(matches!(&instructions[0], Instruction::EnterScope { .. }));
        assert!(matches!(&instructions[1], Instruction::ExitScope { .. }));
    }

    #[test]
    fn rejects_operation_attached_to_the_wrong_block() {
        let mut graph = simple_positioned_graph();
        graph.blocks[0].operations.push(TypedOperation {
            id: SemanticNodeId(7),
            block: 9,
            position: BlockPosition::body(3),
            source_span: None,
            source_derived: false,
            operation: Instruction::EnterScope {
                name: "wrong".into(),
            },
            input_values: vec![],
            output_value: None,
        });
        assert!(matches!(
            graph.validate_values(),
            Err(ValueGraphError::UnknownOperationBlock {
                operation: SemanticNodeId(7),
                block: 9
            })
        ));
    }

    #[test]
    fn rejects_operation_input_defined_after_the_operation() {
        let mut graph = simple_positioned_graph();
        graph.blocks[0].operations.push(TypedOperation {
            id: SemanticNodeId(8),
            block: 0,
            position: BlockPosition::body(1),
            source_span: None,
            source_derived: false,
            operation: Instruction::Declare {
                name: "later".into(),
                kind: ValueKind::Copy,
                region: None,
            },
            input_values: vec![ValueId(1)],
            output_value: None,
        });
        graph.values[1].position = BlockPosition::body(2);
        graph.statements[0] = TypedStatement::Output {
            block: 0,
            position: BlockPosition::body(3),
            source_span: None,
            source_derived: false,
            value: ValueId(1),
        };
        assert!(matches!(
            graph.validate_values(),
            Err(ValueGraphError::OperationInputNotAvailable {
                operation: SemanticNodeId(8),
                value: ValueId(1)
            })
        ));
    }

    #[test]
    fn rejects_use_operation_without_its_required_output() {
        let mut graph = simple_positioned_graph();
        graph.blocks[0].operations.push(TypedOperation {
            id: SemanticNodeId(15),
            block: 0,
            position: BlockPosition::body(3),
            source_span: None,
            source_derived: false,
            operation: Instruction::Use { name: "x".into() },
            input_values: vec![ValueId(0)],
            output_value: None,
        });
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::OperationOutputMismatch(SemanticNodeId(15)))
        );
    }

    #[test]
    fn rejects_binding_phi_with_stale_predecessor_version() {
        let mut graph = TypedSemanticGraph {
            function_name: "stale-phi-input".into(),
            source_text: String::new(),
            entry: 0,
            blocks: vec![
                TypedBasicBlock {
                    id: 0,
                    operations: vec![],
                    branch_condition: Some(ValueId(10)),
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Branch {
                        then_target: 1,
                        else_target: 2,
                    },
                },
                TypedBasicBlock {
                    id: 1,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Jump { target: 3 },
                },
                TypedBasicBlock {
                    id: 2,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Jump { target: 3 },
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
                    id: ValueId(10),
                    ty: SemanticType::Bool,
                    defining_block: 0,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Boolean(true),
                },
                TypedValue {
                    id: ValueId(0),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(1),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(1),
                },
                TypedValue {
                    id: ValueId(1),
                    ty: SemanticType::Int,
                    defining_block: 1,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(2),
                },
                TypedValue {
                    id: ValueId(2),
                    ty: SemanticType::Int,
                    defining_block: 3,
                    position: BlockPosition::entry(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Phi {
                        binding: Some(BindingId(0)),
                        incoming: vec![(1, ValueId(0)), (2, ValueId(0))],
                    },
                },
                TypedValue {
                    id: ValueId(3),
                    ty: SemanticType::Int,
                    defining_block: 3,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::ReadBinding {
                        name: "x".into(),
                        binding: BindingId(0),
                        source: ValueId(2),
                    },
                },
            ],
            statements: vec![
                TypedStatement::Binding {
                    block: 0,
                    position: BlockPosition::body(2),
                    source_span: None,
                    source_derived: false,
                    name: "x".into(),
                    binding: BindingId(0),
                    value: ValueId(0),
                },
                TypedStatement::Assignment {
                    block: 1,
                    position: BlockPosition::body(1),
                    source_span: None,
                    source_derived: false,
                    name: "x".into(),
                    binding: BindingId(0),
                    value: ValueId(1),
                },
                TypedStatement::Output {
                    block: 3,
                    position: BlockPosition::body(2),
                    source_span: None,
                    source_derived: false,
                    value: ValueId(3),
                },
            ],
            bindings: vec![TypedBinding {
                id: BindingId(0),
                name: "x".into(),
                ty: SemanticType::Int,
                mutability: BindingMutability::Mutable,
            }],
            value_types: BTreeMap::new(),
        };
        graph.blocks[3].operations.push(TypedOperation {
            id: SemanticNodeId(32),
            block: 3,
            position: BlockPosition::body(1),
            source_span: None,
            source_derived: false,
            operation: Instruction::Use { name: "x".into() },
            input_values: vec![ValueId(2)],
            output_value: Some(ValueId(3)),
        });
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::PhiBindingInputMismatch {
                phi: ValueId(2),
                binding: BindingId(0),
                predecessor: 1,
                expected: Some(ValueId(1)),
                actual: ValueId(0),
            })
        );
    }

    #[test]
    fn rejects_use_when_its_source_is_defined_after_the_operation() {
        let mut graph = TypedSemanticGraph {
            function_name: "use-before-source".into(),
            source_text: String::new(),
            entry: 0,
            blocks: vec![TypedBasicBlock {
                id: 0,
                operations: vec![],
                branch_condition: None,
                terminator_source_span: None,
                terminator_source_derived: false,
                terminator: Terminator::Return,
            }],
            values: vec![
                TypedValue {
                    id: ValueId(0),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(3),
                },
                TypedValue {
                    id: ValueId(1),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(3),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(4),
                },
                TypedValue {
                    id: ValueId(2),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(4),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::ReadBinding {
                        name: "x".into(),
                        binding: BindingId(0),
                        source: ValueId(1),
                    },
                },
            ],
            statements: vec![
                TypedStatement::Binding {
                    block: 0,
                    position: BlockPosition::body(1),
                    source_span: None,
                    source_derived: false,
                    name: "x".into(),
                    binding: BindingId(0),
                    value: ValueId(0),
                },
                TypedStatement::Output {
                    block: 0,
                    position: BlockPosition::body(5),
                    source_span: None,
                    source_derived: false,
                    value: ValueId(2),
                },
            ],
            bindings: vec![TypedBinding {
                id: BindingId(0),
                name: "x".into(),
                ty: SemanticType::Int,
                mutability: BindingMutability::Immutable,
            }],
            value_types: BTreeMap::new(),
        };
        graph.blocks[0].operations.push(TypedOperation {
            id: SemanticNodeId(30),
            block: 0,
            position: BlockPosition::body(2),
            source_span: None,
            source_derived: false,
            operation: Instruction::Use { name: "x".into() },
            input_values: vec![ValueId(1)],
            output_value: Some(ValueId(2)),
        });
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::OperationInputNotAvailable {
                operation: SemanticNodeId(30),
                value: ValueId(1)
            })
        );
    }

    #[test]
    fn rejects_use_of_a_stale_ssa_version_after_assignment() {
        let mut graph = TypedSemanticGraph {
            function_name: "stale-use".into(),
            source_text: String::new(),
            entry: 0,
            blocks: vec![TypedBasicBlock {
                id: 0,
                operations: vec![],
                branch_condition: None,
                terminator_source_span: None,
                terminator_source_derived: false,
                terminator: Terminator::Return,
            }],
            values: vec![
                TypedValue {
                    id: ValueId(0),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(3),
                },
                TypedValue {
                    id: ValueId(1),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(2),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(4),
                },
                TypedValue {
                    id: ValueId(2),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(5),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::ReadBinding {
                        name: "x".into(),
                        binding: BindingId(0),
                        source: ValueId(0),
                    },
                },
            ],
            statements: vec![
                TypedStatement::Binding {
                    block: 0,
                    position: BlockPosition::body(1),
                    source_span: None,
                    source_derived: false,
                    name: "x".into(),
                    binding: BindingId(0),
                    value: ValueId(0),
                },
                TypedStatement::Assignment {
                    block: 0,
                    position: BlockPosition::body(3),
                    source_span: None,
                    source_derived: false,
                    name: "x".into(),
                    binding: BindingId(0),
                    value: ValueId(1),
                },
                TypedStatement::Output {
                    block: 0,
                    position: BlockPosition::body(6),
                    source_span: None,
                    source_derived: false,
                    value: ValueId(2),
                },
            ],
            bindings: vec![TypedBinding {
                id: BindingId(0),
                name: "x".into(),
                ty: SemanticType::Int,
                mutability: BindingMutability::Mutable,
            }],
            value_types: BTreeMap::new(),
        };
        graph.blocks[0].operations.push(TypedOperation {
            id: SemanticNodeId(31),
            block: 0,
            position: BlockPosition::body(4),
            source_span: None,
            source_derived: false,
            operation: Instruction::Use { name: "x".into() },
            input_values: vec![ValueId(0)],
            output_value: Some(ValueId(2)),
        });
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::OperationUseSourceMismatch {
                operation: SemanticNodeId(31),
                binding: BindingId(0),
                expected: ValueId(1),
                actual: ValueId(0),
            })
        );
    }

    #[test]
    fn rejects_read_binding_without_use_operation_even_when_binding_version_is_stale() {
        let graph = TypedSemanticGraph {
            function_name: "orphan-stale-read".into(),
            source_text: String::new(),
            entry: 0,
            blocks: vec![TypedBasicBlock {
                id: 0,
                operations: vec![],
                branch_condition: None,
                terminator_source_span: None,
                terminator_source_derived: false,
                terminator: Terminator::Return,
            }],
            values: vec![
                TypedValue {
                    id: ValueId(0),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(3),
                },
                TypedValue {
                    id: ValueId(1),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(2),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(4),
                },
                TypedValue {
                    id: ValueId(2),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(5),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::ReadBinding {
                        name: "x".into(),
                        binding: BindingId(0),
                        source: ValueId(0),
                    },
                },
            ],
            statements: vec![
                TypedStatement::Binding {
                    block: 0,
                    position: BlockPosition::body(1),
                    source_span: None,
                    source_derived: false,
                    name: "x".into(),
                    binding: BindingId(0),
                    value: ValueId(0),
                },
                TypedStatement::Assignment {
                    block: 0,
                    position: BlockPosition::body(3),
                    source_span: None,
                    source_derived: false,
                    name: "x".into(),
                    binding: BindingId(0),
                    value: ValueId(1),
                },
                TypedStatement::Output {
                    block: 0,
                    position: BlockPosition::body(6),
                    source_span: None,
                    source_derived: false,
                    value: ValueId(2),
                },
            ],
            bindings: vec![TypedBinding {
                id: BindingId(0),
                name: "x".into(),
                ty: SemanticType::Int,
                mutability: BindingMutability::Mutable,
            }],
            value_types: BTreeMap::new(),
        };
        // Deliberately omit the Use operation that would normally validate
        // ReadBinding(source=ValueId(0)) against the post-assignment version.
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::ReadBindingWithoutUse(ValueId(2)))
        );
    }

    #[test]
    fn rejects_duplicate_use_operations_for_one_read_binding() {
        // Derive a valid graph with one binding read, then duplicate its Use.
        let mut graph = compile_source("sprout main() { seed x: Int = 1; echo(x); }").unwrap();
        let read_id = graph
            .values
            .iter()
            .find_map(|value| {
                matches!(&value.kind, TypedValueKind::ReadBinding { .. }).then_some(value.id)
            })
            .expect("compiled name read exists");
        let block = graph
            .blocks
            .iter_mut()
            .find(|block| {
                block
                    .operations
                    .iter()
                    .any(|operation| operation.output_value == Some(read_id))
            })
            .expect("read operation block exists");
        let mut duplicate = block
            .operations
            .iter()
            .find(|operation| operation.output_value == Some(read_id))
            .expect("read operation exists")
            .clone();
        duplicate.id = SemanticNodeId(999);
        duplicate.position = BlockPosition::body(99);
        block.operations.push(duplicate);
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::DuplicateReadBindingUse(read_id))
        );
    }

    #[test]
    fn rejects_declare_operation_without_a_matching_binding_statement() {
        let mut graph = simple_positioned_graph();
        graph.blocks[0].operations.push(TypedOperation {
            id: SemanticNodeId(16),
            block: 0,
            position: BlockPosition::body(3),
            source_span: None,
            source_derived: false,
            operation: Instruction::Declare {
                name: "orphan".into(),
                kind: ValueKind::Copy,
                region: None,
            },
            input_values: vec![ValueId(0)],
            output_value: None,
        });
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::OperationBindingMismatch(SemanticNodeId(
                16
            )))
        );
    }

    #[test]
    fn rejects_operation_instruction_input_arity_mismatch() {
        let mut graph = simple_positioned_graph();
        graph.blocks[0].operations.push(TypedOperation {
            id: SemanticNodeId(9),
            block: 0,
            position: BlockPosition::body(3),
            source_span: None,
            source_derived: false,
            operation: Instruction::Declare {
                name: "x".into(),
                kind: ValueKind::Copy,
                region: None,
            },
            input_values: vec![],
            output_value: None,
        });
        assert!(matches!(
            graph.validate_values(),
            Err(ValueGraphError::OperationInputCountMismatch {
                operation: SemanticNodeId(9),
                expected: 1,
                actual: 0
            })
        ));
    }

    #[test]
    fn rejects_duplicate_operation_identity() {
        let mut graph = simple_positioned_graph();
        graph.blocks[0].operations = vec![
            TypedOperation {
                id: SemanticNodeId(10),
                block: 0,
                position: BlockPosition::body(3),
                source_span: None,
                source_derived: false,
                operation: Instruction::EnterScope { name: "a".into() },
                input_values: vec![],
                output_value: None,
            },
            TypedOperation {
                id: SemanticNodeId(10),
                block: 0,
                position: BlockPosition::body(4),
                source_span: None,
                source_derived: false,
                operation: Instruction::ExitScope { name: "a".into() },
                input_values: vec![],
                output_value: None,
            },
        ];
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::DuplicateOperation(SemanticNodeId(10)))
        );
    }

    #[test]
    fn rejects_operation_and_statement_position_collision() {
        let mut graph = simple_positioned_graph();
        graph.blocks[0].operations.push(TypedOperation {
            id: SemanticNodeId(12),
            block: 0,
            position: BlockPosition::body(2),
            source_span: None,
            source_derived: false,
            operation: Instruction::EnterScope {
                name: "collision".into(),
            },
            input_values: vec![],
            output_value: None,
        });
        assert!(matches!(
            graph.validate_values(),
            Err(ValueGraphError::DuplicatePosition {
                block: 0,
                position: BlockPosition {
                    phase: PositionPhase::Body,
                    ordinal: 2
                }
            })
        ));
    }

    #[test]
    fn rejects_operation_output_defined_before_its_operation() {
        let mut graph = TypedSemanticGraph {
            function_name: "operation-output".into(),
            source_text: String::new(),
            entry: 0,
            blocks: vec![TypedBasicBlock {
                id: 0,
                operations: vec![],
                branch_condition: None,
                terminator_source_span: None,
                terminator_source_derived: false,
                terminator: Terminator::Return,
            }],
            values: vec![
                TypedValue {
                    id: ValueId(0),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(1),
                },
                TypedValue {
                    id: ValueId(1),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::body(1),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::ReadBinding {
                        name: "x".into(),
                        binding: BindingId(0),
                        source: ValueId(0),
                    },
                },
            ],
            statements: vec![TypedStatement::Output {
                block: 0,
                position: BlockPosition::body(3),
                source_span: None,
                source_derived: false,
                value: ValueId(1),
            }],
            bindings: vec![TypedBinding {
                id: BindingId(0),
                name: "x".into(),
                ty: SemanticType::Int,
                mutability: BindingMutability::Immutable,
            }],
            value_types: BTreeMap::new(),
        };
        graph.blocks[0].operations.push(TypedOperation {
            id: SemanticNodeId(13),
            block: 0,
            position: BlockPosition::body(2),
            source_span: None,
            source_derived: false,
            operation: Instruction::Use { name: "x".into() },
            input_values: vec![ValueId(0)],
            output_value: Some(ValueId(1)),
        });
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::OperationOutputNotAfterOperation {
                operation: SemanticNodeId(13),
                value: ValueId(1),
            })
        );
    }

    #[test]
    fn rejects_unexpected_operation_output() {
        let mut graph = simple_positioned_graph();
        graph.blocks[0].operations.push(TypedOperation {
            id: SemanticNodeId(11),
            block: 0,
            position: BlockPosition::body(3),
            source_span: None,
            source_derived: false,
            operation: Instruction::EnterScope {
                name: "unexpected".into(),
            },
            input_values: vec![],
            output_value: Some(ValueId(1)),
        });
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::OperationOutputMismatch(SemanticNodeId(11)))
        );
    }

    #[test]
    fn rejects_source_derived_value_without_a_span() {
        let mut graph = simple_positioned_graph();
        graph.values[0].source_derived = true;
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::MissingValueSourceSpan(ValueId(0)))
        );
    }

    #[test]
    fn rejects_source_span_outside_the_original_source() {
        let mut graph = simple_positioned_graph();
        graph.source_text = "abcdefgh".into();
        graph.values[0].source_derived = true;
        graph.values[0].source_span = Some(SourceSpan::new(7, 9));
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::InvalidValueSourceSpan(ValueId(0)))
        );
    }

    #[test]
    fn rejects_source_span_on_a_non_utf8_character_boundary() {
        let mut graph = simple_positioned_graph();
        graph.source_text = "é".into();
        graph.values[0].source_derived = true;
        graph.values[0].source_span = Some(SourceSpan::new(1, 2));
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::InvalidValueSourceSpan(ValueId(0)))
        );
    }

    #[test]
    fn rejects_source_derived_statement_without_a_span() {
        let mut graph = simple_positioned_graph();
        if let TypedStatement::Output { source_derived, .. } = &mut graph.statements[0] {
            *source_derived = true;
        }
        assert!(matches!(
            graph.validate_values(),
            Err(ValueGraphError::MissingStatementSourceSpan {
                block: 0,
                position: BlockPosition {
                    phase: PositionPhase::Body,
                    ordinal: 2
                }
            })
        ));
    }

    #[test]
    fn rejects_source_derived_terminator_without_a_span() {
        let mut graph = simple_positioned_graph();
        graph.blocks[0].terminator_source_derived = true;
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::MissingTerminatorSourceSpan(0))
        );
    }

    #[test]
    fn compiled_control_flow_retains_statement_spans_on_terminators() {
        let source = "genesis 1; sprout main() { while true { break; } }";
        let graph = compile_source(source).unwrap();
        let break_start = source.find("break;").unwrap();
        assert!(graph.blocks.iter().any(|block| {
            block.terminator_source_derived
                && block.terminator_source_span
                    == Some(SourceSpan::new(break_start, break_start + "break;".len()))
        }));
        assert!(graph
            .blocks
            .iter()
            .filter(|block| block.terminator_source_derived)
            .all(|block| block
                .terminator_source_span
                .is_some_and(|span| span.is_valid_for(source))));
    }

    #[test]
    fn rejects_source_derived_operation_without_a_span() {
        let mut graph = simple_positioned_graph();
        graph.blocks[0].operations.push(TypedOperation {
            id: SemanticNodeId(14),
            block: 0,
            position: BlockPosition::body(3),
            source_span: None,
            source_derived: true,
            operation: Instruction::EnterScope {
                name: "source".into(),
            },
            input_values: vec![],
            output_value: None,
        });
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::MissingOperationSourceSpan(SemanticNodeId(
                14
            )))
        );
    }

    #[test]
    fn logical_lowering_marks_generated_phi_and_short_circuit_values_synthetic() {
        let source = "genesis 1; sprout main() { if true && false { echo(1); } }";
        let graph = compile_source(source).unwrap();
        assert!(graph.values.iter().any(|value| {
            matches!(&value.kind, TypedValueKind::Phi { .. })
                && !value.source_derived
                && value.source_span.is_none()
        }));
        assert!(graph
            .values
            .iter()
            .filter(|value| value.source_derived)
            .all(|value| value
                .source_span
                .is_some_and(|span| span.is_valid_for(source))));
    }

    #[test]
    fn compiled_source_preserves_spans_on_source_derived_ir_entities() {
        let source = "sprout main() { seed count: Int = 4; echo(count + 1); }";
        let graph = compile_source(source).unwrap();
        assert!(graph
            .values
            .iter()
            .filter(|value| value.source_derived)
            .all(|value| value
                .source_span
                .is_some_and(|span| span.is_valid_for(source))));
        assert!(graph.statements.iter().all(|statement| {
            statement_source_derived(statement)
                && statement_source_span(statement).is_some_and(|span| span.is_valid_for(source))
        }));
        let operations: Vec<_> = graph
            .blocks
            .iter()
            .flat_map(|block| block.operations.iter())
            .collect();
        assert!(operations
            .iter()
            .filter(|operation| operation.source_derived)
            .all(|operation| operation
                .source_span
                .is_some_and(|span| span.is_valid_for(source))));
        assert!(graph
            .blocks
            .iter()
            .filter(|block| block.terminator_source_derived)
            .all(|block| block
                .terminator_source_span
                .is_some_and(|span| span.is_valid_for(source))));
    }

    #[test]
    fn preserves_parser_errors() {
        let error =
            compile_and_check("sprout main() { seed x: Int = 1 }", &Policy::default()).unwrap_err();
        assert!(matches!(
            error,
            CompileCheckError::Compile(CompileError::Parse(_))
        ));
    }

    #[test]
    fn rejects_phi_in_entry_block_without_an_initial_predecessor() {
        let graph = TypedSemanticGraph {
            function_name: "entry-phi".into(),
            source_text: String::new(),
            entry: 0,
            blocks: vec![
                TypedBasicBlock {
                    id: 0,
                    operations: vec![],
                    branch_condition: Some(ValueId(3)),
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Branch {
                        then_target: 1,
                        else_target: 2,
                    },
                },
                TypedBasicBlock {
                    id: 1,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Jump { target: 0 },
                },
                TypedBasicBlock {
                    id: 2,
                    operations: vec![],
                    branch_condition: None,
                    terminator_source_span: None,
                    terminator_source_derived: false,
                    terminator: Terminator::Jump { target: 0 },
                },
            ],
            values: vec![
                TypedValue {
                    id: ValueId(0),
                    ty: SemanticType::Int,
                    defining_block: 1,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(10),
                },
                TypedValue {
                    id: ValueId(1),
                    ty: SemanticType::Int,
                    defining_block: 2,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Integer(20),
                },
                TypedValue {
                    id: ValueId(2),
                    ty: SemanticType::Int,
                    defining_block: 0,
                    position: BlockPosition::entry(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Phi {
                        binding: None,
                        incoming: vec![(1, ValueId(0)), (2, ValueId(1))],
                    },
                },
                TypedValue {
                    id: ValueId(3),
                    ty: SemanticType::Bool,
                    defining_block: 0,
                    position: BlockPosition::body(0),
                    source_span: None,
                    source_derived: false,
                    kind: TypedValueKind::Boolean(true),
                },
            ],
            statements: vec![],
            bindings: vec![],
            value_types: BTreeMap::new(),
        };
        assert_eq!(
            graph.validate_values(),
            Err(ValueGraphError::PhiInEntryBlock(ValueId(2)))
        );
    }

    #[test]
    fn rejects_deeply_left_deep_expression_during_lowering() {
        // A long left-deep chain lowers one frame per operator; it must be
        // rejected with a depth error instead of overflowing the process stack.
        let mut source = "genesis 1; sprout main() { seed x: Int = 1".to_owned();
        for _ in 0..300 {
            source.push_str(" + 1");
        }
        source.push_str("; echo(x); }");
        let error = compile_and_check(&source, &Policy::default()).unwrap_err();
        let is_depth_error = match &error {
            CompileCheckError::Compile(CompileError::AtSpan { error, .. }) => {
                matches!(**error, CompileError::ExpressionNestingExceeded)
            }
            _ => false,
        };
        assert!(
            is_depth_error,
            "expected ExpressionNestingExceeded, got {error:?}"
        );
    }

    #[test]
    fn accepts_shallow_expression_chain_during_lowering() {
        let source = "genesis 1; sprout main() { seed x: Int = 1 + 2 + 3 + 4 + 5; echo(x); }";
        assert!(compile_and_check(source, &Policy::default()).is_ok());
    }

    #[test]
    fn rejects_integer_value_with_boolean_type() {
        let mut graph = simple_positioned_graph();
        graph.values[0].ty = SemanticType::Bool;
        assert!(matches!(
            graph.validate_values(),
            Err(ValueGraphError::ValueTypeMismatch { .. })
        ));
    }

    #[test]
    fn rejects_binary_value_with_boolean_type() {
        let mut graph = simple_positioned_graph();
        graph.values[1].ty = SemanticType::Bool;
        assert!(matches!(
            graph.validate_values(),
            Err(ValueGraphError::ValueTypeMismatch { .. })
        ));
    }
}
