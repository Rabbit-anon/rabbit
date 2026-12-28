# RABBIT Execution Model — Research Draft 0

**Status:** proposed architecture, not implemented or frozen. This document describes a language-owned model without prescribing the language used to implement the compiler.

## 1. Goals and invariants

The execution model must support:

- Explicit, predictable computation.
- Bounded intent-driven computation whose outcomes are constrained by typed contracts.
- Strict authority boundaries and resource budgets.
- Multiple implementation strategies without changing observable program meaning.
- A deterministic core that can be tested offline.

The following are design invariants:

1. **Semantic authority:** source-language rules define behavior; no backend is allowed to redefine it.
2. **Admissibility before optimization:** a plan must satisfy correctness, hard constraints, and granted authority before cost comparison.
3. **No ambient authority:** external effects require explicit capabilities.
4. **Observable equivalence:** optimization or plan substitution must preserve the observations promised by the relevant language construct.
5. **Fail closed:** when validity cannot be established, execution must reject, defer, or use a declared fallback; it must not silently relax a contract.
6. **Evidence separation:** estimates, proofs, runtime checks, and measurements are distinct evidence classes.

## 2. Conceptual execution pipeline

`Source → Parse Tree → Typed Semantic Graph → Execution Representation → Validated Plan → Runtime`

This is a conceptual pipeline, not a commitment to a particular compiler technology.

### Parse Tree

Preserves source structure and locations for diagnostics. Parsing alone does not establish type correctness or permission to execute.

### Typed Semantic Graph (TSG)

A proposed language-owned representation of expressions, control flow, data dependencies, types, effects, and capability requirements. It must preserve source-level meaning and diagnostic provenance.

### Execution Representation (ER)

A target-independent representation of executable operations and their dependencies. It must define ordering constraints, error edges, resource obligations, and observable effects. It is not LLVM IR and must not inherit backend-specific semantics.

### Validated Plan

For explicit code, this is a semantics-preserving implementation of the specified operations. For intent regions, it is a candidate satisfying the typed goal, hard constraints, authority limits, and verification obligations.

### Runtime

Enforces the execution contract, including capabilities, resource budgets, cancellation, and platform isolation. Static checks do not replace operating-system enforcement for hostile or external resources.

## 3. Two computation modes

### Explicit mode

The programmer specifies operations and control flow. The language defines evaluation order and observable behavior. The compiler may optimize only when the transformation preserves those observations.

### Intent mode

The programmer declares a typed goal and its constraints. The runtime or compiler may consider multiple plans, but only within a bounded, auditable region.

A proposed intent contract is:

`I = (X, G, C, A, V, B)`

- `X`: typed inputs and invariants.
- `G`: typed goal or output relation.
- `C`: hard constraints and soft preferences.
- `A`: permitted effects and capabilities.
- `V`: verification obligations and evidence requirements.
- `B`: resource budgets and termination limits.

This tuple is a design notation, not a new mathematical theorem. Each field needs precise syntax and semantics before implementation.

A plan `p` is admissible only when its goal relation, hard constraints, authority requirements, and verification obligations are satisfied. Only then may the implementation compare admissible plans against developer-selected objectives.

## 4. Multi-objective selection

A candidate plan may be evaluated using a vector such as:

`Cost(p) = (latency, peak_memory, energy, reliability_risk)`

Correctness and authority are feasibility conditions, not quantities that can be traded away for speed. Resource estimates must include uncertainty and distinguish measured values from predictions. The language must define how conflicting preferences are resolved; no universal weighting is assumed.

## 5. Safety and effects

The design direction is capability-based authority with explicit effect propagation.

Examples of capability classes include filesystem read/write, network connection, process creation, database access, and model/tool invocation. These are illustrative names, not finalized syntax.

Required properties:

- No ambient filesystem, network, process, or model authority.
- A computation receives only the capabilities explicitly granted to it.
- Delegated computations receive no more authority than their delegator grants.
- Denial, revocation, timeout, cancellation, and budget exhaustion have specified outcomes.
- Runtime and operating-system isolation are required when the threat model crosses the language process boundary.

## 6. Determinism and external effects

Pure core computation should be deterministic for the same inputs under the same language version and defined numeric semantics. External I/O, concurrency, clocks, randomness, and model calls are explicit effects. Their ordering, replayability, and failure behavior must be documented rather than hidden.

## 7. Implementation independence

The compiler may initially be written in Rust, but the TSG, ER, source semantics, conformance suite, and runtime contracts belong to RABBIT. A future backend may target native machine code, WebAssembly, or another execution substrate if it preserves these contracts.

No backend is selected as the permanent architectural authority in this draft.

## 8. Foundation dependency

The [Computational Foundations](COMPUTATIONAL_FOUNDATIONS.md) draft defines the proposed value, memory/resource, concurrency, type, and error rules on which the execution representation depends. These foundations must be formalized and tested before the execution representation or compiler pipeline is expanded.

## 9. Implementation sequence and exit criteria

1. Specify core value and evaluation semantics; test parser and interpreter agreement.
2. Implement a deterministic interpreter for the accepted subset.
3. Specify and implement types, effects, and capability checking.
4. Define the language-owned execution representation and validate its invariants.
5. Add a constrained experimental intent subset with adversarial contract tests.
6. Add backend(s) only after semantic conformance is stable.
7. Begin self-hosting only when the language can express the required compiler and tooling without hidden bootstrap privileges.

Each stage requires tests and documented limitations. This draft does not assert that any stage beyond the current parser prototype is complete.
