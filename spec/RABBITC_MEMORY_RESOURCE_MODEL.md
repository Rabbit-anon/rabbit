# RABBITC Memory and Resource Model — Gate 2 Proposal

**Status:** proposal for technical review; not approved by the project owner.  
**Gate:** D9 prerequisite 2 of 9 — Memory/resource model.  
**Baseline:** Genesis 1 accepted; D1–D9 bootstrap governance decisions approved. Gate 1 remains a separate proposal on PR #50.

## 1. Authority and non-goals

This document proposes a memory/resource contract for ordinary RABBIT programs and the future RABBITC compiler-host profile. It is not an approved language change.

Approval would satisfy only Gate 2. It would not approve Gate 1, compiler implementation, seed expansion, runtime implementation, Genesis 2, merge, release or deployment. D9 still requires all nine technical gates to be specified, technically reviewed and explicitly approved before RABBITC implementation.

The contract must be independent of Rust, C, allocator implementation, host pointer width and target-specific layout. Gates 4–6 retain ownership of filesystem/process capabilities, ABI/backend details and runtime/platform integration.

Initial-profile non-goals:
- Threads, async tasks, shared-memory concurrency, atomics or data-race semantics.
- Tracing garbage collection.
- User-defined destructors or arbitrary finalizer callbacks.
- Unrestricted raw pointers, pointer arithmetic, unsafe blocks or FFI.
- Stable physical object layout or stable address guarantees unless separately specified.
- A promise that allocation can never fail or all resource exhaustion is recoverable.

## 2. Required outcomes

The accepted contract must define:
1. Which values are owned, borrowed, copied or moved.
2. Which aliases may coexist and which mutations are legal.
3. How long a borrow remains valid and how escape is rejected.
4. Initialization, replacement, invalidation and ownership transfer.
5. Recursive and dynamically sized values.
6. Allocation-capable operations and failure behavior.
7. Cleanup on normal and abnormal control-flow exits.
8. Stack, recursion, collection and total-resource limits.
9. Prevention of use-after-free, double-free, dangling references and invalidated collection access in safe code.
10. Conformance evidence for reference and native implementations.

## 3. Terminology

- **Owned value:** a value whose storage/resource responsibility is held by one logical owner at a time.
- **Move:** transfer of ownership that makes the source binding unavailable until valid reinitialization.
- **Copy:** creation of an independent value under explicitly defined copy semantics.
- **Borrow:** temporary access without transferring ownership.
- **Shared borrow:** read-only access through the borrow.
- **Mutable borrow:** exclusive access that permits mutation.
- **Region/lifetime:** a statically checked interval during which a reference is guaranteed to designate a live value.
- **Resource:** runtime-managed capacity or an external entity requiring release.
- **Cleanup:** deterministic release when ownership ends; no user-defined destructor is assumed.
- **Invalidation:** an operation that changes storage identity or lifetime so previous references cannot be used.

## 4. Design candidates and recommendation

| Model | Advantage | Main cost |
|---|---|---|
| Tracing garbage collection | Convenient shared object graphs | Collector/runtime complexity and nondeterministic reclamation |
| Pure value semantics with deep copies | Simple aliasing | Potentially expensive copies and awkward recursive data |
| Affine ownership with checked borrowing | Deterministic ownership and efficient mutation | More complex type checking and diagnostics |
| Reference counting | Convenient shared ownership | Cycles, overhead and reference-count policy |

**Recommendation, not owner-approved:** use affine ownership with checked borrowing:
- One logical owner for each owned non-Copy value.
- Ownership may move but is not implicitly duplicated.
- Copy is limited to explicitly defined value types.
- Multiple shared borrows may coexist.
- A mutable borrow is exclusive with all overlapping borrows.
- References cannot outlive their referents or escape a shorter-lived region.
- No implicit shared ownership or reference counting in H0.
- No unsafe escape hatch in the initial compiler-host profile.

Reviewers must challenge whether this supports compiler ASTs, symbol tables, diagnostics, sequences, strings and recursive types without hidden compiler intrinsics or pervasive awkwardness.

## 5. Ownership and binding semantics

The final contract must define:
- Whether ownership attaches to bindings, expressions, aggregate fields or all three.
- The Copy set and whether aggregate Copy is derived.
- Whether user-defined Copy is allowed; recommendation: exclude it from H0.
- Move points for initialization, assignment, return, arguments and aggregate construction.
- Whether reading a non-Copy binding moves it or requires explicit move syntax.
- Reinitialization of moved-from bindings.
- Partial moves from records and sequences.
- Field-wise ownership and cleanup order.
- Assignment replacement and failure atomicity.
- Pattern matching over owned versus borrowed values.
- Ownership transfer through Result/Option and postfix propagation.
- Return-value ownership and parameter passing.

**Recommendation:** Int, Bool, Float64 and Unit are Copy. Aggregate Copy must be governed by explicit rules, not inferred from representation. Moving a value makes its source binding unusable until reassigned.

## 6. Borrowing and aliasing

At minimum, the specification must define:
- Shared borrows permit reads only through that borrow.
- Mutable borrows permit reads and writes through the exclusive borrow.
- A shared and mutable borrow of overlapping storage cannot coexist.
- Two mutable borrows of overlapping storage cannot coexist.
- Disjoint fields may be borrowed independently only where non-overlap is proven.
- Dynamic index projections are conservative unless non-overlap is proven.
- Temporary borrowing and temporary lifetime extension.
- Returned borrows and function lifetime relationships.
- Borrowed values stored in records or sequences.
- Reallocation or mutation that invalidates a live borrow.
- Prohibition on manufacturing references from integers, raw addresses or unchecked casts.

### 6.1 Syntax and lifetime representation

Gate 1 intentionally left reference types out of its H0 grammar pending Gate 2. This gate must propose:
- Shared and mutable reference type syntax.
- Borrow expression syntax.
- Function parameter and return lifetime relationships.
- Inferred versus explicitly named lifetimes.
- References inside generic types and aggregate fields.
- Whether references may be stored in heap-allocated structures.
- Diagnostics for unsatisfied or ambiguous lifetime constraints.

**Recommendation:** begin with inferred lexical regions and explicit lifetime parameters only where function signatures require them. Do not freeze syntax until examples establish soundness and implementability.

## 7. Mutation and invalidation

The contract must cover mutation through mutable bindings, fields, sequences, byte buffers and borrowed references. Strings remain immutable unless Gate 1 is explicitly revised.

For growable collections, operations that may invalidate element borrows include capacity growth, removal, insertion, clear, shrink, destruction and storage relocation.

**Recommendation:** reject operations that could relocate, remove or invalidate an element while a borrow of that element is live. Do not promise stable element addresses for Seq<T>. Capacity-preserving mutation is allowed only where the contract proves that the borrow remains valid.

## 8. Recursive and dynamically sized structures

The language must distinguish statically sized records/enums, indirect recursive structures, dynamically sized sequence/string/byte storage, cyclic graphs and deep nesting.

**Recommendation:** recursive value types must cross an explicit indirection or dynamically sized container boundary. Reject infinitely sized direct recursive layouts. Cyclic ownership and shared graph identity are not H0 requirements. Gate 5 owns target-specific physical layout; this gate owns semantic validity and lifetime rules.

## 9. Allocation and failure semantics

The final contract must identify allocation-capable operations, including initial allocation, capacity growth, formatting/conversion, compiler data-structure growth and runtime metadata where observable.

It must define size arithmetic overflow, alignment, maximum object size, fragmentation, allocator failure and resource quota exhaustion.

**Recommendation:** public allocation-capable operations return explicit recoverable errors where safe. They must not silently truncate, expose partially initialized values or conflate OOM with bounds errors.

Distinguish:
- Requested-size arithmetic overflow.
- Documented maximum-size violation.
- Allocator OOM.
- Runtime/global resource quota exhaustion.
- Stack exhaustion.

Do not claim OOM is recoverable if the runtime cannot safely construct an error or perform cleanup under OOM. A minimal emergency/fatal path may be necessary and must be specified.

## 10. Deterministic cleanup and resource lifetime

Gate 1 excludes user-defined destructors in H0. Gate 2 must define cleanup without arbitrary user code.

Specify cleanup on normal scope exit, return, break, continue, propagation through ?, runtime errors, allocation failures and partial construction. Define cleanup order for locals, aggregate fields and partially initialized aggregates. Define whether cleanup can fail and how secondary errors interact with the primary error.

**Recommendation:** use deterministic reverse-initialization order for local bindings and aggregate components. Ownership transfer suppresses cleanup in the source. Cleanup must not execute user-defined code in H0. A secondary cleanup failure must never silently replace the primary failure.

Static scope checking is not proof that runtime cleanup executes correctly. Both must eventually be validated.

## 11. Stack, recursion and execution resources

Specify call-stack resource consumption, recursion exhaustion, recovery guarantees, maximum source/program/collection sizes, limit configuration and reporting, and independent budgets for parser nesting, arithmetic, collection growth and recursive type traversal.

**Recommendation:** document deterministic resource-limit errors for ordinary bounded operations where recovery is safe. Do not promise recovery from arbitrary native stack overflow. Use explicit work stacks for attacker-controlled deep traversals where practical.

## 12. Seq access — Gate 1 dependency

Gate 1 deliberately leaves Seq.get unfrozen until Gate 2.

This gate must select a safe contract and specify bounds behavior and borrow duration. Candidate shapes:
- Owned Option<T>, requiring Copy or a defined move-out rule.
- Optional shared borrow, Option<&T>.
- Separate read-borrow and remove/take operations.
- A checked proxy/view with explicit invalidation rules.

Also specify interaction with push, set, removal, clear, growth, mutable access, iteration and mutation.

**Recommendation:** do not implicitly clone or move arbitrary T. Prefer borrowed read access plus a distinct ownership-transfer/removal operation. If reference syntax remains unresolved, keep the Gate 1 signature provisional.

## 13. Conformance and proof obligations

The conformance plan must include positive and negative fixtures for:

### Ownership
- Move then use source (reject); move then reinitialize (accept); double move (reject).
- Copy each Copy type; reject copying non-Copy aggregates.
- Return/argument transfer and partial aggregate moves.

### Borrowing
- Multiple shared borrows (accept).
- Shared plus mutable overlap and two mutable overlapping borrows (reject).
- Disjoint field borrows (accept only if supported).
- Borrow escape and returning a reference to a local (reject).
- Valid returned borrow tied to an input (accept).
- Borrow across collection reallocation (reject).
- Conflicting access during mutable borrow (reject).

### Initialization and cleanup
- Definite initialization across control-flow paths.
- Partial construction failure.
- Cleanup on scope exit, return, break, continue and ?.
- Ownership transfer suppresses source cleanup.
- Deterministic cleanup order and cleanup after runtime failure.
- Cleanup failure does not mask the primary failure.

### Allocation and limits
- Size arithmetic overflow and allocation failure injection.
- Sequence growth failure leaves prior state valid and unchanged.
- Conversion failure and length/capacity boundaries.
- Stack/resource exhaustion behavior.
- Instrumented checks for leaks, double frees and use-after-free.

### Recursive types and native validation
- Finite indirect recursion accepted; infinite inline recursion rejected.
- Deep nesting and traversal limits.
- Recursive aggregate cleanup.
- Differential reference/native behavior.
- Sanitizer or instrumented allocator runs where supported.
- Stress/fuzz tests for borrow checking and cleanup.
- Deterministic diagnostics.

Tests are not a formal proof. Any soundness claim needs a separate proof or a clearly bounded argument.

## 14. Cross-gate ownership

| Topic | Gate 2 | Other gate |
|---|---|---|
| Reference/borrow semantics | Normative language rules | Gate 1 grammar/API |
| Recursive type validity | Semantic validity and lifetime | Gate 1 type declarations; Gate 5 layout |
| Allocation failure | Language-visible outcomes | Gate 6 runtime |
| File/process handle ownership | General ownership and cleanup | Gate 4 capabilities; Gate 6 runtime |
| Native stack/register representation | Abstract resource guarantees | Gate 5 ABI/backend |
| Module/package lifetime interactions | Reference escape rules | Gate 3 module identity |
| Diagnostic fixture format | Ownership diagnostic requirements | Gate 9 conformance |

## 15. Decision register — none owner-approved

| ID | Question | Recommendation | Status |
|---|---|---|---|
| G2-01 | Primary memory model | Affine ownership with checked borrowing | Proposed |
| G2-02 | Copy semantics | Explicit Copy primitives; no implicit aggregate deep-copy | Proposed |
| G2-03 | Borrow kinds | Shared and exclusive mutable borrows | Proposed |
| G2-04 | Lifetime representation | Inferred lexical regions; explicit parameters when needed | Proposed |
| G2-05 | Raw pointers/unsafe | Exclude from initial profile | Proposed |
| G2-06 | Recursive types | Require indirection for recursive layout | Proposed |
| G2-07 | Allocation failure | Recoverable errors where safe; documented fatal path otherwise | Proposed |
| G2-08 | Cleanup | Deterministic reverse-initialization cleanup; no user destructors in H0 | Proposed |
| G2-09 | Collection invalidation | Block relocation/removal while affected borrow is live | Proposed |
| G2-10 | Seq.get | Borrowed read access; separate move-out/removal API | Proposed |
| G2-11 | Stack exhaustion | No promise of recovery from arbitrary native stack overflow | Proposed |
| G2-12 | Shared ownership/cycles | No shared ownership or cycle collection in H0 | Proposed |

## 16. Author pre-review gaps — intentionally unresolved

An author-side review identifies the following areas as insufficiently specified for Gate 2 approval. They are recorded explicitly so reviewers do not mistake the recommendations above for a complete borrow-checking or runtime contract.

1. **Borrow-checking algorithm and control flow:** the proposal does not yet define the exact dataflow model for borrows across branches, loops, early returns, break, continue, and ?. It must define when a borrow begins and ends, including non-lexical last-use behavior if adopted, and how branch joins merge loan states.
2. **Reborrowing:** nested shared and mutable reborrows are not specified. The contract must state when a mutable borrow may be temporarily reborrowed, whether the original borrow is suspended, and when it becomes usable again.
3. **Projection and alias analysis:** overlapping fields, nested fields, dynamic indices, slices, unions/variant payloads and unknown projections need a conservative, deterministic rule. The current phrase “where non-overlap is proven” is not itself an algorithm.
4. **Lifetime constraints:** inference, outlives relations, variance, generic lifetime parameters, lifetime elision and diagnostics need a finite, implementable model. The proposal must not assume a Rust-compatible model without independently specifying it.
5. **Interior mutability:** the proposal does not yet define whether any safe interior-mutability primitive exists. Recommendation for the first profile: none; mutation must require an exclusive mutable borrow.
6. **Partial initialization and destruction:** field initialization state, partially moved aggregates, arrays/sequences with initialized prefixes, and cleanup after a failed element construction need explicit state and ordering rules.
7. **Failure/unwind boundary:** distinguish language-level recoverable errors propagated by Result/?, runtime traps, explicit process termination, fatal OOM, and native faults. State which paths guarantee cleanup and which terminate without unwinding.
8. **External resources:** file/process handles are owned resources but their close semantics and failure behavior are delegated to Gates 4 and 6. Those gates must inherit a single ownership/cleanup contract rather than inventing incompatible rules.
9. **Stack and tail calls:** the language must specify whether stack exhaustion is a catchable runtime error, fatal termination, or platform-defined. Tail-call optimization must not be a correctness requirement unless explicitly guaranteed.
10. **Concurrency and future profiles:** H0 excludes concurrency, but the ownership model should avoid making future thread-safety claims accidentally. No Send/Sync-like property is implied by ownership alone.

These are known completeness gaps, not review findings and not decisions. The proposal must be revised after technical review to close them or explicitly defer them with a safe, testable rule. Gate 2 cannot be approved while a gap leaves safe-program behavior ambiguous or permits unsound references.

## 17. Independent review questions

Reviewers must provide severity, exact section, minimal counterexample, violated requirement and proposed correction.

1. Is the ownership/borrow model sound and implementable without hidden compiler-only features?
2. Can it support compiler AST/IR and ordinary programs without pervasive heap allocation?
3. Is the Copy boundary coherent for generic containers and pattern matching?
4. Are partial moves, assignment replacement and cleanup fully specified?
5. Can recursive AST/type structures be represented safely and efficiently?
6. Is Seq.get safe under growth, mutation and iteration?
7. Is OOM behavior honest when constructing an error may itself allocate?
8. Are cleanup guarantees compatible with all control-flow exits and runtime failures?
9. Are resource limits portable across the approved target matrix?
10. Which claims require formal proof, and what is the smallest defensible soundness argument?

## 18. Acceptance criteria

Gate 2 is ready for owner approval only when:
- Every decision in Section 15 is resolved or explicitly deferred with a safe fallback.
- Ownership, borrowing, aliasing, lifetime and mutation rules are normative and consistent.
- Recursive type and collection invalidation rules are complete.
- Allocation failure, OOM, cleanup and stack/resource exhaustion behavior are explicit.
- Gate 1 Seq.get and reference syntax dependencies are reconciled without silently approving Gate 1.
- Cross-gate responsibilities do not contradict D1–D9.
- The conformance matrix includes positive, negative, failure-injection and native differential cases.
- Independent technical review findings are resolved or explicitly accepted by the owner.
- The project owner explicitly approves Gate 2 as a whole.

Until then, Gate 2 remains unapproved and RABBITC implementation remains blocked by D9.

## 19. Current status

This is a review proposal, not a frozen specification. No RABBITC compiler, Rust seed expansion, runtime, allocator, standard-library implementation or Genesis 2 work is included or authorized. No merge, release or deployment is authorized.
