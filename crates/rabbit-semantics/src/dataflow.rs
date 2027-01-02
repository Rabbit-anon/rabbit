//! Monotone forward dataflow analysis for RABBIT semantic CFGs.
//!
//! The solver joins abstract states at block entries and iterates loops to a
//! fixed point. It never enumerates execution paths. The domain is finite:
//! ownership is Available/Moved/MaybeMoved, definition is definite/maybe,
//! borrows are Must/May, and region stacks must agree exactly at joins.
//! Unknown or path-dependent states are rejected conservatively.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::cfg::{BasicBlock, ControlFlowDiagnostic, ControlFlowGraph, Terminator};
use crate::{BorrowKind, Diagnostic, Instruction, Policy, ValueKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ownership {
    Available,
    Moved,
    MaybeMoved,
}

impl Ownership {
    fn join(self, other: Self) -> Self {
        if self == other {
            self
        } else {
            Self::MaybeMoved
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Certainty {
    Must,
    May,
}

impl Certainty {
    fn join(self, other: Self) -> Self {
        if self == other {
            self
        } else {
            Self::May
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Binding {
    kind: ValueKind,
    scope: Option<String>,
    ownership: Ownership,
    definitely_defined: bool,
    region: Option<String>,
    region_expired: bool,
    definition_site: (u32, usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Borrow {
    owner: String,
    kind: BorrowKind,
    certainty: Certainty,
    creation_site: (u32, usize),
    scope: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct AbstractState {
    bindings: BTreeMap<String, Binding>,
    borrows: BTreeMap<String, Borrow>,
    regions: Vec<String>,
    region_scopes: BTreeMap<String, Option<String>>,
    scopes: Vec<String>,
}

impl AbstractState {
    fn join(&self, other: &Self, block: u32) -> Result<Self, ControlFlowDiagnostic> {
        if self.scopes != other.scopes {
            return Err(graph_error(
                "IncompatibleScopeStateAtJoin",
                block,
                "control-flow predecessors disagree about the active lexical scope stack",
            ));
        }
        if self.regions != other.regions || self.region_scopes != other.region_scopes {
            return Err(graph_error(
                "IncompatibleRegionStateAtJoin",
                block,
                "control-flow predecessors disagree about the active region stack",
            ));
        }

        let mut joined = Self {
            regions: self.regions.clone(),
            region_scopes: self.region_scopes.clone(),
            scopes: self.scopes.clone(),
            ..Self::default()
        };
        let names: BTreeSet<_> = self
            .bindings
            .keys()
            .chain(other.bindings.keys())
            .cloned()
            .collect();
        for name in names {
            match (self.bindings.get(&name), other.bindings.get(&name)) {
                (Some(a), Some(b)) => {
                    if a.kind != b.kind
                        || a.region != b.region
                        || a.scope != b.scope
                        || a.definition_site != b.definition_site
                    {
                        return Err(graph_error(
                            "IncompatibleBindingAtJoin", block,
                            format!("binding '{name}' has incompatible type or region on incoming edges"),
                        ));
                    }
                    joined.bindings.insert(
                        name,
                        Binding {
                            kind: a.kind,
                            ownership: a.ownership.join(b.ownership),
                            definitely_defined: a.definitely_defined && b.definitely_defined,
                            region: a.region.clone(),
                            region_expired: a.region_expired || b.region_expired,
                            scope: a.scope.clone(),
                            definition_site: a.definition_site,
                        },
                    );
                }
                (Some(a), None) | (None, Some(a)) => {
                    let mut maybe = a.clone();
                    maybe.definitely_defined = false;
                    joined.bindings.insert(name, maybe);
                }
                (None, None) => unreachable!(),
            }
        }

        let ids: BTreeSet<_> = self
            .borrows
            .keys()
            .chain(other.borrows.keys())
            .cloned()
            .collect();
        for id in ids {
            match (self.borrows.get(&id), other.borrows.get(&id)) {
                (Some(a), Some(b)) => {
                    if a.owner != b.owner
                        || a.kind != b.kind
                        || a.scope != b.scope
                        || a.creation_site != b.creation_site
                    {
                        return Err(graph_error(
                            "IncompatibleBorrowAtJoin",
                            block,
                            format!(
                                "borrow '{id}' has different owners or kinds on incoming edges"
                            ),
                        ));
                    }
                    joined.borrows.insert(
                        id,
                        Borrow {
                            owner: a.owner.clone(),
                            kind: a.kind,
                            certainty: a.certainty.join(b.certainty),
                            creation_site: a.creation_site,
                            scope: a.scope.clone(),
                        },
                    );
                }
                (Some(a), None) | (None, Some(a)) => {
                    let mut maybe = a.clone();
                    maybe.certainty = Certainty::May;
                    joined.borrows.insert(id, maybe);
                }
                (None, None) => unreachable!(),
            }
        }
        Ok(joined)
    }
}

fn graph_error(
    code: &'static str,
    block: u32,
    message: impl Into<String>,
) -> ControlFlowDiagnostic {
    ControlFlowDiagnostic {
        code,
        block: Some(block),
        message: message.into(),
        semantic: None,
    }
}

fn semantic_error(
    code: &'static str,
    index: usize,
    message: impl Into<String>,
    block: u32,
) -> ControlFlowDiagnostic {
    let diagnostic = Diagnostic {
        code,
        instruction_index: index,
        message: message.into(),
    };
    ControlFlowDiagnostic {
        code,
        block: Some(block),
        message: diagnostic.message.clone(),
        semantic: Some(diagnostic),
    }
}

fn require_binding<'a>(
    state: &'a AbstractState,
    name: &str,
    index: usize,
    block: u32,
) -> Result<&'a Binding, ControlFlowDiagnostic> {
    let binding = state.bindings.get(name).ok_or_else(|| {
        semantic_error(
            "UndefinedName",
            index,
            format!("binding '{name}' does not exist"),
            block,
        )
    })?;
    if !binding.definitely_defined {
        return Err(semantic_error(
            "PossiblyUndefinedName",
            index,
            format!("binding '{name}' is not defined on every incoming path"),
            block,
        ));
    }
    if binding.ownership != Ownership::Available {
        let code = if binding.ownership == Ownership::Moved {
            "UseAfterMove"
        } else {
            "PossiblyMoved"
        };
        return Err(semantic_error(
            code,
            index,
            format!("binding '{name}' is not definitely available on every incoming path"),
            block,
        ));
    }
    if binding.region_expired
        || binding
            .region
            .as_ref()
            .is_some_and(|r| !state.regions.contains(r))
    {
        return Err(semantic_error(
            "RegionExpired",
            index,
            format!("binding '{name}' belongs to an exited region"),
            block,
        ));
    }
    Ok(binding)
}

fn has_borrow(state: &AbstractState, name: &str) -> bool {
    state.borrows.values().any(|b| b.owner == name)
}

fn transfer(
    state: &mut AbstractState,
    instruction: &Instruction,
    policy: &Policy,
    index: usize,
    block: u32,
) -> Result<(), ControlFlowDiagnostic> {
    match instruction {
        Instruction::EnterScope { name } => {
            if state.scopes.iter().any(|scope| scope == name) {
                return Err(semantic_error(
                    "DuplicateScope",
                    index,
                    format!("scope '{name}' is already active"),
                    block,
                ));
            }
            state.scopes.push(name.clone());
        }
        Instruction::ExitScope { name } => {
            if state.scopes.last() != Some(name) {
                return Err(semantic_error(
                    "ScopeNesting",
                    index,
                    format!("scope '{name}' is not the innermost active scope"),
                    block,
                ));
            }
            let live_borrow = state.borrows.values().any(|borrow| {
                borrow.scope.as_deref() == Some(name)
                    || state
                        .bindings
                        .get(&borrow.owner)
                        .is_some_and(|binding| binding.scope.as_deref() == Some(name))
            });
            if live_borrow {
                return Err(semantic_error(
                    "ScopeHasLiveBorrow",
                    index,
                    format!("scope '{name}' contains a possibly live borrow"),
                    block,
                ));
            }
            if state
                .region_scopes
                .values()
                .any(|scope| scope.as_deref() == Some(name))
            {
                return Err(semantic_error(
                    "ScopeHasActiveRegion",
                    index,
                    format!("scope '{name}' contains a region that has not been exited"),
                    block,
                ));
            }
            if state.bindings.values().any(|binding| {
                binding.scope.as_deref() == Some(name)
                    && binding.kind == ValueKind::Resource
                    && binding.ownership != Ownership::Moved
            }) {
                return Err(semantic_error("LiveResourceAtScopeExit", index,
                    format!("scope '{name}' contains an owned resource that was not transferred or released"), block));
            }
            state
                .bindings
                .retain(|_, binding| binding.scope.as_deref() != Some(name));
            state.scopes.pop();
        }
        Instruction::EnterRegion { name } => {
            if state.regions.iter().any(|r| r == name) {
                return Err(semantic_error(
                    "DuplicateRegion",
                    index,
                    format!("region '{name}' is already active"),
                    block,
                ));
            }
            state.regions.push(name.clone());
            state
                .region_scopes
                .insert(name.clone(), state.scopes.last().cloned());
        }
        Instruction::ExitRegion { name } => {
            if state.regions.last() != Some(name) {
                return Err(semantic_error(
                    "RegionNesting",
                    index,
                    format!("region '{name}' is not the innermost active region"),
                    block,
                ));
            }
            if state.borrows.values().any(|b| {
                !b.owner.is_empty()
                    && state
                        .bindings
                        .get(&b.owner)
                        .is_some_and(|v| v.region.as_deref() == Some(name))
            }) {
                return Err(semantic_error(
                    "RegionHasLiveBorrow",
                    index,
                    format!("region '{name}' contains a possibly live borrow"),
                    block,
                ));
            }
            if state.bindings.values().any(|binding| {
                binding.region.as_deref() == Some(name)
                    && binding.kind == ValueKind::Resource
                    && binding.ownership != Ownership::Moved
            }) {
                return Err(semantic_error("LiveResourceAtRegionExit", index,
                    format!("region '{name}' contains an owned resource that was not transferred or released"), block));
            }
            // Retain expired bindings for precise diagnostics, but never revive
            // them if a later region reuses this name.
            for binding in state.bindings.values_mut() {
                if binding.region.as_deref() == Some(name) {
                    binding.region_expired = true;
                }
            }
            state.regions.pop();
            state.region_scopes.remove(name);
        }
        Instruction::Declare { name, kind, region } => {
            if state.bindings.contains_key(name) {
                return Err(semantic_error(
                    "DuplicateBinding",
                    index,
                    format!("binding '{name}' already exists on at least one incoming path"),
                    block,
                ));
            }
            if let Some(r) = region {
                if !state.regions.contains(r) {
                    return Err(semantic_error(
                        "InactiveRegion",
                        index,
                        format!("region '{r}' is not active"),
                        block,
                    ));
                }
            }
            state.bindings.insert(
                name.clone(),
                Binding {
                    kind: *kind,
                    ownership: Ownership::Available,
                    definitely_defined: true,
                    region: region.clone(),
                    region_expired: false,
                    scope: state.scopes.last().cloned(),
                    definition_site: (block, index),
                },
            );
        }
        Instruction::Use { name } => {
            require_binding(state, name, index, block)?;
            if state
                .borrows
                .values()
                .any(|b| b.owner == *name && b.kind == BorrowKind::Exclusive)
            {
                return Err(semantic_error(
                    "UseDuringExclusiveBorrow",
                    index,
                    format!("binding '{name}' has a possibly active exclusive borrow"),
                    block,
                ));
            }
        }
        Instruction::Move { from, to } => {
            if state.bindings.contains_key(to) {
                return Err(semantic_error(
                    "DuplicateBinding",
                    index,
                    format!("destination binding '{to}' already exists"),
                    block,
                ));
            }
            let source = require_binding(state, from, index, block)?.clone();
            if has_borrow(state, from) {
                return Err(semantic_error(
                    "MoveWhileBorrowed",
                    index,
                    format!("binding '{from}' may still be borrowed"),
                    block,
                ));
            }
            if source.kind != ValueKind::Copy {
                state
                    .bindings
                    .get_mut(from)
                    .expect("checked binding")
                    .ownership = Ownership::Moved;
            }
            state.bindings.insert(
                to.clone(),
                Binding {
                    ownership: Ownership::Available,
                    definitely_defined: true,
                    definition_site: (block, index),
                    scope: state.scopes.last().cloned(),
                    ..source
                },
            );
        }
        Instruction::Borrow {
            name,
            borrow_id,
            kind,
        } => {
            if state.borrows.contains_key(borrow_id) {
                return Err(semantic_error(
                    "DuplicateBorrowId",
                    index,
                    format!("borrow id '{borrow_id}' may already be active"),
                    block,
                ));
            }
            require_binding(state, name, index, block)?;
            let conflict = state.borrows.values().any(|b| {
                b.owner == *name
                    && (*kind == BorrowKind::Exclusive || b.kind == BorrowKind::Exclusive)
            });
            if conflict {
                return Err(semantic_error(
                    "BorrowConflict",
                    index,
                    format!("binding '{name}' may have a conflicting active borrow"),
                    block,
                ));
            }
            state.borrows.insert(
                borrow_id.clone(),
                Borrow {
                    owner: name.clone(),
                    kind: *kind,
                    certainty: Certainty::Must,
                    creation_site: (block, index),
                    scope: state.scopes.last().cloned(),
                },
            );
        }
        Instruction::EndBorrow { borrow_id } => {
            let borrow = state.borrows.get(borrow_id).ok_or_else(|| {
                semantic_error(
                    "UnknownBorrow",
                    index,
                    format!("borrow '{borrow_id}' is not active"),
                    block,
                )
            })?;
            if borrow.certainty != Certainty::Must {
                return Err(semantic_error(
                    "BorrowNotDefinitelyActive",
                    index,
                    format!("borrow '{borrow_id}' is not active on every incoming path"),
                    block,
                ));
            }
            state.borrows.remove(borrow_id);
        }
        Instruction::CopyOut { from, to } => {
            if state.bindings.contains_key(to) {
                return Err(semantic_error(
                    "DuplicateBinding",
                    index,
                    format!("destination binding '{to}' already exists"),
                    block,
                ));
            }
            let source = require_binding(state, from, index, block)?;
            let region = source.region.as_ref().ok_or_else(|| {
                semantic_error(
                    "NotRegionBound",
                    index,
                    format!("binding '{from}' is not region-bound"),
                    block,
                )
            })?;
            if state
                .borrows
                .values()
                .any(|borrow| borrow.owner == *from && borrow.kind == BorrowKind::Exclusive)
            {
                return Err(semantic_error(
                    "UseDuringExclusiveBorrow",
                    index,
                    format!("binding '{from}' cannot be copied out while exclusively borrowed"),
                    block,
                ));
            }
            if source.kind != ValueKind::Copy {
                return Err(semantic_error(
                    "RegionEscape",
                    index,
                    format!("non-Copy value '{from}' cannot be copied out of region '{region}'"),
                    block,
                ));
            }
            state.bindings.insert(
                to.clone(),
                Binding {
                    kind: ValueKind::Copy,
                    ownership: Ownership::Available,
                    definitely_defined: true,
                    region: None,
                    region_expired: false,
                    scope: state.scopes.last().cloned(),
                    definition_site: (block, index),
                },
            );
        }
        Instruction::Perform { effect, capability } => {
            if !policy.declared_effects.contains(effect) {
                return Err(semantic_error(
                    "UndeclaredEffect",
                    index,
                    format!("effect '{effect}' is not declared by the contract"),
                    block,
                ));
            }
            let required = policy.effect_capabilities.get(effect).ok_or_else(|| {
                semantic_error(
                    "EffectCapabilityUnmapped",
                    index,
                    format!("effect '{effect}' has no capability mapping"),
                    block,
                )
            })?;
            if required != capability {
                return Err(semantic_error(
                    "CapabilityMismatch",
                    index,
                    format!(
                        "effect '{effect}' requires capability '{required}', not '{capability}'"
                    ),
                    block,
                ));
            }
            if !policy.granted_capabilities.contains(required) {
                return Err(semantic_error(
                    "CapabilityDenied",
                    index,
                    format!("capability '{required}' was not granted"),
                    block,
                ));
            }
        }
    }
    Ok(())
}

fn successors(block: &BasicBlock) -> Vec<u32> {
    match &block.terminator {
        Terminator::Return => Vec::new(),
        Terminator::Jump { target } => vec![*target],
        Terminator::Branch {
            then_target,
            else_target,
        } => vec![*then_target, *else_target],
    }
}

/// Check a CFG with a worklist fixed-point solver. All edges are treated as
/// feasible; no condition-based pruning or path enumeration is performed.
pub fn check_dataflow(
    graph: &ControlFlowGraph,
    policy: &Policy,
) -> Result<(), ControlFlowDiagnostic> {
    let mut blocks = BTreeMap::new();
    for block in &graph.blocks {
        if blocks.insert(block.id, block).is_some() {
            return Err(graph_error(
                "DuplicateBlock",
                block.id,
                "basic block is defined more than once",
            ));
        }
    }
    if !blocks.contains_key(&graph.entry) {
        return Err(graph_error(
            "MissingEntryBlock",
            graph.entry,
            "entry block does not exist",
        ));
    }
    for block in &graph.blocks {
        for target in successors(block) {
            if !blocks.contains_key(&target) {
                return Err(graph_error(
                    "MissingTargetBlock",
                    block.id,
                    format!("block {} targets missing block {target}", block.id),
                ));
            }
        }
    }

    let mut incoming: BTreeMap<u32, AbstractState> = BTreeMap::new();
    incoming.insert(graph.entry, AbstractState::default());
    let mut queue = VecDeque::from([graph.entry]);
    let mut queued = BTreeSet::from([graph.entry]);
    let mut returns = BTreeSet::new();

    while let Some(id) = queue.pop_front() {
        queued.remove(&id);
        let block = blocks[&id];
        let mut state = incoming[&id].clone();
        for (index, instruction) in block.instructions.iter().enumerate() {
            transfer(&mut state, instruction, policy, index, id)?;
        }
        if matches!(&block.terminator, Terminator::Return) {
            returns.insert(id);
            if let Some(scope) = state.scopes.last() {
                return Err(semantic_error(
                    "ScopeNotExited",
                    block.instructions.len(),
                    format!("scope '{scope}' remains active at return"),
                    id,
                ));
            }
            if let Some((borrow_id, borrow)) = state.borrows.iter().next() {
                return Err(semantic_error(
                    "BorrowNotEnded",
                    block.instructions.len(),
                    format!(
                        "borrow '{borrow_id}' of '{}' may remain active at return",
                        borrow.owner
                    ),
                    id,
                ));
            }
            if let Some(region) = state.regions.last() {
                return Err(semantic_error(
                    "RegionNotExited",
                    block.instructions.len(),
                    format!("region '{region}' remains active at return"),
                    id,
                ));
            }
            if let Some((name, _binding)) = state.bindings.iter().find(|(_, binding)| {
                binding.kind == ValueKind::Resource && binding.ownership != Ownership::Moved
            }) {
                return Err(semantic_error(
                    "LiveResourceAtReturn",
                    block.instructions.len(),
                    format!("resource '{name}' remains owned at function return"),
                    id,
                ));
            }
        }

        for target in successors(block) {
            let changed = match incoming.get(&target) {
                None => {
                    incoming.insert(target, state.clone());
                    true
                }
                Some(previous) => {
                    let merged = previous.join(&state, target)?;
                    if &merged != previous {
                        incoming.insert(target, merged);
                        true
                    } else {
                        false
                    }
                }
            };
            if changed && queued.insert(target) {
                queue.push_back(target);
            }
        }
    }

    // Infinite loops are valid control flow; they are not mistaken for missing returns.
    let _ = returns;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cfg::{BasicBlock, ControlFlowGraph, Terminator};
    use crate::{BorrowKind, ValueKind};

    fn block(id: u32, instructions: Vec<Instruction>, terminator: Terminator) -> BasicBlock {
        BasicBlock {
            id,
            instructions,
            terminator,
        }
    }

    #[test]
    fn converges_on_a_valid_loop_without_enumerating_paths() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![
                block(
                    0,
                    vec![Instruction::Declare {
                        // This test covers fixed-point convergence, not resource
                        // cleanup. A Copy value may remain live at function return.
                        name: "item".into(),
                        kind: ValueKind::Copy,
                        region: None,
                    }],
                    Terminator::Jump { target: 1 },
                ),
                block(
                    1,
                    vec![],
                    Terminator::Branch {
                        then_target: 2,
                        else_target: 3,
                    },
                ),
                block(
                    2,
                    vec![Instruction::Use {
                        name: "item".into(),
                    }],
                    Terminator::Jump { target: 1 },
                ),
                block(
                    3,
                    vec![Instruction::Use {
                        name: "item".into(),
                    }],
                    Terminator::Return,
                ),
            ],
        };
        assert_eq!(check_dataflow(&graph, &Policy::default()), Ok(()));
    }

    #[test]
    fn fixed_point_detects_a_move_on_a_loop_back_edge() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![
                block(
                    0,
                    vec![Instruction::Declare {
                        name: "socket".into(),
                        kind: ValueKind::Identity,
                        region: None,
                    }],
                    Terminator::Jump { target: 1 },
                ),
                block(
                    1,
                    vec![],
                    Terminator::Branch {
                        then_target: 2,
                        else_target: 3,
                    },
                ),
                block(
                    2,
                    vec![Instruction::Move {
                        from: "socket".into(),
                        to: "owned".into(),
                    }],
                    Terminator::Jump { target: 1 },
                ),
                block(
                    3,
                    vec![Instruction::Use {
                        name: "socket".into(),
                    }],
                    Terminator::Return,
                ),
            ],
        };
        let error = check_dataflow(&graph, &Policy::default()).unwrap_err();
        assert!(matches!(error.code, "PossiblyMoved" | "DuplicateBinding"));
    }

    #[test]
    fn joins_branch_specific_borrows_as_maybe_active() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![
                block(
                    0,
                    vec![Instruction::Declare {
                        name: "x".into(),
                        kind: ValueKind::Identity,
                        region: None,
                    }],
                    Terminator::Branch {
                        then_target: 1,
                        else_target: 2,
                    },
                ),
                block(
                    1,
                    vec![Instruction::Borrow {
                        name: "x".into(),
                        borrow_id: "read".into(),
                        kind: BorrowKind::Shared,
                    }],
                    Terminator::Jump { target: 3 },
                ),
                block(2, vec![], Terminator::Jump { target: 3 }),
                block(
                    3,
                    vec![Instruction::Move {
                        from: "x".into(),
                        to: "y".into(),
                    }],
                    Terminator::Return,
                ),
            ],
        };
        let error = check_dataflow(&graph, &Policy::default()).unwrap_err();
        assert_eq!(error.code, "MoveWhileBorrowed");
    }

    #[test]
    fn rejects_incompatible_region_stacks_at_join() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![
                block(
                    0,
                    vec![],
                    Terminator::Branch {
                        then_target: 1,
                        else_target: 2,
                    },
                ),
                block(
                    1,
                    vec![Instruction::EnterRegion { name: "a".into() }],
                    Terminator::Jump { target: 3 },
                ),
                block(2, vec![], Terminator::Jump { target: 3 }),
                block(3, vec![], Terminator::Return),
            ],
        };
        assert_eq!(
            check_dataflow(&graph, &Policy::default()).unwrap_err().code,
            "IncompatibleRegionStateAtJoin"
        );
    }
    fn abstract_binding(ownership: Ownership) -> AbstractState {
        let mut state = AbstractState::default();
        state.bindings.insert(
            "resource".into(),
            Binding {
                kind: ValueKind::Resource,
                ownership,
                definitely_defined: true,
                region: None,
                region_expired: false,
                scope: None,
                definition_site: (7, 0),
            },
        );
        state
    }

    fn represented_ownership(value: Ownership) -> Vec<Ownership> {
        match value {
            Ownership::Available => vec![Ownership::Available],
            Ownership::Moved => vec![Ownership::Moved],
            Ownership::MaybeMoved => vec![Ownership::Available, Ownership::Moved],
        }
    }

    #[test]
    fn ownership_join_is_idempotent_commutative_and_associative() {
        let values = [
            Ownership::Available,
            Ownership::Moved,
            Ownership::MaybeMoved,
        ];
        for a in values {
            assert_eq!(a.join(a), a);
            for b in values {
                assert_eq!(a.join(b), b.join(a));
                for c in values {
                    assert_eq!(a.join(b).join(c), a.join(b.join(c)));
                }
            }
        }
    }

    #[test]
    fn ownership_join_overapproximates_both_concrete_inputs() {
        let values = [
            Ownership::Available,
            Ownership::Moved,
            Ownership::MaybeMoved,
        ];
        for a in values {
            for b in values {
                let joined = a.join(b);
                let represented = represented_ownership(joined);
                for concrete in represented_ownership(a)
                    .into_iter()
                    .chain(represented_ownership(b))
                {
                    assert!(represented.contains(&concrete));
                }
            }
        }
    }

    #[test]
    fn certainty_join_obeys_lattice_laws() {
        let values = [Certainty::Must, Certainty::May];
        for a in values {
            assert_eq!(a.join(a), a);
            for b in values {
                assert_eq!(a.join(b), b.join(a));
                for c in values {
                    assert_eq!(a.join(b).join(c), a.join(b.join(c)));
                }
            }
        }
    }

    #[test]
    fn compatible_abstract_state_join_is_associative() {
        let mut available = abstract_binding(Ownership::Available);
        let mut moved = abstract_binding(Ownership::Moved);
        let maybe = abstract_binding(Ownership::MaybeMoved);
        available.borrows.insert(
            "shared".into(),
            Borrow {
                owner: "resource".into(),
                kind: BorrowKind::Shared,
                certainty: Certainty::Must,
                creation_site: (8, 0),
                scope: None,
            },
        );
        moved.borrows.insert(
            "shared".into(),
            Borrow {
                owner: "resource".into(),
                kind: BorrowKind::Shared,
                certainty: Certainty::Must,
                creation_site: (8, 0),
                scope: None,
            },
        );
        let left = available.join(&moved, 9).unwrap().join(&maybe, 9).unwrap();
        let right = available.join(&moved.join(&maybe, 9).unwrap(), 9).unwrap();
        assert_eq!(left, right);
        assert_eq!(left.bindings["resource"].ownership, Ownership::MaybeMoved);
    }

    #[test]
    fn join_with_missing_binding_marks_it_possibly_undefined() {
        let present = abstract_binding(Ownership::Available);
        let absent = AbstractState::default();
        let joined = present.join(&absent, 10).unwrap();
        assert!(!joined.bindings["resource"].definitely_defined);
    }

    #[test]
    fn join_with_missing_borrow_marks_it_maybe_active() {
        let mut active = AbstractState::default();
        active.borrows.insert(
            "loan".into(),
            Borrow {
                owner: "resource".into(),
                kind: BorrowKind::Shared,
                certainty: Certainty::Must,
                creation_site: (2, 0),
                scope: None,
            },
        );
        let joined = active.join(&AbstractState::default(), 11).unwrap();
        assert_eq!(joined.borrows["loan"].certainty, Certainty::May);
    }

    #[test]
    fn branch_local_move_is_rejected_after_join() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![
                block(
                    0,
                    vec![Instruction::Declare {
                        name: "file".into(),
                        kind: ValueKind::Resource,
                        region: None,
                    }],
                    Terminator::Branch {
                        then_target: 1,
                        else_target: 2,
                    },
                ),
                block(
                    1,
                    vec![Instruction::Move {
                        from: "file".into(),
                        to: "owned".into(),
                    }],
                    Terminator::Jump { target: 3 },
                ),
                block(2, vec![], Terminator::Jump { target: 3 }),
                block(
                    3,
                    vec![Instruction::Use {
                        name: "file".into(),
                    }],
                    Terminator::Return,
                ),
            ],
        };
        assert_eq!(
            check_dataflow(&graph, &Policy::default()).unwrap_err().code,
            "PossiblyMoved"
        );
    }

    #[test]
    fn branch_local_definition_is_not_visible_after_join() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![
                block(
                    0,
                    vec![],
                    Terminator::Branch {
                        then_target: 1,
                        else_target: 2,
                    },
                ),
                block(
                    1,
                    vec![Instruction::Declare {
                        name: "maybe".into(),
                        kind: ValueKind::Copy,
                        region: None,
                    }],
                    Terminator::Jump { target: 3 },
                ),
                block(2, vec![], Terminator::Jump { target: 3 }),
                block(
                    3,
                    vec![Instruction::Use {
                        name: "maybe".into(),
                    }],
                    Terminator::Return,
                ),
            ],
        };
        assert_eq!(
            check_dataflow(&graph, &Policy::default()).unwrap_err().code,
            "PossiblyUndefinedName"
        );
    }

    #[test]
    fn conditional_borrow_cannot_be_unconditionally_ended() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![
                block(
                    0,
                    vec![Instruction::Declare {
                        name: "value".into(),
                        kind: ValueKind::Identity,
                        region: None,
                    }],
                    Terminator::Branch {
                        then_target: 1,
                        else_target: 2,
                    },
                ),
                block(
                    1,
                    vec![Instruction::Borrow {
                        name: "value".into(),
                        borrow_id: "loan".into(),
                        kind: BorrowKind::Shared,
                    }],
                    Terminator::Jump { target: 3 },
                ),
                block(2, vec![], Terminator::Jump { target: 3 }),
                block(
                    3,
                    vec![Instruction::EndBorrow {
                        borrow_id: "loan".into(),
                    }],
                    Terminator::Return,
                ),
            ],
        };
        assert_eq!(
            check_dataflow(&graph, &Policy::default()).unwrap_err().code,
            "BorrowNotDefinitelyActive"
        );
    }

    #[test]
    fn unended_borrow_on_a_loop_back_edge_is_rejected() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![
                block(
                    0,
                    vec![Instruction::Declare {
                        name: "value".into(),
                        kind: ValueKind::Identity,
                        region: None,
                    }],
                    Terminator::Jump { target: 1 },
                ),
                block(
                    1,
                    vec![],
                    Terminator::Branch {
                        then_target: 2,
                        else_target: 3,
                    },
                ),
                block(
                    2,
                    vec![Instruction::Borrow {
                        name: "value".into(),
                        borrow_id: "loop-loan".into(),
                        kind: BorrowKind::Shared,
                    }],
                    Terminator::Jump { target: 1 },
                ),
                block(3, vec![], Terminator::Return),
            ],
        };
        let error = check_dataflow(&graph, &Policy::default()).unwrap_err();
        assert!(matches!(error.code, "DuplicateBorrowId" | "BorrowNotEnded"));
    }

    #[test]
    fn loop_local_binding_is_removed_at_scope_exit_and_can_be_redeclared() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![
                block(0, vec![], Terminator::Jump { target: 1 }),
                block(
                    1,
                    vec![],
                    Terminator::Branch {
                        then_target: 2,
                        else_target: 3,
                    },
                ),
                block(
                    2,
                    vec![
                        Instruction::EnterScope {
                            name: "iteration".into(),
                        },
                        Instruction::Declare {
                            name: "local".into(),
                            kind: ValueKind::Copy,
                            region: None,
                        },
                        Instruction::Use {
                            name: "local".into(),
                        },
                        Instruction::ExitScope {
                            name: "iteration".into(),
                        },
                    ],
                    Terminator::Jump { target: 1 },
                ),
                block(3, vec![], Terminator::Return),
            ],
        };
        assert_eq!(check_dataflow(&graph, &Policy::default()), Ok(()));
    }

    #[test]
    fn scope_local_binding_is_inaccessible_after_scope_exit() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![block(
                0,
                vec![
                    Instruction::EnterScope {
                        name: "inner".into(),
                    },
                    Instruction::Declare {
                        name: "local".into(),
                        kind: ValueKind::Copy,
                        region: None,
                    },
                    Instruction::ExitScope {
                        name: "inner".into(),
                    },
                    Instruction::Use {
                        name: "local".into(),
                    },
                ],
                Terminator::Return,
            )],
        };
        assert_eq!(
            check_dataflow(&graph, &Policy::default()).unwrap_err().code,
            "UndefinedName"
        );
    }

    #[test]
    fn lexical_scope_stacks_must_match_at_control_flow_joins() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![
                block(
                    0,
                    vec![],
                    Terminator::Branch {
                        then_target: 1,
                        else_target: 2,
                    },
                ),
                block(
                    1,
                    vec![Instruction::EnterScope {
                        name: "branch".into(),
                    }],
                    Terminator::Jump { target: 3 },
                ),
                block(2, vec![], Terminator::Jump { target: 3 }),
                block(3, vec![], Terminator::Return),
            ],
        };
        assert_eq!(
            check_dataflow(&graph, &Policy::default()).unwrap_err().code,
            "IncompatibleScopeStateAtJoin"
        );
    }

    #[test]
    fn borrow_created_in_inner_scope_cannot_escape_scope_exit() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![block(
                0,
                vec![
                    Instruction::Declare {
                        name: "owner".into(),
                        kind: ValueKind::Identity,
                        region: None,
                    },
                    Instruction::EnterScope {
                        name: "borrow-scope".into(),
                    },
                    Instruction::Borrow {
                        name: "owner".into(),
                        borrow_id: "inner-loan".into(),
                        kind: BorrowKind::Shared,
                    },
                    Instruction::ExitScope {
                        name: "borrow-scope".into(),
                    },
                ],
                Terminator::Return,
            )],
        };
        assert_eq!(
            check_dataflow(&graph, &Policy::default()).unwrap_err().code,
            "ScopeHasLiveBorrow"
        );
    }

    #[test]
    fn rejects_copy_out_during_exclusive_borrow_in_cfg() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![block(
                0,
                vec![
                    Instruction::EnterRegion {
                        name: "scratch".into(),
                    },
                    Instruction::Declare {
                        name: "number".into(),
                        kind: ValueKind::Copy,
                        region: Some("scratch".into()),
                    },
                    Instruction::Borrow {
                        name: "number".into(),
                        borrow_id: "write".into(),
                        kind: BorrowKind::Exclusive,
                    },
                    Instruction::CopyOut {
                        from: "number".into(),
                        to: "escaped".into(),
                    },
                ],
                Terminator::Return,
            )],
        };
        let error = check_dataflow(&graph, &Policy::default()).unwrap_err();
        assert_eq!(error.code, "UseDuringExclusiveBorrow");
    }

    #[test]
    fn rejects_unscoped_live_resource_at_function_return() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![block(
                0,
                vec![Instruction::Declare {
                    name: "socket".into(),
                    kind: ValueKind::Resource,
                    region: None,
                }],
                Terminator::Return,
            )],
        };
        let error = check_dataflow(&graph, &Policy::default()).unwrap_err();
        assert_eq!(error.code, "LiveResourceAtReturn");
        assert!(error.message.contains("socket"));
    }

    #[test]
    fn owned_resource_must_not_be_abandoned_at_scope_exit() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![block(
                0,
                vec![
                    Instruction::EnterScope {
                        name: "resource-scope".into(),
                    },
                    Instruction::Declare {
                        name: "file".into(),
                        kind: ValueKind::Resource,
                        region: None,
                    },
                    Instruction::ExitScope {
                        name: "resource-scope".into(),
                    },
                ],
                Terminator::Return,
            )],
        };
        assert_eq!(
            check_dataflow(&graph, &Policy::default()).unwrap_err().code,
            "LiveResourceAtScopeExit"
        );
    }

    #[test]
    fn region_created_in_scope_cannot_outlive_that_scope() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![block(
                0,
                vec![
                    Instruction::EnterScope {
                        name: "owner-scope".into(),
                    },
                    Instruction::EnterRegion {
                        name: "local-region".into(),
                    },
                    Instruction::ExitScope {
                        name: "owner-scope".into(),
                    },
                ],
                Terminator::Return,
            )],
        };
        assert_eq!(
            check_dataflow(&graph, &Policy::default()).unwrap_err().code,
            "ScopeHasActiveRegion"
        );
    }

    #[test]
    fn outer_region_can_remain_active_across_inner_scope_exit() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![block(
                0,
                vec![
                    Instruction::EnterScope {
                        name: "outer".into(),
                    },
                    Instruction::EnterRegion {
                        name: "outer-region".into(),
                    },
                    Instruction::EnterScope {
                        name: "inner".into(),
                    },
                    Instruction::ExitScope {
                        name: "inner".into(),
                    },
                    Instruction::ExitRegion {
                        name: "outer-region".into(),
                    },
                    Instruction::ExitScope {
                        name: "outer".into(),
                    },
                ],
                Terminator::Return,
            )],
        };
        assert_eq!(check_dataflow(&graph, &Policy::default()), Ok(()));
    }

    #[test]
    fn region_scope_ownership_survives_control_flow_joins() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![
                block(
                    0,
                    vec![
                        Instruction::EnterScope {
                            name: "owner-scope".into(),
                        },
                        Instruction::EnterRegion {
                            name: "joined-region".into(),
                        },
                    ],
                    Terminator::Branch {
                        then_target: 1,
                        else_target: 2,
                    },
                ),
                block(1, vec![], Terminator::Jump { target: 3 }),
                block(2, vec![], Terminator::Jump { target: 3 }),
                block(
                    3,
                    vec![Instruction::ExitScope {
                        name: "owner-scope".into(),
                    }],
                    Terminator::Return,
                ),
            ],
        };
        assert_eq!(
            check_dataflow(&graph, &Policy::default()).unwrap_err().code,
            "ScopeHasActiveRegion"
        );
    }

    #[test]
    fn reentering_region_does_not_revive_expired_binding() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![block(
                0,
                vec![
                    Instruction::EnterRegion {
                        name: "scratch".into(),
                    },
                    Instruction::Declare {
                        name: "local".into(),
                        kind: ValueKind::Copy,
                        region: Some("scratch".into()),
                    },
                    Instruction::ExitRegion {
                        name: "scratch".into(),
                    },
                    Instruction::EnterRegion {
                        name: "scratch".into(),
                    },
                    Instruction::Use {
                        name: "local".into(),
                    },
                    Instruction::ExitRegion {
                        name: "scratch".into(),
                    },
                ],
                Terminator::Return,
            )],
        };
        assert_eq!(
            check_dataflow(&graph, &Policy::default()).unwrap_err().code,
            "RegionExpired"
        );
    }

    #[test]
    fn rejects_live_resource_at_region_exit() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![block(
                0,
                vec![
                    Instruction::EnterRegion {
                        name: "scratch".into(),
                    },
                    Instruction::Declare {
                        name: "socket".into(),
                        kind: ValueKind::Resource,
                        region: Some("scratch".into()),
                    },
                    Instruction::ExitRegion {
                        name: "scratch".into(),
                    },
                ],
                Terminator::Return,
            )],
        };
        assert_eq!(
            check_dataflow(&graph, &Policy::default()).unwrap_err().code,
            "LiveResourceAtRegionExit"
        );
    }
}
