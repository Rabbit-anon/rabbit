# RABBIT Bootstrap and Self-Hosting Roadmap

**Status:** architectural plan; no self-hosting milestone is complete yet.

## Decision

RABBIT permits Rust as temporary bootstrap infrastructure. Rust is not part of the language definition and must not be a permanent dependency of RABBIT users or the final toolchain.

The long-term goal is a RABBIT-written compiler and the RABBIT-owned runtime, standard library, package manager, and developer tools. Native machine code, operating-system interfaces, linkers, and hardware ABIs remain explicit implementation boundaries.

## Stages and exit criteria

### Stage 0 — Specify the language independently

- Define source semantics, type/effect/ownership rules, resource behavior, and diagnostics without relying on Rust semantics.
- Maintain versioned machine-readable conformance suites.
- Keep implementation-specific behavior out of normative specifications.

**Exit:** the supported language subset has a stable semantic profile and passing positive, negative, boundary, and adversarial tests.

### Stage 1 — Trusted temporary bootstrap

- Use the current Rust implementation only to produce an executable reference implementation.
- Keep the bootstrap small and auditable.
- Record compiler/toolchain versions, dependency versions, source revisions, and build inputs.
- Do not require Rust for RABBIT end users.

**Exit:** the bootstrap reliably builds and tests the defined RABBIT subset from a documented source revision.

### Stage 2 — RABBIT semantic infrastructure

- Implement the semantic checker in a way that is specified independently of Rust.
- Enforce ownership, borrowing, region lifetimes, effect declarations, and capability requirements.
- Add machine-readable conformance fixtures for accepted and rejected programs.
- Keep the Rust implementation as a temporary host for this work; do not let Rust types or borrow-checker behavior silently define RABBIT semantics.

**Exit:** the checker passes the semantic conformance suite and its safety invariants have adversarial/property-based coverage.

### Stage 3 — RABBIT-written compiler

- Implement the lexer, parser, typed semantic representation, diagnostics, and compiler pipeline in RABBIT.
- Compile the RABBIT compiler using the temporary bootstrap.
- Differentially compare the RABBIT implementation with the reference implementation on the same conformance suite.

**Exit:** both implementations agree on the declared supported profile, with mismatches investigated and resolved.

### Stage 4 — RABBIT-owned runtime and standard library

- Implement core runtime services and standard library components in RABBIT where practical.
- Define narrow, documented native/OS boundaries for operations that necessarily interact with machine or operating-system facilities.
- Keep capability enforcement and resource safety active at those boundaries.
- Do not claim that a runtime is self-hosted merely because its front end is.

**Exit:** RABBIT programs can use the supported standard library without Rust runtime dependencies.

### Stage 5 — Self-hosting and bootstrap retirement

- Use the RABBIT compiler to compile its own source.
- Rebuild the compiler from the resulting compiler and compare outputs or normalized artifacts.
- Run the complete conformance suite on each stage.
- Document reproducibility, trust assumptions, and supported targets.
- Remove Rust from required build and execution paths only after the exit criteria are met.

**Exit:** a documented RABBIT-to-RABBIT bootstrap chain can rebuild the supported compiler/toolchain and pass conformance without invoking Rust.

## Non-goals and cautions

- Replacing Rust immediately before RABBIT has the semantics and tests to support a safe compiler is not progress.
- Reimplementing every low-level operating-system facility in RABBIT is not required; native interfaces may remain explicit boundaries.
- A RABBIT-written compiler alone does not prove the runtime, package manager, or entire toolchain is self-hosted.
- Passing differential tests does not prove correctness; formal and adversarial evidence remains necessary.
- No stage may claim completion without reproducible artifacts and recorded test results.

## Current status

- Temporary Rust parser/evaluator: exists as an experimental implementation.
- Executable ownership/region/effect/capability checker: not implemented.
- RABBIT-written compiler: not implemented.
- RABBIT-owned runtime and standard library: not implemented.
- Self-hosting: not achieved.
