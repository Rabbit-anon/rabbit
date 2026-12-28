# Executable Semantic Checker — Genesis 0 Prototype

**Status:** executable research prototype; not a normative language guarantee and not production-ready.

## Purpose

The `rabbit-semantics` crate provides an executable checker over a typed semantic instruction stream. This keeps semantic validation independent from the experimental source grammar: no syntax was added to express ownership, borrowing, regions, effects, or capabilities.

## Implemented checks

- **Ownership:** affine move for identity/resource values, use-after-move rejection, move-while-borrowed rejection. Plain Copy values remain usable after a move operation.
- **Borrowing:** multiple shared borrows may coexist; exclusive borrowing conflicts with every active borrow; exclusive borrows block ordinary use; every borrow must be explicitly ended before program completion.
- **Regions:** region nesting is checked; region-bound values cannot be accessed after region exit; explicit copy-out creates an independent plain Copy binding; identity and resource values cannot escape.
- **Effects:** an operation's effect must be declared by the enclosing policy.
- **Capabilities:** the environment must explicitly map each effect to its required capability, the instruction must request that exact capability, and the capability must be granted. A declaration does not itself grant authority.

## Current abstraction and limitations

The checker now has two layers. The base checker analyzes a straight-line instruction stream. The CFG layer explores every reachable path in an acyclic graph and checks each complete path independently; therefore a use after a move on even one branch is rejected at a later join. This is conservative path enumeration, not a merged-state fixed-point dataflow solver. A source adapter now parses the supported Genesis AST and lowers its expressions/bindings into a single-block CFG, then invokes the same semantic checker. The current source grammar has no branch or loop constructs, so this adapter cannot yet produce multi-block source CFGs. The adapter is an early compiler pipeline integration point, not yet a full compiler-owned typed semantic graph. It does not yet implement:

- loop fixed-point analysis (reachable cycles are explicitly rejected with `LoopAnalysisNotImplemented`), CFG state merging, or function/module boundaries;
- scalable symbolic path analysis beyond the fixed 4,096 path limit;
- lifetime inference, reborrowing, reference escape analysis, or borrow checking across suspension;
- region promotion as a value-producing typed operation;
- task/actor isolation, concurrency, cancellation, cleanup, or runtime capability revocation;
- type inference, generic constraints, unsafe blocks, or ABI/FFI validation.

`CopyOut` creates an abstract destination binding only in the checker model. It is not yet a runtime memory copy or a lowering operation; the future typed semantic graph must implement and verify that operation.

## Acceptance evidence

Unit tests cover accepted and rejected ownership, shared/exclusive borrow combinations, moves while borrowed, region escape and expired-region access, undeclared effects, missing capabilities, and effect/capability mismatches. CFG tests cover valid branch paths, a move on only one branch followed by a use at the join, a borrow left active on one branch, missing targets, and explicit rejection of cycles. Source-adapter tests cover valid parsed source, undefined names, duplicate bindings, and preserved parser errors. The required CI workflow runs `cargo test --workspace`.

A passing suite demonstrates only these modeled rules. It does not prove type soundness, memory safety of generated machine code, correctness of a runtime, or full RABBIT conformance.
