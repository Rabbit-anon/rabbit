# RABBITC — Architecture and Language Requirements

**Status:** architecture proposal for review; not implemented, not a frozen language specification, and not authorization to begin compiler implementation.  
**Document version:** 0.1  
**Design baseline:** Genesis 1 integrated candidate, PR #45 head `774a707a84b0465bfae9db3cb1f3c25367451bf7`  
**Scope:** define the architecture, prerequisites, trust boundaries, and acceptance criteria for a compiler whose permanent implementation source is RABBIT (`.rt`).

## 1. Purpose and governing decisions

RABBITC is the proposed official compiler implementation for the RABBIT language. Its compiler implementation must ultimately be written in RABBIT itself. Rust is permitted only as temporary bootstrap infrastructure and must not become a permanent compiler, runtime, standard-library, package-manager, or end-user build dependency.

This document is subordinate to the versioned normative RABBIT language specification and the [Independence Charter](INDEPENDENCE_CHARTER.md). The project owner accepted Genesis 1 on 2026-12-31. This document does not change Genesis 1 semantics, authorize Genesis 2, or authorize compiler implementation beyond the separately approved architecture and sequencing decisions.

### 1.1 Binding project constraints

- Official source extension: `.rt`. The legacy `.rabbit` extension remains compatibility-only.
- The compiler's permanent implementation source must be RABBIT. No Rust, C, C++, Python, JavaScript, or other general-purpose language may implement permanent RABBITC compiler phases.
- Temporary bootstrap infrastructure may use Rust under the existing bootstrap policy. Its scope, inputs, outputs, and retirement criteria must be documented.
- The language core and compiler must work offline. No mandatory hosted service, model API, database, GPU, paid service, or network access.
- The compiler must be CPU-first and support documented resource limits.
- Compiler semantics must be defined by RABBIT specifications and conformance tests, never by host-language behavior.
- The compiler must preserve deterministic language behavior, checked arithmetic, source locations, and existing Genesis 0/1 compatibility.
- Compiler implementation may be planned only after Genesis 1 acceptance and the required compiler-host/bootstrap specifications and decision records are complete. Genesis 1 was explicitly accepted by the project owner on 2026-12-31.
- No merge, release, or deployment is authorized by this architecture document.

### 1.2 What “RABBIT-only compiler” means

The term applies to the source implementation of permanent compiler logic: lexer, parser, module resolver, semantic analysis, typed IR, validation, optimization, lowering, code generation, diagnostics, and compiler-owned tooling.

It does not mean that a compiler can avoid all machine-specific interfaces. A native backend may emit machine code or object files and may invoke a documented assembler/linker or operating-system interface. Those tools are external build boundaries, not alternate implementations of RABBITC source modules. The project owner has approved a staged multi-platform target policy (Section 13). The first backend preference is native executable generation, but the final bootstrap/backend decision record must still specify the seed, artifact, runtime, object format, ABI, linker boundary, and Rust-retirement path.

The RABBIT-written compiler must not merely be interpreted by a Rust program forever. The self-hosting goal requires a RABBIT compiler executable/artifact that can compile RABBIT source, including its own source, under a documented bootstrap chain.

## 2. Current baseline and verified capability boundary

The design baseline is the integrated candidate represented by PR #45 at the SHA above. PR #45 is a draft stacked on the Genesis 1 implementation sequence; it is not merged into `main`.

The current workspace contains three Rust crates:

| Existing crate | Current responsibility | Reuse direction |
|---|---|---|
| `rabbit-syntax` | Lexer, parser, AST and source-map/diagnostic foundations | Preserve observable grammar and diagnostic behavior; port semantics to RABBIT later. |
| `rabbit-semantics` | Source lowering, typed SSA graph, CFG validation, dominance and fixed-point semantic analysis | Treat current invariants and conformance tests as reference behavior; do not copy Rust-specific representation as language semantics. |
| `rabbit-eval` | Reference evaluator and CLI for the implemented source subset | Preserve as temporary differential oracle while it remains useful; it is not a native code generator. |

The current executable source subset is deliberately narrow: one zero-argument `sprout main()` function per source file; Genesis 0 integer bindings, expressions and output; and the selected Genesis 1 Boolean, mutable-binding, assignment, branch, range-loop, while/loop, break and continue constructs.

The current source language does **not** provide several facilities needed to implement a non-trivial compiler in RABBIT: multiple function declarations, parameters and return values, modules/imports, user-defined types, strings, general-purpose collections, a general standard library, source-level ownership/resource constructs, source-level effects/capabilities, filesystem APIs, or a complete error/result API. Some ownership, borrow, region, effect and capability behavior exists only in lower-level semantic CFG models, not as complete source-language guarantees.

**Consequence:** the present Genesis 1 subset is insufficient to express RABBITC. This is a language-capability dependency, not a reason to bypass the language with foreign-language compiler modules.

The existing typed semantic graph and CFG contracts are useful design inputs. They are not a complete optimizer IR, executable backend IR, native ABI, or production runtime. The existing fixed-point analyzer is a research prototype; its tests are not a mechanized soundness proof.

## 3. Product goals and non-goals

### 3.1 Goals

1. Compile well-formed RABBIT source according to a versioned language profile.
2. Produce deterministic, inspectable diagnostics with accurate source ranges.
3. Reject invalid programs before execution or code generation.
4. Preserve the semantics of the selected Genesis profile across interpreter and compiled execution.
5. Support a staged path from the temporary Rust bootstrap to a RABBIT-written compiler.
6. Support reproducible builds and independent bootstrap verification.
7. Keep the core compiler offline-capable, CPU-first, and free of mandatory hosted dependencies.
8. Make compiler correctness, resource use, and supported features measurable.
9. Keep target-specific behavior isolated behind explicit backend contracts.

### 3.2 Non-goals for the first RABBITC milestone

- Implementing every proposed RABBIT feature before a minimal compiler can compile useful programs.
- Designing a novel optimizer or claiming superiority over LLVM, GCC, Rust, or other compilers without comparative evidence.
- Requiring AI, natural-language intent execution, cloud compilation, a package registry, or remote build services.
- Implementing a full IDE, debugger, package ecosystem, or distributed build system as a prerequisite for the first compiler.
- Treating the existing Rust evaluator as if it already emits native executables.
- Removing Rust before a trusted replacement bootstrap chain exists.
- Making native machine-code generation the first milestone if a smaller, verifiable execution artifact provides a safer initial path.

## 4. Proposed compiler architecture

The architecture is a sequence of explicit, validated representations. Each phase consumes a defined input, returns a defined output or structured diagnostics, and must not silently repair invalid source or IR.

```text
.rt source files
      |
      v
Source Manager + Explicit Source Discovery
      |
      v
Lexer + Source Map
      |
      v
Parser -> AST + Import Declarations
      |
      v
Module Graph / Import Resolution
      |
      v
Declaration Collection + Name Resolution
      |
      v
Typed Semantic Analysis
      |
      v
HIR (source-oriented, typed)
      |
      v
Typed RABBIT IR (target-independent)
      |
      v
IR / CFG Verification
      |
      v
Semantics-preserving Optimizations
      |
      v
Lowered Execution IR
      |
      +---------------------+
      |                     |
      v                     v
Reference/VM backend     Native backend (later)
      |                     |
      v                     v
Runnable artifact        Object/code artifact
      |                     |
      +----------+----------+
                 |
                 v
         Diagnostics + Build Manifest
```

The spacing in the first diagram label is visual only: source files use the literal `.rt` extension.

### 4.1 Source management and module resolution

These are separate operations even though they share the source manager.

**Source discovery and loading** responsibilities:
- Accept an explicit root source-file list or project manifest; do not infer project membership from arbitrary directory enumeration.
- Read source files through a bounded, capability-controlled input interface.
- Assign stable source-file identities for one compilation and preserve exact byte offsets and line/column mappings.
- Record source hashes and reject unreadable, missing, oversized, or changed-during-read inputs.

**Module graph resolution** runs only after the relevant source units have been lexed and parsed. It consumes parsed module declarations and import nodes; it must not attempt to resolve source-level imports before parsing has exposed them.
- Resolve imports deterministically using an explicit search path and project manifest.
- Detect duplicate module identities, missing modules, disallowed import cycles and path escapes.
- Record the exact dependency graph in the build manifest.

Requirements:
- No implicit network fetches and no arbitrary filesystem access. The compiler receives explicit readable roots and a separately granted output directory.
- Canonicalize and validate paths before opening files; reject traversal outside allowed roots.
- Define case-sensitivity and Unicode normalization behavior for module names and paths before stabilizing the module system.
- Define deterministic diagnostic ordering when parsing or resolving multiple source units fails.

The module system is a language prerequisite; it is not present in the current Genesis 1 source subset. The required phase order is source discovery/loading -> lexing/parsing -> module graph resolution -> declaration collection/name resolution.

### 4.2 Lexer and source mapping

Responsibilities:
- Convert source bytes into tokens with source spans.
- Enforce the selected language profile and lexical rules.
- Preserve comments/trivia only if a future formatter or source transformation requires them.
- Report malformed UTF-8, invalid tokens, and unterminated lexical constructs using structured diagnostics.

Requirements:
- Define whether source text is required to be UTF-8 and how invalid byte sequences are reported.
- Keep byte offsets canonical; derive display and editor coordinates from a tested source map.
- Preserve current UTF-8-byte to UTF-16 LSP mapping behavior.
- Avoid unbounded recursion and unbounded token allocation.
- Enforce configurable source-size and token-count limits with deterministic diagnostics.

### 4.3 Parser and AST

Responsibilities:
- Parse the selected grammar into a source-located AST.
- Separate syntax errors from semantic errors.
- Recover only where recovery is explicitly designed; never generate executable IR from an invalid or ambiguously recovered construct.
- Enforce bounded nesting and report source-located errors instead of overflowing the host stack.

Requirements:
- The AST must represent language constructs, not host-language implementation details.
- Public AST evolution must be versioned before downstream consumers rely on it.
- Parser output must be deterministic for a given source and grammar version.
- Grammar changes require positive, negative, boundary and malformed-input conformance cases.

### 4.4 Declaration collection and name resolution

Responsibilities:
- Build lexical/module scopes.
- Resolve names to stable declaration identities.
- Enforce the language's no-shadowing rule and existing same-scope duplicate-declaration diagnostic behavior.
- Resolve imports and qualified names without depending on filesystem enumeration order.
- Diagnose unresolved and ambiguous names before code generation.

Requirements:
- Binding identity must not be represented solely by its source spelling.
- Declaration order and initialization rules must follow the normative language specification.
- No phase may mutate a resolved declaration into a different identity to make later validation pass.

### 4.5 Typed semantic analysis

Responsibilities:
- Check expression and statement types.
- Check function signatures, generic constraints and conversions when those language features are specified.
- Check control-flow validity and definite initialization.
- Enforce ownership, borrowing, region, effect and capability rules only when their source-level semantics are normative and implemented.
- Produce typed diagnostics with source provenance.

Requirements:
- No implicit numeric conversion unless the language specification explicitly defines it.
- Checked integer arithmetic and the specified division behavior must be preserved.
- Effects describe possible behavior; capabilities grant authority. A type or effect declaration alone must not grant filesystem, network, process, or other authority.
- Unknown or unsupported constructs must be rejected, not treated as dynamically safe.
- The first compiler milestone must not claim memory safety until source-level ownership/resource rules and the runtime boundary are actually enforced.

### 4.6 High-level IR (HIR)

HIR retains source-level constructs after name resolution and type checking. It is intended to make control flow, lexical scopes, binding identities, and diagnostics explicit without prematurely committing to machine-level details.

Requirements:
- Every node has a stable identity within its compilation unit.
- Every node retains source provenance.
- Desugaring must be specified and semantics-preserving.
- HIR verification must reject invalid references, missing declarations and malformed control-flow constructs.
- HIR is an internal compiler contract, not a user-visible serialization format unless separately versioned.

### 4.7 Typed RABBIT IR

The existing [Target-Independent IR contract](TARGET_INDEPENDENT_IR.md) is the starting reference for graph identity, typed values, CFG edges, dominance, predecessor-indexed phi inputs, and source spans. It is not sufficient by itself as a complete backend IR.

The RABBITC IR specification must additionally define:
- Value and type identity, layout abstraction, constants and aggregate construction.
- Function and module boundaries.
- Explicit operations and terminators.
- Control-flow and data-flow dependencies.
- Memory/resource operations and aliasing model.
- Effect and capability requirements.
- Error and cancellation edges where supported.
- Source provenance through transformations.
- Deterministic serialization or canonical hashing if IR artifacts are cached or exchanged.

Invariant: an invalid IR graph is rejected before optimization, interpretation, or backend lowering. Phi values are edge-selected, not eagerly evaluated expressions. All operand/type/dominance/position rules must be checked independently of the backend.

The IR must not encode Rust data layouts, Rust pointers, a specific target ABI, or implicit host evaluation rules.

### 4.8 Verification and optimization

Verification precedes optimization and runs again after transformations.

Initial optimization policy:
- Begin with a small, auditable set of local transformations.
- Preserve source-language observable behavior, including checked overflow, division errors, evaluation order, output order, and specified failure behavior.
- Keep correctness and authority as hard constraints; never trade them for speed.
- Retain a way to disable optimizations for differential debugging.
- Record the optimization level and compiler version in build metadata.

Every optimization requires:
1. A written precondition and postcondition.
2. A semantics-preservation argument.
3. Positive and negative IR tests.
4. Differential tests against an unoptimized execution path where feasible.
5. Adversarial and boundary cases.
6. Benchmarks only when a performance claim is made.

The fixed-point analyzer must not be described as formally sound merely because it converges or passes tests. Any soundness claim requires a separate proof or clearly bounded assurance argument.

### 4.9 Lowering and backend boundary

Lowering converts verified typed IR into a backend-oriented representation. It must not change source semantics or grant new authority.

Backend choices are intentionally unresolved:
- A small RABBIT-owned bytecode/VM path may provide the simplest initial executable target, but it creates a runtime and bytecode-format maintenance obligation.
- Native code generation may provide direct executables, but requires target-specific instruction selection, object format, calling convention, ABI, relocation, linker and platform support.
- A third-party backend may be evaluated as a replaceable tool boundary, but it must not define RABBIT semantics or introduce a permanent requirement for a foreign-language implementation of compiler phases.

Before choosing a backend, conduct a documented comparison using correctness, portability, implementation complexity, artifact size, compile time, runtime performance, offline availability, licensing, and long-term maintenance. Do not select LLVM, a custom native backend, or a VM by assumption in this document.

The first supported implementation target is Linux x86-64. The staged target policy and target-specific acceptance requirements are recorded in Section 13.

### 4.10 Diagnostics and build manifest

Diagnostics:
- Have stable machine-readable phase and code identifiers.
- Include primary and optional secondary source spans.
- Distinguish lexical, parse, resolution, type, semantic, IR, backend, I/O and internal compiler failures.
- Never expose secrets or arbitrary host paths beyond the configured diagnostic policy.
- Do not use panic/crash as ordinary invalid-source reporting.

Build manifest:
- Records compiler identity/version, language profile, target, optimization level, source hashes, imported module hashes, relevant flags and backend/toolchain versions.
- Does not record secret values.
- Supports reproducibility checks and provenance inspection.
- Uses a stable format only after the format is specified and versioned.

## 5. RABBIT language capability requirements

The compiler source must be expressible in RABBIT. This section defines requirements for a compiler-host profile; it does not add these features to Genesis 1 or authorize their implementation before Genesis 1 acceptance.

Priority meanings:
- **P0 — compiler-host blocker:** required before a meaningful RABBITC implementation can be expressed and tested.
- **P1 — first usable compiler:** required for a maintainable compiler that handles real multi-file programs and reports failures robustly.
- **P2 — later compiler quality:** improves scale, usability or performance; not required for the first working compiler.

| Capability | Priority | Required language contract |
|---|---:|---|
| Multiple functions | P0 | Function declarations, calls, parameters, return types, return statements, recursion policy and call evaluation order. |
| Module/import system | P0 | Module identity, visibility, import syntax, deterministic resolution, cycles and duplicate definitions. |
| Strings and bytes | P0 | UTF-8 text, byte sequences, indexing/iteration rules, equality, slicing and safe conversion boundaries. |
| Dynamic collections | P0 | At least bounded/dynamic arrays or vectors, indexing, iteration, capacity/length, mutation/aliasing rules and specified allocation-failure behavior. |
| Records and tagged unions | P0 | Struct/record and enum/sum types sufficient to represent tokens, AST nodes, types, diagnostics and IR instructions. |
| Memory, allocation and indirection | P0 | A normative memory model sufficient for recursive AST/type/IR structures: allocation/deallocation, mutation and aliasing, lifetime validity, recursion, out-of-memory behavior, and deterministic resource cleanup. The first compiler may use arenas plus checked handles, but only if handle validity and arena lifetime are specified and enforced. |
| Error values | P0 | A specified Result/Option-like model, propagation and error construction; compiler errors must not rely on panics. |
| File input | P0 | Capability-gated, bounded source-file reading with deterministic I/O errors. |
| File output | P0 | Capability-gated artifact writing, temporary-file/atomic-replacement semantics and output-path restrictions. |
| Standard output/error | P0 | Explicit process I/O interface for CLI output and diagnostics. |
| Integer/size types | P0 | Explicit-width integers, checked arithmetic, pointer-sized or target-independent size model, and overflow behavior. |
| Pattern matching | P1 | Exhaustive matching for enums/sums, with defined behavior for partial matching if supported. |
| Iterators/loops over collections | P1 | Defined iteration semantics and mutation restrictions. |
| Generic functions/types | P1 | Parametric semantics, coherent constraint resolution and deterministic diagnostics. |
| Testing support | P1 | A way to define compiler tests and assert results/diagnostics without host-language test code in the permanent toolchain. |
| Process arguments/exit status | P1 | A small explicit CLI API; no ambient process creation or shell execution. |
| Deterministic maps/sets | P1 | Stable key equality/hash semantics and deterministic iteration where output order is observable. |
| Formatting support | P2 | Formatter APIs or a formatter written in RABBIT; formatting must not change program meaning. |
| Incremental compilation/cache | P2 | Content-addressed invalidation, cache corruption handling and deterministic fallback to full compilation. |
| Parallel compilation | P2 | Only after deterministic dependency resolution and safe concurrency semantics exist. |

### 5.1 Language requirements that must not be guessed

Before implementation, separate proposals from normative decisions for:
- Function syntax and return semantics.
- Module naming, file-to-module mapping, visibility and import cycles.
- String/byte representation and Unicode behavior.
- Collection and allocation semantics.
- Recursive data types and memory representation.
- Ownership, borrowing, mutation and resource cleanup.
- Generic constraints and coherence.
- Error propagation and cleanup on failure.
- File-system capabilities and process I/O.
- Integer widths, target-independent sizes and conversions.
- Standard-library versioning and compatibility.

The compiler-host profile must be a named, versioned RABBIT language profile with conformance tests. It must not silently become a collection of compiler-only language privileges. Any bootstrap-only intrinsic must be documented, minimized, and have a removal plan.

### 5.2 Minimum viable compiler-host profile

The first compiler-host profile should be the smallest subset that can express:
- A multi-module compiler executable.
- A lexer and parser with bounded input.
- AST, type and IR data structures.
- Name resolution and semantic validation.
- Structured diagnostics.
- Reading source files and writing output artifacts.
- A test runner or deterministic compiler test harness.

It does not initially require concurrency, intent computation, network access, package registry access, a GUI, or a large standard library.

## 6. Bootstrap architecture and trust model

### 6.1 Critical bootstrap gap and seed compiler

The current Rust implementation is a reference parser/semantic pipeline/evaluator for a narrow source subset. It has no general code generator and cannot compile the proposed compiler-host profile. It therefore cannot currently compile `rabbitc.rt` into a runnable compiler artifact.

The first usable bootstrap must be a **temporary seed compiler**. Under the existing independence charter, this seed may extend the Rust bootstrap with the minimum front end, semantic checks and backend needed for the selected compiler-host profile. This temporary seed is not RABBITC, must be kept small and auditable, and must be disposable. Its Rust implementation must not be treated as the permanent home of any RABBITC compiler phase.

Before B1 begins, a reviewed bootstrap decision record must specify:
- the exact compiler-host language profile and the subset the seed supports;
- which temporary Rust components are added or changed, and which existing components are reused;
- the artifact produced (for example, versioned RABBIT bytecode or a target-native executable/object);
- the runtime/loader that executes that artifact at each stage;
- the target platform, linker/assembler boundary if any, and required tool versions;
- how the seed is built, pinned, tested, inspected and independently verified;
- which temporary components are deleted or made optional at each retirement milestone.

The seed must compile the same normative RABBIT profile exposed to ordinary programs. No undocumented compiler-only syntax, intrinsic or semantic privilege is permitted. If a temporary bootstrap intrinsic is unavoidable, it must be individually specified, tested, clearly marked temporary, and have an explicit removal milestone. The default policy is no compiler-only language extensions.

A RABBIT interpreter that merely executes RABBITC source is useful for experiments but does not produce a standalone compiler artifact. If RABBITC is emitted as bytecode and that bytecode runs on a temporary Rust VM, compiler-source self-rebuild may be demonstrated, but the compiler toolchain still has a Rust runtime dependency. That state must not be called Rust-independent.

### 6.2 Bootstrap stages

| Stage | Description | Exit evidence |
|---|---|---|
| B0 — Reference baseline | Preserve the existing Rust parser/semantic checker/evaluator as an executable behavioral reference for its supported profile. | Exact source revision, toolchain, conformance results and limitations recorded. |
| B1 — Temporary seed compiler | Extend/build the disposable Rust seed to compile the selected compiler-host profile and emit the artifact chosen by the bootstrap decision record. | A versioned RABBIT test corpus compiles; the artifact runs through its explicitly identified temporary or native runtime; exact source/toolchain/artifact provenance is recorded. |
| B2 — RABBITC first build | Use B1 to compile the RABBIT-written compiler sources. | The compiler implementation source is `.rt`; the produced compiler artifact compiles ordinary supported `.rt` programs and passes the shared conformance suite. Its execution runtime is explicitly recorded. |
| B3 — Compiler-source self-rebuild | Use the B2 RABBITC artifact to compile the same RABBITC source tree. | B2 and B3 artifacts are identical or match a documented reproducible normalization rule; tests pass. This proves compiler-source self-rebuild only, not Rust-free execution if the artifact still requires a Rust VM/runtime. |
| B4 — Bootstrap comparison | Rebuild through an independent stage/path and compare compiler behavior and artifacts. | Trust assumptions, artifact hashes, differential results and residual bootstrap risks are published. |
| B5 — Bootstrap retirement | Remove Rust from required compiler build and execution paths. | Clean environment without Rust builds and runs the supported RABBITC toolchain and passes the full conformance suite. |

Do not claim compiler-source self-rebuild at B2 merely because compiler source is written in RABBIT. B3 demonstrates a RABBITC artifact rebuilding its own source, but the term **full toolchain self-hosting/independence** is reserved for the later gate where the compiler artifact, runtime, standard library, package manager and required developer tools build and execute without Rust. A B3 compiler running on a temporary Rust VM remains Rust-dependent.

### 6.3 Trust and reproducibility

- Pin and record bootstrap source revisions, compiler versions, build flags, target assumptions and dependency hashes.
- Keep bootstrap artifacts and their provenance inspectable.
- Use clean, offline builds for the core path.
- Compare outputs byte-for-byte where deterministic; otherwise specify a stable normalization that excludes only genuinely nondeterministic metadata.
- Run the same versioned conformance suite at every bootstrap stage.
- Test corrupted, truncated and mismatched artifacts.
- Do not treat reproducibility as proof against a compromised initial bootstrap; document the initial trust root and independent verification strategy.
- Keep the bootstrap compiler small and auditable; do not expand it into a permanent parallel compiler.

## 7. Runtime, operating-system and target boundary

A compiler and its generated programs need a defined contract with the host environment.

The design must distinguish:
- Compiler process APIs: arguments, environment allowlist, input/output streams and exit codes.
- Compiler filesystem authority: explicitly granted source roots and output destinations.
- Program runtime APIs: allocation, arithmetic, standard I/O and other language-defined operations.
- Native platform boundary: ABI, system calls, executable format, loader, linker and platform-specific services.

The filesystem host contract must define root containment and path canonicalization, symlink/junction handling, case sensitivity, race behavior, and the guarantees available when creating temporary outputs and replacing final artifacts. “Atomic replacement” is not assumed to be identical across filesystems or operating systems. The selected host target must document the strongest supported guarantee and the failure behavior when that guarantee is unavailable. Failed compilation must not leave a partial artifact advertised as successful.

The deterministic core must not require network access. Optional package downloads, remote caches, model services and cloud execution must remain opt-in adapters and must not be needed for ordinary compilation.

Runtime resource management must not depend on garbage-collector timing for external resource release. Resource ownership and deterministic cleanup need normative source semantics and runtime enforcement before compiler-generated programs may claim those guarantees.

### 7.1 Filesystem host contract and acceptance

Before file APIs are stabilized, the host boundary must specify:
- How an authorized root is represented and canonicalized, including Windows drive paths, UNC paths, POSIX paths and platform-specific separators on declared targets.
- Whether symlinks, Windows junctions and other reparse points are followed, rejected, or resolved under a race-resistant policy.
- Case sensitivity and Unicode normalization behavior for path identity.
- How the implementation prevents path traversal and time-of-check/time-of-use escapes when opening source files and creating outputs.
- How temporary outputs are created in the destination filesystem, how final replacement is attempted, and what atomicity/durability guarantee is actually provided by the selected platform/filesystem.
- What happens when atomic replacement is unavailable, a file is locked, permissions change, disk space is exhausted, or the process is interrupted.
- Whether an existing successful artifact is preserved after any failed compile or failed replacement.

Required conformance tests include traversal attempts, symlink/junction escapes, case-colliding paths on supported filesystems, concurrent path substitution where testable, interrupted writes, locked destinations, out-of-space simulation where available, and replacement failure. The compiler must never report success for a partial artifact. Platform-specific guarantees must be documented rather than generalized across all filesystems.

## 8. Security and robustness requirements

The compiler processes potentially hostile source files and must treat source input as untrusted.

Required protections:
- Bounded source size, token count, nesting depth, AST/IR node count, compile time and memory use, with configurable limits and deterministic failure diagnostics.
- No stack overflow from deeply nested source or malformed input.
- No path traversal or writes outside explicitly granted output roots.
- No shell command construction from source-controlled strings.
- No implicit network access.
- No deserialization of untrusted compiler artifacts without validation and size limits.
- Validate every IR invariant before optimization and code generation.
- Use atomic output replacement or an equivalent safe write strategy so failed compilation does not leave a partial executable presented as successful.
- Preserve prior successful output only according to a documented output policy; do not silently overwrite a valid artifact with a truncated one.
- Keep compiler crashes, resource exhaustion, invalid source, I/O errors and internal invariant failures distinguishable.
- Fuzz lexer, parser, module resolver, IR verifier and artifact reader independently when those components exist.

The current bounded parser tests and malformed-input smoke tests are useful regression evidence; they are not systematic coverage-guided fuzzing.

## 9. Testing and verification strategy

Every phase must have unit tests and phase-boundary tests. The project-wide conformance suite remains the behavioral authority.

### 9.1 Required test layers

1. **Lexical:** valid tokens, invalid bytes, comments, Unicode, EOF and numeric boundaries.
2. **Parsing:** valid grammar, malformed syntax, nesting limits, source spans and recovery behavior.
3. **Resolution:** duplicate declarations, prohibited shadowing, missing/ambiguous imports, cycles and deterministic module order.
4. **Typing/semantics:** accepted and rejected programs, type boundaries, control-flow joins, ownership/effect/capability cases as implemented.
5. **IR verification:** malformed IDs, dangling edges, invalid phi inputs, dominance failures, type mismatches, invalid positions and source provenance.
6. **Optimization:** transformation preconditions, adversarial graphs, differential execution and optimization-disabled comparison.
7. **Backend:** instruction/bytecode selection, overflow, division by zero, control flow, I/O boundaries and artifact validation.
8. **End-to-end:** compile and run representative `.rt` programs on each declared target.
9. **Bootstrap:** B1/B2/B3 rebuilds, artifact comparisons, clean offline builds and conformance at every stage.
10. **Robustness:** fuzzing, resource-limit tests, corrupted artifacts and filesystem boundary tests.

### 9.2 Differential testing

While the temporary reference implementation remains available:
- Run equivalent source fixtures through the reference and RABBITC implementations.
- Compare acceptance/rejection, diagnostic phase/code, source spans where contracts match, and observable execution results.
- Classify intentional differences only through an approved specification revision and conformance update.
- Never weaken the normative rules merely to make the implementations agree.

Differential agreement is evidence, not proof of correctness.

### 9.3 Performance claims

No performance claim is accepted without:
- A documented workload corpus.
- Reproducible hardware/software environment.
- Warm/cold compile-time and runtime measurements as applicable.
- Peak memory and artifact-size measurements.
- Multiple runs and variance reporting.
- Correctness/conformance confirmation for every measured build.

Correctness and safety are hard constraints, not benchmark trade-offs.

## 10. Proposed repository organization

The exact layout is subject to review. This is a logical organization proposal, not a request to create these directories now.

```text
compiler/
  src/
    driver.rt
    source/
    lexer/
    parser/
    ast/
    modules/
    resolve/
    types/
    semantics/
    hir/
    ir/
    verify/
    optimize/
    lower/
    backend/
    diagnostics/
    manifest/
  tests/
    lexer/
    parser/
    resolve/
    semantics/
    ir/
    optimize/
    backend/
    end_to_end/
  bootstrap/
    README.md
    manifests/
spec/
  RABBITC_ARCHITECTURE_AND_REQUIREMENTS.md
  RABBITC_IR.md                 # only when the IR contract is ready to split/version
  RABBITC_BOOTSTRAP.md          # only if bootstrap policy needs a dedicated normative record
```

All compiler implementation files use `.rt`. Build scripts, CI configuration and platform integration may use the repository's existing declarative formats or explicitly documented host tooling, but they must not contain alternate implementations of compiler phases. No code is created by this architecture proposal.

## 11. Work breakdown after the implementation gate

This work breakdown is conditional on Genesis 1 acceptance. It is not an authorization to start any item now.

| Work package | Depends on | Deliverables | Definition of done |
|---|---|---|---|
| W0 — Language capability specification | Genesis 1 accepted; this architecture reviewed | Versioned compiler-host language profile and conformance plan | All P0 language contracts resolved and independently reviewable. |
| W1 — Bootstrap decision | W0 | Bootstrap route, threat model, toolchain and artifact policy | A reproducible minimal path is demonstrated without permanent foreign-language compiler modules. |
| W2 — Core library prerequisites | W0 | Strings/bytes, collections, errors, file APIs and test support as specified | Conformance suite passes; APIs are sufficient to express compiler data structures and I/O. |
| W3 — RABBITC front end | W1, W2 | Lexer, parser, AST, source map, module resolver and diagnostics in `.rt` | Compiles its own front-end tests and matches the reference behavior for the supported profile. |
| W4 — Semantic pipeline and IR | W3 | Name resolution, type checking, HIR, typed IR and verifier | Valid/invalid program corpus behaves according to the normative profile. |
| W5 — Initial backend | W4 and backend decision record | First executable backend and runtime contract | End-to-end programs compile and run with checked semantics on the first declared target. |
| W6 — Optimization | W5 | Small verified optimization passes | Each pass has proof obligations, adversarial tests and differential results. |
| W7 — RABBITC self-rebuild | W5 | B2/B3 compiler artifacts and bootstrap manifest | RABBITC compiles its own source and the rebuild is reproducible. |
| W8 — Toolchain independence | W7 plus runtime/tooling work | Rust-free required build/run path | Clean offline environment without Rust builds, tests and runs the supported toolchain. |

Each work package requires a separate implementation plan, branch and review. No work package may bypass the Genesis 1 gate.

## 12. Acceptance criteria for this architecture

This document is ready for architecture review only when reviewers can answer “yes” to all applicable items:

- [ ] The RABBIT-only implementation boundary is unambiguous.
- [ ] Temporary bootstrap responsibilities and retirement conditions are explicit.
- [ ] The current Rust evaluator is not misrepresented as a native compiler.
- [ ] The minimum compiler-host language requirements are explicit and prioritized.
- [ ] Every missing P0 capability has a planned normative specification and conformance gate.
- [ ] Compiler phases, representations and validation boundaries are defined.
- [ ] The existing typed IR contract is reused without claiming it is a complete backend IR.
- [ ] Backend selection is deferred until evidence-based comparison.
- [ ] Security, resource limits, offline operation and deterministic behavior are covered.
- [ ] Testing includes differential, adversarial, fuzzing and bootstrap verification.
- [ ] No Genesis 2 or Genesis 1 acceptance decision is implied.
- [ ] Repository layout and work breakdown are clearly proposals rather than implemented structure.

Architecture approval is not language-feature approval. The P0 compiler-host profile must still be specified, reviewed and added to the normative language/conformance system before implementation.

## 13. Open decisions requiring explicit resolution

1. **Bootstrap backend:** what exact temporary seed compiler changes are required to support the selected compiler-host profile and produce the first runnable artifact?
2. **First execution target:** RABBIT-owned bytecode/VM first, or native executable generation first? The decision must also state which runtime executes compiler artifacts before and after Rust retirement.
3. **Initial host target — RESOLVED:** Linux x86-64 is the first implementation target.
4. **Module system:** what is the normative module identity, import syntax, visibility and cycle policy?
5. **Memory model:** compare arena allocation with checked handles, ownership-based references, reference counting and tracing collection. Select a model by specifying aliasing/mutation, lifetime validity, recursive structures, allocation failure, cleanup and resource behavior; add positive, negative, boundary and adversarial conformance tests before the compiler-host profile is approved.
6. **Standard library and filesystem boundary:** which file, process, collection, text and error APIs are core, which require explicit capabilities, and what exact path-containment and artifact-replacement guarantees does each supported host provide?
7. **Compiler-host profile:** should the compiler be allowed a narrowly defined bootstrap profile, or must it use only the same general-purpose language profile available to ordinary users?
8. **Artifact format:** what is the initial executable/object format, and how is it versioned and validated?



9. **Multi-platform target policy — APPROVED 2026-12-31:** The project owner approved multi-target architecture from day one, with staged backend delivery:
   - **P0:** Linux x86-64 — first implementation target.
   - **P1:** Windows x86-64, Linux ARM64, and macOS ARM64.
   - **P2:** macOS x86-64 and Windows ARM64.
   - **P3:** additional operating systems and architectures as separately prioritized.
   
   The compiler frontend, language semantics, and target-independent IR must not assume a single operating system, architecture, pointer width, object format, or ABI. Target-specific behavior belongs behind explicit target/backend contracts. Each declared target requires documented ABI and data-layout rules, object/executable format support, linker/toolchain integration, runtime/OS boundary behavior, and target-specific conformance plus end-to-end tests. A target is not supported merely because the frontend can parse its source.

No answer is silently assumed by this document. Each unresolved decision needs a rationale, alternatives, compatibility impact and acceptance tests.

## 14. Current status

- Architecture: proposed in this document; staged multi-platform target policy approved by the project owner on 2026-12-31; remaining bootstrap/backend decisions are open.
- Compiler-host language profile: requirements identified; normative syntax and semantics not yet specified.
- RABBITC source implementation: not started.
- Native backend: not implemented.
- RABBIT-owned production runtime and standard library: not implemented.
- Self-hosting: not achieved.
- Rust retirement: not achieved.
- Genesis 1: accepted by explicit project-owner decision on 2026-12-31; outstanding assurance items remain recorded separately and do not reverse that owner decision.
- Genesis 2 implementation: blocked.
- Merge/deployment: not authorized.

**The next permitted step is review and revision of this architecture document. Compiler implementation remains gated.**
