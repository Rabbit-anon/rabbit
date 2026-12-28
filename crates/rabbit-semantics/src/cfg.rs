//! Control-flow-aware semantic checking for acyclic Genesis control-flow graphs.
//!
//! The checker explores every reachable branch path and applies the existing
//! ownership/effect/region checker to each complete path. This is conservative
//! at joins: a use is accepted only if it is valid on every reachable path.
//! Cyclic graphs are explicitly rejected until loop fixed-point analysis exists.

use std::collections::{BTreeMap, BTreeSet};

use crate::{check, Diagnostic, Instruction, Policy, Program};

const MAX_PATHS: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Terminator {
    Return,
    Jump { target: u32 },
    Branch { then_target: u32, else_target: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasicBlock {
    pub id: u32,
    pub instructions: Vec<Instruction>,
    pub terminator: Terminator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlFlowGraph {
    pub entry: u32,
    pub blocks: Vec<BasicBlock>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlFlowDiagnostic {
    pub code: &'static str,
    pub block: Option<u32>,
    pub message: String,
    pub semantic: Option<Diagnostic>,
}

impl ControlFlowDiagnostic {
    fn graph(code: &'static str, block: Option<u32>, message: impl Into<String>) -> Self {
        Self { code, block, message: message.into(), semantic: None }
    }

    fn semantic(block: u32, diagnostic: Diagnostic) -> Self {
        Self {
            code: diagnostic.code,
            block: Some(block),
            message: diagnostic.message.clone(),
            semantic: Some(diagnostic),
        }
    }
}

/// Analyze all reachable paths in an acyclic control-flow graph.
///
/// Every path from entry to a Return terminator is checked independently.
/// A branch join is safe only when the following instructions pass on every
/// incoming path. This intentionally favors rejection over assuming that a
/// value is available merely because it is available on one path.
///
/// Loops are not silently approximated: any reachable cycle produces
/// LoopAnalysisNotImplemented.
pub fn check_control_flow(
    graph: &ControlFlowGraph,
    policy: &Policy,
) -> Result<(), ControlFlowDiagnostic> {
    let mut blocks = BTreeMap::new();
    for block in &graph.blocks {
        if blocks.insert(block.id, block).is_some() {
            return Err(ControlFlowDiagnostic::graph(
                "DuplicateBlock",
                Some(block.id),
                format!("basic block {} is defined more than once", block.id),
            ));
        }
    }

    if !blocks.contains_key(&graph.entry) {
        return Err(ControlFlowDiagnostic::graph(
            "MissingEntryBlock",
            Some(graph.entry),
            format!("entry block {} does not exist", graph.entry),
        ));
    }

    for block in &graph.blocks {
        let targets: Vec<u32> = match block.terminator {
            Terminator::Return => Vec::new(),
            Terminator::Jump { target } => vec![target],
            Terminator::Branch { then_target, else_target } => vec![then_target, else_target],
        };
        for target in targets {
            if !blocks.contains_key(&target) {
                return Err(ControlFlowDiagnostic::graph(
                    "MissingTargetBlock",
                    Some(block.id),
                    format!("block {} targets missing block {target}", block.id),
                ));
            }
        }
    }

    let mut path_count = 0usize;
    let mut path = Vec::new();
    let mut active = BTreeSet::new();
    let mut first_failure = None;
    walk(
        graph.entry,
        &blocks,
        policy,
        &mut path,
        &mut active,
        &mut path_count,
        &mut first_failure,
    )?;

    if let Some(failure) = first_failure {
        return Err(failure);
    }
    if path_count == 0 {
        return Err(ControlFlowDiagnostic::graph(
            "NoReturningPath",
            Some(graph.entry),
            "the entry block has no reachable Return path",
        ));
    }
    Ok(())
}

fn walk(
    current: u32,
    blocks: &BTreeMap<u32, &BasicBlock>,
    policy: &Policy,
    path: &mut Vec<u32>,
    active: &mut BTreeSet<u32>,
    path_count: &mut usize,
    first_failure: &mut Option<ControlFlowDiagnostic>,
) -> Result<(), ControlFlowDiagnostic> {
    if active.contains(&current) {
        return Err(ControlFlowDiagnostic::graph(
            "LoopAnalysisNotImplemented",
            Some(current),
            format!("reachable cycle detected at block {current}; loop fixed-point analysis is not implemented"),
        ));
    }
    if *path_count >= MAX_PATHS {
        return Err(ControlFlowDiagnostic::graph(
            "PathLimitExceeded",
            Some(current),
            format!("control-flow graph exceeds the {MAX_PATHS}-path analysis limit"),
        ));
    }

    let block = blocks[&current];
    active.insert(current);
    path.push(current);

    match block.terminator {
        Terminator::Return => {
            *path_count += 1;
            let instructions = path
                .iter()
                .flat_map(|id| blocks[id].instructions.iter().cloned())
                .collect();
            if let Err(diagnostic) = check(&Program::new(instructions), policy) {
                if first_failure.is_none() {
                    *first_failure = Some(ControlFlowDiagnostic::semantic(current, diagnostic));
                }
            }
        }
        Terminator::Jump { target } => {
            walk(target, blocks, policy, path, active, path_count, first_failure)?;
        }
        Terminator::Branch { then_target, else_target } => {
            walk(then_target, blocks, policy, path, active, path_count, first_failure)?;
            walk(else_target, blocks, policy, path, active, path_count, first_failure)?;
        }
    }

    path.pop();
    active.remove(&current);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BorrowKind, ValueKind};

    fn block(id: u32, instructions: Vec<Instruction>, terminator: Terminator) -> BasicBlock {
        BasicBlock { id, instructions, terminator }
    }

    #[test]
    fn accepts_branch_when_all_paths_preserve_valid_ownership() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![
                block(0, vec![Instruction::Declare { name: "item".into(), kind: ValueKind::Resource, region: None }], Terminator::Branch { then_target: 1, else_target: 2 }),
                block(1, vec![Instruction::Use { name: "item".into() }], Terminator::Jump { target: 3 }),
                block(2, vec![Instruction::Use { name: "item".into() }], Terminator::Jump { target: 3 }),
                block(3, vec![Instruction::Use { name: "item".into() }], Terminator::Return),
            ],
        };
        assert_eq!(check_control_flow(&graph, &Policy::default()), Ok(()));
    }

    #[test]
    fn rejects_use_after_move_on_only_one_branch_at_join() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![
                block(0, vec![Instruction::Declare { name: "socket".into(), kind: ValueKind::Resource, region: None }], Terminator::Branch { then_target: 1, else_target: 2 }),
                block(1, vec![Instruction::Move { from: "socket".into(), to: "owned".into() }], Terminator::Jump { target: 3 }),
                block(2, vec![], Terminator::Jump { target: 3 }),
                block(3, vec![Instruction::Use { name: "socket".into() }], Terminator::Return),
            ],
        };
        let error = check_control_flow(&graph, &Policy::default()).unwrap_err();
        assert_eq!(error.code, "UseAfterMove");
    }

    #[test]
    fn rejects_borrow_left_active_on_one_branch() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![
                block(0, vec![Instruction::Declare { name: "x".into(), kind: ValueKind::Identity, region: None }], Terminator::Branch { then_target: 1, else_target: 2 }),
                block(1, vec![Instruction::Borrow { name: "x".into(), borrow_id: "b".into(), kind: BorrowKind::Shared }], Terminator::Jump { target: 3 }),
                block(2, vec![], Terminator::Jump { target: 3 }),
                block(3, vec![], Terminator::Return),
            ],
        };
        let error = check_control_flow(&graph, &Policy::default()).unwrap_err();
        assert_eq!(error.code, "BorrowNotEnded");
    }

    #[test]
    fn rejects_reachable_cycles_instead_of_assuming_safety() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![
                block(0, vec![], Terminator::Jump { target: 1 }),
                block(1, vec![], Terminator::Branch { then_target: 1, else_target: 2 }),
                block(2, vec![], Terminator::Return),
            ],
        };
        assert_eq!(check_control_flow(&graph, &Policy::default()).unwrap_err().code, "LoopAnalysisNotImplemented");
    }

    #[test]
    fn rejects_missing_branch_target() {
        let graph = ControlFlowGraph {
            entry: 0,
            blocks: vec![block(0, vec![], Terminator::Jump { target: 99 })],
        };
        assert_eq!(check_control_flow(&graph, &Policy::default()).unwrap_err().code, "MissingTargetBlock");
    }
}
