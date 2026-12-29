# Executable Semantic Checker — Genesis Source Subset

**Status:** executable research prototype for the documented Genesis subset; not a normative language-wide guarantee and not production-ready.

## Purpose

The `rabbit-semantics` crate participates in the real source-to-evaluator pipeline:

`source -> lexer/parser -> source-located AST -> typed SSA graph -> validated CFG -> fixed-point semantic analysis -> reference evaluator`

`compile_source` and `compile_and_check` operate on parsed RABBIT source. The evaluator consumes the compiler-owned graph; it does not maintain a second parser or type checker. The current language is deliberately narrow: one zero-argument `sprout main()` function per source file, with the implemented Genesis 0 and Genesis 1 statements and expressions. See `spec/GENESIS_1_STATE_AND_CONTROL_FLOW.md`.

The source parser/compiler currently emits ordinary binding, read, scope, branch, loop, and phi structures. The lower-level semantic CFG model additionally defines borrow, region, effect, and capability instructions. Those lower-level rules are exercised through direct CFG tests; the current RABBIT source grammar does not yet provide source constructs that emit all of them.

## Implemented checks

- **Typed values:** integer and Boolean values are distinct; arithmetic, comparison, Boolean operators, conditions, and output are type-checked. Mutable binding updates are lowered to SSA versions and merge phis.
- **CFG/SSA integrity:** IDs and block ownership are validated; source spans and block-local positions are checked; same-block definitions must precede uses; ordinary cross-block uses must satisfy dominance; phi inputs are validated against their incoming predecessor edges and binding versions.
- **Ownership model:** the CFG checker models affine moves for identity/resource values, use-after-move rejection, move-while-borrowed rejection, and Copy values that remain usable after a move operation. Current source-level bindings are Copy; source syntax for resource/identity ownership is not implemented.
- **Borrowing model:** multiple shared borrows may coexist; exclusive borrowing conflicts with every active borrow; exclusive borrows block ordinary use; every possibly active borrow must be ended before a return.
- **Lexical scopes and resource boundaries:** explicit scope entry/exit is tracked; bindings are removed at scope exit; scope stacks must agree at joins; and per-iteration locals can be re-declared after their loop-body scope closes. Borrows created in a scope must end before exit. Regions cannot outlive their creating scope. Region exit invalidates region-bound bindings and rejects live Resource values; live Resource values are also rejected at scope exit and function return until deterministic cleanup is implemented.
- **Regions:** nesting and region-bound value access are checked; region exit permanently invalidates all bindings tied to that region (retaining them only to report `RegionExpired`), even if the same region name is later reused. A live Resource cannot be abandoned at region exit. Explicit copy-out creates an independent plain Copy binding; identity and resource values cannot escape.
- **Effects and capabilities (IR-level):** an operation's effect must be declared by the enclosing policy; the environment must map each effect to its required capability; the instruction must request that capability; and the capability must be granted. A declaration does not itself grant authority.

## CFG dataflow model

The canonical CFG entry point is a forward worklist solver; path enumeration and the 4,096-path cutoff have been removed.

- Each reachable block has an abstract input state. Instructions apply transfer functions, and outgoing states are propagated to successors.
- At joins, ownership is joined into `MaybeMoved` when predecessors disagree; bindings not defined on every predecessor become possibly undefined; borrows are joined as `Must` or `May` active.
- Region and lexical-scope stacks must agree exactly at a join. Incompatible binding/borrow identities are rejected rather than silently merged. Static definition and borrow sites are retained so unrelated branch-local declarations are not mistaken for one shared value.
- The state domain is finite for a finite CFG and finite instruction set. The worklist repeats a block when its joined input changes, so reachable cycles are analyzed to a fixed point rather than rejected merely for being cycles.
- All CFG edges are considered feasible. There is no condition-based path pruning, symbolic execution, or constant propagation.

This is a conservative abstract interpretation, not an executable proof of full RABBIT soundness. It may reject valid graphs when the current IR cannot express a safe merge or lexical lifetime precisely. A diagnostic must never be suppressed just to make a graph pass.

## Compiler-owned typed graph

The parser supports Genesis 0 integer bindings, expressions, and output by default. The explicitly selected Genesis 1 profile adds Boolean values/operators/output, mutable bindings and assignment, `if`/`else`, half-open bounded `for` ranges, `while`, unconditional `loop`, `break`, and `continue`. The compiler lowers these constructs into a multi-block `TypedSemanticGraph` with source spans, explicit block-local positions, SSA values, branch/loop terminators, and predecessor-indexed phi nodes. `compile_and_check` validates the graph and sends its CFG projection to `check_dataflow`.

Phi and malformed-graph tests also construct graphs directly so that invalid predecessor edges, dominance, positions, and mutually dependent loop-carried values can be tested independently of parser reachability. The evaluator consumes the validated graph and executes statements by their explicit positions rather than relying on vector order.

## Explicit limitations

- No parameters, multiple function declarations, user-defined types, generics, modules, strings, comments, or general-purpose standard library.
- The source language does not yet expose ownership qualifiers, borrows, regions, effects, or capability declarations. Their current checker rules are IR-level models, not source-level guarantees.
- No lifetime inference, reborrowing, reference escape analysis, or borrow checking across suspension.
- Scope exit rejects live Resource values rather than running destructors; deterministic cleanup-stack execution is not implemented.
- `CopyOut` creates an abstract destination binding only in the checker model; it is not a runtime memory copy or lowering operation.
- No task/actor isolation, concurrency, cancellation, runtime capability revocation, native code generation, ABI, or FFI validation.
- This crate and its build currently use Rust as temporary bootstrap implementation infrastructure. That is not a RABBIT user requirement or permanent toolchain design; the staged self-hosting policy remains in `BOOTSTRAP_AND_SELF_HOSTING.md`.

## Acceptance evidence

Tests cover source-to-evaluator Genesis 0/1 conformance, SSA branch and loop merges, nested control flow, short-circuit behavior, malformed typed graphs, dominance and predecessor-edge phi invariants, ownership-lattice properties, branch-specific borrows, incompatible region states, region-name reuse after expiry, live-resource rejection at region exit, loop fixed-point convergence, source-located compiler/runtime diagnostics, and Unicode/UTF-16 source-map conversion. The required CI workflow runs strict Clippy and the complete workspace test suite.

A passing suite demonstrates only these modeled rules. It does not prove type soundness, memory safety of future generated machine code, correctness of a production runtime, or full RABBIT conformance.
