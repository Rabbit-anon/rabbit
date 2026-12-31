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
| Primitive types | H0 | Preserve `Int` and `Bool`; add explicit-width integer types and a target-independent size/index type with specified conversions and checked arithmetic. | Gate 1; data layout details cross-reference Gate 5. |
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
| Deterministic test support | H0 | A language-level or profile-standard test harness capable of asserting values, errors and diagnostics without permanent foreign-language test logic. | Gate 1; exact harness format may be a repository/tooling decision. |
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
| Test | Assertions for values, errors, diagnostics and deterministic fixture execution. |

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

## 11. Open owner decisions for Gate 1

The following choices need explicit resolution before Gate 1 can be approved:

1. Review the remaining H0 capability set and the detailed generic constraint/coherence and exhaustive matching semantics; the priority of minimum generics and exhaustive matching as H0 is already owner-approved.
2. The owner has approved named functions only for H0, function values at H1 and closures at H2. Remaining work is to specify named-function declaration/call rules for H0; H1/H2 semantics remain deferred.
3. The owner has approved separate H0 `String` and `Bytes` types, explicit conversions, and byte-level access. Remaining work is to specify conversion failures, text/byte length and indexing/slicing semantics, Unicode scalar operations, and normalization policy.
4. The owner has approved maps and sets for H1, with deterministic iteration requirements. Remaining work is to specify key equality, ordering guarantees, hashing/collision behavior if hashing is used, key constraints, and resource limits.
5. The owner has approved a named, versioned, ordinary-user-accessible profile, rejected a privileged compiler mode, and approved both source declaration and CLI selection. The provisional source syntax is `profile RCHP-1;`; the CLI option spelling is `--profile` (for example, `rabbitc --profile RCHP-1 main.rt`). Conflicting selections must fail; absent selection preserves the existing default; unknown profiles must be rejected without fallback. `RCHP-1` remains a provisional working identifier, not a final language-version designation. Exact CLI parsing, diagnostic identifiers, and conformance-fixture behavior remain unresolved.
6. Decide whether H0 requires a source-level test harness or whether an external conformance runner is sufficient temporarily. Any permanent required developer tooling must ultimately be RABBIT-owned per the self-hosting policy.
7. Specify the local-project/dependency workflow for H0 without a built-in package manager; later decide package-manager priority and its registry, versioning, lockfile, integrity and resolution contracts.

These are proposals, not assumed decisions.

## 12. Status and non-authorization

- Gate 1: proposed and not approved as a whole. The project owner has approved minimum generics and exhaustive pattern matching as H0; named functions only for H0, function values deferred to H1, and closures deferred to H2; separate H0 `String`/`Bytes` types with explicit conversions and byte-level access; maps/sets deferred to H1 with deterministic iteration requirements; and a named, versioned, ordinary-user-accessible profile rather than a privileged compiler mode; a built-in package manager is deferred beyond H0, with H0 limited to local project compilation and deterministic imports; both source declaration and CLI selection are supported (`profile RCHP-1;` and `--profile RCHP-1` are approved as provisional syntax/spelling), conflicts fail, absent selection preserves the existing default, and unknown profiles are rejected; `RCHP-1` remains a provisional identifier.
- Gates 2–9: not yet individually specified/approved.
- RABBITC implementation and seed expansion: not authorized.
- Runtime/standard-library implementation: not authorized.
- Genesis 2 implementation: not authorized.
- Merge, release and deployment: not authorized.

This document is intended for technical review and project-owner decisions only.
