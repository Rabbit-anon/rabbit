//! Target-independent control-flow dominance analysis.
//!
//! This module depends only on the semantic CFG contract (block IDs and
//! terminators). It has no target, ABI, instruction-selection, or host-runtime
//! assumptions and can be reused by the evaluator and future backends.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::cfg::{ControlFlowGraph, Terminator};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DominanceError {
    DuplicateBlock(u32),
    MissingEntry(u32),
    MissingTarget { from: u32, target: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DominanceInfo {
    entry: u32,
    reachable: BTreeSet<u32>,
    predecessors: BTreeMap<u32, BTreeSet<u32>>,
    dominators: BTreeMap<u32, BTreeSet<u32>>,
    immediate_dominators: BTreeMap<u32, Option<u32>>,
    dominance_frontiers: BTreeMap<u32, BTreeSet<u32>>,
}

impl DominanceInfo {
    /// Computes reachable blocks, dominator sets, immediate dominators, and
    /// dominance frontiers using the classic iterative data-flow algorithm.
    pub fn compute(graph: &ControlFlowGraph) -> Result<Self, DominanceError> {
        let mut blocks = BTreeMap::new();
        for block in &graph.blocks {
            if blocks.insert(block.id, block).is_some() {
                return Err(DominanceError::DuplicateBlock(block.id));
            }
        }
        if !blocks.contains_key(&graph.entry) {
            return Err(DominanceError::MissingEntry(graph.entry));
        }

        let mut successors = BTreeMap::<u32, BTreeSet<u32>>::new();
        let mut predecessors = blocks.keys().map(|id| (*id, BTreeSet::new()))
            .collect::<BTreeMap<_, _>>();
        for block in &graph.blocks {
            let targets: Vec<u32> = match &block.terminator {
                Terminator::Return => Vec::new(),
                Terminator::Jump { target } => vec![*target],
                Terminator::Branch { then_target, else_target } => {
                    if then_target == else_target { vec![*then_target] }
                    else { vec![*then_target, *else_target] }
                }
            };
            let mut unique = BTreeSet::new();
            for target in targets {
                if !blocks.contains_key(&target) {
                    return Err(DominanceError::MissingTarget { from: block.id, target });
                }
                unique.insert(target);
                predecessors.get_mut(&target).expect("target was validated").insert(block.id);
            }
            successors.insert(block.id, unique);
        }

        let mut reachable = BTreeSet::new();
        let mut queue = VecDeque::from([graph.entry]);
        while let Some(block) = queue.pop_front() {
            if !reachable.insert(block) { continue; }
            for next in successors.get(&block).into_iter().flatten() {
                if !reachable.contains(next) { queue.push_back(*next); }
            }
        }

        let reachable_predecessors = |block: u32| -> BTreeSet<u32> {
            predecessors.get(&block).into_iter().flatten()
                .filter(|pred| reachable.contains(pred)).copied().collect()
        };

        let mut dominators = BTreeMap::new();
        for block in &reachable {
            if *block == graph.entry {
                dominators.insert(*block, BTreeSet::from([*block]));
            } else {
                dominators.insert(*block, reachable.clone());
            }
        }

        let mut changed = true;
        while changed {
            changed = false;
            for block in reachable.iter().copied().filter(|id| *id != graph.entry) {
                let preds = reachable_predecessors(block);
                let mut next = if let Some(first) = preds.iter().next() {
                    dominators.get(first).cloned().unwrap_or_default()
                } else {
                    BTreeSet::new()
                };
                for pred in preds.iter().skip(1) {
                    let pred_doms = dominators.get(pred).cloned().unwrap_or_default();
                    next = next.intersection(&pred_doms).copied().collect();
                }
                next.insert(block);
                if dominators.get(&block) != Some(&next) {
                    dominators.insert(block, next);
                    changed = true;
                }
            }
        }

        let mut immediate_dominators = BTreeMap::new();
        immediate_dominators.insert(graph.entry, None);
        for block in reachable.iter().copied().filter(|id| *id != graph.entry) {
            let strict = dominators.get(&block).cloned().unwrap_or_default()
                .into_iter().filter(|candidate| *candidate != block)
                .collect::<Vec<_>>();
            let immediate = strict.iter().copied().find(|candidate| {
                strict.iter().all(|other| {
                    other == candidate || dominators.get(candidate)
                        .is_some_and(|set| set.contains(other))
                })
            });
            if let Some(parent) = immediate {
                immediate_dominators.insert(block, Some(parent));
            }
        }

        let mut dominance_frontiers = reachable.iter()
            .map(|id| (*id, BTreeSet::new())).collect::<BTreeMap<_, _>>();
        for block in reachable.iter().copied() {
            let preds = reachable_predecessors(block);
            if preds.len() < 2 { continue; }
            let stop = immediate_dominators.get(&block).copied().flatten();
            for pred in preds {
                let mut runner = Some(pred);
                while let Some(current) = runner {
                    if Some(current) == stop { break; }
                    dominance_frontiers.entry(current).or_default().insert(block);
                    runner = immediate_dominators.get(&current).copied().flatten();
                }
            }
        }

        Ok(Self {
            entry: graph.entry,
            reachable,
            predecessors,
            dominators,
            immediate_dominators,
            dominance_frontiers,
        })
    }

    pub fn entry(&self) -> u32 { self.entry }

    pub fn is_reachable(&self, block: u32) -> bool {
        self.reachable.contains(&block)
    }

    pub fn reachable_blocks(&self) -> &BTreeSet<u32> {
        &self.reachable
    }

    pub fn predecessors(&self, block: u32) -> BTreeSet<u32> {
        self.predecessors.get(&block).into_iter().flatten()
            .filter(|pred| self.reachable.contains(pred)).copied().collect()
    }

    pub fn dominates(&self, dominator: u32, block: u32) -> bool {
        self.dominators.get(&block).is_some_and(|set| set.contains(&dominator))
    }

    pub fn dominators(&self, block: u32) -> Option<&BTreeSet<u32>> {
        self.dominators.get(&block)
    }

    pub fn immediate_dominator(&self, block: u32) -> Option<u32> {
        self.immediate_dominators.get(&block).copied().flatten()
    }

    pub fn dominance_frontier(&self, block: u32) -> Option<&BTreeSet<u32>> {
        self.dominance_frontiers.get(&block)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cfg::{BasicBlock, Terminator};

    fn block(id: u32, terminator: Terminator) -> BasicBlock {
        BasicBlock { id, instructions: vec![], terminator }
    }

    #[test]
    fn computes_dominators_and_frontiers_for_diamond() {
        let graph = ControlFlowGraph { entry: 0, blocks: vec![
            block(0, Terminator::Branch { then_target: 1, else_target: 2 }),
            block(1, Terminator::Jump { target: 3 }),
            block(2, Terminator::Jump { target: 3 }),
            block(3, Terminator::Return),
        ]};
        let info = DominanceInfo::compute(&graph).unwrap();
        assert!(info.dominates(0, 3));
        assert!(!info.dominates(1, 3));
        assert_eq!(info.immediate_dominator(3), Some(0));
        assert_eq!(info.dominance_frontier(1), Some(&BTreeSet::from([3])));
        assert_eq!(info.dominance_frontier(2), Some(&BTreeSet::from([3])));
    }

    #[test]
    fn computes_loop_header_dominance_and_backedge_frontier() {
        let graph = ControlFlowGraph { entry: 0, blocks: vec![
            block(0, Terminator::Jump { target: 1 }),
            block(1, Terminator::Branch { then_target: 2, else_target: 3 }),
            block(2, Terminator::Jump { target: 1 }),
            block(3, Terminator::Return),
        ]};
        let info = DominanceInfo::compute(&graph).unwrap();
        assert!(info.dominates(1, 2));
        assert!(info.dominates(1, 3));
        assert_eq!(info.immediate_dominator(1), Some(0));
        assert_eq!(info.dominance_frontier(2), Some(&BTreeSet::from([1])));
        assert_eq!(info.dominance_frontier(1), Some(&BTreeSet::from([1])));
    }

    #[test]
    fn unreachable_predecessors_do_not_change_reachable_dominance() {
        let graph = ControlFlowGraph { entry: 0, blocks: vec![
            block(0, Terminator::Jump { target: 1 }),
            block(1, Terminator::Return),
            block(2, Terminator::Jump { target: 1 }),
        ]};
        let info = DominanceInfo::compute(&graph).unwrap();
        assert!(info.is_reachable(1));
        assert!(!info.is_reachable(2));
        assert_eq!(info.predecessors(1), BTreeSet::from([0]));
    }

    #[test]
    fn rejects_duplicate_blocks_missing_entry_and_dangling_edges() {
        let duplicate = ControlFlowGraph { entry: 0, blocks: vec![
            block(0, Terminator::Return), block(0, Terminator::Return),
        ]};
        assert_eq!(DominanceInfo::compute(&duplicate), Err(DominanceError::DuplicateBlock(0)));
        let missing = ControlFlowGraph { entry: 9, blocks: vec![block(0, Terminator::Return)] };
        assert_eq!(DominanceInfo::compute(&missing), Err(DominanceError::MissingEntry(9)));
        let dangling = ControlFlowGraph { entry: 0, blocks: vec![
            block(0, Terminator::Jump { target: 4 }),
        ]};
        assert_eq!(DominanceInfo::compute(&dangling), Err(DominanceError::MissingTarget { from: 0, target: 4 }));
    }
}
