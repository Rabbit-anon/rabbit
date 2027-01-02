# RABBITC Compiler-Host Language Profile — Gate 1 Proposal

**Status:** technical-gate proposal for review; minimum generics, exhaustive sum-type matching, named-functions-only H0 scope, separate `String`/`Bytes` types with explicit conversion and byte-level access, and H1 maps/sets with deterministic iteration requirements have explicit owner approval; function values are deferred to H1 and closures to H2; a built-in package manager is deferred beyond H0; the complete Gate 1 profile remains unapproved and not implemented.  
**Gate:** D9 prerequisite 1 of 9 — Compiler-host language profile.  
**Working profile label:** RCHP-1 (provisional; not a language-version or Genesis designation).  
**Design baseline:** RABBIT Genesis 1 accepted by the project owner on 2026-12-31; RABBITC bootstrap decisions D1–D9 approved as governance decisions.  
**Source extension:** `.rt`.

## 1. Purpose and authority

This document proposes the smallest general-purpose RABBIT language profile capable of expressing the permanent RABBITC compiler and its compiler tests.

It is a language-profile proposal, not an implementation plan. Approval of this document would approve only Gate 1's language capability contract. It would not authorize compiler, seed, runtime, standard-library, or Genesis 2 implementation. The other eight D9 technical gates remain independent prerequisites.

The profile must be an ordinary RABBIT profile available to non-compiler programs. RABBITC must not receive undocumented syntax, privileged types, hidden intrinsics, or semantic exceptions unavailable to ordinary RABBIT users. The temporary Rust seed may support only this same approved profile, consistent with D6.

This proposal does not name the profile Genesis 2 and does not make any Genesis 2 decision.

## 2. Verified baseline and capability gap

The current repository's executable source implementation is much smaller than the compiler-host requirements:

- Genesis 0/1 currently accepts one zero-argument `sprout main()` function per source file.
- Implemented source types are `Int` (signed 64-bit) and, in Genesis 1, `Bool`.
- Implemented statements include immutable and mutable bindings, assignment, output, branches, range loops, while/loop, break and continue.
- Expressions include integer/Boolean literals, names, arithmetic, comparisons, Boolean negation and short-circuit logical operators.
- The current source grammar has no multiple function declarations, parameters, return values, modules/imports, strings, byte buffers, user-defined records or tagged unions, general collections, generic declarations, or source-level Result/Option API.
- Existing lower-level semantic models do not make ownership, borrowing, regions, effects or capabilities complete source-language guarantees.

The current Rust parser, semantic checker and evaluator are reference/bootstrap infrastructure. Their Rust data structures and behavior do not define the future RABBIT language contract.

**Finding:** Genesis 1 alone cannot express a useful multi-module compiler. A real language capability expansion is required before RABBITC implementation, and that expansion must be specified and conformance-tested first.

## 3. Design principles

1. **One public language:** compiler code and ordinary applications use the same profile.
2. **Versioned semantics:** every accepted construct has a stable grammar, typing rule, evaluation rule, failure behavior and conformance coverage.
3. **No host leakage:** Rust, C, platform pointer layouts, allocator behavior and host collection semantics do not define RABBIT behavior.
4. **Target independence:** language-level integer, text, collection and module semantics do not vary with the selected backend or ABI.
5. **Explicit failure:** invalid input, allocation failure, bounds failure and I/O failure have specified outcomes; ordinary failures do not rely on panic.
6. **Bounded processing:** compiler-host programs must be able to impose documented limits on source size, token count, nesting, collection growth and execution resources.
7. **No ambient authority:** filesystem and process operations require explicit capabilities and remain subject to Gate 4 and Gate 6 contracts.
8. **No premature guarantees:** memory safety, deterministic cleanup, race freedom and formal soundness must not be claimed until their independent semantics and enforcement are approved and implemented.

## 4. Proposed capability profile

Priority meanings:

- **H0 — compiler-host blocker:** needed for a minimal compiler that can parse, analyze and process real source files.
- **H1 — maintainable first compiler:** needed for a maintainable multi-module compiler and its self-tests, but can be staged after a minimal H0 implementation if the profile explicitly permits that staging.
- **H2 — later quality:** useful but not necessary for the first compiler.

The priorities below are proposals except where explicitly marked owner-approved. On 2026-12-31, the project owner explicitly approved promoting minimum generics and exhaustive pattern matching to H0. These approvals are limited to the stated capability-priority decisions; they do not approve the complete Gate 1 profile or any implementation.

| Capability | Proposed priority | Minimum profile requirement | Contract owner / dependency |
|---|---:|---|---|
| Multiple functions | H0 | Named functions, typed parameters, typed return values, direct calls, explicit return, defined evaluation order and recursion/stack policy. Function values are excluded from H0. | Gate 1; stack/resource details cross-reference Gate 2. |
| Function values | H1 — owner-approved deferral | Functions may be represented as values, stored, passed as arguments and returned; exact function type, call, equality (if any), and lifetime rules require specification. | Gate 1; representation/lifetime cross-reference Gate 2 and ABI details cross-reference Gate 5. |
| Closures | H2 — owner-approved deferral | Capturing lexical environments is deferred; capture-by-value/reference, mutation, escape and lifetime rules require a separate future design. | Future language decision; depends on Gate 2 memory/resource semantics. |
| Primitive types | H0 | Preserve `Int` (signed 64-bit) and `Bool`; add `Float64` with explicitly specified IEEE 754 binary64 semantics. `Float32` and other numeric types are deferred. Size/index types and any additional integer widths require separate explicit specification; no implicit numeric conversions. | Gate 1; data layout details cross-reference Gate 5. |
| Records and tagged unions | H0 | Named records and tagged sum types sufficient for tokens, AST nodes, diagnostics, types and IR instructions. | Gate 1; storage, aliasing and recursive layout cross-reference Gate 2. |
| Strings and bytes | H0 — owner-approved capability decision | `String` is valid UTF-8 text; `Bytes` is an arbitrary byte sequence. Conversion is explicit, with byte-level access for lexer/source processing. Deterministic equality, length and slicing rules still require normative specification. | Gate 1; allocation/aliasing cross-reference Gate 2. |
| Dynamic sequence | H0 | A growable sequence with length, capacity, checked indexing, append and iteration primitives sufficient for compiler data structures. | Gate 1; allocation and mutation/aliasing cross-reference Gate 2. |
| Maps/sets | H1 — owner-approved deferral | Deterministic map/set API with specified key equality and deterministic iteration ordering wherever observable. H0 may use sorted sequences where suitable. | Gate 1; hashing and resource costs need explicit limits. |
| Generic functions/types | H0 — owner-approved minimum | Parametric functions and types sufficient to define reusable containers and result types; coherent deterministic constraint rules. | Gate 1; generic representation is target-independent; ABI details cross-reference Gate 5. |
| Error values | H0 | `Result<T, E>` and `Option<T>`-equivalent typed sum values, explicit propagation and construction; no implicit exception control flow for routine failures. | Gate 1; memory and cleanup on propagation cross-reference Gate 2. |
| Pattern matching | H0 — owner-approved exhaustive subset | Exhaustive matching over tagged unions and Result/Option; explicit behavior for partial matching if allowed. | Gate 1. Required to consume typed error values safely. |
| Modules/imports | H0 | Module declarations, imports, visibility and separate compilation boundaries. | Surface requirement in Gate 1; identity, path resolution, cycles and diagnostics are decided in Gate 3. |
| Standard output/error | H0 | Explicit output and diagnostic interfaces usable by a CLI compiler and tests. | Gate 1 API shape; runtime behavior and OS boundary cross-reference Gate 6. |
| File input/output | H0 | Bounded source reading and safe artifact writing through explicit capabilities. | API shape in Gate 1; path authority and filesystem safety cross-reference Gate 4; runtime interface cross-reference Gate 6. |
| Process arguments/exit status | H1 | Explicit argument access and exit status; no implicit shell or process creation. | Gate 1 API shape; process authority and invocation cross-reference Gate 4/6. |
| Package manager and dependency registry | Deferred beyond H0 — priority to be decided | H0 supports local project compilation from source files and deterministic module imports. Package resolution, registries, dependency versioning, lockfiles and package integrity are not H0 requirements; they need a separate reviewed design before introduction. | Gate 1 surface and future tooling decision; module identity/resolution cross-reference Gate 3; filesystem/process safety cross-reference Gate 4. |
| Deterministic test support | H0 | An external deterministic conformance runner initially asserts values, runtime errors and diagnostics. A RABBIT-owned source-level test harness may be introduced later; it is not an H0 compiler dependency. | Gate 1; exact runner/fixture format is specified with the conformance plan. |
| Iterators | H1 | Defined iteration protocol and mutation restrictions; index-based iteration may be used in the H0 subset. | Gate 1; borrow/alias rules cross-reference Gate 2. |
| Concurrency, networking, reflection, macros, FFI | H2 / excluded from H0 | Not required to implement the first compiler. No ambient network, process, model or reflection authority. | Separate future decisions; not a Gate 1 prerequisite. |

### 4.1 Priority consistency resolution

The existing RABBITC architecture table places generic functions/types and pattern matching at P1, while it places dynamic collections and Result/Option-style errors at P0. That creates two potential expressiveness gaps:

- A reusable `Vec<T>` or `Map<K,V>` API needs a defined generic mechanism, or else the language must deliberately provide a smaller set of concrete built-in collection types. A compiler-only generic shortcut is not acceptable.
- A typed `Result<T,E>` / `Option<T>` model needs a safe way to inspect its variants. Exhaustive pattern matching should be H0, or the profile must define an equally expressive, type-safe alternative.

**Resolved owner decision (2026-12-31):** minimum generics and exhaustive pattern matching are H0 requirements. This does not approve higher-kinded types, specialization, dependent types, unrestricted metaprogramming, or any particular generic constraint/coherence design. Those details still require technical specification and review. Advanced generic features remain deferred.

## 5. Function and type-system contract to specify

The normative profile must settle at least:

- Function declaration, parameter and return syntax.
- H0 is named functions only; function values are deferred to H1 and closures to H2 by owner decision on 2026-12-31.
- Named-function overload policy, declaration visibility, direct-call resolution and recursion behavior.
- When H1 function values are designed, specify function types, passing/returning, indirect calls, equality (if supported), and lifetime/resource semantics.
- When H2 closures are designed, specify lexical capture, mutation, escape and lifetime semantics.
- Argument evaluation order and call evaluation order.
- Return from nested control flow.
- Recursion support, stack exhaustion and deterministic failure behavior.
- Type inference boundaries; public signatures should be explicit in H0.
- Nominal record/sum identity, field access and construction rules.
- Exhaustiveness and unreachable-arm diagnostics.
- Generic parameter, constraint and coherence rules for the supported subset.
- Integer widths, signedness, checked operations, conversions and size/index semantics.
- `Float64` IEEE 754 binary64 operations, NaN/signed-zero/infinity behavior, rounding and explicit conversion semantics.
- Whether any implicit conversions exist (recommendation: none for numeric types).

These rules must not be inferred from Rust enums, structs, generics, integer casts or stack behavior.

## 6. Text, byte and collection contract to specify

The profile should distinguish:

- `String`: valid UTF-8 text.
- `Bytes`: arbitrary byte sequence.
- Byte length from Unicode scalar count.
- Explicit byte-oriented operations from text-oriented operations.
- Text equality from any optional normalization operation.
- Checked bounds behavior for indexing and slicing.
- Collection length/capacity and overflow behavior.
- Mutation and aliasing rules.
- Allocation failure and capacity-growth failure.

**Owner decision (2026-12-31):** separate `String` and `Bytes` types are approved as H0 capabilities, with explicit conversions and byte-level access. This does not approve detailed conversion error types, indexing/slicing semantics, Unicode scalar APIs, normalization behavior, or memory/resource semantics; those remain to be specified and reviewed.

**Owner decision (2026-12-31):** maps and sets are deferred to H1, not required in H0. Their API must define key equality and deterministic iteration ordering wherever iteration is observable. H0 compiler algorithms may use sorted sequences where sufficient. This does not approve a hashing algorithm, collision policy, key-type constraints, or resource-cost limits; those require technical specification and review.

**Recommendation:** do not make grapheme-cluster indexing implicit. Provide byte access for lexer/source processing and a clearly named Unicode-scalar iteration operation for text. Do not make text implicitly convertible to arbitrary bytes or vice versa.

The exact memory ownership, aliasing, lifetime, recursive structure and allocation-failure semantics belong to Gate 2. This profile must reference that contract rather than invent one.

## 7. Error model and standard-library surface

The compiler must be able to report expected failures as values, not panic:

- Invalid source and malformed syntax.
- Unresolved names and invalid types.
- Missing or unreadable source files.
- Invalid UTF-8 where text is required.
- Bounds and size overflow.
- Allocation/resource exhaustion.
- Artifact write and replacement failures.
- Unsupported target or toolchain errors.

Proposed minimum standard-library modules (names are illustrative, not approved API names):

| Area | Minimum operations |
|---|---|
| Core | Primitive types, checked conversions, equality and basic value utilities. |
| Text | UTF-8 validation, byte view, scalar iteration, equality, slicing and formatting primitives. |
| Bytes | Bounded buffers, byte indexing, append and explicit text conversion. |
| Collections | Growable sequence; deterministic map may be H1 if H0 algorithms can use sorted sequences. |
| Result/Option | Construction, inspection, propagation and exhaustive handling. |
| Diagnostics | Structured phase/code, source span, message and related locations. |
| I/O | Capability-checked bounded read, write, stdout and stderr operations. |
| Test | External conformance runner initially; later RABBIT-owned test tooling is a documented evolution path, not an H0 compiler dependency. |

This table defines a proposed surface, not a frozen API or a claim that these modules exist today. The standard library must be implemented in RABBIT wherever practical. Any runtime intrinsic must be documented, minimal, testable, and available to ordinary programs using the same profile.

## 8. Profile selection and compatibility

The current implementation recognizes Genesis 0 by default and an explicit `genesis 1;` source declaration for Genesis 1. A new compiler-host profile must not silently change either profile.

The Gate 1 decision must select:
- A stable profile identifier and versioning policy.
- Whether selection is by source declaration, compiler option, or both.
- Precedence and conflict behavior when source and CLI selections disagree.
- How old tools reject unknown profiles.
- How conformance fixtures identify the exact profile.
- Whether the compiler-host profile is simply a named ordinary RABBIT profile or a staged feature-set profile that later becomes part of a general language edition.

**Owner decisions (2026-12-31):**
- Use a named, versioned, ordinary-user-accessible language profile; do not create a privileged compiler mode.
- Support both an explicit source declaration and a compiler CLI profile selection.
- If the source declaration and CLI selection disagree, compilation must fail with a clear diagnostic; neither silently overrides the other.
- If neither source declaration nor CLI selection is supplied, preserve the existing default profile behavior for backward compatibility.
- Unknown profile identifiers must be rejected explicitly; tools must not silently fall back to another profile.
- `RCHP-1` remains a provisional working identifier pending final naming and versioning rules. Do not label it Genesis 2.

**Owner decision (2026-12-31):** approve `profile RCHP-1;` as the provisional source-declaration syntax. Example (illustrative only; it does not imply that the surrounding function syntax is already fully specified):

```rabbit
profile RCHP-1;

sprout main() {
    show("Hello, RABBIT!");
}
```

The declaration is a provisional Gate 1 proposal, not a frozen grammar or final language-version designation. The working identifier `RCHP-1` remains provisional.

**Owner decision (2026-12-31):** approve `--profile` as the CLI option spelling for profile selection. Example:

```powershell
rabbitc --profile RCHP-1 main.rt
```

This selects the same ordinary-user-accessible profile as the source declaration. If both are present and disagree, compilation fails; if neither is present, the existing default profile behavior is preserved; unknown identifiers are rejected without fallback. Exact CLI parsing details, diagnostic phase/code for conflicts and unknown profiles, and how conformance fixtures declare and validate the selected profile still require specification and technical review.

## 9. Conformance and acceptance requirements

Every capability admitted to the profile requires:
1. Positive syntax and execution cases.
2. Negative syntax/type/semantic cases.
3. Boundary cases (empty, minimum/maximum, overflow, large input and resource limits as applicable).
4. Stable diagnostic phase/code identifiers.
5. Cross-profile regression cases proving Genesis 0 and accepted Genesis 1 behavior remain unchanged.
6. Multi-module and end-to-end tests once Gate 3 and the relevant runtime gates are approved.
7. Differential comparison against the reference implementation where the feature is supported by both.

The current conformance format v1 compares stable result status, phase, code and stdout for the declared profile. It may need a reviewed extension for module fixtures, multiple source files, structured values and diagnostics. Do not silently change the existing Genesis 0/1 fixtures or their meaning.

Gate 1 is ready for owner approval only when:
- The H0/H1 boundary is coherent and implementable.
- All H0 syntax and semantics are specified or explicitly delegated to a named prerequisite gate with no ambiguity about ownership.
- No H0 feature depends on an unspecified compiler-only privilege.
- The profile can express a multi-module compiler, its AST/IR structures, diagnostics and tests.
- Profile selection and compatibility are explicit.
- Conformance fixtures and negative/boundary test requirements are defined.
- The technical review has no unresolved blocking issue.

## 10. Explicitly deferred to other D9 gates

This proposal must not settle or bypass:

- **Gate 2 — Memory/resource model:** allocation strategy, ownership, aliasing, mutation, lifetimes, recursive representation, OOM and deterministic cleanup.
- **Gate 3 — Module/import contract:** canonical module identity, path-to-module mapping, visibility details, cycle policy, search order and deterministic resolution.
- **Gate 4 — Filesystem/process contract:** capability roots, path containment, symlink/reparse behavior, TOCTOU defenses, process invocation and safe artifact replacement.
- **Gate 5 — Backend/ABI contract:** target data layout, assembly dialect, relocations, linker invocation and startup details.
- **Gate 6 — Runtime interface:** runtime entry, allocation, I/O, error translation and libc-versus-direct-syscall decision.
- **Gate 7 — Seed manifest:** exact Rust components, supported profile, pinned toolchain, artifact chain and retirement mapping.
- **Gate 8 — Reproducible-build design:** deterministic build inputs, normalization and provenance verification.
- **Gate 9 — Conformance plan:** complete source-to-native conformance and end-to-end validation matrix.

No implementation may begin until all nine technical gates are separately approved under D9.

## 11. Remaining Gate 1 specification work

The following work remains before Gate 1 can be approved as a whole. Capability-priority and policy choices already approved are recorded in Sections 13 and 15; this list concerns detailed normative specification and technical validation, not a request to repeat those decisions.

1. Complete the grammar and typing rules for H0 functions, records, tagged unions, constructors, traits, generic constraints, and exhaustive matching.
2. Define trait identity, implementation coherence across modules, permitted implementation locations, and deterministic generic constraint resolution.
3. Specify exact `Float64` operations, NaN and signed-zero comparisons, rounding, conversions, formatting, and conformance vectors.
4. Specify all checked integer operations and named wrapping operation names, including the `Int64.MIN / -1` remainder edge case.
5. Freeze the `String`/`Bytes` standard API names and error types, including byte length, scalar operations, UTF-8 slicing, conversion, and allocation/view behavior delegated to Gate 2.
6. Specify mutability syntax for parameters and aggregate fields without pre-empting Gate 2 ownership, aliasing, or lifetime rules.
7. Specify constructor grammar and the enforceable boundary for type invariants; do not imply that arbitrary runtime invariants can always be proven statically.
8. Define exact `Result` propagation syntax, standard error taxonomy, panic boundary, and interaction with runtime failures in Gate 6.
9. Define H0 standard-library module names and signatures for text, bytes, sequences, diagnostics, I/O, and process-independent test fixtures. File/process authority remains Gate 4; runtime behavior remains Gate 6.
10. Define profile versioning, CLI parsing, diagnostic phase/code identifiers, source/CLI conflict fixtures, unknown-profile fixtures, and backward-compatibility fixtures.
11. Specify the H0 local-project manifest/build layout needed for deterministic imports without a package manager; module identity and resolution remain Gate 3.
12. Complete negative, boundary, compatibility, and end-to-end conformance fixtures. The external runner is the initial test mechanism; a RABBIT-owned harness is a later evolution path.

Gate 1 may be presented for final technical review only after these items have normative answers or explicit, precise cross-gate ownership. Any unresolved blocker must remain visible; standing authorization does not permit silently guessing underspecified semantics.
 
## 12. Status and non-authorization

- Gate 1: proposal; not approved as a whole.
- Individual capability and policy decisions approved by the project owner, including decisions made under the limited standing authorization, are enumerated in Sections 13 and 15.
- Detailed normative grammar, semantic edge cases, standard-library signatures, diagnostic identifiers, conformance fixtures, and technical review remain outstanding as described in Section 11.
- Gates 2–9: independently unapproved.
- RABBITC implementation and seed expansion: not authorized.
- Runtime/standard-library implementation: not authorized.
- Genesis 2 implementation: not authorized.
- Merge, release, and deployment: not authorized.

## 13. Additional Gate 1 decisions and standing authorization (2026-12-31)

The project owner granted standing authorization on 2026-12-31 for the assistant to approve and record its technically justified recommendations for all remaining Gate 1 decisions without requesting a separate confirmation each time. This authorization is limited to Gate 1 proposal decisions. It does not approve Gate 1 as a whole, Gates 2–9, implementation, merge, release, deployment, or Genesis 2. Decisions below are recorded under that limited authorization and remain subject to technical review.

### 13.1 H0 type inference

**Approved under standing authorization:**

- Infer local binding types from their initializers when the initializer provides an unambiguous type.
- Function parameter types and function return types must be explicit in H0.
- Infer generic type arguments only where inference is unambiguous; otherwise require explicit arguments.
- No implicit conversions between unrelated types.
- Ambiguous inference is a compile-time diagnostic, not a fallback to a default type.

### 13.2 Numeric types and floating-point semantics

**Approved under standing authorization:**

- H0 includes `Int` (signed 64-bit), `Bool`, and `Float64`.
- `Float64` follows explicitly specified IEEE 754 binary64 behavior.
- The normative specification and conformance suite must cover NaN comparisons, positive and negative zero, positive and negative infinity, rounding, and conversions.
- `Float32` and other numeric types are deferred.
- Floating-point behavior must not be conflated with checked integer arithmetic. IEEE 754 floating-point division may produce infinities or NaN according to the specified operation; integer division-by-zero remains a defined runtime error.
- Conversions between integer and floating-point types are explicit and must specify range, precision-loss, NaN, infinity, and rounding behavior. No implicit numeric conversions are introduced.

### 13.3 Integer arithmetic and division

**Approved under standing authorization:**

- Ordinary integer addition, subtraction, multiplication, negation, division, and remainder use checked semantics. Overflow produces a defined runtime error; ordinary arithmetic never silently wraps.
- Explicitly named wrapping operations are available for operations where modular arithmetic is intended. Their exact names and widths must be standardized in the normative API.
- Integer division truncates toward zero.
- Integer remainder follows the dividend's sign.
- Division by zero and remainder by zero produce defined runtime errors.
- `Int64.MIN / -1` produces a checked overflow error; the corresponding remainder edge case must also be specified consistently and tested.
- The conformance suite must cover minimum/maximum values, every arithmetic operator, zero divisors, and wrapping boundaries.

### 13.4 Boolean conditions

**Approved under standing authorization:**

- Conditions in `if`, `while`, and every other control-flow construct require `Bool`.
- No implicit truthiness is defined for integers, floats, strings, collections, or other values.
- Comparisons and Boolean operators produce `Bool`; invalid condition types are compile-time errors.

### 13.5 Binding and field mutability

**Approved under standing authorization:**

- `let` declares an immutable binding.
- `var` declares a mutable binding.
- Reassignment to a `let` binding is a compile-time error.
- Mutability must be represented consistently for local bindings, function parameters, and aggregate fields; the exact parameter/field declaration grammar and mutation/aliasing interaction must be specified without bypassing Gate 2.
- This decision does not define ownership, borrowing, aliasing, or lifetime semantics; those remain Gate 2.

### 13.6 Visibility

**Approved under standing authorization:**

- Declarations are private by default.
- `pub` explicitly grants external visibility.
- Private declarations cannot be accessed outside their permitted visibility scope.
- Exact module boundaries, re-exports, visibility paths, and import resolution remain Gate 3 responsibilities.

### 13.7 Record and tagged-union construction

**Approved under standing authorization:**

- Record construction uses named fields; field order does not determine meaning.
- Duplicate, missing, and unknown fields are compile-time errors.
- Tagged-union variants are constructed and referenced using explicit variant names.
- Positional record construction is excluded from H0.
- Constructor/type-invariant behavior must be explicit; no hidden implicit constructor behavior is permitted.

### 13.8 Optional values and recoverable errors

**Approved under standing authorization:**

- No implicit `null` values or nullable references are part of H0.
- Optional values use `Option<T>`, with `Some(value)` for presence and `None` for absence.
- Recoverable failures use `Result<T, E>`, with `Ok(value)` for success and `Err(error)` for failure.
- Exhaustive pattern matching must account for every variant, including `Some`/`None` and `Ok`/`Err`.
- Recoverable error propagation is explicit and documented. Panics are reserved for unrecoverable programming/runtime failures; ordinary operational failures must not be silently converted into panics.
- Exact propagation syntax, error taxonomy, and runtime translation remain normative specification work and must align with Gates 2 and 6.

### 13.9 Restricted generics and traits

**Approved under standing authorization:**

- H0 supports generic functions and generic types.
- Type parameters may have explicit constraints.
- Generic behavior is statically checked and deterministic.
- No higher-kinded types, dependent types, specialization, or overlapping implementations in H0.
- H0 supports explicitly declared traits/interfaces and explicit type implementations.
- No automatic implementation discovery and no default methods initially.
- Generic constraints may require explicit trait implementations.
- Coherence rules must guarantee one unambiguous applicable implementation.
- The precise constraint grammar, trait identity, orphan/coherence boundaries, and diagnostics must be specified. No implementation may infer these rules from Rust.

### 13.10 Constructors and cleanup

**Approved under standing authorization:**

- H0 supports named constructors.
- Constructors initialize every required field and preserve declared type invariants.
- No implicit constructors with hidden behavior.
- Constructor overloading is deferred.
- Statically detectable invalid construction produces compile-time diagnostics.
- User-defined destructors are excluded from H0.
- Resource cleanup must have explicit semantics; scoped resource-management mechanisms may be included only where safe.
- Cleanup must be compatible with Gate 2 ownership and lifetime rules. Garbage collection is not a substitute for deterministic resource management.

### 13.11 Concurrency and metaprogramming

**Approved under standing authorization:**

- Concurrency is deferred to H2. H0 has no threads, `async/await`, actors, or parallel execution. H0 execution is sequential, with I/O behavior explicitly specified. The architecture must leave room for future concurrency without changing existing sequential semantics.
- Macros, user-defined syntax extensions, and arbitrary compile-time code execution are excluded from H0 and deferred beyond H0 for a separately reviewed future profile. Compiler behavior should remain deterministic, bounded, and diagnosable.

### 13.12 H0 test and package workflow

**Approved under standing authorization:**

- H0 initially uses an external conformance runner rather than requiring a built-in source-level test harness.
- The runner must be deterministic, exercise values/errors/diagnostics, and avoid making the compiler depend on a test framework it cannot yet compile.
- The project must retain a documented path toward a RABBIT-owned test harness and tooling as the language/toolchain matures; permanent foreign-language test logic is not the end state.
- A built-in package manager is deferred beyond H0. H0 supports local project compilation and deterministic module imports. Package resolution, registries, dependency versioning, lockfiles, integrity verification, and package-manager priority require a separate reviewed design.

### 13.13 Status effect on earlier sections

This decision log supplements and supersedes any earlier open-decision wording in Sections 4, 5, 6, 7, 8, and 11 where those sections describe the above topics as awaiting owner choice. Those sections still require detailed normative rules and conformance fixtures; recording a capability or policy decision does not imply that every semantic edge case is fully specified.

## 14. Updated status and non-authorization

- Gate 1 remains a proposal and is **not approved as a whole**.
- The capability priorities and policy decisions explicitly listed in this document have owner approval, including approvals made under the limited standing authorization.
- Remaining detailed normative semantics, grammar, diagnostic identifiers, standard-library API names, conformance fixtures, and technical review remain outstanding.
- Gates 2–9 remain independently unapproved.
- RABBITC implementation, seed expansion, runtime/standard-library implementation, and Genesis 2 implementation remain unauthorized.
- Merge, release, and deployment remain unauthorized.


## 15. Further Gate 1 decisions under standing authorization

The following recommendations are approved under the limited standing authorization recorded in Section 13. They refine H0 boundaries; they do not approve Gate 1 as a whole.

### 15.1 Operator overloading

- User-defined operator overloading is excluded from H0 and deferred for a separately reviewed future profile.
- H0 operators are defined only for the built-in operand types and combinations explicitly listed by the normative specification.
- A user-defined type cannot change the meaning of an existing operator.
- No implicit conversion may be inserted to make an operator expression type-check.
- Each supported operator must specify operand types, result type, evaluation order, overflow/failure behavior, and conformance cases.

**Rationale:** Operator overloading combined with generics and traits would expand type checking, coherence, diagnostics, and cross-module resolution before those foundations are established.

### 15.2 Named-function declaration and call rules

- H0 has named functions and direct calls only; function values and indirect calls remain H1, and closures remain H2.
- Function overloading is excluded from H0: a module may not declare multiple functions with the same name. Duplicate declarations are compile-time errors.
- H0 function parameters and return types are explicit.
- A direct call must resolve to exactly one visible declaration under the Gate 3 module/import rules; ambiguous or unresolved calls are compile-time errors.
- Arguments are evaluated exactly once, from left to right, before function entry. The normative specification must define the behavior of argument evaluation failures.
- Recursive direct calls are permitted only with a specified stack-exhaustion/resource failure contract; the actual stack and resource model belongs to Gate 2.
- Function declaration order must not silently change name resolution; declaration visibility and cross-module availability are governed by Gate 3.

### 15.3 Exhaustive matching boundary

- Exhaustiveness is mandatory for finite tagged unions, `Bool`, `Option<T>`, and `Result<T,E>`.
- H0 supports explicit variant patterns and a wildcard pattern for intentionally covering remaining values.
- Integer, floating-point, and string domains are not implicitly treated as finite; a match over such a domain requires a wildcard/default arm unless a future specification defines a sound finite coverage rule.
- Guarded arms do not contribute to proving exhaustiveness because their predicates may fail.
- Duplicate or statically unreachable arms produce compile-time diagnostics.
- Matching has no implicit fallthrough; exactly one matching arm is selected.
- Float64 literal patterns are excluded from H0. Float64 comparisons in guards follow the approved IEEE 754 contract and must be covered by tests.

### 15.4 String and Bytes operations

- `String` stores valid UTF-8. Its equality is exact Unicode-scalar UTF-8 content equality; no implicit Unicode normalization is performed.
- H0 exposes clearly distinguished byte length and Unicode-scalar iteration/count operations; an ambiguous generic `len` or index operation must not conflate bytes, scalars, or grapheme clusters. Whether text slices and byte views copy or borrow is governed by Gate 2.
- Byte-oriented source processing uses explicit `Bytes` access. Arbitrary byte indexing/slicing is bounds-checked.
- Text slicing must preserve UTF-8 validity; a slice boundary inside a UTF-8 encoding is rejected through a defined error result rather than producing an invalid `String`.
- `Bytes` to `String` conversion validates UTF-8 and returns a recoverable result on invalid input. `String` to `Bytes` conversion is explicit.
- Grapheme-cluster segmentation and locale-sensitive text behavior are deferred. No implicit normalization, case folding, or locale-dependent comparison is performed.
- Whether byte views/conversions copy or borrow storage, and the associated lifetime/aliasing rules, remain Gate 2 matters.

### 15.5 H1 map/set determinism boundary

- H1 maps and sets must expose deterministic iteration order independent of hash-table layout, process address, randomized hash seed, or insertion history unless insertion order is explicitly part of a separately approved API.
- Key equality and ordering must be consistent: keys that compare equal are the same logical key.
- The public H1 contract should prefer a deterministic total-order requirement for keys; an implementation may use hashing internally only if observable iteration remains deterministic and collision behavior is correct.
- No public hash value or hash iteration order is exposed as a stable language guarantee in the initial H1 design.
- Key constraints, ordering semantics for floating-point special values, resource limits, and algorithmic complexity require a separate H1 technical specification. In particular, NaN keys must not be admitted without a precise equality/order rule.

## 16. Updated Gate 1 status

The standing authorization has been used to resolve additional H0 policy boundaries in Sections 13 and 15. Gate 1 is still not approved as a whole. The remaining work is now primarily normative specification and review: complete grammar, type/trait coherence rules, numeric and text API definitions, memory-safe mutability/cleanup integration with Gate 2, module/name resolution integration with Gate 3, diagnostic identifiers, standard-library contracts, and conformance fixtures. Gates 2–9 remain independent and unapproved. No implementation, merge, release, deployment, or Genesis 2 work is authorized.


## 17. Float64 and numeric conversion details

The following detailed H0 rules are approved under the standing authorization and refine Sections 13.2 and 15.4.

### Float64 evaluation

- H0 `Float64` uses IEEE 754 binary64 values and round-to-nearest, ties-to-even for ordinary arithmetic and decimal-literal conversion.
- Subnormal values are preserved; implementations must not silently flush subnormals to zero.
- Positive and negative zero are preserved as distinct representations. They compare equal under ordinary equality and neither is less than the other.
- NaN compares unequal to every value, including itself; `!=` is true for NaN comparisons; ordered comparisons (`<`, `<=`, `>`, `>=`) involving NaN are false.
- Positive and negative infinity participate in ordinary IEEE 754 comparisons and arithmetic.
- Floating-point division by positive or negative zero follows IEEE 754 (including signed infinity or NaN results); it is not the integer division-by-zero error.
- Invalid floating-point operations produce NaN; overflow produces the corresponding infinity; underflow follows gradual-underflow/subnormal behavior.
- Each basic arithmetic operation rounds to binary64. The compiler must not silently contract separate operations into fused multiply-add or otherwise change observable rounding.
- H0 does not expose floating-point exception flags or NaN payload inspection as language guarantees. NaN payload bits are not a portable semantic contract.
- Decimal floating literals must be parsed deterministically and rounded to the nearest representable binary64 value using ties-to-even.

### Numeric conversions

- Integer-to-Float64 conversion is explicit and rounds to nearest, ties-to-even; precision loss for large integers is permitted and must be documented.
- Float64-to-Int conversion is explicit, truncates toward zero, and returns a defined recoverable conversion error for NaN, infinity, or a value outside the signed 64-bit range.
- No implicit integer/floating-point conversions are permitted in expressions, comparisons, assignments, or function calls.
- Formatting must use a deterministic representation that round-trips finite binary64 values; exact formatting syntax and exponent thresholds belong in the standard-library specification.

### Integer remainder edge case

- `Int64.MIN % -1` evaluates to zero. The remainder is mathematically representable even though the corresponding quotient `Int64.MIN / -1` overflows.
- The conformance suite must test this separately from the division overflow case.


## 18. Normative H0 type-system and declaration rules

This section converts the approved H0 capability decisions into a conservative proposed semantic contract. Where it names provisional syntax, the syntax remains subject to grammar validation and Gate 3 integration; it is not permission to implement.

### 18.1 Type identity and compatibility

- H0 uses nominal identity for user-declared records, tagged unions, and traits. Two declarations with identical fields are still distinct types unless one is an explicit type alias under a separately specified alias rule.
- Primitive types are `Int` (signed 64-bit), `Bool`, and `Float64`; `String` and `Bytes` are distinct standard types.
- `Option<T>`, `Result<T,E>`, and the growable sequence type are ordinary generic types supplied by the H0 standard library, not compiler-only privileged types.
- No implicit subtyping, structural record conversion, numeric conversion, text/bytes conversion, or truthiness conversion exists.
- Assignment and argument passing require identical types, except where an explicitly specified generic substitution or named conversion applies.
- Type aliases, if admitted, introduce an alternate name only; they do not create a new nominal type. Newtypes require a distinct record or tagged-union declaration.
- H0 has no null type, bottom type exposed to users, union coercion, implicit optional injection, or type aliases. Type aliases are excluded categorically; nominal identity is introduced only by record and tagged-union declarations.

### 18.2 Type inference and literal typing

- A local `let` or `var` binding may infer its type from an initializer only when that initializer has one fully determined type.
- A binding without an initializer requires an explicit type annotation and must be definitely initialized before every read.
- Function parameter and return types are explicit in H0. A function returning no value has the unit result; unit syntax and spelling must be standardized in the grammar.
- Generic type arguments may be inferred from explicit argument and expected-result types only when exactly one substitution satisfies all declared constraints. Otherwise the call is ambiguous and requires explicit type arguments.
- H0 does not perform implicit generalization of local bindings into polymorphic values. Genericity is declared on function/type declarations.
- Integer literals have type `Int` and must fit the signed 64-bit range; out-of-range literals are compile-time errors. There is no silent wrap or implicit promotion.
- Floating literals with a fractional or exponent form have type `Float64`; conversion to `Int` is explicit.
- Boolean literals have type `Bool`. String and byte literals, once their exact lexical forms are frozen, have types `String` and `Bytes` respectively; there is no implicit conversion between them.
- Inference is local and syntax-directed; it must not depend on optimization, target architecture, declaration order, or runtime values.

### 18.3 Functions and calls

- H0 functions are named declarations with explicit parameter types and an explicit return type or explicit unit result.
- Function declarations are not first-class values in H0. There are no function pointers, indirect calls, lambdas, or closures.
- A module cannot declare two functions with the same name. There is no overloading by parameter list, return type, generic constraints, or visibility.
- Every call resolves statically to exactly one visible function declaration. Dynamic dispatch is not part of H0.
- Arguments are evaluated left-to-right, exactly once. The callee begins only after all argument expressions have completed successfully.
- A return expression must match the declared return type. A non-unit function must return on every reachable normal control-flow path; failure to do so is a compile-time error.
- A unit-returning function may use a bare return or reach the end of its body. Returning a value from a unit function is an error.
- Direct recursion is permitted. Stack exhaustion is a defined resource failure owned by Gate 2/6; it must not produce memory unsafety or silent success. Tail-call elimination is an optimization only and cannot change observable behavior.
- Function parameter bindings are immutable by default. A parameter may be explicitly declared mutable using the same `var` mutability marker as local bindings; this changes only rebinding of that local parameter, not caller storage. Aliasing and mutation through references remain Gate 2.
- Calls with a failed argument expression do not enter the callee. Error propagation follows Section 18.8.

### 18.4 Records, tagged unions, fields and constructors

- Record and tagged-union declarations are nominal and module-scoped.
- Record construction supplies each required field exactly once by name. Field order is irrelevant. Missing, duplicate, or unknown fields are compile-time errors.
- Record fields are immutable by default. A field may be declared mutable explicitly using `var`; assignment to it requires a mutable access path under Gate 2's aliasing rules.
- Tagged-union variants are named and may carry zero or more named payload fields. H0 does not support positional tuple payloads or positional record construction.
- Variant construction names the variant and every required payload field. Duplicate, missing, and unknown payload fields are compile-time errors.
- A named constructor is an ordinary statically resolved function associated with a type by a declared naming convention or namespace rule. It has no hidden allocation, I/O, or side effects beyond its body.
- Every record value must have all fields initialized before it becomes observable. Partially initialized values cannot escape a constructor.
- The language does not claim to prove arbitrary semantic invariants. Statically checkable structural constraints are compile-time errors; dynamic invariants must be checked by constructor code and reported through `Result` or another explicit return type.
- User-defined destructors and implicit finalizers are absent from H0. Resource acquisition/release constructs may be added only after Gate 2 specifies deterministic cleanup on normal return, early return, error propagation, and panic.

### 18.5 Mutability and assignment

- `let` bindings cannot be rebound after initialization; `var` bindings can be rebound.
- Parameters and record fields are immutable by default; an explicit `var` marker is required to permit rebinding or field assignment.
- Mutability is not transitive: a mutable binding to an immutable record does not make its fields mutable, and an immutable binding does not by itself determine whether referenced storage may be mutated. The precise distinction between binding mutability and reachable-object mutation is governed by Gate 2.
- Assignment evaluates the destination place and right-hand expression exactly once in the specified order; the normative evaluator order must be consistent across local and field assignment.
- Assignment type must exactly match the destination type; no implicit conversion occurs.
- A variable must be definitely initialized before read. Control-flow joins require initialization on every reachable incoming path.
- Shadowing remains prohibited in the same scope in accordance with the existing RABBIT language rule. A nested-scope declaration with an existing outer name is also rejected unless a future language decision explicitly changes that rule; diagnostics must identify both declarations.
- These rules do not define pointer/reference/borrow syntax, aliasing, interior mutability, or lifetime inference.

### 18.6 Traits, constraints and coherence

- Traits declare a finite set of required named functions with explicit parameter and return types. H0 traits have no fields, associated types, default method bodies, dynamic dispatch, or runtime reflection.
- Implementations explicitly bind one type to one trait and provide every required method exactly once. Missing, duplicate, or signature-incompatible methods are compile-time errors.
- Trait implementation lookup is compile-time only. A generic constraint is satisfied only by an explicit implementation visible in the complete compilation unit.
- The orphan rule: an implementation may be declared only in the defining package of the trait or in the defining package of the implementing type. Gate 3 must define package identity before this rule can be enforced across modules.
- For a given trait and concrete type, at most one implementation may exist in the program's complete module graph. Two generic implementation heads that could unify for any permitted type substitution are overlapping and rejected, even if their constraints appear mutually exclusive.
- H0 does not support blanket implementations over unconstrained type parameters. A generic implementation is permitted only when its implementing type has a declared nominal outer constructor and the implementation head is non-overlapping under unification.
- Constraints are explicit and conjunctive. There is no implicit constraint inference from method use and no automatic trait implementation.
- Method selection is static and unambiguous. Trait methods are called through a statically known trait constraint or a statically known concrete implementation; no runtime vtables or dynamic dispatch are implied.
- Trait method names do not inject arbitrary methods into scope. A call must resolve through an explicit trait qualification/import or an unambiguous statically known constraint; the exact qualification grammar is frozen with the module grammar.
- Coherence is checked over the entire reachable program module graph before code generation; separate compilation must not permit a later module to invalidate an already accepted implementation set.
- These conservative restrictions are H0 profile rules, not assumptions inherited from Rust.

### 18.7 Exhaustive pattern matching

- H0 matching is an expression or statement over a value with a statically known scrutinee type. Every arm has the same result type when the match is an expression.
- Finite domains requiring exhaustive coverage are `Bool`, every declared tagged union, `Option<T>`, and `Result<T,E>`.
- Variant patterns name the exact variant and bind payload fields by name. Field omissions are permitted only with an explicit wildcard for ignored payload fields.
- A wildcard arm covers all remaining values and may appear at most once, as the final unguarded arm.
- Guard expressions must have type `Bool`. Guarded arms do not contribute to exhaustiveness because a guard may evaluate false.
- Duplicate variants, duplicate wildcard arms, and arms proven unreachable by prior unguarded coverage are compile-time errors.
- Integer, Float64, String and Bytes domains are open for exhaustiveness purposes and require a final wildcard arm. No range analysis is used to claim total coverage in H0.
- NaN does not match an equality-based literal pattern. If a Float64 pattern form is retained, its matching semantics must explicitly distinguish NaN and signed zero; otherwise Float64 literal patterns are excluded from H0 and callers use guards/comparisons.
- Exactly one arm executes. There is no fallthrough. Arm evaluation order is source order.
- A match with a non-exhaustive finite-domain pattern is a compile-time error, not a runtime trap.

### 18.8 Option, Result and error propagation

- `Option<T>` has exactly two variants: `Some(T)` and `None`.
- `Result<T,E>` has exactly two variants: `Ok(T)` and `Err(E)`.
- These are ordinary tagged unions with standard names and no privileged control-flow behavior.
- H0 adopts postfix `?` as the provisional propagation operator. On `Result<T,E>`, it yields the `T` from `Ok(T)`; on `Err(E)`, it returns that error from the enclosing function, whose return type must be `Result<U,E>` with a compatible error type. On `Option<T>`, it yields the `T` from `Some(T)`; on `None`, it returns `None` from an enclosing function returning `Option<U>`.
- The propagation operator is not a panic, exception, or implicit conversion. It is syntactic control flow with a statically checked enclosing return type.
- Error-type conversion is not implicit. If the enclosing error type differs, the program must explicitly map/construct the enclosing error before returning.
- The operand of `?` is evaluated exactly once. Its error/absence branch returns immediately from the current function; cleanup behavior is governed by Gate 2.
- A function may return `Result` or `Option` without using `?`; explicit pattern matching remains available.
- Unrecoverable panic/fatal termination is distinct from `Err`. The runtime contract must identify which failures are catchable (none in H0 absent an explicit future construct) and which terminate the current process with a structured failure status.
- Allocation failure, stack exhaustion, and runtime I/O failures must have defined behavior and must not be silently converted to `None` or `Err` unless the relevant API explicitly returns that type.

### 18.9 Core expression evaluation

- Expression operands are evaluated left-to-right, exactly once, unless a specified short-circuit operator says otherwise.
- Boolean `&&` and `||` short-circuit: the right operand is evaluated only when required by the left operand.
- Arithmetic operands are evaluated before the operation's checked/IEEE behavior is applied.
- Comparison operators return `Bool`. Equality is defined only for types that explicitly support it; H0 standard primitive equality is defined for Int, Bool, Float64, String and Bytes. User-defined equality is not customizable in H0.
- Float64 equality follows IEEE 754: NaN is unequal to all values, and positive and negative zero compare equal.
- String and Bytes equality compares exact contents. String equality performs no normalization or locale processing.
- Assignment is not an expression in H0 and cannot be nested inside another expression.
- No implicit operator overload, user-defined conversion, or evaluation-order variation is permitted.

## 19. H0 standard-library surface contract

The following names and signatures are proposed as the minimal public H0 API. They are language-library contracts, not claims that implementations exist. The final grammar may adjust namespace punctuation, but not the types, failure behavior, or explicitness requirements without a reviewed specification change.

### 19.1 Core and collections

- `Option<T>`, `Result<T,E>`, and `Seq<T>` are standard generic types.
- `Seq<T>` provides `new`, `len`, `is_empty`, checked `get`, checked `set`, `push`, and iteration in ascending index order.
- Indexes and lengths use `Int` in H0; negative indexes are invalid. A future dedicated index type requires a separate language decision.
- `get(i)` returns an optional read-only access to the element; the concrete reference/view type and lifetime are Gate 2 dependencies and must not be specified as a by-value copy unless H0 defines a corresponding copy constraint. `set(i,value)` returns `Result<Unit, BoundsError>`; `push(value)` and sequence construction return `Result` values that distinguish capacity/allocation failure.
- Sequence iteration observes elements in increasing index order. Mutation during active iteration is prohibited unless Gate 2 defines a safe, deterministic rule.
- No map or set is part of H0.

### 19.2 Text and bytes

- `String` operations include byte length, Unicode scalar count/iteration, exact equality, UTF-8-valid slicing, and explicit conversion to `Bytes`.
- `Bytes` operations include byte length, checked byte read/write, checked slicing, append, and UTF-8 validation/conversion to `String`.
- Byte access returns a value or a bounds error; it never reads outside the sequence.
- UTF-8 conversion failure returns a structured recoverable error containing the invalid byte offset where safely available.
- The standard library does not promise grapheme segmentation, locale-aware collation, normalization, case folding, or terminal-width measurement in H0.

### 19.3 Diagnostics and I/O

- Diagnostics are structured values containing phase, stable code, severity, primary source span, message, and zero or more related spans/notes. Human-readable wording may improve; phase/code and span meaning are the compatibility contract.
- Standard output and standard error are separate explicit APIs. Output ordering is the order of successful writes in the single-threaded execution model.
- Source and artifact file operations require explicit capability values; there is no ambient current-directory authority and no implicit shell execution.
- File APIs use bounded reads/writes and return `Result` values. Exact capability constructors, path containment, symlink policy, atomic replacement, and process invocation are Gate 4 contracts; OS-specific runtime implementation is Gate 6.
- H0 excludes process spawning and environment mutation. Process arguments and exit-status APIs remain H1 and require Gate 4/6 review.
- Any operation whose failure is expected must return a typed `Result`; it must not panic for ordinary I/O, UTF-8, bounds, or capacity failures.

### 19.4 Unit and standard error types

- H0 defines a single unit value/type for functions with no meaningful result. Its spelling is provisional and must be standardized before the profile is frozen.
- Standard errors must be typed and distinguish at least bounds failure, capacity/allocation failure, invalid UTF-8, conversion failure, and I/O failure.
- Error values must be inspectable by exhaustive pattern matching. Human-readable messages are not a stable machine interface; stable error variant identity and fields are.

## 20. H0 local project and deterministic module workflow

The absence of a package manager does not remove the need for a deterministic local project boundary. The following is the H0 proposal; Gate 3 owns module identity/resolution, and Gate 4 owns filesystem containment.

- A project has one explicit root directory and one project manifest named `rabbit.project`.
- The manifest is UTF-8 text with a deliberately small, versioned, non-executable format. It declares the project profile, one entry source, and an ordered list of local source roots. It cannot declare remote dependencies, scripts, plugins, environment interpolation, or arbitrary commands.
- All manifest paths are relative to the project root, normalized before use, and must remain within authorized roots after symlink/reparse evaluation. Gate 4 defines the exact enforcement.
- No glob expansion, directory-order dependence, implicit source discovery, or ambient current-working-directory imports are permitted.
- Every imported module must resolve to exactly one source file within the declared roots. Missing or multiply resolved modules are deterministic diagnostics.
- The import graph is built before declaration/type analysis. Cycles are rejected in H0 with a diagnostic that identifies the cycle path; mutually recursive declarations across modules are deferred until a later reviewed rule.
- Source roots and manifest entries are processed in manifest order; within a module, declaration order does not affect name resolution.
- The compiler records the normalized manifest and source-file set in its build provenance. A source file outside the project roots is rejected even if reachable through a symlink.
- The manifest does not pin external dependencies because H0 has no package resolution, registry, lockfile, or package integrity workflow.
- The exact grammar and fields of `rabbit.project` must be versioned and validated by Gate 3/4 before implementation.

## 21. Diagnostics, profile selection and conformance contracts

### 21.1 Diagnostic identity

- Every diagnostic has a stable phase identifier and stable code identifier. Human-readable messages may change without changing the code's meaning.
- Required phases are: command-line/configuration, project/module discovery, lexical analysis, parsing, name resolution, type/trait checking, control-flow/definite initialization, lowering/IR validation, code generation, toolchain invocation, and runtime.
- A diagnostic includes a primary source span when one exists; command-line and project errors may instead identify the manifest field or argument index.
- Source spans use byte offsets into the original UTF-8 source, with line/column derived deterministically. The column unit (byte or Unicode scalar) must be fixed in the source-map contract; the recommendation is one-based Unicode-scalar columns while retaining byte offsets for slicing.
- Diagnostics are emitted in deterministic order: phase order first, then normalized source path, byte offset, and stable code. Where a diagnostic depends on graph order, Gate 3 defines the canonical module ordering.
- The compiler must not emit duplicate diagnostics for the same primary failure merely because multiple later phases observe its invalid state.
- No panic or process crash is an acceptable diagnostic for malformed user source.

### 21.2 Profile selection

- Source declaration `profile RCHP-1;` and CLI `--profile RCHP-1` select the same ordinary-user-accessible profile.
- If both are present, they must match exactly. A mismatch is a command-line/configuration diagnostic and compilation does not proceed.
- If neither is present, the existing Genesis 0 default remains unchanged. A Genesis 1 source declaration continues to select Genesis 1 under its existing rules.
- Unknown profile identifiers are rejected before parsing profile-specific syntax; there is no fallback.
- A source declaration must occur before all other tokens except permitted whitespace/comments. Duplicate declarations are errors.
- The working identifier remains provisional; final identifier/versioning requires a separately reviewed compatibility policy.

### 21.3 Conformance fixture format

- The external conformance runner is the initial normative test harness. Each fixture declares an exact profile, source files, expected compile/run status, expected diagnostic phase/code sequence, and expected stdout/stderr/exit status as applicable.
- Fixtures must be hermetic: no network, ambient environment dependence, host-path assumptions, or undeclared external tools.
- Positive fixtures cover parse, type-check, execution, output and native artifact behavior. Negative fixtures cover malformed syntax, invalid types, ambiguous generics, incoherent traits, non-exhaustive matching, invalid conversions, bounds, overflow, invalid UTF-8, and module resolution.
- Runtime fixtures distinguish a normal return, a recoverable `Err`, a defined runtime failure, and an unrecoverable process termination. They must assert exact exit/status categories without depending on unstable message wording.
- Boundary fixtures cover Int64 min/max, wrapping boundaries, Float64 signed zero/NaN/infinity/subnormals, UTF-8 multi-byte boundaries, empty sequences, capacity exhaustion, recursion/resource limits, and maximum configured input sizes.
- Cross-profile regression fixtures must prove Genesis 0 and accepted Genesis 1 behavior is unchanged.
- Each fixture has a stable identifier and an expected-result file format version. The runner rejects unknown fixture versions rather than guessing.
- The runner itself must not become a compiler dependency; it can initially be implemented in existing tooling, while the long-term path remains a RABBIT-owned test harness.

## 22. Gate 1 completeness checklist and remaining cross-gate ownership

The following items are now specified at the policy/contract level in this proposal. They still require technical review and conformance fixture implementation before Gate 1 can be approved.

| Area | Proposed Gate 1 contract | Cross-gate dependency still required |
|---|---|---|
| Type system | Nominal types, syntax-directed inference, explicit function signatures, no implicit conversions | Gate 5 data layout |
| Functions | Named direct calls, no overloads, left-to-right argument evaluation, definite return | Gate 2 stack/resource limits |
| Generics/traits | Explicit constraints, conservative orphan/coherence rule, no overlap/blanket impls | Gate 3 package/module identity |
| Pattern matching | Exhaustive finite-domain matching, guard/wildcard rules, no fallthrough | Gate 1 conformance |
| Numeric | Checked Int, named wrapping ops, binary64 IEEE contract and explicit conversions | Gate 5 representation; Gate 6 runtime failure |
| Text/bytes | Valid UTF-8 String, arbitrary Bytes, explicit conversions, no normalization | Gate 2 ownership/borrowing |
| Mutability | let/var binding and field rules, definite initialization | Gate 2 aliasing/lifetimes |
| Errors | Option/Result and explicit `?` propagation | Gate 2 cleanup; Gate 6 runtime translation |
| Standard library | Seq, text, bytes, diagnostics and capability-based I/O surface | Gates 2, 4 and 6 |
| Local project | Manifested source roots and deterministic imports | Gate 3 resolution; Gate 4 path safety |
| Diagnostics | Stable phases/codes, deterministic order and spans | Gate 3 graph order |
| Conformance | Versioned hermetic external fixtures | Gate 9 native conformance plan |

**Gate 1 remains not approved as a whole.** This proposal is now detailed enough for focused technical review, but the following cross-gate specifications must be completed and reconciled before final Gate 1 acceptance: memory/resource and ownership rules (Gate 2), module/package identity and resolution (Gate 3), filesystem capability/path rules (Gate 4), target data layout and ABI mapping (Gate 5), runtime error/startup/I/O behavior (Gate 6), seed scope/provenance (Gate 7/8), and native conformance acceptance (Gate 9). A cross-reference is not a substitute for those gates.

No RABBITC implementation, seed expansion, runtime/standard-library implementation, Genesis 2 work, merge, release, or deployment is authorized.


## 23. Final Gate 1 specification review notes

A consistency pass over the H0 proposal identifies the following precise constraints. These are approved under the limited Gate 1 standing authorization; cross-gate implementation details remain gated.

### 23.1 Canonical integer names and wrapping API

- The source type remains named `Int`, representing signed 64-bit two's-complement values.
- The standard library exposes constants `Int64.MIN` and `Int64.MAX` as canonical boundary names for the `Int` range. These are constants, not a second integer type.
- Ordinary `+`, `-`, `*`, unary `-`, `/`, and `%` on `Int` are checked as specified above.
- Wrapping operations are explicit named functions, not overloaded operators: `Int.wrapping_add(a,b)`, `Int.wrapping_sub(a,b)`, `Int.wrapping_mul(a,b)`, and `Int.wrapping_neg(a)`. Each returns an `Int` using modulo-(2^{64}) two's-complement interpretation.
- No wrapping division or remainder is provided in H0. Division/remainder by zero remain defined runtime errors, and `Int64.MIN / -1` remains checked overflow.
- The exact namespace/qualification grammar is provisional, but the operation names and semantics above are the H0 API recommendation.

### 23.2 Assignment order

- For a simple local assignment, the right-hand expression is evaluated once, then the binding is updated.
- For a field or indexed-place assignment, the destination base and each index expression are evaluated once from left to right, then the right-hand expression is evaluated once, then the store occurs.
- If evaluation of the destination or right-hand expression fails, no store occurs.
- The compiler must not reorder these evaluations. Any reference/alias safety rule for the destination is Gate 2.

### 23.3 Sequence API and Gate 2 ownership boundary

- `Seq<T>` is the sole required growable collection in H0. H0 does not require maps, sets, hash tables, or implicit iterators.
- Construction and capacity growth are fallible and return a typed `Result`; allocation failure is never reported as an empty sequence or silent truncation.
- `get` is bounds-checked and returns an optional read-only access. The concrete reference/view type, borrow lifetime, and whether any API copies or moves an element cannot be frozen until Gate 2 specifies ownership and aliasing.
- `set` is bounds-checked and cannot mutate through an immutable access path. `push` preserves sequence order and either appends exactly one element or returns a failure without partially changing the observable sequence.
- Indexes are non-negative `Int` values. Negative indexes are bounds errors; no Python-style negative indexing or implicit clamping exists.
- Mutation during iteration is rejected in H0 unless Gate 2 later specifies a safe, deterministic rule.

### 23.4 Trait and generic compilation boundary

- H0 type checking resolves all generic constraints and trait implementations statically before lowering.
- Trait implementation coherence is checked over the complete project module graph; no plugin, registry, runtime loading, or dependency discovery participates.
- H0 excludes specialization, default methods, blanket implementations, overlapping implementations, dynamic dispatch, and implicit trait derivation.
- Generic type/function declarations must be finite and non-recursive in their constraint expansion. Cyclic or recursively expanding constraints are compile-time errors.
- The implementation strategy (monomorphization, dictionary passing, or another deterministic lowering) is not a Gate 1 language guarantee; it belongs to Gate 5/implementation design and must preserve the same observable semantics.
- Public API compatibility does not promise a stable generic ABI in H0. Native ABI details belong to Gate 5.

### 23.5 Constructor and initialization boundary

- H0 guarantees that no observable record or tagged-union value contains an uninitialized required field.
- H0 does not guarantee compile-time proof of arbitrary user-defined predicates. Constructors may return `Result<T,E>` when invariant validation can fail.
- Constructor bodies follow ordinary function evaluation, visibility, and error rules; no special implicit constructor execution occurs.
- A type without a public constructor cannot be externally instantiated by bypassing its visibility or required-field checks.

### 23.6 Remaining Gate 2/3/4/5/6/9 blockers

These are not unresolved Gate 1 owner preferences. They are explicit technical dependencies that must be resolved by their own gates before Gate 1 can be frozen for implementation:

- **Gate 2:** value/reference model for sequence and text access; copy/move/borrow rules; aliasing; parameter and field mutation; cleanup on `return`, `?`, runtime failure and panic; allocation and stack exhaustion.
- **Gate 3:** exact module syntax, project/package identity, source-file-to-module identity, import grammar, cycle policy integration, visibility/re-export rules, deterministic graph ordering, and how orphan/coherence checks span modules.
- **Gate 4:** project-root capabilities, manifest path containment, symlink/reparse behavior, source reads, output writes, atomic replacement, and external tool invocation.
- **Gate 5:** primitive and aggregate data layout, Float64 representation, generic lowering, calling convention, target ABI, startup and assembly constraints.
- **Gate 6:** runtime startup, stdout/stderr behavior, typed runtime failure translation, allocation/OOM interface, panic termination, and OS-service boundary.
- **Gate 9:** executable conformance corpus and acceptance thresholds, including negative tests, edge cases, cross-profile regression, and native end-to-end tests.

No Gate 1 rule may be treated as implemented merely because its syntax or behavior is specified here. Each cross-gate contract must be reviewed and approved through its own gate.

## 24. Gate 1 proposal readiness assessment

**Assessment: ready for independent technical review as a proposal; not ready for implementation and not approved as a complete technical gate.**

The document now records:
- The H0/H1/H2 capability boundary and all owner-approved priority decisions.
- Core H0 type, function, numeric, mutability, visibility, aggregate, generic/trait, matching, error, text/bytes, and collection semantics.
- Provisional syntax/selection and local-project workflow.
- Standard-library surface, diagnostics, and conformance requirements.
- Explicit ownership of all remaining cross-gate contracts.

Before the project owner can approve Gate 1 as a whole, independent reviewers must assess implementability, internal consistency, compatibility with Genesis 0/1, and the completeness of the cross-gate interfaces. Any review finding that changes a language guarantee must be returned for an explicit decision or handled under the limited Gate 1 standing authorization if it is a remaining Gate 1 recommendation.

**Non-authorization remains unchanged:** no RABBITC implementation, seed expansion, runtime/standard-library implementation, Genesis 2 work, merge, release, or deployment is authorized.


## 25. Provisional H0 grammar profile

The following grammar is the recommended H0 surface syntax under the standing authorization. It is intentionally compact and excludes function values, closures, overloading, macros, operator overloading, tuple types, type aliases, and implicit constructors. It is a grammar proposal for technical review; lexical details and parser conformance must be validated before Gate 1 approval.

### 25.1 Declarations

```ebnf
source_file       = profile_decl?, module_decl?, import_decl*, declaration* ;
profile_decl      = "profile", profile_id, ";" ;
profile_id        = identifier, "-", digit+ ;
identifier        = (letter | "_"), (letter | digit | "_")* ;
letter            = "A"…"Z" | "a"…"z" ;
digit             = "0"…"9" ;
module_decl       = "module", qualified_name, ";" ;
import_decl       = "use", qualified_name, ("as", identifier)?, ";" ;

declaration       = visibility?, function_decl
                  | visibility?, record_decl
                  | visibility?, union_decl
                  | visibility?, trait_decl
                  | visibility?, impl_decl ;

visibility        = "pub" ;
function_decl     = "sprout", identifier, generic_params?,
                    "(", parameter_list?, ")", "->", type, block ;
parameter_list    = parameter, (",", parameter)* ;
parameter         = ("var")?, identifier, ":", type ;

record_decl       = "record", identifier, generic_params?,
                    "{", field_decl*, "}" ;
field_decl        = ("let" | "var"), identifier, ":", type, ";" ;

union_decl        = "union", identifier, generic_params?,
                    "{", variant_decl, (",", variant_decl)*, ","? "}" ;
variant_decl      = identifier, ("{", field_decl_payload*, "}")? ;
field_decl_payload= identifier, ":", type, (",", identifier, ":", type)* ;

trait_decl        = "trait", identifier, generic_params?,
                    ("where", constraints)?, "{", trait_fn_sig*, "}" ;
trait_fn_sig      = "sprout", identifier, generic_params?,
                    "(", parameter_list?, ")", "->", type, ";" ;
trait_ref         = qualified_name, generic_args? ;
impl_decl         = "impl", generic_params?, trait_ref, "for", type,
                    ("where", constraints)?, "{", function_decl*, "}" ;

generic_params    = "<", generic_param, (",", generic_param)*, ">" ;
generic_param     = lifetime
                  | identifier, (":", qualified_name, ("+", qualified_name)*)? ;
constraints       = constraint, (",", constraint)* ;
constraint        = identifier, ":", qualified_name, ("+", qualified_name)* ;
```

### 25.2 Types and expressions

```ebnf
type              = primitive_type
                  | "&", lifetime?, type
                  | "&", lifetime?, "mut", type
                  | qualified_name, generic_args? ;
lifetime          = "'", identifier ;
generic_args      = "<", type, (",", type)*, ">" ;
primitive_type    = "Int" | "Bool" | "Float64" | "String" | "Bytes" | "Unit" ;

block             = "{", statement*, expression? , "}" ;
statement         = binding_stmt | assignment_stmt | return_stmt
                  | if_stmt | while_stmt | for_range_stmt | loop_stmt
                  | break_stmt | continue_stmt | expression_stmt ;
binding_stmt      = ("let" | "var"), identifier, (":", type)?, "=", expression, ";" ;
assignment_stmt   = place, "=", expression, ";" ;
return_stmt       = "return", expression?, ";" ;
if_stmt           = "if", expression, block, ("else", (block | if_stmt))? ;
while_stmt        = "while", expression, block ;
for_range_stmt    = "for", identifier, "in", expression, "..", expression, block ;
loop_stmt         = "loop", block ;
break_stmt        = "break", ";" ;
continue_stmt     = "continue", ";" ;
expression_stmt   = expression, ";" ;

expression        = logical_or ;
logical_or        = logical_and, ("||", logical_and)* ;
logical_and       = equality, ("&&", equality)* ;
equality          = comparison, (("==" | "!="), comparison)? ;
comparison        = additive, (("<" | "<=" | ">" | ">="), additive)? ;
additive          = multiplicative, (("+" | "-"), multiplicative)* ;
multiplicative    = unary, (("*" | "/" | "%"), unary)* ;
unary             = ("-" | "!"), unary | postfix ;
postfix           = primary, postfix_suffix* ;
postfix_suffix    = ".", identifier
                  | "[", expression, "]"
                  | "?" ;
primary           = literal | call | qualified_name | match_expr
                  | record_construct | union_construct | option_result_construct
                  | "(", expression, ")" ;
call              = qualified_name, generic_args?, "(", argument_list?, ")" ;
(* A call is permitted only when the callee is a qualified name. Generic
   arguments are recognized only when a balanced closing ">" is immediately
   followed by "(". Otherwise "<" and ">" are comparison tokens. *)
option_result_construct
                  = "Some", "(", expression, ")"
                  | "None"
                  | "Ok", "(", expression, ")"
                  | "Err", "(", expression, ")" ;
argument_list     = expression, (",", expression)* ;
record_construct  = "new", qualified_name, generic_args?, "{", named_value_list?, "}" ; (* "new" is reserved *)
union_construct   = qualified_name, "::", identifier,
                    ("{", named_value_list?, "}")? ;
named_value_list  = identifier, ":", expression, (",", identifier, ":", expression)* ;
place             = identifier, ("." , identifier | "[", expression, "]")* ;
qualified_name    = identifier, ("::", identifier)* ;
literal           = integer_literal | float_literal | string_literal
                  | bytes_literal | "true" | "false" | "unit" ;
match_expr        = "match", expression, "{", match_arm, (",", match_arm)*, ","? "}" ;
match_arm         = pattern, ("if", expression)?, "=>", expression ;
pattern           = "_"
                  | "true" | "false" | "None"
                  | "Some", "(", identifier, ")"
                  | "Ok", "(", identifier, ")"
                  | "Err", "(", identifier, ")"
                  | qualified_name, ("{", pattern_fields?, "}")?
                  | integer_literal | string_literal | bytes_literal ;
pattern_fields    = pattern_field, (",", pattern_field)* ;
pattern_field     = identifier, (":", (identifier | "_"))? ;
```

This grammar deliberately leaves exact qualified-name resolution, import paths and module identity to Gate 3. H0 admits shared and mutable reference types using the forms defined above; their ownership, borrowing, lifetime and escape semantics are governed by Gate 2. A lifetime parameter is declared in the generic parameter list using an apostrophe followed by an identifier. The apostrophe-plus-identifier sequence is one lifetime token; a standalone apostrophe is a lexical error in H0 because character literals are not supported. Generic arguments in a call are recognized only when a balanced closing ">" is immediately followed by "(", so ordinary comparisons remain unambiguous. Record construction requires the reserved "new" keyword and cannot consume an "if"/loop block. A match is one expression form; when its value is discarded, it is used as an expression statement with a trailing semicolon. Match arms always produce an expression; block-valued arms are not part of H0.

### 25.3 Standard type and value names

- The no-value result type is `Unit`, with the single value `unit`. A function with no meaningful result declares `-> Unit`; falling off the end is permitted only for such a function.
- H0 excludes tuple types and tuple expressions. Multiple values are represented by named records or tagged unions.
- Record construction uses the reserved `new Type { field: value }` form so it cannot be confused with a control-flow block; `new` is not a general allocation operator.
- H0 excludes type aliases. A new nominal type is declared only by a record or tagged union.
- `Option<T>` and `Result<T,E>` are standard tagged unions with the exact variants `Some(value)`, `None`, `Ok(value)`, and `Err(error)`. These four constructor/pattern spellings are reserved keywords, not ordinary function names. Their payloads are positional for these standard variants only; user-defined tagged-union variants use named payload fields.
- `Seq<T>` is the standard growable sequence. The `get` access signature and element ownership behavior remain pending Gate 2; no reference/view behavior is implied in H0 before that gate is approved.
- The standard integer boundary constants are `Int64.MIN` and `Int64.MAX`; they do not introduce a separate `Int64` value type.
- `Float64` literals use a deterministic decimal grammar and IEEE binary64 conversion as specified in Section 17. Byte literals must be lexically distinct from text literals; the exact spelling is to be frozen with lexer tests.

### 25.4 Grammar exclusions and lexical contract

- Function declarations use the existing `sprout` introducer. The source extension remains `.rt`.
- `//` begins a line comment. Comments and whitespace do not affect declaration semantics.
- String literals produce valid UTF-8 `String` values. Byte literals produce arbitrary `Bytes` values and cannot be implicitly interpreted as text.
- Identifiers are case-sensitive and compared by exact code-point sequence; no Unicode normalization is performed on identifiers in H0. The allowed identifier character set must be explicitly defined by the lexer (recommended: ASCII letters/underscore initially, followed by ASCII letters/digits/underscore).
- Numeric literals cannot contain separators or suffixes unless the lexer specification explicitly adds them. Overflowing integer literals are compile-time errors.
- The grammar does not admit lambdas, function references, dynamic dispatch, overloaded functions/operators, macros, reflection, arbitrary compile-time evaluation, tuple syntax, type aliases, implicit constructors, or user-defined destructors.
- All declaration and expression grammar must have bounded nesting and token/source-size limits. The limits must be explicit profile constants and tested at boundary values; the compiler must reject excessive input with a diagnostic rather than stack overflow.

### 25.5 Operator precedence and lexical details

The H0 precedence table is fixed from highest to lowest. Operators at a level are left-associative except comparisons/equality, which are non-associative and cannot be chained without parentheses.

| Precedence | Operators / forms | Associativity |
|---:|---|---|
| 90 | call, field access, indexing, postfix `?` | left-to-right postfix |
| 80 | unary `-`, `!` | right-to-left |
| 70 | `*`, `/`, `%` | left |
| 60 | `+`, `-` | left |
| 50 | `<`, `<=`, `>`, `>=` | non-associative |
| 40 | `==`, `!=` | non-associative |
| 30 | `&&` | left, short-circuit |
| 20 | `||` | left, short-circuit |

Assignment is a statement, not an expression. Range `..` is permitted only in the H0 range-loop header and is not a general arithmetic operator. Parentheses explicitly override precedence. The lexer/parser must reject chained comparisons such as `a < b < c` unless parenthesized into separately typed Boolean expressions.

- Text literals use double quotes and decode a documented escape set; the decoded sequence must be valid UTF-8.
- Byte literals use a distinct `b"…"` form. Byte escapes represent exact byte values; unescaped source characters are UTF-8 encoded. The lexer must reject malformed escapes.
- Text literals accept exactly `\\`, `\"`, `\n`, `\r`, `\t`, and `\u{H...}` where braces contain 1–6 hexadecimal digits denoting a Unicode scalar value. Surrogates and values above U+10FFFF are rejected. Text literals reject `\xHH`.
- Byte literals accept the same simple escapes plus `\xHH`, where exactly two hexadecimal digits encode one byte. Unicode escapes are not accepted in byte literals. Unescaped source characters in byte literals are UTF-8 encoded. A trailing backslash, unknown escape, incomplete hex escape, malformed Unicode escape, or invalid scalar is a lexical diagnostic; no replacement-character recovery is permitted.
- Integer literals are decimal in H0; hexadecimal/binary/octal prefixes and numeric separators are deferred unless explicitly added to the lexical contract.
- Float64 literals use decimal significand and optional exponent notation. The lexer/parser must distinguish integer literals from Float64 literals without target-dependent parsing.
- The identifier recommendation is ASCII letters/underscore followed by ASCII letters/digits/underscore, case-sensitive. Non-ASCII identifiers are deferred to avoid normalization and confusable-character ambiguity in H0.
- The source profile identifier token is a dedicated token allowing the hyphen in `RCHP-1`; it is not a general identifier.
- Integer tokens are one or more ASCII decimal digits. Float64 tokens are either a decimal significand containing a decimal point and at least one digit after it, optionally followed by an exponent, or an integer significand followed by an exponent. An exponent is `e` or `E`, an optional sign, and one or more decimal digits. Thus `7` is Int, `7.0` and `7e0` are Float64, and `7.` is not a valid Float64 literal.
- A leading sign is always a unary operator, not part of a numeric token. Integer range checking occurs after parsing the magnitude so the minimum signed value can be represented without an intermediate positive-Int overflow.
- String and byte token boundaries are delimited by unescaped double quotes; the escape rules above determine which quote/backslash sequences are valid. Newlines are not permitted literally inside either token in H0.



### 25.6 Control-flow semantics

- `if` and `while` conditions must have type `Bool`; no truthiness conversion is allowed.
- A `while` condition is evaluated before each iteration. If false, the body is not entered.
- `loop` repeats until a reachable `break` exits the innermost enclosing loop. `continue` proceeds to the next condition/iteration of the innermost enclosing loop.
- `break` and `continue` outside a loop are compile-time errors.
- H0 range loops use half-open ascending ranges: the start is included and the end is excluded. Start and end expressions are evaluated exactly once, left-to-right, before iteration. If start is greater than or equal to end, the body executes zero times. The loop variable is immutable within the body.
- Range-loop increment must not overflow. The implementation must terminate after the last representable value without computing an overflowing successor.
- H0 does not support user-defined range operators, custom iterators, or mutation of the active range bounds.
- A non-unit function must return a value on every reachable normal path. A loop proven non-terminating may be treated as not reaching the function end; the compiler is not required to prove arbitrary loop termination.
- Control-flow analysis must reject unreachable statements only where unreachability is statically certain; it must not reject code based on heuristic termination guesses.

### 25.7 Grammar validation still required

Before Gate 1 approval, the technical review must validate that:
- The grammar is unambiguous and admits no conflicting parse for generic argument lists versus comparison operators.
- The block-tail expression rule and statement/expression distinction are consistent.
- Function return syntax and Unit handling preserve Genesis 0/1 compatibility.
- Tagged-union payload field grammar is consistent with named construction and exhaustive patterns.
- `Result`/`Option` variant construction and pattern syntax are consistent.
- Trait and implementation grammar supports the static dispatch rules without implicit method injection.
- Source profile declarations are recognized before profile-specific syntax and conflict with CLI selection deterministically.
- Reference types are present in the H0 grammar (§25.2, §28) with lifetime parameters; their ownership, borrowing, lifetime and escape semantics are governed by Gate 2. The grammar review must confirm tokenization of apostrophe-prefixed lifetime identifiers and unambiguous interaction with existing generic arguments.
- Trait references admit optional generic arguments (`trait_ref = qualified_name, generic_args?`); a generic trait declaration such as `trait Render<T>` must be instantiable in an implementation header such as `impl Render<Int> for Widget`. The grammar review must confirm unambiguous parsing of `trait_ref` adjacent to `generic_params?`, `for`, and the implementing `type`.
- Lexical, nesting, and source-size limits are enforceable and conformance-tested.

The following programs must parse and be accepted by the grammar validation (they exercise generic trait declaration and instantiation):

```rabbit
trait Render<T> {
    sprout render(value: T) -> Unit;
}

impl Render<Int> for Widget {
    sprout render(value: Int) -> Unit {
        ...
    }
}

sprout main() -> Unit {
    unit;
}
```

```rabbit
trait Mapper<A, B> {
    sprout map(value: A) -> B;
}

impl<T> Mapper<T, T> for Identity<T> {
    sprout map(value: T) -> T {
        value;
    }
}
```

The following must be rejected by coherence/overlap checking (not by the grammar alone):

- Two implementations of the same instantiated generic trait for the same type: `impl Render<Int> for Widget` and `impl Render<Int> for Widget` overlap.
- An implementation whose trait arguments are incompatible with the declared trait's parameter list (arity or kind mismatch).

This grammar is a review candidate, not a frozen parser contract. A reviewer may identify ambiguity or inconsistency; such findings must be resolved before Gate 1 is presented for final approval.


## 26. H0 standard-library signature baseline

This section supplies the missing type-level API baseline. Names are module-qualified for clarity; exact module spelling remains subject to Gate 3. These are proposed public signatures, not implemented functions. Gate 2 owns value passing, ownership, borrowing, aliasing, and cleanup; no signature grants an unspecified reference or view.

| Area | Proposed H0 signature | Contract |
|---|---|---|
| Sequence | `Seq.new<T>() -> Result<Seq<T>, AllocError>` | Creates an empty sequence; allocation failure is explicit. |
| Sequence | `Seq.len<T>(value: Seq<T>) -> Int` | Returns element count; non-negative. |
| Sequence | `Seq.is_empty<T>(value: Seq<T>) -> Bool` | True exactly when length is zero. |
| Sequence | `Seq.get` | Intentionally not frozen: Gate 2 must select a safe value/borrow/move contract for arbitrary T before a public signature is committed. |
| Sequence | `Seq.set<T>(var value: Seq<T>, index: Int, element: T) -> Result<Unit, BoundsError>` | Replaces one existing element or leaves the sequence unchanged. |
| Sequence | `Seq.push<T>(var value: Seq<T>, element: T) -> Result<Unit, AllocError>` | Appends one element or leaves the sequence unchanged. |
| String | `String.byte_len(value: String) -> Int` | UTF-8 byte count. |
| String | `String.scalar_count(value: String) -> Int` | Unicode scalar count. |
| String | `String.equals(left: String, right: String) -> Bool` | Exact UTF-8 content equality; no normalization. |
| String | `String.slice_scalars(value: String, start: Int, end: Int) -> Result<String, BoundsError>` | Half-open scalar-index slice; result is valid UTF-8. |
| String/Bytes | `String.to_bytes(value: String) -> Bytes` | Explicit UTF-8 encoding. |
| Bytes | `Bytes.len(value: Bytes) -> Int` | Byte count. |
| Bytes | `Bytes.get(value: Bytes, index: Int) -> Option<Int>` | Checked byte read; a present value is guaranteed to be in the inclusive range 0–255. |
| Bytes | `Bytes.set(var value: Bytes, index: Int, byte: Int) -> Result<Unit, BytesSetError>` | Checked update; `BytesSetError` distinguishes out-of-range index from byte values outside 0–255; failure leaves the buffer unchanged. |
| Bytes | `Bytes.to_string(value: Bytes) -> Result<String, Utf8Error>` | Validates UTF-8; failure identifies the first invalid byte offset. |
| I/O | `IO.write_stdout(cap: StdoutCapability, bytes: Bytes) -> Result<Unit, IoError>` | Writes bytes or reports failure; partial-write behavior belongs to Gate 6. |
| I/O | `IO.write_stderr(cap: StderrCapability, bytes: Bytes) -> Result<Unit, IoError>` | Same contract for stderr. |
| I/O | `IO.read_file(cap: ReadCapability, path: String, limit: Int) -> Result<Bytes, IoError>` | Bounded read; path authority and containment belong to Gate 4. |

**Unresolved Gate 1 decisions exposed by these signatures:** the precise mutation receiver/parameter form and whether value-returning `Seq.get` is viable for non-Copy element types. `BytesSetError` is a public tagged union with exactly `OutOfBounds` and `ValueOutOfRange` variants. These cannot be marked closed by listing signatures. They require technical review and remain Gate 1 decisions under the standing authorization. The signatures do not define ownership or copying; Gate 2 must settle those semantics before Gate 1 is frozen.
## 27. Independent technical review brief

**Review status:** internal consistency corrections have been applied; independent external technical review remains outstanding. This section is a review brief, not evidence that a human reviewer has approved the proposal.

Reviewers should return findings with severity, exact section/line, a minimal counterexample, the violated contract, and a proposed correction. At minimum, assess:

1. Whether the EBNF is unambiguous, implementable with bounded lookahead, and consistent with lexical rules; specifically generic-call parsing, record construction, match, if blocks, and pattern parsing.
2. Whether H0 types, inference, generic constraints, trait coherence, orphan rules, and exhaustive matching form a sound and implementable static type system.
3. Whether checked Int and IEEE Float64 behavior is portable and fully testable across the approved targets.
4. Whether String/Bytes semantics and the proposed public API are implementable without hidden compiler-only privileges.
5. Whether var parameters, mutation, Seq.get, recursive types, and error propagation can be reconciled cleanly with Gate 2 without weakening safety.
6. Whether module visibility, trait coherence, deterministic diagnostics, and project compilation are consistent with Gate 3.
7. Whether capability-based I/O signatures can be implemented without violating Gate 4/6 authority boundaries.
8. Whether all H0 requirements have positive, negative, boundary, and Genesis 0/1 regression conformance cases, and whether unresolved dependencies are accurately isolated to Gates 2–9.

No reviewer should infer implementation authorization from this proposal or review request. Gate 1 approval requires the project owner's explicit acceptance after findings are resolved. D9 still blocks RABBITC implementation until all nine technical gates are approved.

## 28. Gate 2 capability-reference syntax reconciliation

**Status:** proposed Gate 1 grammar/API amendment; not approved as a whole.

Gate 1 adopts the following provisional reference type forms to express the parameter modes already defined by Gate 2 Section 3.2:

```ebnf
type              = primitive_type
                  | "&", lifetime?, type
                  | "&", lifetime?, "mut", type
                  | qualified_name, generic_args? ;
lifetime          = "'", identifier ;
generic_param     = lifetime | identifier, (":", qualified_name, ("+", qualified_name)*)? ;
```

A lifetime parameter is declared in the existing generic parameter list. Examples:

```rabbit
sprout write_stdout<'a>(cap: &'a StdoutCapability, bytes: Bytes) -> Result<Unit, IoError> {
    ...
}

sprout revoke<'a>(authority: &'a mut RevocationHandle) -> Result<Unit, RevokeError> {
    ...
}
```

The lexer MUST tokenize apostrophe followed immediately by an H0 identifier as one lifetime token; a standalone apostrophe is a lexical error. The parser MUST reject duplicate lifetime parameter names, undeclared lifetime references, and lifetime parameters in positions that do not support them. H0 does not add lifetime inference for returned references: a returned reference must be tied to exactly one declared input lifetime under Gate 2 Section 10.

Capability standard-library signatures are revised as follows:

| Area | Proposed H0 signature | Contract |
|---|---|---|
| I/O | `IO.write_stdout<'a>(cap: &'a StdoutCapability, bytes: Bytes) -> Result<Unit, IoError>` | Borrows access authority; does not consume the capability handle. |
| I/O | `IO.write_stderr<'a>(cap: &'a StderrCapability, bytes: Bytes) -> Result<Unit, IoError>` | Borrows access authority; does not consume the capability handle. |
| I/O | `IO.read_file<'a>(cap: &'a ReadCapability, path: String, limit: Int) -> Result<Bytes, IoError>` | Borrows read authority; path containment and operation enforcement belong to Gate 4/6. |
| Authority | `Authority.revoke<'a>(authority: &'a mut RevocationHandle) -> Result<Unit, RevokeError>` | Requires exclusive access; idempotent after successful revocation. |

The previous value-taking capability signatures in Section 26 are superseded by this table. Gate 2 owns the semantic meaning of shared/exclusive borrowing; Gate 6 owns runtime authority identity and revocation behavior.

The following resource-limit query declarations are also provisional H0 APIs. Each MUST be non-allocating and return the effective process/profile limit used by the runtime:

| Area | Proposed H0 signature | Contract |
|---|---|---|
| Runtime limits | `RuntimeLimits.max_owned_depth() -> Int` | Effective maximum owned-graph depth used by Gate 2 construction and cleanup checks. |
| Runtime limits | `RuntimeLimits.max_authority_depth() -> Int` | Effective maximum root-to-leaf authority lineage depth used by Gate 6. |
| Runtime limits | `RuntimeLimits.max_authority_records() -> Int` | Maximum simultaneously retained authority records, including records retained for descendants or admitted operations. |
| Runtime limits | `RuntimeLimits.max_revocation_work_items() -> Int` | Effective bounded work capacity guaranteed for non-allocating subtree revocation. |

These APIs expose configured limits, not instantaneous usage. They MUST return stable values for the process lifetime. Their error categories and units must be defined by Gate 6. This table does not freeze Gate 6 runtime values or approve Gate 1.

The grammar and examples are provisional until the Gate 1 grammar review confirms tokenization of apostrophe-prefixed lifetime identifiers, parsing of nested reference types, generic lifetime parameters and unambiguous interaction with existing generic arguments. This amendment does not approve Gate 1 or authorize implementation.
