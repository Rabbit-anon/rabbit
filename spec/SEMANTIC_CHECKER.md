# Executable Semantic Checker — Genesis 0 Prototype

**Status:** executable research prototype; not a normative language guarantee and not production-ready.

## Purpose

The `rabbit-semantics` crate provides an executable checker over a typed semantic instruction stream. This keeps semantic validation independent from the experimental source grammar: no syntax was added to express ownership, borrowing, regions, effects, or capabilities.

## Implemented checks

- **Ownership:** affine move for identity/resource values, use-after-move rejection, move-while-borrowed rejection. Plain Copy values remain usable after a move operation.
- **Borrowing:** multiple shared borrows may coexist; exclusive borrowing conflicts with every active borrow; exclusive borrows block ordinary use; every borrow must be explicitly ended before program completion.
- **Regions:** region nesting is checked; region-bound values cannot be accessed after region exit; explicit escape/copy-out is accepted only for plain Copy values; identity and resource values cannot escape.
- **Effects:** an operation's effect must be declared by the enclosing policy.
- **Capabilities:** the environment must explicitly map each effect to its required capability, the instruction must request that exact capability, and the capability must be granted. A declaration does not itself grant authority.

## Current abstraction and limitations

The checker is a single-pass analysis of a straight-line instruction stream. It is not yet connected to the parser, evaluator, or a compiler-owned typed semantic graph. It does not yet implement:

- control-flow graphs, branch joins, loops, path-sensitive state, or function/module boundaries;
- lifetime inference, reborrowing, reference escape analysis, or borrow checking across suspension;
- region promotion as a value-producing typed operation;
- task/actor isolation, concurrency, cancellation, cleanup, or runtime capability revocation;
- type inference, generic constraints, unsafe blocks, or ABI/FFI validation.

The current `EscapeRegion` instruction is a checker-level assertion that the requested escape is permitted; it does not itself create a destination binding. The caller must not treat it as a runtime copy operation.

## Acceptance evidence

Unit tests cover accepted and rejected ownership, shared/exclusive borrow combinations, moves while borrowed, region escape and expired-region access, undeclared effects, missing capabilities, and effect/capability mismatches. The required CI workflow runs `cargo test --workspace`.

A passing suite demonstrates only these modeled rules. It does not prove type soundness, memory safety of generated machine code, correctness of a runtime, or full RABBIT conformance.
