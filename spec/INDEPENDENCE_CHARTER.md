# RABBIT Independence Charter

**Status:** architectural policy for the Genesis phase. This charter governs design decisions; it does not claim that the proposed capabilities are implemented.

## 1. Identity

RABBIT is an independent general-purpose programming language and computational system. Its identity is defined by its own normative semantics, type and effect rules, execution model, safety guarantees, and developer-facing behavior.

RABBIT is not defined as a replacement for, competitor to, or syntax variant of another language. Comparisons with existing systems are permitted as engineering evidence, not as the purpose or identity of the project.

## 2. Bootstrap implementation is not language identity

The current parser prototype is implemented in Rust. Rust is an implementation tool selected for the initial development phase; it is not a normative dependency of RABBIT programs and does not dictate RABBIT's semantics.

The following boundaries are mandatory:

- RABBIT source programs must not require Rust syntax, concepts, libraries, or runtime behavior.
- RABBIT's type system, memory model, concurrency model, error model, and capability model must be specified on their own merits.
- Compiler internals may use Rust while that is the safest practical bootstrap choice. This choice is replaceable.
- Backend choices such as LLVM, native code generation, or WebAssembly are implementation targets, not the definition of the language.
- A future self-hosted compiler must preserve the normative semantics and pass the same conformance suite as every other implementation.

Changing the bootstrap language is not itself progress. The goal is a correct, maintainable implementation of the RABBIT specification.

## 3. Bootstrap and self-hosting policy

RABBIT adopts a staged self-hosting strategy:

- **Temporary bootstrap:** the initial compiler and evaluator may be implemented in Rust to establish an executable implementation and test the language semantics.
- **No user toolchain dependency:** RABBIT programmers must not need Rust, its compiler, or its runtime to build and run ordinary RABBIT programs.
- **Replacement path:** compiler, runtime, standard library, package manager, and developer tooling are progressively reimplemented in RABBIT.
- **Bootstrap independence:** once the RABBIT-written compiler is capable, it must compile the RABBIT compiler and its required toolchain components without invoking Rust.
- **Reproducibility:** self-hosted releases must document the bootstrap chain, compiler versions, source hashes, target assumptions, and conformance results.
- **Retirement criterion:** Rust is removed from the required build and execution path only after the RABBIT toolchain can reproduce its own supported artifacts and pass the shared conformance suite.

Rust may remain an optional contributor tool during migration, but no permanent RABBIT language or runtime guarantee may depend on Rust-specific behavior or libraries. Native code generation, assemblers, linkers, operating-system interfaces, and hardware ABIs are implementation boundaries; their use does not make another programming language part of RABBIT source semantics.

This policy does not pretend that bootstrapping can begin without an executable artifact. The first compiler must be built by an available host toolchain or supplied as a verified bootstrap binary. That initial trust boundary must be documented and progressively reduced through reproducible builds and independent verification.

## 4. Design authority

The authority order is:

1. Versioned normative language specification.
2. Conformance tests that operationalize that specification.
3. Reference implementation and compiler implementations.
4. Tutorials, examples, design notes, and research proposals.

When implementation behavior conflicts with the normative specification, record the discrepancy and resolve it through tests and a specification change or an implementation fix. An implementation accident does not silently become a language rule.

## 5. Independent design obligations

Before a subsystem is declared stable, its specification must define observable behavior and edge cases.

| Area | Required RABBIT decision |
|---|---|
| Values and types | Value categories, type relations, inference boundaries, generics, and type errors |
| Memory and resources | Lifetime/resource model, allocation, destruction, aliasing, and failure behavior |
| Effects and authority | Effect propagation, capability acquisition, revocation, and denial behavior |
| Concurrency | Task, synchronization, cancellation, ordering, and data-race semantics |
| Errors | Recoverable errors, propagation, panic/failure boundaries, and cleanup |
| Execution | Evaluation order, determinism, observable effects, and runtime guarantees |
| Intent computation | Typed contracts, admissible plans, verification, budgets, and fallback behavior |
| Interoperability | Stable foreign-function boundary and explicit representation rules |

No design may be adopted merely because another language uses it. Existing research and implementations should be studied, adapted where justified, and credited where appropriate.

## 6. Evidence standard

A design is not original merely because it has a new name. For every claimed contribution:

1. State the problem and the exact proposed mechanism.
2. Review the closest prior art.
3. Identify what is materially different, if anything.
4. Define measurable acceptance and falsification criteria.
5. Publish limitations, negative results, and compatibility costs.

Use established techniques when they are the best engineering choice. Independence does not require rejecting useful prior work.

## 7. Quality gates

RABBIT advances by verified capability, not by feature count.

- **Specification gate:** semantics are precise enough to test, including failure cases.
- **Conformance gate:** positive, negative, boundary, and regression tests pass.
- **Safety gate:** authority and resource boundaries are enforced at the runtime/OS boundary where required, not merely promised by syntax.
- **Portability gate:** behavior is reproducible across declared supported targets.
- **Performance gate:** measurements include correctness, representative workloads, variance, and resource costs.
- **Self-hosting gate:** a RABBIT-written compiler can build itself reproducibly and pass the same conformance suite; bootstrapping stages and trust assumptions are documented.

A feature that has not passed its relevant gate remains experimental.

## 8. Explicit non-goals

- Copying another language's syntax or architecture to gain familiarity.
- Rejecting established engineering techniques solely to appear novel.
- Making unsupported claims of universal superiority, safety, or speed.
- Requiring a network connection, cloud account, or hosted AI model for the deterministic language core.
- Treating natural-language instructions as executable authority without typed contracts, explicit permissions, and verification.

## 9. Revision policy

This charter may evolve through reviewed changes. Changes to the identity, design-authority order, or quality gates require an explicit rationale and corresponding updates to the core specification and conformance strategy.
