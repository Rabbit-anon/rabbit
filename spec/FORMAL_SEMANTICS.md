# RABBIT Formal Core Semantics — Research Draft 0

**Status:** formalization proposal; non-normative and incomplete. The Genesis 0 reference evaluator implements only the existing integer-expression subset.  
**Depends on:** [Computational Foundations](COMPUTATIONAL_FOUNDATIONS.md), [Core Language](CORE_LANGUAGE.md), and [Execution Model](EXECUTION_MODEL.md).

This document defines candidate judgments, transition systems, and conformance obligations. The parser and reference evaluator implement a narrow Genesis 0/1 source subset: a single zero-argument function with integer and Boolean expressions, bindings, and the documented structured-control-flow constructs. They do not implement the ownership, capability, region, task, cancellation, or cleanup rules described by this research draft. The Genesis 0 choices in §12 resolve the design profile but do not make unimplemented facilities executable.

## 1. Scope and semantic domains

The abstract core covers static typing, effects/capabilities, value and resource ownership, regions, expression evaluation, structured tasks, cancellation, cleanup, and failure propagation. It does not freeze final syntax, a garbage collector, ABI, actor mailbox semantics, scheduler algorithm, or intent-planner correctness.

Let e range over expressions, v over values, T over types, ρ over regions, ℓ over locations, r over resource identities, t over task identifiers, κ over capabilities, ε over effect sets, and E over failures.

A machine configuration is:

    C = ⟨e, σ, H, O, R, Q, K⟩

where σ is the environment/store, H the managed heap, O the ownership/borrow ledger, R the region ledger, Q the task table, and K the capabilities granted to the current computation.

A transition is C → C'; →* is its reflexive-transitive closure. Terminal outcomes are success, recoverable error, cancellation, panic, or fatal runtime failure.

An observation includes returned values/failure classes, externally visible effects and their specified order, resource-release obligations, and outcomes visible at task join/supervision boundaries. Heap strategy and instruction selection are not observations unless a later version exposes them. Optimization is valid only when it preserves specified observations.

## 2. Typing, effects, and authority

### 2.1 Contexts and judgment

- Γ: ordinary typing environment.
- Ω: ownership context.
- Λ: region/lifetime context and outlives relation.
- K: capabilities available to the computation.
- Π: runtime policy describing permitted capability use.

Ownership entries are abstractly Plain(x:T), Identity(x:T, owner=t), Resource(x:R, live), or Borrow(x:R, shared|exclusive, lifetime=α).

The central judgment is:

    Γ; Ω; Λ; K; Π ⊢ e : T ! ε ▷ Ω'

It means e has type T, may perform effects ε, and transforms ownership context Ω into Ω'. A derivation is valid only when all static obligations hold. Runtime checks remain necessary when authority depends on external policy or can be revoked.

### 2.2 Core rules

**Plain read:** if Γ(x)=T and Plain(x:T) is in Ω, then x has type T, has no effects, and leaves Ω unchanged. Plain immutable values are duplicable.

**Affine move:** if Γ(x)=R and Resource(x:R,live) is in Ω, using x as a resource value consumes its source entry. The destination receives the unique live authority. No typing rule duplicates a live resource.

**Function call:** a function type declares parameter modes, result type, and effect set. Arguments are checked left-to-right using their declared ownership modes. The call is valid only when its required capabilities are present and policy permits the operation.

**Effect inclusion:** an expression with effects ε is admissible in a function declaring ε_f only if ε ⊆ ε_f. Pure functions declare ε_f=∅. Effects describe possible actions; they do not grant authority.

**Capability use:** an operation requiring κ is statically admissible when κ∈K and Π permits it. If policy is only knowable at runtime, denial produces PermissionDenied. A type name alone never grants capability possession.

### 2.3 Mutable identity and borrowing

A mutable identity value has one owning isolation domain. Safe code cannot create two simultaneous exclusive authorities to the same identity. Shared borrows are read-only; an exclusive borrow excludes all other live borrows and mutation authorities.

Borrow obligations:
1. borrow lifetime α is contained in the owner's lifetime;
2. multiple shared borrows may coexist;
3. an exclusive borrow is unique;
4. a borrow cannot be stored or returned beyond α;
5. Genesis 0 forbids every borrow from crossing a task suspension. A later language version may add suspension-safe borrows only with a specified proof and representation.

The borrow checker algorithm, reborrowing, variance, pinning, and suspension-safe references remain unresolved. These are safety constraints, not a finished checker design.

### 2.4 Type-safety goals

**Preservation:** a well-typed configuration that takes a valid step remains well-typed under updated contexts, or reaches a specified terminal failure.

**Progress:** a closed, well-typed program with required capabilities is a value, can step, or is blocked only on an explicitly modeled external event. It must not become stuck due to an unclassified internal state.

These are proof goals; this draft does not prove them.

## 3. Ownership, transfer, and regions

### 3.1 Resource state

Each external resource has exactly one authoritative state:

    Unallocated → Live(owner) → Released
    Live(owner=t1) → Live(owner=t2)     (atomic transfer)

A failed transfer leaves the original owner unchanged. A successful transfer invalidates source-side use. No transition creates two live owners.

### 3.2 Move, borrow, release

**MOVE:** permitted only when the current task owns a live resource and transfer to the destination is allowed. The source binding becomes unavailable; the destination becomes the sole owner.

**BORROW:** permitted only while the owner is live, no conflicting borrow exists, and the borrow lifetime is within the owner's lifetime. A borrow grants access, not ownership.

**RELEASE:** permitted only for the live owner and when no borrow remains. Release consumes the authority exactly once. A second release, use-after-release, or release during a live borrow is rejected statically where possible and trapped at runtime otherwise. If external close fails, logical ownership remains consumed; the handle does not become reusable.

### 3.3 Regions

A region ρ has a lexical lifetime. A reference into ρ cannot outlive ρ. Genesis 0 permits explicit copy-out only for immutable plain values whose type is marked Copy; the operation creates a distinct value owned by the destination region. It does not preserve object identity. Mutable identity values and resource handles cannot be promoted or copied out. Region teardown invalidates region-local references. Region exhaustion is an explicit resource/budget failure; no silent unbounded fallback is permitted.

### 3.4 Managed heap boundary

The managed heap may reclaim unreachable managed allocations using an implementation-defined tracing or hybrid strategy. Moving/compacting collection is permitted but must preserve all language-visible references and object identity. Identity equality is not exposed by Genesis 0 syntax; if introduced later, it must remain stable across collection. Mutable identity objects have one owning task/isolation domain. External resource handles are never finalized or released by garbage-collection timing; resource ownership remains explicit and affine.

This distinction is essential: managed storage and affine external-resource authority solve different problems.

## 4. Evaluation semantics

A small-step transition has the form:

    ⟨e, σ, H, O, R, Q, K⟩ → ⟨e', σ', H', O', R', Q', K'⟩

The pure sequential core is deterministic for fixed inputs and numeric semantics. External effects and task scheduling are explicit sources of nondeterminism.

### 4.1 Evaluation order and arithmetic

For a binary operation, evaluate the left operand before the right operand. Integer arithmetic is checked. Overflow produces ArithmeticOverflow; division by zero produces DivisionByZero; signed minimum divided by -1 produces ArithmeticOverflow. Integer division truncates toward zero. Wrapping and saturating behavior require separately specified operations.

### 4.2 Bindings and scope

A binding evaluates its initializer before introducing its name. A name is visible only after its binding in the lexical scope. Duplicate same-scope bindings and use-before-definition are rejected. Inner-scope shadowing must be explicitly adopted by the language version.

On block exit, lexical bindings and borrows end. Owned resources are released by the cleanup stack in reverse acquisition order on normal return and every modeled failure/cancellation path.

### 4.3 External operations

An external operation declares an effect and capability requirement. It may return a value or a defined failure such as PermissionDenied, NotFound, TimedOut, or Unavailable. The runtime must not fabricate success when the external result is unknown.

## 5. Error and outcome semantics

### 5.1 Outcome algebra

    Outcome<T> =
      Success(T) | Error(E) | Cancelled(CancelInfo)
      | Panicked(PanicInfo) | Fatal(FatalInfo)

Recoverable domain errors use Result<T,E>; absence uses Option<T>. Cancellation is not success and is not an ordinary domain error. Fatal denotes runtime/process conditions for which normal task-level recovery is not guaranteed.

### 5.2 Propagation

- Error(e) terminates the current expression path and propagates to an enclosing result boundary unless handled.
- Cancelled(c) terminates ordinary computation at a cancellation point and enters cleanup.
- Panicked(p) terminates normal execution of the current task and enters cleanup.
- Fatal(f) may terminate the process/runtime; cleanup guarantees are limited to the runtime's explicit fatal-failure contract.
- No failure class may silently become Success.

### 5.3 Cleanup protocol

Each resource scope maintains a cleanup stack in acquisition order. On exit:
1. stop admitting new ordinary work in the scope;
2. run cleanup in reverse acquisition order;
3. run each cleanup at most once;
4. do not let ordinary cancellation skip an already-started cleanup action;
5. record cleanup failures without replacing an existing primary failure;
6. release scope ownership entries and invalidate its borrows;
7. propagate the combined outcome.

Genesis 0 cleanup actions are synchronous, non-suspending, non-spawning, and must not perform unbounded blocking work. Each language-level cleanup action receives its own deterministic instruction budget. Exhaustion produces CleanupBudgetExceeded for that action, records the failure, and continues with remaining cleanup actions. A host adapter may participate only if it declares a bounded cleanup contract. RABBIT does not promise to forcibly terminate a hung foreign call; such a call violates the adapter contract and may prevent process termination.

### 5.4 Deterministic failure aggregation

Represent combined failures as FailureBundle(primary, secondary[]).

| Body outcome | Cleanup outcomes | Result |
|---|---|---|
| Success | all succeed | Success |
| Success | one or more fail | first cleanup failure is primary; remaining failures are secondary |
| Error(e) | any fail | e remains primary; cleanup failures are secondary |
| Cancelled(c) | any fail | cancellation remains primary; cleanup failures are secondary |
| Panicked(p) | any fail | panic remains primary; cleanup failures are secondary |
| Fatal(f) | cleanup attempted and fails | fatal remains primary where observable; cleanup failures are diagnostic attachments |

“First cleanup failure” means first encountered in reverse-acquisition cleanup order, not whichever asynchronous callback reports first. Secondary failures preserve that order. Nested scopes combine internally first; their resulting outcome becomes the enclosing body's outcome.

Cancellation is cooperative at defined points. Once cleanup begins, ordinary cancellation is masked until the current bounded cleanup action returns. Cleanup cannot suspend, spawn tasks, or acquire new authority. Process termination by the host OS is outside language cleanup guarantees.

## 6. Task-state transition system

### 6.1 States

Created, Runnable, Running, CancelRequested, Cleaning(outcome), Completed(value), Failed(error), Cancelled(info), Panicked(info), and Fatal(info). Genesis 0 has no detached-task state.

Terminal states are Completed, Failed, Cancelled, Panicked, and Fatal. Genesis 0 has no detach transition.

### 6.2 Allowed lifecycle

    Created --start--> Runnable --dispatch--> Running
    Created/Runnable/Running --cancel request--> CancelRequested
    Running --normal return/error/panic/cancel observed--> Cleaning(outcome)
    Cleaning --cleanup succeeds--> corresponding terminal outcome
    Cleaning --cleanup fails--> Failed if body succeeded;
                                otherwise preserve body outcome and attach cleanup failure
    Running --fatal runtime failure--> Fatal (best-effort cleanup only)

Cancellation requested is not cancellation completed. A task becomes Cancelled only after observing cancellation and completing required cleanup.

### 6.3 Transition invariants

1. A task starts at most once.
2. Terminal states are absorbing.
3. Repeated cancellation is idempotent and cannot duplicate cleanup.
4. Join may suspend until the task is terminal.
5. A parent cannot complete until every structured child is terminal.
6. Parent error, panic, or cancellation requests cancellation of all live structured children; the parent then waits for their cleanup and terminal outcomes.
7. A child failure does not implicitly cancel siblings. The scope waits for all children, then aggregates outcomes deterministically.
8. Genesis 0 does not support detach. A future supervised-task feature requires a separate explicit design and conformance profile.

### 6.4 Parent/child failure aggregation

The parent records child outcomes in child-creation order, regardless of completion order. If the parent body failed, panicked, or was cancelled, that body outcome remains primary and child outcomes are secondary. If the body succeeded, the first non-success child outcome in creation order becomes primary; later child outcomes are secondary. A child failure does not trigger implicit sibling cancellation: the scope waits for all children. This wait-for-all policy is chosen to make failure aggregation independent of scheduler timing. A future fail-fast mode, if desired, must be explicit and separately specified.

### 6.5 Scheduling

The scheduler may choose any runnable task. Genesis 0 promises no deterministic interleaving, fairness, or bounded scheduling latency. Race freedom does not imply deterministic output order. Deterministic aggregation is based on task-creation order, never completion order.

## 7. Intent boundary

An intent computation cannot bypass core semantics. Its authority must be a subset of caller-granted capabilities; its budget cannot exceed the caller's remaining budget; each candidate plan must preserve ownership, effect, task, and error obligations. A planner cannot turn denied authority into permission, duplicate a resource, extend a borrow lifetime, suppress failure, or detach a task without authority. Planner soundness requires a separate formal specification.

## 8. Worked examples

These are abstract pseudocode, not accepted parser syntax.

**Valid transfer:** acquire resource a; move a into b; close b. After the move, a is unusable and b is the sole live owner.

**Invalid duplication:** acquire a; assign b=a without move or an explicitly supported shared abstraction. Reject because affine authority would be duplicated.

**Invalid region escape:** return a reference to a value allocated in an inner region. Reject because the reference outlives its region; require checked promotion/copy.

**Invalid capability:** a function declares filesystem-read effect but has no filesystem-read capability. Reject statically if known; otherwise runtime returns PermissionDenied.

**Cleanup precedence:** acquire A, then B, then fail with BodyError. Cleanup order is B then A. If both closes fail, BodyError remains primary and secondary failures are ordered [B,A].

**Cancellation:** parent requests cancellation while child is in a cancellation-aware wait. Child observes cancellation at the next defined point, enters Cleaning, releases resources once, then becomes Cancelled. Parent cannot complete before every structured child is terminal.

## 9. Machine-testable conformance schema

A test record should contain a stable ID, language version, source, expected phase, expected structured diagnostic/outcome code, and observable trace. The harness must compare structured results, not diagnostic prose.

| ID | Area | Condition | Expected |
|---|---|---|---|
| TYP-001 | typing | integer binding with integer initializer | accept |
| TYP-002 | typing | integer binding with boolean initializer | reject at type check |
| EFF-001 | effects | pure function performs filesystem read | reject |
| CAP-001 | capability | operation without required capability | static reject or runtime PermissionDenied |
| OWN-001 | ownership | move live resource | accept; source invalidated |
| OWN-002 | ownership | use source after move | reject |
| OWN-003 | ownership | duplicate resource handle | reject |
| OWN-004 | borrowing | two shared borrows | accept |
| OWN-005 | borrowing | shared and exclusive borrow overlap | reject |
| OWN-006 | borrowing | release while borrowed | reject |
| REG-001 | regions | return shorter-lived reference | reject |
| REG-002 | regions | checked promotion succeeds | accept |
| EVAL-001 | evaluation | observable operand effects | left operand first |
| NUM-001 | arithmetic | integer overflow | ArithmeticOverflow |
| NUM-002 | arithmetic | division by zero | DivisionByZero |
| NUM-003 | arithmetic | signed minimum divided by -1 | ArithmeticOverflow |
| ERR-001 | errors | success body; cleanup fails | cleanup failure primary |
| ERR-002 | errors | body and cleanup fail | body failure primary |
| ERR-003 | errors | multiple cleanup failures | reverse acquisition order |
| TASK-001 | tasks | parent exits with live child | wait/cancel; never abandon |
| TASK-002 | tasks | repeated cancellation | one cleanup execution |
| TASK-003 | tasks | cancellation during cancellable wait | Cancelled after cleanup |
| TASK-004 | tasks | child failure at join | parent observes failure |
| TASK-005 | tasks | attempt to use unsupported detach feature | reject as unsupported syntax |
| INT-001 | intent | plan requests capability outside contract | reject before execution |
| INT-002 | intent | plan exceeds resource budget | reject before execution |

Property-based/adversarial tests must assert: at most one live owner per resource; no safe use-after-release; no reference outlives region; no conflicting borrows; each resource cleanup at most once; cleanup/error order independent of scheduler timing; terminal task states absorb transitions; repeated cancellation does not duplicate cleanup; parent completion implies every structured child is terminal; denied capabilities never produce successful external operations; optimized execution preserves reference-evaluator observations.

## 10. Conformance architecture

1. Parser tests: syntax and source locations.
2. Static semantic tests: type, effect, capability, ownership, borrow, region.
3. Reference evaluator: deterministic expression evaluation and observable results for the supported subset; an explicit small-step transition engine remains future work.
4. Runtime protocol tests: cleanup, task lifecycle, cancellation, aggregation.
5. Differential tests: optimized execution versus reference evaluator.
6. Model-based tests: generated task/ownership event sequences.
7. Adversarial tests: revoked capabilities, allocation exhaustion, failing cleanup, cancellation races, malformed external results.

Each test labels whether it checks a normative rule, proposed rule, or implementation-specific property. A test passing does not by itself make a draft rule normative.

## 11. Security obligations

- Static checks do not replace runtime validation at FFI, deserialization, plugin, or OS boundaries.
- Capability handles must be unforgeable within the threat model and scoped to delegated operations.
- Resource release must be guarded at runtime even if static checking rejects duplicate release.
- Cancellation and cleanup must not create authority escalation.
- Task IDs, resource identities, and region tokens must not be forgeable by untrusted source.
- Unsafe code must state which static invariants it may violate and which runtime checks remain mandatory.
- Fatal runtime corruption is outside ordinary cleanup guarantees; the boundary must be documented.

## 12. Resolved Genesis 0 semantic profile

The following choices resolve the corresponding design questions for the Genesis 0 profile. They are binding for this profile once adopted; they do not claim that all facilities are implemented by the current evaluator.

1. **Borrowing across suspension:** forbidden. No live borrow may cross await, yield, or any task suspension point.
2. **Region promotion:** explicit copy-out is allowed only for immutable plain Copy values. Identity and resource values cannot be promoted by copying; resource ownership can move only through an explicit transfer operation.
3. **Managed heap identity:** moving collection is permitted but must preserve references and identity. Genesis 0 exposes no identity-comparison operator. Mutable identity remains confined to one task/isolation owner.
4. **Child failure:** wait-for-all. A child failure does not implicitly cancel siblings. Parent body error/panic/cancellation cancels live children; the parent waits for all child cleanup. Aggregate by child-creation order.
5. **Cancellation points:** before each statement, at loop back-edges, immediately before task suspension, immediately after resumption, and before/after an external operation. A non-cancellable host call already admitted is allowed to return; cancellation is observed at the next point. Constructs not present in Genesis 0 have no runtime cancellation behavior yet.
6. **Cleanup:** synchronous, non-suspending, non-spawning, bounded language cleanup. Cleanup budget exhaustion is CleanupBudgetExceeded and does not skip later cleanup entries. Host cleanup adapters must declare bounded behavior. RABBIT cannot forcibly kill a hung foreign call.
7. **Fatal failures:** ordinary resource, allocation, permission, and host-operation failures are not Fatal. Fatal is reserved for runtime-integrity/process-level failures. Best-effort cleanup may run only while runtime integrity is known; no cleanup guarantee is made after corruption or host process termination.
8. **Capability revocation:** authority is checked when an external operation is admitted. Revocation blocks subsequent operations but does not retroactively cancel an already-admitted atomic operation. Long-lived streams re-check at each externally visible operation boundary.
9. **Effects:** Genesis 0 reserves the canonical names io.console.write, fs.read, fs.write, net.connect, process.spawn, clock.read, random.secure, task.spawn, model.invoke, and unsafe.memory. Effect sets are finite and explicit; effect-row polymorphism and higher-order effect inference are deferred. Effects do not grant capabilities.
10. **Numbers:** Int is signed 64-bit two's-complement with checked arithmetic on every target. Wrapping and saturating operations must be explicit future operators. Floating-point types and their portable NaN/rounding/conversion profile are deferred.
11. **Detached tasks:** unsupported in Genesis 0. Every task is structurally owned and joined by its parent. A future supervised-task facility requires its own explicit capability, lifetime, shutdown, and failure policy.
12. **Diagnostics:** stable machine codes are phase-qualified. Genesis 0 uses ParseError; DuplicateBinding and UndefinedName; DivisionByZero and ArithmeticOverflow. Runtime cleanup/task codes are reserved for a later executable profile, including CleanupBudgetExceeded and TaskCancelled.

These decisions make the selected Genesis 0 behavior unambiguous. They do not imply that the current syntax or evaluator implements borrows, regions, capabilities, tasks, cleanup, or cancellation.

## 13. Remaining research questions

The following remain outside the executable Genesis 0 subset and must be settled before the corresponding features are implemented: exact borrow-checking and reborrowing rules; actor/mailbox semantics; resource transfer across isolation domains; async resource-close protocols; task fairness and priority; explicit fail-fast supervision if ever added; floating-point semantics; effect polymorphism; capability delegation and revocation races for multi-step operations; ABI/FFI guarantees; and a proof or mechanized model of preservation/progress for an expanded language.

The current parser/evaluator support the narrow Genesis 0/1 subset described in the repository's conformance fixtures. No implementation may claim conformance for ownership, capability, region, task, cancellation, cleanup, or other semantic facilities that are not represented in source and exercised end-to-end.

## 14. Normative status and versioning

All rules here are proposed, not normative. A normative edition must assign a language version; freeze grammar, semantic domains, judgments, and transition rules; remove omitted premises; prove or machine-check applicable preservation/progress claims; define cleanup/task/cancellation policies; and provide stable structured diagnostics plus conformance tests.

The current parser/evaluator cannot execute or validate most of the broader examples and facilities in this research draft. No compiler expansion should rely on unresolved research questions in §13.
