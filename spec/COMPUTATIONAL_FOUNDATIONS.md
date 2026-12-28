# RABBIT Computational Foundations — Design Draft 0

**Status:** foundational proposal for review; not normative or implemented. These are proposed Genesis decisions. They require formal rules, counterexamples, and conformance tests before a language version freezes.

## 0. Design constraints

The five foundations—values, memory/resources, concurrency, types, and errors—must be designed together. The result must provide predictable value behavior, safe default memory management, deterministic external-resource release, race-free safe concurrency, static rejection where practical, and explicit failure behavior. It must support both application development and resource-conscious systems programming.

## 1. Value model

### 1.1 Three semantic categories

1. **Plain values:** integers, booleans, characters, floating-point numbers, tuples, and immutable aggregates. Assignment and parameter passing have value semantics.
2. **Identity values:** mutable state-bearing objects with stable identity. Mutation requires explicit authority and is restricted to the owning isolation domain or an authorized exclusive reference.
3. **Resource values:** handles to external or scarce resources such as files, sockets, locks, processes, and device sessions. They are affine: ownership can be transferred, but a live resource cannot be implicitly duplicated.

The compiler may copy or share immutable representations only when observable value behavior is unchanged.

### 1.2 Mutability and aliasing

Bindings are immutable by default. Mutation must be explicit. A mutable binding does not automatically make every reachable object mutable; mutation authority is separate.

Safe code may not create two simultaneous mutable authorities to the same identity-bearing state. Read-only aliases may coexist when no conflicting mutation can occur. Conflicting read/write and write/write access must be rejected or mediated by an explicit synchronization primitive.

### 1.3 Numeric types and semantics

The initial numeric family is explicit-width:

- Signed integers: I8, I16, I32, I64, I128.
- Unsigned integers: U8, U16, U32, U64, U128.
- Floating point: F32 and F64, with a documented IEEE 754 profile.
- Bool, Char, and Unit.

Portable public interfaces must not silently depend on platform-sized integers. A future target-sized type must be visibly target-dependent and excluded from portable serialization/ABI assumptions.

Integer arithmetic is checked by default. Overflow, division by zero, and signed minimum divided by negative one produce defined arithmetic failures. Wrapping and saturating behavior are explicit operations. Integer division truncates toward zero.

Floating-point rules must specify NaN comparisons, signed zero, infinities, conversions, and whether reassociation or contraction is permitted. Strict mode must not silently reassociate expressions.

### 1.4 Composite values

The core data model includes tuples, named records, tagged enumerations, generic containers, and user-defined algebraic data types. Option<T> represents absence; Result<T,E> represents success or failure. There is no implicit null.

Declared records and enumerations are nominal by default; tuples are structural. Pattern matching is exhaustive unless explicitly marked partial with a defined failure path.

### 1.5 Text and bytes

String is valid UTF-8 text. ByteBuffer is arbitrary bytes and is not implicitly interchangeable with text. The recommended initial string iteration unit is Unicode scalar value, with separately named byte and grapheme operations. The language must not imply that one scalar equals one user-perceived character.

Text normalization is not automatic. Equality compares scalar sequences unless a normalization operation is explicitly requested.

## 2. Memory and resource model

### 2.1 Three storage domains

The proposed model has three domains:

1. **Value storage:** compiler-managed storage for plain values. Immutable values may be copied or shared transparently.
2. **Managed heap:** ordinary dynamically sized object graphs are managed by the runtime. Collection timing is not observable and must never be used for external-resource cleanup.
3. **Explicit regions:** opt-in arenas/regions with bounded lifetime and bulk reclamation. A region-allocated value cannot escape its region unless copied or promoted through a checked operation.

This provides a safe default and explicit allocation tools for performance-sensitive code. The managed-heap algorithm—tracing, reference counting, or hybrid—is an implementation choice only when observable guarantees remain identical.

### 2.2 External resources

Files, sockets, locks, processes, and similar resources use affine handles with one logical owner. A handle may be moved or explicitly transferred, never implicitly copied.

Release is deterministic:
- A resource is explicitly closed or owned by a lexical resource scope that guarantees close on every exit path.
- Scope cleanup runs in reverse acquisition order.
- Cleanup runs on normal return, recoverable error propagation, cancellation, and supported task-failure unwinding.
- Finalizers and garbage-collector timing are not resource-management mechanisms.
- If cleanup fails, the primary failure is preserved and cleanup failures are attached through a defined aggregation/reporting mechanism.

Exact syntax for resource scopes is deferred.

### 2.3 Allocation failure

Allocation failure is observable. APIs that may fail allocation return a defined allocation error or follow a documented task/process failure policy. Capacity growth, size arithmetic, and region exhaustion are checked. The language does not promise that all allocations succeed.

## 3. Concurrency model

### 3.1 Structured tasks

Concurrency is based on structured tasks. A task is created inside a parent scope and must be joined, cancelled, or explicitly detached through an authority-bearing operation before that scope completes.

- Child tasks do not silently outlive their parent.
- Cancellation propagates from parent to child.
- Parent scopes observe child completion and failure.
- Detachment requires explicit authority and a declared supervision/lifetime policy.

### 3.2 Isolation and communication

Safe concurrent code follows isolation:

- Immutable plain values may be shared.
- Mutable identity-bearing state belongs to one task or actor isolation domain at a time.
- Cross-domain communication uses typed messages/channels or explicit ownership transfer.
- Shared mutable memory requires explicit synchronization.
- Safe code must not contain data races.

An actor is an isolated state owner processing messages. Mailbox ordering, capacity, backpressure, shutdown, and supervision semantics must be specified before actors become stable features.

### 3.3 Synchronization, cancellation, and scheduling

Locks, channels, atomics, and coordination are explicit operations. Atomic memory orderings and target requirements must be specified. High-level channels and locks are the preferred safe interface; low-level atomics are advanced facilities.

Unbounded task creation and unbounded mailboxes are not guaranteed. Runtime limits and backpressure are part of the contract.

Cancellation is cooperative at defined cancellation points and has a distinct outcome. Blocking operations must be cancellation-aware or documented as non-cancellable. The scheduler must document progress guarantees but must not promise deterministic scheduling or strict fairness unless explicitly requested and enforceable.

Race freedom does not imply deterministic output ordering. Concurrent programs are deterministic only to the extent that synchronization and effect ordering establish a deterministic order.

## 4. Type system

### 4.1 Static core

The core is statically checked and sound for safe constructs. Dynamic values and reflection, if introduced, cross explicit checked boundaries.

The system should support nominal algebraic data types, parametric generics, coherent constraints/interfaces, exhaustive pattern matching, function types, explicit effect/capability signatures, and distinct immutable, mutable, and resource authority.

### 4.2 Inference and conversions

Inference is local and predictable:
- Infer local expression and binding types when unambiguous.
- Require explicit public function parameter and return types in the initial stable language.
- Do not infer across module boundaries in ways that silently change public APIs.
- Do not perform implicit numeric widening or narrowing. Conversions are explicit and checked unless a named lossy conversion is requested.

### 4.3 Generics and constraints

Generics are parametric: generic code cannot inspect hidden concrete representation unless a declared constraint provides that operation. Constraint resolution must be deterministic and coherent; one type/constraint pair cannot resolve to conflicting implementations in the same program.

Higher-kinded types, unrestricted specialization, dependent types, and runtime type generation are not Genesis requirements. They remain research options.

### 4.4 Effects and capabilities

Function contracts describe externally observable effects and required capabilities. Pure functions have no external effects. Capability possession is explicit and cannot be conjured by ordinary code.

An effect signature describes what an operation may do; a capability grants authority to attempt a protected operation; runtime policy decides whether that authority is valid in the current environment. A valid effect signature does not guarantee that I/O succeeds.

### 4.5 Unsafe boundary

Unsafe operations are explicit and lexically scoped. They may bypass selected static guarantees but do not bypass runtime authority, resource limits, or OS security. Each unsafe operation documents its proof obligations. Safe callers may rely only on guarantees the unsafe implementation actually upholds.

## 5. Error and failure model

### 5.1 Recoverable errors

Expected failures are values represented by Result<T,E>. Absence is represented by Option<T>. Error propagation is explicit and preserves original error context.

Examples include file-not-found, permission-denied, parse failure, network timeout, invalid input, arithmetic overflow, and allocation failure.

### 5.2 Panics and invariant violations

A panic represents a violated program invariant or explicitly unrecoverable local condition, not ordinary control flow. It is distinct from Result.

The default panic boundary is the current task:
- The task stops normal execution.
- Registered cleanup runs according to resource-scope rules.
- The task reports a panic outcome to its parent/supervisor.
- A panic is never silently converted into success.

Whether the process continues depends on supervisor policy. Foreign code or corrupted runtime state may require process termination. Payload and stack-trace formats are implementation-defined within a portable diagnostic contract.

### 5.3 Cleanup and failure precedence

Cleanup runs on all specified exits. If the body fails and cleanup also fails, the body failure remains primary and cleanup failures are attached as secondary failures. If the body succeeds but cleanup fails, cleanup failure becomes the operation's failure. Cleanup failures are never silently discarded.

### 5.4 No implicit exception control flow

The initial language does not use implicit exceptions for routine recoverable failures. Any future exception-like facility requires a precise effect, control-flow, cleanup, and concurrency specification.

### 5.5 Distinct failure classes

The runtime and APIs distinguish at least:
- Recoverable domain error.
- Cancellation.
- Resource/budget exhaustion.
- Panic/invariant violation.
- Process/runtime fatal failure.

These outcomes must not collapse into null, false, or an empty value.

## 6. Cross-system invariants

1. No safe data race.
2. No implicit duplication of resource ownership.
3. No use-after-release through safe references.
4. No cleanup dependent on garbage-collection timing.
5. No child task silently outliving a structured parent.
6. No hidden external effect in a function declared pure.
7. No optimization that changes specified observable behavior.
8. No ordinary recoverable failure represented as panic.
9. No panic silently represented as success.
10. No capability inferred from a type alone; runtime authority must be granted.

## 7. Formalization required before implementation

The next revision must define typing judgments and type well-formedness; value evaluation and observable equivalence; resource ownership/transfer and region escape; task creation, join, cancellation, and failure propagation; effect/capability typing and runtime authorization; cleanup ordering; and numeric/text edge cases.

Each rule needs positive, negative, boundary, and adversarial tests. This draft is not sufficient to implement a production compiler.

## 8. Decisions deliberately deferred

Exact syntax for mutability, ownership transfer, regions, tasks, actors, effects, and resource scopes; managed-heap algorithm; actor core-vs-library status; full floating-point reproducibility across heterogeneous hardware; ABI/FFI/serialization layout; distributed execution; dependent/refinement types; and advanced metaprogramming remain open.

An implementation must not guess a deferred decision and present it as a stable language guarantee.

## 9. Acceptance matrix

| Foundation | Minimum conformance evidence |
|---|---|
| Values | Copy/value behavior, identity, numeric boundaries, UTF-8 validity, exhaustive sums |
| Memory/resources | Move/transfer, alias conflict rejection, region escape rejection, cleanup on every exit |
| Concurrency | Parent-child lifetime, cancellation, failure propagation, message transfer, race rejection |
| Types | Type soundness tests, inference boundaries, generic coherence, explicit conversions |
| Errors | Result propagation, panic boundaries, cleanup precedence, cancellation/budget distinction |

Passing these tests is necessary, not sufficient, for a stable language release.
