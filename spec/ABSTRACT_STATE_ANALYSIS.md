# Abstract-State Dataflow: Domain and Proof Obligations

**Status:** executable research specification for the current semantic CFG checker. It is not a proof of the complete RABBIT language, and it does not define new source syntax.

## 1. Concrete states and abstraction

For a single binding, the concrete ownership state is either available or moved. The abstract ownership domain is:

\[
O^\# = \{Available, Moved, MaybeMoved\}
\]

with partial order:

\[
Available \sqsubseteq MaybeMoved, \quad Moved \sqsubseteq MaybeMoved
\]

and no ordering between Available and Moved. The join is:

\[
a \sqcup b =
\begin{cases}
a & a=b \\
MaybeMoved & a\ne b
\end{cases}
\]

For borrow liveness, the concrete state is active or inactive. The abstract domain is Must and May, ordered Must ⊑ May; joining disagreement yields May. Definition certainty uses the same two-point shape: definitely-defined is below possibly-undefined.

An abstract binding also carries its value kind, region identity, and static definition site. Those fields are not joined by guessing: if incoming paths disagree about kind, region, or definition identity, the join reports an incompatible-state diagnostic. This is a deliberate conservative rejection, not a complete lattice element for arbitrary programs.

The borrow map similarly retains owner, kind, and static creation site. Different borrow identities cannot be merged by name alone. Region and lexical scope stacks are exact: unequal stacks are rejected. Region-to-scope ownership must also agree at joins. A region cannot outlive its creating scope, although an outer region may remain active while an inner scope exits.

## 2. Abstract state and join

An abstract state is the product of:
- a finite map from source binding names to abstract binding facts;
- a finite map from borrow IDs to abstract borrow facts;
- an exact stack of active region identities;
- an exact stack of active lexical scope identities;
- a mapping from each active region to the scope that created it.

For a binding present on both incoming edges, join combines ownership and definition certainty and requires the identity metadata to match. A binding present on only one edge is retained with definitely_defined = false. A borrow present on only one edge is retained with certainty = May.

This representation intentionally does not synthesize a binding or borrow identity for distinct definitions. Explicit typed SSA values and phi nodes are the compiler IR mechanism for representing value merges; source-name ownership checking remains conservative until lowering connects those identities to the semantic checker.

## 3. Transfer functions

Let F_i# be the abstract transfer for instruction i. The implemented transfers are partial: if a precondition cannot be established for every represented concrete state, the transfer returns a diagnostic instead of continuing.

- Declare(x): requires x absent from the abstract environment and any declared region active; adds an available, definitely-defined binding.
- Use(x): requires x definitely defined, available, and in a live region; rejects use during a possibly active exclusive borrow.
- Move(x,y): requires x definitely available and unborrowed, y absent; consumes x for affine kinds and creates y with the same value/region identity.
- Borrow(x,b,k): requires x available and no conflicting borrow; adds a definitely active borrow.
- EndBorrow(b): requires b definitely active; a possibly active borrow cannot be ended unconditionally.
- EnterRegion/ExitRegion: enforce unique active region names and stack nesting; exiting with a live borrow is rejected.
- CopyOut: permits only a region-bound Copy value, rejects an active exclusive borrow, and creates a non-region-bound copy.
- Perform: requires the effect declared, mapped to the requested capability, and granted by policy.

A transfer is sound when every concrete state represented by its input either satisfies the instruction's preconditions and maps to a concrete state represented by its output, or is rejected. The current tests check selected instances and finite-domain laws; they are not a mechanized proof of every transfer.

## 4. Fixed-point solver

For each reachable basic block b, the solver stores an abstract input state IN_b#. It initializes the entry block with the empty state and other blocks as unreachable. For every predecessor edge, it joins the predecessor's output state into the successor input. A block is reprocessed when its input changes.

The finite instruction graph bounds the number of binding and borrow identities; ownership, definition, borrow certainty, region facts, and scope facts have finite height. Therefore, on graphs whose joins remain representable, monotone propagation reaches a fixed point. Incompatible metadata and region states terminate analysis with diagnostics rather than widening away safety facts.

All CFG edges are considered feasible. The analysis does not use branch predicates, symbolic execution, or path-sensitive constant propagation.

## 5. Compiler-owned SSA value graph

The compiler IR assigns a unique ValueId to every typed value definition. Integer and Boolean constants, binding reads, arithmetic/comparison/logical expressions, and phi values are explicit definitions. Phi is an explicit merge node carrying predecessor-block and incoming-ValueId pairs associated with the source binding where applicable. Typed statements refer to values by ID, and typed semantic operations retain their input/output references alongside the checker instruction.

The implemented Genesis source subset is versioned: Genesis 0 remains the default integer profile; an explicit Genesis 1 header enables Boolean expressions/output, mutable bindings and assignment, if/else, bounded for-ranges, while, unconditional loop, break, and continue. The parser lowers these constructs into a multi-block CFG. The compiler creates SSA versions for mutable bindings and predecessor-indexed phi nodes at control-flow joins and loop headers.

Each compiled Genesis function is wrapped in an explicit lexical scope. Scope entry/exit are semantic IR instructions, not new source syntax. Scope exit removes local bindings, rejects borrows and regions that cross the scope boundary, and conservatively rejects live Resource values until deterministic runtime cleanup exists. Loop-body scopes allow per-iteration locals to be redeclared on a back-edge.

The typed-graph validator checks unique IDs, existing blocks, typed operands, source-span validity, unified block-local entity positions, definition-before-use, ordinary cross-block dominance, predecessor-edge phi completeness and binding-version consistency, and CFG terminator/branch-condition invariants. The evaluator uses the same typed graph and actual predecessor edges to select phi operands. The evaluator resolves all selected inputs against the predecessor's unchanged runtime state and installs the resulting phi values simultaneously on successor entry, including mutually dependent loop-carried phis.

This is a source-to-SSA implementation for the narrow Genesis 0/1 subset, not a general optimizer-grade SSA framework. Parameters, multiple functions, user-defined types, generic types, source-level ownership/borrow/region/effect/capability constructs, and native code generation remain outside the current language implementation.

## 6. Evaluator integration

The reference evaluator consumes the compiler-owned typed graph and follows SSA value references, including binding-read aliases and predecessor-selected phi inputs. It no longer maintains a second parser/type-checker implementation. The canonical pipeline is parse → source-located AST → typed SSA graph → CFG/phi/position validation → fixed-point semantic analysis → evaluator.

The evaluator executes the selected branch/loop edges, re-evaluates block-local SSA definitions on each block visit, and installs phi results simultaneously from the actual incoming predecessor. Execution has a configurable block-step budget (the default is 1,000,000) so a non-terminating program produces a controlled diagnostic rather than running indefinitely. Genesis 0 remains compatible as the default profile; Genesis 1 adds the documented Boolean, mutation, and control-flow subset. This does not imply support for functions with parameters, multiple functions, strings, modules, ownership source syntax, or the broader language roadmap.

## 7. Verification obligations and tests

The test suite must cover:
- join idempotence, commutativity, and associativity for compatible abstract facts;
- concretization inclusion: every concrete state represented by either input is represented by their join;
- monotonicity of transfer behavior for each supported instruction;
- positive and negative examples at branches, loop back-edges, moves, borrows, and region exits;
- malformed SSA IDs, missing operands, type mismatches, and invalid phi inputs;
- evaluator output and diagnostics against the versioned Genesis 0 and Genesis 1 conformance fixtures.

The finite-domain tests are exhaustive for the modeled scalar lattices. Scope tests cover loop-local redeclaration, out-of-scope access, borrow escape, region escape, resource abandonment, and mismatched scope joins. CFG tests cover selected branch and loop joins, fixed-point convergence, back-edge ownership changes, phi invariants, and evaluator execution; they are not exhaustive over all possible graphs. No formal theorem prover, refinement proof, native backend, or runtime memory-safety proof is claimed.
