# Genesis 1 Executable Language Expansion Plan

**Status:** engineering proposal; no Genesis 1 syntax or semantics are frozen by this document.  
**Compatibility baseline:** Genesis 0 as implemented by the reference parser, typed graph, semantic checker, evaluator, and `tests/conformance/genesis-0.json`.

## 1. Purpose and constraints

Genesis 0 is intentionally too small to implement a compiler. Genesis 1 must add the minimum expressive and runtime foundations needed to build substantial programs, while preserving the existing Genesis 0 profile.

This document is a staged implementation contract, not a claim that the listed features exist.

Hard constraints:

- Genesis 0 source accepted today must retain its parse, type-check, evaluation, output, and diagnostic behavior unless a separately versioned correction is approved.
- New syntax and semantics must be versioned. A parser must not silently reinterpret existing source.
- The language specification, not Rust implementation behavior, defines RABBIT.
- Rust remains temporary bootstrap infrastructure. No new Rust-specific behavior may become a source-language guarantee or a permanent user dependency.
- Safe source programs must not gain ambient filesystem, network, process, or model authority.
- Native machine code, OS calls, linkers, and hardware ABIs remain explicit target/runtime boundaries.
- Each milestone must be independently testable and must not be described as complete before its acceptance tests pass.

## 2. Compatibility model

Use an explicit language-profile identifier in conformance fixtures and compiler configuration.

- `genesis-0`: the existing grammar and semantics. Preserve its current fixture unchanged except for separately reviewed corrections.
- `genesis-1`: the additive language profile introduced by subsequent implementation PRs.
- A missing profile must not silently select a future profile. The CLI/default policy must be documented before Genesis 1 source is accepted.
- A source file's profile must be selected deterministically (for example, by an explicit compiler option or a version declaration); the exact mechanism is an open design decision.
- Every new feature requires positive cases, negative cases, boundary cases, and stable structured diagnostic codes.
- Cross-profile tests must prove that Genesis 0 inputs retain their Genesis 0 behavior.

The first implementation PR that changes executable syntax must define the profile-selection mechanism and test it. This planning PR intentionally does not choose syntax.

## 3. Required language capabilities

The following capabilities are prerequisites for a useful self-hosted compiler. They are ordered by dependency, not by visual prominence.

| Capability | Minimum executable contract | Depends on | Acceptance evidence |
|---|---|---|---|
| Function model | Multiple functions, parameters, return values, calls, recursion policy | typed IR, call semantics | direct, nested, recursive and invalid-call tests |
| Control flow | Boolean conditions, conditional branches, loops, break/continue or an explicitly smaller equivalent | CFG lowering, dominance, phi execution | branch/loop conformance and CFG differential tests |
| Data types | Bool, records/tuples, tagged unions or enums, exhaustive matching | type checker, layout-independent type model | type/layout-independent semantic tests |
| Error handling | Result/Option-like typed values and propagation rules | algebraic types, control flow | success/failure and propagation tests |
| Text and bytes | UTF-8 text contract, byte buffers, deterministic conversions and indexing rules | runtime allocation, bounds checks | malformed UTF-8, bounds, empty and large-input tests |
| Collections | At least a growable sequence and map with defined ownership and iteration behavior | generic/type model, allocator/runtime | mutation, aliasing, iteration and exhaustion tests |
| Modules | Module identity, imports, visibility, cycles, deterministic resolution | function/type namespaces, build model | multi-module compile and resolution tests |
| Core I/O boundary | Explicit standard input/output and file operations behind capabilities | runtime host interface, effect model | denied-capability and host-failure tests |

A feature is not accepted merely because its syntax parses. It must have typed semantics, a compiler representation, evaluator/runtime behavior, diagnostics, conformance fixtures, and documentation.

## 4. Recommended implementation slices

### Slice A — Versioned language and IR boundary

- Introduce explicit language-profile selection without changing Genesis 0 defaults.
- Define a target-independent typed IR contract separate from Rust data structures.
- Separate source-oriented representation from control-flow/value representation.
- Give every value, block, function, type, and source location a stable identity within a compilation unit.
- Specify validation invariants before adding source control flow.

**Exit gate:** Genesis 0 compiles through the documented pipeline; the IR can represent multiple functions, typed parameters/results, branches, loops, and merge values even if some constructs are not yet source-expressible. IR validation rejects malformed identities, edges, types, and operands.

### Slice B — Correct control-flow and SSA foundation

- Implement reachability and predecessor/successor validation.
- Implement dominator computation and dominance-frontier calculation (or a demonstrably equivalent algorithm).
- Construct phi nodes at required merge points, including loop headers.
- Validate ordinary uses against dominance and phi inputs against their corresponding incoming edges.
- Define and implement phi selection during execution; a phi is selected by the actual predecessor edge, never by arbitrary evaluation order.
- Handle unreachable blocks and malformed cycles deterministically.

**Exit gate:** generated CFG tests cover diamonds, nested branches, irreducible or rejected control flow, loops, loop-carried values, unreachable blocks, and adversarial malformed graphs. Evaluator results agree with a simple reference execution model.

### Slice C — Function and data model

- Add multiple functions, parameters, returns, and function calls.
- Define evaluation order, argument evaluation, recursion/stack behavior, and call failure semantics.
- Add Bool and a small algebraic data model (records/tuples and tagged unions).
- Specify equality, copying, identity, ownership, and representation boundaries separately; do not infer them from Rust types.
- Add Result/Option-style error values before broad I/O APIs.

**Exit gate:** functions and data types are executable in the reference evaluator and represented in typed IR; recursive/cyclic calls, invalid types, and invalid pattern matches have defined outcomes.

### Slice D — Structured control flow and scopes

- Add conditionals and loops only after CFG/SSA correctness is established.
- Define condition typing, branch evaluation, loop back-edge behavior, break/continue, and return from nested scopes.
- Connect lexical scope entry/exit to source blocks and CFG edges.
- Ensure loop-local declarations receive distinct dynamic activations while static identities remain valid for analysis.
- Reject resource abandonment until deterministic cleanup is executable.

**Exit gate:** source-level branches and loops compile to CFG and execute correctly; path-sensitive ownership, borrow, region, and scope checks pass generated and adversarial tests.

### Slice E — Runtime and standard-library minimum

- Define a target-independent runtime contract for allocation, text/bytes, collections, I/O, process termination, and structured errors.
- Keep the runtime host interface narrow and explicit. Every external operation checks capability authority at the runtime boundary.
- Specify allocation failure, bounds failure, invalid encoding, I/O failure, and resource exhaustion.
- Add deterministic cleanup only with an executable cleanup stack and exactly-once release tests.
- Keep concurrency, native FFI, and model invocation outside the minimum self-hosting prerequisite until their separate semantics are ready.

**Exit gate:** representative programs use text, byte buffers, collections, Result/Option, and permitted I/O without relying on Rust runtime behavior. Denied authority and host failures are covered.

### Slice F — Modules and compiler-sized programs

- Add module declarations/imports, visibility, deterministic name resolution, and cycle policy.
- Add a build-unit/module graph and stable diagnostics for unresolved, duplicate, or cyclic imports.
- Implement the compiler's own data structures and algorithms in RABBIT once the preceding slices provide sufficient expressiveness.
- Compile the RABBIT compiler with the temporary bootstrap and compare its results against the reference implementation.

**Exit gate:** a nontrivial multi-module RABBIT program can compile, run, and test; the compiler implementation itself can be expressed in RABBIT without embedding a second language as a user requirement.

## 5. Target-independent IR contract

The IR must not encode a host compiler's object model as RABBIT semantics.

Minimum layers:

1. **Parsed AST:** source constructs and exact source spans.
2. **Typed HIR:** resolved names, types, function signatures, effects, and source-level control constructs.
3. **Control-flow/value IR:** explicit basic blocks, terminators, typed values, calls, memory/resource operations, and merge values.
4. **Target lowering boundary:** target-specific layout, calling convention, instruction selection, and runtime ABI.

Required invariants:

- Every ID is unique within its declared compilation unit and references a valid object.
- Every block terminator has valid successors; the entry block is unique.
- Every ordinary value use is dominated by its definition.
- Every phi has exactly one valid incoming value for each reachable predecessor (with a documented policy for unreachable predecessors).
- Every phi incoming value is available on its incoming edge.
- Types agree at all operands, call boundaries, and merge points.
- Source spans survive parsing and lowering sufficiently for stable diagnostics.
- Effects and capabilities remain explicit through lowering; optimization cannot add authority.
- Checked integer behavior and observable evaluation order are preserved by transformations.
- The evaluator and every backend consume the same validated semantic IR contract.

A native backend is not part of the first IR milestone. The first consumer remains the reference evaluator, followed by an interpreter/runtime backend and only then native code generation.

## 6. Runtime boundary and language independence

The runtime is not synonymous with the Rust implementation.

- Runtime semantics must be specified independently.
- The initial host may use Rust temporarily, but RABBIT programs and users must not need Rust installed.
- Runtime interfaces must be narrow, versioned, and testable with a fake host.
- Memory allocation, text/bytes, collections, resource identity, cleanup, and capability checks must have language-level contracts.
- Operating-system and hardware interactions may use small target-specific shims. These are explicit implementation boundaries, not permanent source-language dependencies.
- A RABBIT-written standard library may call documented runtime intrinsics; it must not silently inherit host-language semantics.

## 7. Self-hosting readiness gates

Self-hosting work must not start just because the parser has become larger.

| Gate | Required evidence |
|---|---|
| Expressiveness | RABBIT can express compiler data structures, algorithms, diagnostics, module loading, and file processing |
| Semantic stability | versioned conformance suite covers every feature used by the compiler |
| Runtime sufficiency | required collections, text/bytes, allocation, errors, and file I/O work without Rust runtime dependencies |
| IR completeness | compiler can represent and execute its own control flow and data transformations |
| Bootstrap reproducibility | fixed source revision and toolchain inputs produce repeatable compiler artifacts |
| Differential agreement | bootstrap compiler and RABBIT-written compiler agree on conformance and compiler test corpus |
| Bootstrap retirement | a RABBIT-to-RABBIT rebuild passes without invoking Rust in the required build or execution path |

Passing one gate does not imply later gates are complete. A RABBIT-written front end alone is not a self-hosted toolchain.

## 8. Verification strategy

Each implementation slice must include:

- Genesis 0 regression run.
- Positive and negative language conformance tests.
- Boundary tests for overflow, empty values, invalid indices, malformed inputs, and resource exhaustion as applicable.
- Generated/property-based tests for CFG, SSA, type, ownership, and runtime invariants.
- Differential tests between the reference evaluator and any new execution path.
- Deterministic test seeds and minimized regression cases for generated failures.
- A clear distinction between normative language rules, implementation tests, and research hypotheses.

For SSA and dataflow, finite-domain algebraic laws and selected examples are not a proof of transfer soundness. Define a concrete-state relation, prove or mechanize each transfer's preservation obligation, and use generated tests as additional evidence rather than a substitute.

## 9. Explicit non-goals for this plan

- No source syntax is frozen here.
- No claim that Genesis 1 features, a complete IR, a runtime, standard library, native backend, or self-hosted compiler currently exist.
- No immediate removal of Rust before an equivalent RABBIT implementation exists and passes the same conformance suite.
- No broad rewrite of the current Genesis pipeline.
- No native code generation before IR and runtime contracts are stable.
- No weakening of strict safety to accelerate feature demonstrations.

## 10. Immediate next implementation target

The first implementation PR after this plan should establish the version-selection mechanism and the target-independent IR invariants while keeping the Genesis 0 parser/evaluator path unchanged. The next PR should add full CFG dominance and correct phi execution before introducing source-level branches or loops. This order avoids adding syntax that the compiler cannot represent or execute soundly.
