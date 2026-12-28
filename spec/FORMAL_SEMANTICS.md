# RABBIT Formal Core Semantics — Research Draft 0

**Status:** formalization proposal; non-normative, incomplete, and not implemented.  
**Depends on:** [Computational Foundations](COMPUTATIONAL_FOUNDATIONS.md), [Core Language](CORE_LANGUAGE.md), and [Execution Model](EXECUTION_MODEL.md).

This document defines candidate judgments, transition systems, and conformance obligations. It does not claim that the current parser or any runtime implements these rules. A future normative edition must resolve §12 and ship an executable conformance suite.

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
5. a borrow cannot cross task suspension unless its validity and isolation are explicitly proven.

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

A region ρ has a lexical lifetime. Values allocated in ρ cannot escape to a longer-lived destination unless a checked promotion/copy creates a value owned by the destination region. A reference into ρ cannot outlive ρ. Region teardown invalidates region-local references. Region exhaustion is an explicit resource/budget failure; no silent unbounded fallback is permitted.

### 3.4 Managed heap boundary

The managed heap may reclaim unreachable plain/identity allocations using an implementation-defined strategy, provided language-visible identity and lifetime rules are preserved. External resource handles are not released by garbage-collection timing. An object owning a resource must use explicit deterministic resource-scope ownership; reachability alone is insufficient.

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

Cleanup must be bounded or governed by a cleanup budget. A cleanup action that blocks forever is incompatible with guaranteed scope termination; timeout/abort semantics must be defined before promising hard termination. Arbitrary foreign destructors and non-cancellable system calls cannot be assumed safely interruptible.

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

Cancellation is cooperative at defined points. Once cleanup begins, ordinary cancellation is masked for each cleanup action. A separate hard-abort mechanism may exist only as an explicit runtime/fatal policy. Cleanup cannot start unbounded child tasks or acquire new authority.

## 6. Task-state transition system

### 6.1 States

Created, Runnable, Running, CancelRequested, Cleaning(outcome), Completed(value), Failed(error), Cancelled(info), Panicked(info), Fatal(info), and Detached(supervisor).

Terminal states are Completed, Failed, Cancelled, Panicked, and Fatal. Detached is not terminal; the task remains observable to its supervisor.

### 6.2 Allowed lifecycle

    Created --start--> Runnable --dispatch--> Running
    Created/Running --cancel request--> CancelRequested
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
5. A parent cannot complete while structured children remain non-terminal, unless supervision is explicitly transferred by detach.
6. Parent cancellation requests cancellation of structured children; it cannot silently abandon them.
7. Child failure is observed at join/supervision and cannot silently become parent success.
8. Detach requires explicit authority, a named supervisor/lifetime policy, and a failure-observation path.

### 6.4 Parent/child failure aggregation

The parent records child outcomes in child-creation order. If the parent body failed, that body failure remains primary and child failures are secondary. If the body succeeded, the first non-success child outcome in creation order becomes primary; later outcomes are secondary. Parent-requested cancellation remains primary when it initiated scope cancellation.

The child-panic policy (fail-fast sibling cancellation or wait-for-all) remains unresolved. Once the observed outcome set is known, aggregation order is independent of scheduler completion order.

### 6.5 Scheduling

The scheduler may choose any runnable task unless a construct specifies ordering/priority. This draft promises neither deterministic interleaving, fairness, nor bounded scheduling latency. Race freedom does not imply deterministic output order.

## 7. Intent boundary

An intent computation cannot bypass core semantics. Its authority must be a subset of caller-granted capabilities; its budget cannot exceed the caller's remaining budget; each candidate plan must preserve ownership, effect, task, and error obligations. A planner cannot turn denied authority into permission, duplicate a resource, extend a borrow lifetime, suppress failure, or detach a task without authority. Planner soundness requires a separate formal specification.

## 8. Worked examples

These are abstract pseudocode, not accepted parser syntax.

**Valid transfer:** acquire resource a; move a into b; close b. After the move, a is unusable and b is the sole live owner.

**Invalid duplication:** acquire a; assign b=a without move or an explicitly supported shared abstraction. Reject because affine authority would be duplicated.

**Invalid region escape:** return a reference to a value allocated in an inner region. Reject because the reference outlives its region; require checked promotion/copy.

**Invalid capability:** a function declares filesystem-read effect but has no filesystem-read capability. Reject statically if known; otherwise runtime returns PermissionDenied.

**Cleanup precedence:** acquire A, then B, then fail with BodyError. Cleanup order is B then A. If both closes fail, BodyError remains primary and secondary failures are ordered [B,A].

**Cancellation:** parent requests cancellation while child is in a cancellation-aware wait. Child observes cancellation at the next defined point, enters Cleaning, releases resources once, then becomes Cancelled. Parent cannot complete before the child is terminal or validly detached.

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
| TASK-005 | tasks | detach without authority/supervisor | reject |
| INT-001 | intent | plan requests capability outside contract | reject before execution |
| INT-002 | intent | plan exceeds resource budget | reject before execution |

Property-based/adversarial tests must assert: at most one live owner per resource; no safe use-after-release; no reference outlives region; no conflicting borrows; each resource cleanup at most once; cleanup/error order independent of scheduler timing; terminal task states absorb transitions; repeated cancellation does not duplicate cleanup; parent completion implies children terminal or validly detached; denied capabilities never produce successful external operations; optimized execution preserves reference-evaluator observations.

## 10. Conformance architecture

1. Parser tests: syntax and source locations.
2. Static semantic tests: type, effect, capability, ownership, borrow, region.
3. Reference evaluator: small-step transitions for deterministic subset.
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

## 12. Decisions blocking normative freeze

1. Borrowing across await/suspension and the required proof/representation.
2. Region promotion rules and identity preservation.
3. Observable identity/equality under moving or compacting GC.
4. Child failure policy: fail-fast sibling cancellation or wait-for-all.
5. Exact cancellation points and non-cancellable foreign-call behavior.
6. Cleanup timeout and hard-abort policy.
7. Fatal-failure cleanup guarantees.
8. Whether capability revocation interrupts in-flight operations or only blocks future ones.
9. Canonical effect names, effect polymorphism, and higher-order propagation.
10. Full numeric profile: widths, floating-point NaN/rounding/conversions, target independence.
11. Detached-task supervision failure and process-shutdown behavior.
12. Stable error codes/payloads and nested failure-bundle representation.

These decisions change observable behavior and must be resolved through review, not guessed during implementation.

## 13. Normative status and versioning

All rules here are proposed, not normative. A normative edition must assign a language version; freeze grammar, semantic domains, judgments, and transition rules; remove omitted premises; prove or machine-check applicable preservation/progress claims; define cleanup/task/cancellation policies; and provide stable structured diagnostics plus conformance tests.

The current parser supports only a small integer-expression subset. It cannot execute or validate most examples here. No compiler expansion should rely on unresolved rules in §12.
