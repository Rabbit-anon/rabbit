# Executable Semantic Checker — Genesis 0 Prototype

**Status:** executable research prototype; not a normative language guarantee and not production-ready.

## Purpose

The `rabbit-semantics` crate provides an executable compiler pipeline for the supported Genesis source subset. Parsing is lowered into a compiler-owned typed semantic graph, then projected into a control-flow graph consumed by the semantic dataflow solver. The source grammar is unchanged; ownership, borrowing, regions, effects, and capabilities remain semantic IR concepts rather than new source constructs.

## Implemented checks

- **Ownership:** affine move for identity/resource values, use-after-move rejection, move-while-borrowed rejection. Plain Copy values remain usable after a move operation.
- **Borrowing:** multiple shared borrows may coexist; exclusive borrowing conflicts with every active borrow; exclusive borrows block ordinary use; every possibly active borrow must be ended before a return.
- **Lexical scopes:** explicit scope entry/exit is tracked in the abstract state; bindings are removed at scope exit, scope stacks must agree at joins, and per-iteration locals can be re-declared after their loop-body scope closes. Borrows created in a scope (including borrows of outer values) must end before that scope exits. Regions are associated with their creating scope and cannot outlive it; an outer region may remain active across an inner scope exit. A live Resource cannot be abandoned at scope exit; until deterministic cleanup is implemented, the checker rejects it.
- **Regions:** region nesting is checked; region-bound values cannot be accessed after region exit; explicit copy-out creates an independent plain Copy binding; identity and resource values cannot escape.
- **Effects:** an operation's effect must be declared by the enclosing policy.
- **Capabilities:** the environment must explicitly map each effect to its required capability, the instruction must request that exact capability, and the capability must be granted. A declaration does not itself grant authority.

## CFG dataflow model

The canonical CFG entry point is a forward worklist solver; path enumeration and the 4,096-path cutoff have been removed.

- Each reachable block has an abstract input state. Instructions apply transfer functions, and outgoing states are propagated to successors.
- At joins, ownership is joined into `MaybeMoved` when predecessors disagree; bindings that are not defined on every predecessor become possibly undefined; borrows are joined as `Must` or `May` active.
- Region and lexical-scope stacks must agree exactly at a join. Incompatible binding/borrow identities are rejected rather than silently merged. Static definition/borrow sites are retained so unrelated branch-local declarations are not mistaken for one shared value.
- The state domain is finite for a finite CFG and finite instruction set. The worklist repeats a block when its joined input changes, so reachable cycles are analyzed to a fixed point rather than rejected merely for being cycles.
- All CFG edges are considered feasible. There is no condition-based path pruning, symbolic execution, or constant propagation.

This is a conservative abstract interpretation, not an executable proof of full RABBIT soundness. It may reject valid programs when the current IR cannot express a safe merge or lexical lifetime precisely. A diagnostic must never be suppressed just to make a graph pass.

## Compiler-owned typed graph

`compiler::compile_source` parses the existing Genesis grammar and lowers it into `TypedSemanticGraph`, wrapping each function body in an explicit lexical scope. The graph has unique `ValueId` definitions for integer constants, binding reads, and binary operations; typed statements refer to those values, and semantic operations retain their value inputs/outputs. The IR also defines explicit `Phi` merge values with predecessor/value pairs and validates IDs, references, and type agreement. `compile_and_check` sends the graph's CFG projection directly to `check_dataflow`.

The current parser supports only a single function with integer bindings, integer expressions, and output. Consequently, parsed source currently produces a one-block graph and does not emit phi values. Explicit phi nodes are currently exercised through direct typed-graph construction; full cross-block dominance analysis and source-to-SSA lowering are not yet implemented. The current validator checks direct predecessor membership, complete phi inputs, and that each phi input is defined in its predecessor. Multi-block and loop behavior is exercised by direct typed-CFG construction; no branch or loop syntax has been introduced.

## Explicit limitations

- No parser syntax for branches, loops, functions with parameters, or user-defined types.
- The typed graph currently models the supported `Int` subset; general type inference, generic constraints, and typed phi/value nodes are not implemented.
- The current source grammar has no nested blocks or loop syntax, so nested and per-iteration scope behavior is tested by direct semantic CFG construction rather than parsed source. Shadowing is still rejected; it has not been adopted by the language version.
- Scope exit rejects live Resource values rather than running cleanup; deterministic cleanup-stack execution is not implemented.
- No lifetime inference, reborrowing, reference escape analysis, or borrow checking across suspension.
- `CopyOut` creates an abstract destination binding only in the checker model; it is not a runtime memory copy or lowering operation.
- No task/actor isolation, concurrency, cancellation, cleanup, runtime capability revocation, code generation, ABI, or FFI validation.
- This crate and its build currently use Rust as temporary bootstrap implementation infrastructure. That is not a RABBIT user requirement or permanent toolchain design; the staged self-hosting policy remains in `BOOTSTRAP_AND_SELF_HOSTING.md`.

## Acceptance evidence

Tests cover scalar lattice idempotence, commutativity, associativity and ownership concretization coverage; compatible abstract-state join associativity; branch joins, branch-specific borrow states, incompatible region states, valid loop convergence, and a move that becomes unsafe after a loop back-edge is merged. Compiler tests verify unique typed SSA values, explicit phi shape validation, undefined-name rejection, and parser error preservation. The reference evaluator now consumes the compiler-owned typed graph rather than maintaining a second parser/type-checker. The required CI workflow runs `cargo test --workspace`.

A passing suite demonstrates only these modeled rules. It does not prove type soundness, memory safety of generated machine code, correctness of a runtime, or full RABBIT conformance.
