# Target-Independent Typed IR and CFG Dominance

**Status:** implementation contract for the Genesis compiler prototype. This document defines the first reusable control-flow/value IR invariants; it does not claim a complete optimizer IR or native backend.

## 1. Independence boundary

The IR is a language-semantic representation, not a serialization of a host compiler's data structures. Its meaning must not depend on Rust layout, Rust evaluation rules, a target instruction set, a calling convention, or an operating system.

The implementation may currently be hosted in Rust. That is a bootstrap choice only. The same graph contract must be consumable by the reference evaluator and future interpreter/native backends.

The current Genesis compiler graph carries semantic-check instructions as an analysis projection. Those instructions are not target instructions. Target-specific lowering must be a separate layer and must not change source-level arithmetic, evaluation order, effects, capability requirements, or ownership rules.

## 2. Representation layers

1. **Source AST:** parsed syntax with source spans.
2. **Typed semantic graph:** typed values, stable graph-local IDs, basic blocks, terminators, explicit semantic operations, and source-to-value references.
3. **Analysis facts:** reachability, predecessor/successor relations, dominators, immediate dominators, and dominance frontiers. These are derived from the graph and are not source-language semantics.
4. **Execution/backend lowering:** evaluator dispatch or target-specific instruction selection and ABI mapping.

No native instruction, host pointer, Rust type layout, or target ABI belongs in the typed semantic graph.

## 3. Identity and CFG invariants

- Value and semantic-node IDs are unique within a graph.
- Block IDs are unique; the entry block exists.
- Every branch/jump target names an existing block.
- Reachability is computed from the entry block; unreachable blocks do not contribute predecessor edges to reachable phi nodes.
- Every typed value names an existing defining block.
- Every ordinary cross-block operand is defined in a block that dominates its use block.
- Every ordinary same-block operand is defined earlier than its use.
- Every phi has exactly one incoming value for each reachable predecessor and no duplicate or non-predecessor inputs.
- A phi incoming value must be available on that incoming edge: its defining block must dominate the predecessor block. A definition in the predecessor itself is available at its outgoing edge.
- All operands of a typed operation and all incoming values of a phi have compatible types.
- A future source statement/operation representation must carry an explicit block and position so its uses can be checked with the same dominance rule.

A graph that violates these invariants is rejected before evaluation or backend lowering.

## 4. Dominance analysis

For each reachable block, its dominator set contains the blocks that occur on every path from the entry to that block. The entry block dominates only itself. The fixed-point equations are:

```text
Dom(entry) = {entry}
Dom(block) = {block} union intersection(Dom(pred) for pred in reachable_predecessors(block))
```

The implementation also derives the immediate dominator and dominance frontier. Unreachable blocks are excluded from this analysis. Missing entries, duplicate block identities, and dangling edges are structural errors, not silently ignored.

The initial implementation uses a straightforward iterative algorithm suitable for the current prototype. A more efficient algorithm may replace it only if it preserves the same observable analysis results and passes the same graph corpus.

## 5. Phi semantics and implemented Genesis 1 control flow

A phi is an edge-selected value merge. When execution enters block (b) from predecessor (p), each phi in (b) selects exactly the input associated with (p). It is not an ordinary eager expression and must not evaluate every incoming operand. For loop-carried and mutually dependent phis, selected incoming values are resolved against the unchanged predecessor-iteration state before any destination phi is published.

The implemented Genesis 1 source subset emits multi-block CFGs for conditional branches, range loops, while loops, unconditional loops, and loop exits. Mutable bindings and loop indices use explicit phi values where control-flow paths merge. The reference evaluator executes these CFG edges and materializes phi values on edge traversal.

This is a prototype implementation, not a complete optimizer IR or native backend. It does not establish correctness for arbitrary future transformations or every possible graph shape; the validation and test corpus define the currently exercised contract.

## 6. Verification

The analysis suite covers:

- diamond and nested-join dominators/frontiers;
- loop headers and back-edge frontiers;
- unreachable blocks;
- duplicate block IDs, missing entry blocks, and dangling edges;
- values defined in a common dominator and used in successor blocks;
- rejection of cross-branch values that do not dominate a use;
- phi inputs defined in the predecessor or in a block dominating that predecessor;
- exact reachable-predecessor coverage and type agreement;
- unchanged Genesis 0 conformance behavior.

These tests are executable evidence for the implemented cases, not a mechanized proof of the entire language or all possible compiler transformations.
