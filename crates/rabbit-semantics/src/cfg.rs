//! Control-flow graph data structures and the canonical semantic-check entry point.
//!
//! CFG checking is delegated to the fixed-point dataflow solver. Path enumeration
//! is intentionally not retained as an alternate analysis implementation.

use crate::{Diagnostic, Instruction, Policy};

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

/// Canonical CFG checker. Uses joined abstract states and loop fixed points.
pub fn check_control_flow(
    graph: &ControlFlowGraph,
    policy: &Policy,
) -> Result<(), ControlFlowDiagnostic> {
    crate::dataflow::check_dataflow(graph, policy)
}
