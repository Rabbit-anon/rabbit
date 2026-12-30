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
            // Strict dominators of a reachable block form a chain. The
            // immediate dominator is therefore the strict dominator with the
            // largest dominator set; selecting it avoids pairwise candidate
            // comparisons on deep control-flow graphs.
            let immediate = dominators.get(&block).into_iter().flatten()
                .copied().filter(|candidate| *candidate != block)
                .max_by_key(|candidate| {
                    dominators.get(candidate).map_or(0, BTreeSet::len)
                });
            if let Some(parent) = immediate {
                immediate_dominators.insert(block, Some(parent));
            }
        }

        let mut dominance_frontiers = reachable.iter()
            .map(|id| (*id, BTreeSet::new())).collect::<BTreeMap<_, _>>();
        for block in reachable.iter().copied() {
            let preds = reachable_predecessors(block);
            // A single-predecessor self-loop can put the block in its own
            // dominance frontier (notably when the entry block loops to itself).
            // The runner algorithm is valid for every non-empty predecessor set.
            if preds.is_empty() { continue; }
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


    // Deliberately independent oracle: enumerate every simple entry-to-block
    // path and intersect its nodes. A cyclic path with a repeated node can have
    // that cycle removed without changing whether a node dominates the target,
    // so simple paths are sufficient for this small test-only CFG oracle.
    fn reference_successors(graph: &ControlFlowGraph) -> BTreeMap<u32, BTreeSet<u32>> {
        graph.blocks.iter().map(|block| {
            let targets = match &block.terminator {
                Terminator::Return => BTreeSet::new(),
                Terminator::Jump { target } => BTreeSet::from([*target]),
                Terminator::Branch { then_target, else_target } =>
                    BTreeSet::from([*then_target, *else_target]),
            };
            (block.id, targets)
        }).collect()
    }

    fn collect_simple_paths(
        current: u32,
        target: u32,
        successors: &BTreeMap<u32, BTreeSet<u32>>,
        visited: &mut BTreeSet<u32>,
        path: &mut Vec<u32>,
        paths: &mut Vec<Vec<u32>>,
    ) {
        if current == target {
            paths.push(path.clone());
            return;
        }
        for next in successors.get(&current).into_iter().flatten() {
            if visited.insert(*next) {
                path.push(*next);
                collect_simple_paths(*next, target, successors, visited, path, paths);
                path.pop();
                visited.remove(next);
            }
        }
    }

    fn reference_dominators(graph: &ControlFlowGraph) -> BTreeMap<u32, BTreeSet<u32>> {
        let successors = reference_successors(graph);
        let mut result = BTreeMap::new();
        for block in graph.blocks.iter().map(|block| block.id) {
            let mut paths = Vec::new();
            let mut visited = BTreeSet::from([graph.entry]);
            let mut path = vec![graph.entry];
            collect_simple_paths(
                graph.entry, block, &successors, &mut visited, &mut path, &mut paths,
            );
            if paths.is_empty() {
                continue;
            }
            let mut dominators = paths[0].iter().copied().collect::<BTreeSet<_>>();
            for path in paths.iter().skip(1) {
                let path_nodes = path.iter().copied().collect::<BTreeSet<_>>();
                dominators = dominators.intersection(&path_nodes).copied().collect();
            }
            result.insert(block, dominators);
        }
        result
    }

    fn reference_immediate_dominators(
        dominators: &BTreeMap<u32, BTreeSet<u32>>,
        entry: u32,
    ) -> BTreeMap<u32, Option<u32>> {
        let mut result = BTreeMap::from([(entry, None)]);
        for (block, set) in dominators {
            if *block == entry { continue; }
            let strict = set.iter().copied().filter(|candidate| candidate != block)
                .collect::<BTreeSet<_>>();
            let immediate = strict.iter().copied().find(|candidate| {
                strict.iter().all(|other| {
                    other == candidate || dominators.get(candidate)
                        .is_some_and(|candidate_doms| candidate_doms.contains(other))
                })
            });
            result.insert(*block, immediate);
        }
        result
    }

    fn reference_frontiers(
        graph: &ControlFlowGraph,
        dominators: &BTreeMap<u32, BTreeSet<u32>>,
    ) -> BTreeMap<u32, BTreeSet<u32>> {
        let successors = reference_successors(graph);
        let reachable = dominators.keys().copied().collect::<BTreeSet<_>>();
        let mut predecessors = reachable.iter().map(|id| (*id, BTreeSet::new()))
            .collect::<BTreeMap<_, _>>();
        for (from, targets) in successors {
            if !reachable.contains(&from) { continue; }
            for target in targets {
                if reachable.contains(&target) {
                    predecessors.entry(target).or_default().insert(from);
                }
            }
        }
        let mut frontiers = reachable.iter().map(|id| (*id, BTreeSet::new()))
            .collect::<BTreeMap<_, _>>();
        for dominator in &reachable {
            for block in &reachable {
                let strictly_dominates_block = dominator != block
                    && dominators.get(block).is_some_and(|set| set.contains(dominator));
                if strictly_dominates_block { continue; }
                let dominated_predecessor = predecessors.get(block).into_iter().flatten()
                    .any(|pred| dominators.get(pred).is_some_and(|set| set.contains(dominator)));
                if dominated_predecessor {
                    frontiers.entry(*dominator).or_default().insert(*block);
                }
            }
        }
        frontiers
    }

    fn assert_dominance_matches_independent_path_oracle(graph: &ControlFlowGraph) {
        let info = DominanceInfo::compute(graph).unwrap();
        let expected_dominators = reference_dominators(graph);
        let expected_immediate = reference_immediate_dominators(&expected_dominators, graph.entry);
        let expected_frontiers = reference_frontiers(graph, &expected_dominators);

        assert_eq!(
            info.reachable_blocks(),
            &expected_dominators.keys().copied().collect(),
            "reachable blocks"
        );
        for (block, expected) in &expected_dominators {
            assert_eq!(info.dominators(*block), Some(expected), "dominators of {block}");
            assert_eq!(
                info.immediate_dominator(*block),
                expected_immediate.get(block).copied().flatten(),
                "immediate dominator of {block}"
            );
            assert_eq!(
                info.dominance_frontier(*block),
                expected_frontiers.get(block),
                "dominance frontier of {block}"
            );
        }
    }

    #[test]
    fn optimized_immediate_dominators_match_reference_across_generated_cfgs() {
        let mut state = 0x6a09_e667_f3bc_c909_u64;
        for size in 2..=8_u32 {
            for _ in 0..96 {
                let mut blocks = Vec::with_capacity(size as usize);
                for id in 0..size {
                    state = state.wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1_442_695_040_888_963_407);
                    let first = (state % u64::from(size)) as u32;
                    state = state.wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1_442_695_040_888_963_407);
                    let second = (state % u64::from(size)) as u32;
                    let terminator = match state % 3 {
                        0 => Terminator::Return,
                        1 => Terminator::Jump { target: first },
                        _ => Terminator::Branch {
                            then_target: first,
                            else_target: second,
                        },
                    };
                    blocks.push(block(id, terminator));
                }
                assert_dominance_matches_independent_path_oracle(&ControlFlowGraph {
                    entry: 0,
                    blocks,
                });
            }
        }
    }

    #[test]
    fn independent_path_oracle_covers_adversarial_cfg_shapes() {
        let graphs = [
            // Two distinct backedges into one loop header.
            ControlFlowGraph { entry: 0, blocks: vec![
                block(0, Terminator::Jump { target: 1 }),
                block(1, Terminator::Branch { then_target: 2, else_target: 3 }),
                block(2, Terminator::Jump { target: 1 }),
                block(3, Terminator::Jump { target: 4 }),
                block(4, Terminator::Branch { then_target: 1, else_target: 5 }),
                block(5, Terminator::Return),
            ]},
            // An irreducible SCC with two entry edges from the entry block.
            ControlFlowGraph { entry: 0, blocks: vec![
                block(0, Terminator::Branch { then_target: 1, else_target: 2 }),
                block(1, Terminator::Jump { target: 3 }),
                block(2, Terminator::Jump { target: 3 }),
                block(3, Terminator::Branch { then_target: 1, else_target: 2 }),
            ]},
            // Nested diamonds.
            ControlFlowGraph { entry: 0, blocks: vec![
                block(0, Terminator::Branch { then_target: 1, else_target: 2 }),
                block(1, Terminator::Jump { target: 3 }),
                block(2, Terminator::Jump { target: 3 }),
                block(3, Terminator::Branch { then_target: 4, else_target: 5 }),
                block(4, Terminator::Jump { target: 6 }),
                block(5, Terminator::Jump { target: 6 }),
                block(6, Terminator::Return),
            ]},
            // An unreachable block is a predecessor of a reachable block.
            ControlFlowGraph { entry: 0, blocks: vec![
                block(0, Terminator::Jump { target: 1 }),
                block(1, Terminator::Return),
                block(2, Terminator::Jump { target: 1 }),
            ]},
        ];

        for graph in &graphs {
            assert_dominance_matches_independent_path_oracle(graph);
        }
    }

    #[test]
    fn computes_immediate_dominators_for_a_deep_linear_cfg() {
        let count = 256_u32;
        let blocks = (0..count).map(|id| {
            let terminator = if id + 1 == count {
                Terminator::Return
            } else {
                Terminator::Jump { target: id + 1 }
            };
            block(id, terminator)
        }).collect();
        let info = DominanceInfo::compute(&ControlFlowGraph { entry: 0, blocks }).unwrap();
        assert_eq!(info.immediate_dominator(count - 1), Some(count - 2));
        assert_eq!(info.immediate_dominator(count / 2), Some(count / 2 - 1));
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
