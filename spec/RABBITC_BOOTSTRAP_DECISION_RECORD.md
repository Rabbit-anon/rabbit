# RABBITC Bootstrap Decision Record

**Status:** Partially approved by project owner; D1–D9 approved. The nine prerequisite technical gates remain individually unapproved until their specifications are reviewed and explicitly accepted; no implementation authorized.. No implementation authorized.  
**Record:** RBDR-0001  
**Date:** 2026-12-31  
**Depends on:** RABBITC Architecture and Language Requirements.

## 1. Decision summary

The project owner formally approved **D1 — native-first compilation**, **D2 — first native target**, **D3 — assembly-first backend**, **D4 — ELF64 artifact format**, **D5 — System V AMD64 ABI**, **D6 — temporary Rust seed compiler**, **D7 — RABBIT-owned runtime boundary**, and **D8 — manifested reproducible bootstrap and provenance** on 2026-12-31. RABBITC will prioritize native executable generation and will not require a permanent RABBIT-specific bytecode VM as part of its compiler/runtime architecture. Temporary target-independent compiler IR remains permitted. An optional VM may be developed later only if it provides independent value; it must not become a required execution dependency. These approvals cover D1–D9 only. D9 is a sequencing rule; it does not approve any of the prerequisite technical designs or resolve outstanding subdecisions.

Approved first target; remaining artifact-chain details are proposals:

- **Approved target (D2):** `x86_64-unknown-linux-gnu` (Linux x86-64 GNU userspace).
- **Approved artifact format (D4):** ELF64 relocatable object files (`.o`) and ELF64 native executables.
- **Approved ABI (D5):** System V AMD64 calling convention for Linux x86-64, including argument/return conventions, register preservation, stack alignment and interoperability rules.
- **Approved backend route (D3):** RABBITC emits documented target-specific assembly; a pinned assembler produces native object files; a pinned linker produces native executables. A direct ELF object writer may be considered later, after relocation handling and object validation are sufficiently tested.
- **Approved runtime boundary (D7):** a small, separately versioned RABBIT-owned runtime with a narrow, documented Linux/platform boundary. Small assembly shims are permitted where unavoidable. The libc-versus-direct-syscall choice remains open and requires separate technical evaluation.
- **Approved seed policy (D6):** a disposable Rust seed compiler may be used solely to bootstrap RABBITC. It is not RABBITC and must not become the permanent home of compiler phases; it may compile only the approved RABBIT compiler-host language profile, must use no undocumented compiler-only language features, and must have an explicit retirement plan.
- Permanent compiler source: RABBIT .rt files only. No undocumented compiler-only syntax, intrinsic or semantic privilege.

Assembly emission is an intentional first step: it avoids requiring a complete ELF object writer before the first native executable can be produced. A direct ELF writer may replace the assembler only after object-format, relocation and validation tests exist. The assembler and linker are external platform tools, not alternate implementations of compiler phases.

## 2. Goals and non-goals

### Goals

1. Produce a native Linux x86-64 executable from the approved compiler-host language profile.
2. Keep RABBIT semantics independent of Rust, assembly syntax, ELF and host ABI.
3. Make the seed temporary, minimal, auditable, reproducible and disposable.
4. Identify the artifact and runtime at every bootstrap stage.
5. Establish a verifiable route from Rust-seeded compilation to a RABBITC-produced compiler that rebuilds itself.
6. Keep target-specific code generation behind backend contracts for later approved platforms.
7. Record every external tool, runtime component, target assumption and trust boundary.

### Non-goals

- Supporting every target in the first backend.
- Introducing a permanent RABBIT bytecode VM merely to avoid native code generation.
- Writing a complete linker in the first milestone.
- Claiming full toolchain independence merely because compiler source is written in RABBIT.
- Claiming formal correctness from reproducibility or differential testing alone.
- Starting implementation before prerequisite language/runtime/backend specifications are approved.

## 3. Bootstrap stages and artifact ownership

| Stage | Producer | Output | Execution environment | Exit evidence |
|---|---|---|---|---|
| B0 — Reference baseline | Existing Rust workspace | Reference parser, semantic graph and evaluator | Rust toolchain | Exact source/toolchain identity, conformance results and limitations |
| B1 — Temporary seed | Disposable Rust seed compiler | Native assembly/object inputs and linked RABBITC executable | Linux loader plus declared RABBIT runtime and OS boundary | Seed compiles the approved host profile; artifact provenance and corpus results recorded |
| B2 — First RABBITC build | B1 executable | Native compiler executable from RABBIT .rt sources | Linux loader and RABBIT runtime | Compiles ordinary supported .rt programs and passes shared conformance |
| B3 — Compiler-source self-rebuild | B2 executable | B3 executable from the same compiler source tree | Linux loader and RABBIT runtime | B2/B3 artifacts identical or match a predeclared safe normalization; conformance passes |
| B4 — Independent comparison | Independent build path or independently verified seed | Comparison artifacts and provenance | Corresponding native runtime | Independent reproduction and trust analysis |
| B5 — Rust retirement | RABBIT-built compiler and required RABBIT-owned components | Supported compiler/toolchain distribution | Native OS loader and documented platform boundaries | Clean offline environment without Rust builds, tests and runs the required toolchain |

B2 means the compiler source has been compiled by the temporary seed. B3 means a RABBITC-produced compiler compiles that same source again. Neither alone proves full toolchain independence.

Full Rust retirement requires that the compiler, runtime, standard library, package manager and required developer/build tools can be built and executed without Rust or a Rust runtime. Optional contributor tooling may remain external only if it is not required to build or use RABBIT.

## 4. B1 temporary Rust seed contract

The seed is bootstrap infrastructure, not the official RABBIT compiler implementation. It may reuse and extend existing Rust workspace components where justified, but every changed or added component must be listed in a bootstrap manifest.

The seed must:

- Implement only the minimum frontend, semantic checks, lowering and native backend required by the approved compiler-host profile.
- Consume the same normative RABBIT source profile available to ordinary users.
- Reject unsupported syntax and invalid programs rather than silently accepting them.
- Preserve specified observable behavior and diagnostics where its profile overlaps the reference implementation.
- Emit the declared assembly/object inputs and linked executable.
- Use no undocumented compiler-only syntax, hidden intrinsic or semantic privilege.
- Record Rust modules, dependencies, toolchain versions, build flags and external tools.
- Map every temporary component to a deletion or retirement milestone.
- Remain small enough for source review, reproducible builds and independent verification.

New language features required by the compiler-host profile must first be specified as RABBIT features and covered by conformance tests. They must not exist only as seed-specific extensions.

## 5. Initial native artifact pipeline

~~~text
RABBIT source (.rt)
       |
       v
Frontend + semantic validation
       |
       v
Target-independent verified IR
       |
       v
Linux x86-64 backend
       |
       v
Documented assembly (.s)
       |
       v
Pinned assembler
       |
       v
ELF64 relocatable object (.o)
       |
       +---- RABBIT runtime objects/libraries
       |
       v
Pinned system linker
       |
       v
ELF64 executable
~~~

Tool invocation must use structured process arguments, a controlled environment and explicit executable paths. It must not construct shell commands from source-controlled strings.

### Artifact contract

The build produces:

- Assembly intermediate tagged with backend version, target triple and dialect.
- ELF64 relocatable object validated for class, endianness, machine type, relocation types and symbol constraints.
- ELF64 executable for the declared target and runtime contract.
- Machine-readable manifest containing source hashes, seed/compiler identity, target, ABI, backend version, assembler/linker identities and versions, flags, runtime identity, dependency hashes, artifact hashes and conformance identifiers.

The assembly file is an intermediate, not a stable public compiler output format. Artifact readers must impose size/structure limits and reject malformed or mismatched inputs.

### Determinism

Identical source, compiler version, target configuration and options must produce deterministic assembly. Object/executable reproducibility additionally requires control of timestamps, build IDs, paths, flags and other nondeterministic metadata.

If final artifacts cannot be byte-identical, define a normalization procedure before using normalized equality as a bootstrap gate. It must not discard code, relocation, symbol or ABI differences that affect execution.

## 6. Linux x86-64 target contract

The first target is x86_64-unknown-linux-gnu. This is a GNU/Linux userspace target, not a promise that one executable works on every Linux distribution.

Before support is declared, pin or document:

- Minimum kernel and userspace assumptions.
- Minimum glibc baseline if dynamically linked.
- ELF class, endianness, machine type and supported relocations.
- System V AMD64 calling convention, stack alignment, register preservation and parameter/return rules.
- Data layout, integer widths, pointer width and alignment.
- Thread-local storage and unwind behavior if used.
- Executable entry/process-startup contract.
- Required assembler, linker and platform-tool versions.

The exact kernel and glibc baselines remain open until tested on chosen CI and deployment environments.

The build must not assume cc, gcc, clang, as and ld are interchangeable. The supported assembler dialect, directives, relocation behavior, linker flags and startup-object policy must be tested as one toolchain profile. Missing or incompatible tools must produce a structured failure; no silent fallback to a different ABI, linker or runtime is allowed.

## 7. Runtime and OS boundary

The RABBIT runtime must be separately versioned and linked through a narrow interface. Its contract must define process startup/exit, arguments and environment, standard streams, allocation and OOM behavior, panic/fatal boundaries, stack limits, resource cleanup when implemented, error translation and ABI compatibility.

**Open subdecision — libc or direct syscalls:**

- A minimal syscall boundary reduces dependency on a userspace C library, but increases architecture-specific OS coupling and maintenance.
- A libc boundary reuses a stable platform interface, but creates a libc baseline and deployment dependency.

Neither is selected here. Compare them with prototypes and portability/security tests.

The runtime should be written in RABBIT wherever the approved profile permits. Tiny assembly/platform shims may exist only for unavoidable ABI/OS entry points. Every shim needs a documented symbol, purpose, calling convention, source and retirement status. This is not permission to implement compiler phases in another language.

## 8. Why native-first instead of bytecode plus a temporary Rust VM?

A bytecode VM can provide portability, sandboxing and deterministic execution. But if compiler artifacts require a temporary Rust VM, they still require Rust to execute. That adds a runtime subsystem which must later be replaced before Rust retirement.

Native-first can produce a compiler executable run by the OS loader and a RABBIT-owned runtime without a permanent RABBIT-specific VM. It is not universally simpler: complexity moves to code generation, ABI correctness, object generation, linking, runtime startup and target testing.

The assembly-to-object-to-executable pipeline limits the initial object-writer burden while preserving native output. A VM route may be reconsidered only if a concrete prototype demonstrates a safer or more reproducible bootstrap and defines a Rust-free VM retirement path.

## 9. Reproducibility, provenance and trust

**D8 — Manifested reproducible bootstrap and provenance: APPROVED on 2026-12-31.** All B0–B5 stages must be explicitly manifested. Bootstrap builds must use pinned toolchains and declared dependencies, support clean offline execution from the declared inputs, record source and tool provenance, and hash produced artifacts. Reproducibility checks must compare outputs under a documented policy and identify or normalize nondeterministic metadata. Reproducibility and provenance improve auditability but do not, by themselves, prove the initial seed compiler trustworthy or establish formal correctness.

Each bootstrap build must record:

- Repository, source commit, dirty-tree status and source hashes.
- Seed identity, source hash, build toolchain and dependency hashes.
- Language/compiler-host profile version.
- Target triple, ABI, data layout and backend version.
- Assembler/linker identity, versions, flags and hashes where feasible.
- Runtime/startup-object identity.
- Build-affecting environment variables, excluding secret values.
- Artifact hashes and normalized comparison hashes if applicable.
- Conformance suite revision/results and build host/platform information.

Required controls include pinned toolchains and lockfiles, clean offline core builds, no unrecorded network fetches, secret-free manifests, clean-checkout rebuilds, independent seed verification, malformed/corrupt artifact tests and a documented threat model for the initial seed.

Reproducibility narrows the trust problem; it does not prove the initial seed is uncompromised. The initial trust root and independent verification strategy must be explicit.

## 10. Multi-target architecture

The approved staged policy remains binding:

| Priority | Target |
|---|---|
| P0 | Linux x86-64 |
| P1 | Windows x86-64, Linux ARM64, macOS ARM64 |
| P2 | macOS x86-64, Windows ARM64 |
| P3 | Additional operating systems and architectures |

The frontend, semantics and target-independent IR must not assume one OS, architecture, pointer width, object format or ABI.

Each target requires its own target triple/data layout, ABI, object/executable format, backend and relocation rules, assembler/object writer and linker integration, runtime/OS boundary, startup contract, CI strategy, conformance and end-to-end tests. Parsing source or cross-emitting an object does not alone constitute target support.

## 11. Gates before implementation

**D9 — Implementation authorization gate: APPROVED on 2026-12-31.** This is a mandatory sequencing constraint, not approval of the underlying technical designs. No RABBITC implementation work—including seed expansion, native backend, runtime or bootstrap executable—may begin until each of the following nine prerequisite gates has a reviewable specification, has been technically reviewed, and has received explicit project-owner approval:

1. Compiler-host language profile: syntax, types, functions, modules, strings/bytes, collections, error model and required standard library.
2. Memory/resource model: allocation, aliasing, mutation, lifetimes, recursive structures, OOM and cleanup.
3. Module/import contract: identity, paths, visibility, cycles and deterministic diagnostics.
4. Filesystem/process contract: capability roots, path containment, symlink/reparse policy, process invocation and safe artifact replacement.
5. Backend/ABI contract: Linux x86-64 calling convention, data layout, assembly dialect, object format, relocation subset, linker invocation and startup.
6. Runtime interface contract: runtime entry/startup, allocation, I/O, error translation, ownership and the documented platform boundary. The libc-versus-direct-syscall subdecision remains unresolved and must be explicitly decided before implementing the affected OS-service boundary; D9 does not choose it.
7. Seed manifest: exact Rust components, supported profile, toolchain, artifact chain and retirement mapping.
8. Reproducible-build design: deterministic inputs, output normalization, provenance and independent seed verification.
9. Conformance plan: source-to-native arithmetic, overflow, division by zero, branches, loops, output, diagnostics, malformed input and runtime failures.

This record itself authorizes no compiler implementation. Approval of D9 does not satisfy any of the nine gates. Each gate requires a reviewable specification, technical review and explicit project-owner approval before implementation planning or coding begins.

## 12. Risks and mitigations

| Risk | Consequence | Mitigation |
|---|---|---|
| ABI mismatch | Crash or silent corruption | ABI tests, generated-call tests, register/stack validation |
| Toolchain drift | Invalid or non-reproducible artifacts | Pin dialect/tools, manifests and supported matrix |
| Hidden Rust/C runtime dependency | Rust retirement fails | RABBIT-owned runtime plan, narrow shims, dependency audits |
| Seed becomes permanent | Self-hosting stalls | Scope limit, retirement map and B1 exit review |
| Host profile is underpowered | Compiler cannot be expressed in .rt | Specify/test P0 capabilities first |
| Native/reference mismatch | Semantic incompatibility | Differential corpus and diagnostic/result comparisons |
| Target-specific leakage | Frontend redesign for later targets | Target-independent IR and explicit backend contracts |
| Partial output reported as success | Corrupt executable | Temporary output, validation, safe replacement and failure injection |
| Compromised seed | False confidence | Independent seed build/inspection and trust-root analysis |

## 13. Project-owner decisions required

Approve, reject or amend each item separately:

| ID | Proposed decision | Status |
|---|---|---|
| D1 | Native-first bootstrap; no permanent bytecode VM dependency | **Approved by project owner 2026-12-31** |
| D2 | First target x86_64-unknown-linux-gnu | **Approved by project owner 2026-12-31** |
| D3 | Emit documented assembly, then use pinned assembler/linker; consider direct ELF writer later | **Approved by project owner 2026-12-31** |
| D4 | ELF64 relocatable objects and ELF64 executable | **Approved by project owner 2026-12-31** |
| D5 | System V AMD64 ABI as the initial Linux x86-64 calling convention | **Approved by project owner 2026-12-31** |
| D6 | Disposable Rust seed solely for bootstrapping RABBITC, limited to the approved compiler-host profile, with no undocumented compiler-only features and an explicit retirement plan | **Approved by project owner 2026-12-31** |
| D7 | RABBIT-owned, separately versioned runtime with a narrow documented Linux/platform boundary; small assembly shims only where unavoidable | **Approved by project owner 2026-12-31; libc versus direct syscalls remains open** |
| D8 | Manifested B0–B5 stages; pinned toolchains and dependencies; clean offline builds; artifact hashes; source provenance; reproducibility checks | **Approved by project owner 2026-12-31** |
| D9 | No RABBITC implementation until all nine prerequisite technical gates have reviewable, technically reviewed specifications and explicit project-owner approval | **Approved by project owner 2026-12-31; sequencing rule only** |

The target triple does not settle minimum kernel/glibc versions, assembly dialect, linker implementation, static/dynamic linking or libc/syscall policy. These require evidence, not assumptions.

## 14. References and status

This record supplements:
- RABBITC Architecture and Language Requirements.
- Bootstrap and Self-Hosting Roadmap.
- Independence Charter.
- Computational Foundations.
- Target-Independent IR.

Genesis 1 remains accepted by the project owner. The multi-platform policy remains approved. Genesis 2 remains outside this record. No merge, release or deployment is authorized.

Current status:
- Bootstrap governance decisions D1–D9 are approved. The nine technical prerequisite gates remain closed pending individual review and explicit project-owner approval; technical subdecisions remain unresolved where noted.
- Native backend and Rust seed expansion: not implemented.
- RABBIT-owned native runtime: not implemented.
- RABBITC source, self-rebuild and Rust retirement: not achieved.
- Compiler implementation gate: closed pending approval of prerequisite contracts.
