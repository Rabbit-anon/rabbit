# RABBIT

**RABBIT** is an independent, experimental general-purpose programming language and computational system. Its identity is defined by its own semantics, execution model, type/effect rules, safety guarantees, and developer-facing behavior—not by the language used to bootstrap its compiler.

RABBIT explores a hybrid of explicit programming and typed, contract-constrained intent computation. This is a research direction, not a claim that a new paradigm or algorithm has already been proven.

## Project status

**Genesis / research prototype — not production-ready.**

The current executable artifacts include a Rust-based lexer/parser, a compiler-owned typed SSA value graph, a fixed-point semantic CFG checker, and a reference evaluator for the implemented Genesis 0 and Genesis 1 source subset. The evaluator consumes the compiler graph; it does not maintain a separate parser/type-checker pipeline. Rust is temporary implementation infrastructure: it is not required by RABBIT programs and does not define RABBIT's syntax, type system, memory model, runtime, compiler architecture, or long-term implementation language.

The project is working toward:

1. A precise, versioned language definition.
2. An executable reference implementation with diagnostics, semantic checks, and a deterministic interpreter.
3. A language-owned, target-independent execution representation.
4. Verified compiler backends and a permissioned runtime.
5. A staged self-hosting compiler, once the language is capable of expressing and validating its own compiler.
6. Experimental research with prior-art review, falsifiable hypotheses, reproducible measurements, and published negative results.

Features are implemented only when source code and tests demonstrate them. A design document is not an implementation.

## RABBIT source files

The official RABBIT source-file extension is `.rt`, for example `hello.rt`. The earlier `.rabbit` extension remains accepted for compatibility; new examples and projects should use `.rt`. A preview Visual Studio Code language extension is available in [`editors/vscode`](editors/vscode/README.md), with syntax highlighting and basic editor configuration.

## Run the reference implementation

With a stable Rust toolchain installed:

```sh
cargo run -p rabbit-core -- examples/hello.rt
cargo run -p rabbit-core -- -
cargo test --workspace
```

The hyphen reads source from standard input. The interpreter prints one line per `echo` statement and reports structured phase/code diagnostics on standard error.

`crates/rabbit-core` is the dependency-free executable reference implementation (lexer, recursive-descent parser, typed checker, deterministic tree-walking interpreter) for two language profiles:

- **core-0** (default): the minimal executable subset — Int/Bool, `seed`/`let mut` bindings, `if`/`for`/`while`/`loop`, `break`/`continue`, `echo`, checked arithmetic. Defined in [`spec/CORE_LANGUAGE_MINIMAL.md`](spec/CORE_LANGUAGE_MINIMAL.md); conformance suite [`tests/conformance/core-0.json`](tests/conformance/core-0.json).
- **genesis-2**: additive expansion selected by a source file beginning with `genesis 2;` — adds `fn` declarations with typed parameters and return values, `return` statements, the `String` type with string literals (escapes `\"`, `\\`, `\n`, `\t`, `\r`), `Float64` literals and arithmetic, record and tagged-union declarations, record construction (`new`), field access, pattern matching (`match` with constructor, record, literal, and wildcard patterns), sequence literals (`[1, 2, 3]`), `Bytes` via `bytes(...)`, postfix indexing (`s[i]`), `len`, and the `?` unwrap operator for union-encoded Option/Result. Defined in [`spec/GENESIS_2.md`](spec/GENESIS_2.md); conformance suite [`tests/conformance/genesis-2.json`](tests/conformance/genesis-2.json).
- **genesis-3**: additive expansion selected by a source file beginning with `genesis 3;` — adds parametric polymorphism with `Option<T>` and `Result<T, E>` generic types, dedicated `Value::Option`/`Value::Result` runtime representation, construction syntax (`Some(expr)`, `None`, `Ok(expr)`, `Err(expr)`), and a type-aware `?` unwrap operator. Defined in [`spec/GENESIS_3.md`](spec/GENESIS_3.md); conformance suite [`tests/conformance/genesis-3.json`](tests/conformance/genesis-3.json).
- **genesis-4**: additive expansion selected by a source file beginning with `genesis 4;` — adds modules: namespaced units grouping declarations, `pub` visibility control, and `import` of public bindings and functions by bare name. Imports are not transitive, import cycles are rejected, module bindings initialize in dependency order, and imported bindings are copied by value (snapshot semantics). `module`, `import`, and `pub` are contextual identifiers. Defined in [`spec/GENESIS_4.md`](spec/GENESIS_4.md); conformance suite [`tests/conformance/genesis-4.json`](tests/conformance/genesis-4.json).

Each profile's expected behavior is established exclusively by its executable conformance suite; a spec document is not an implementation claim. `cargo test --workspace` runs every conformance case plus unit tests across all workspace crates.

## Design commitments

- **Independent identity:** RABBIT's specification is the authority. Bootstrap language and backend choices are replaceable implementation decisions.
- **Hybrid execution:** explicit computation remains predictable; intent computation is bounded by typed contracts, constraints, permissions, and verification obligations.
- **Balanced optimization:** latency, memory, energy, and reliability are considered together. Correctness and safety are hard constraints.
- **Strict safety:** effects and authority are explicit. External I/O, process execution, filesystem writes, network access, and model/tool invocation require declared capabilities.
- **Deterministic core:** the language core must be testable offline without hosted services or AI providers.
- **Vendor neutrality:** model providers and cloud platforms are optional adapters.
- **Evidence before novelty:** new names do not establish originality. Research claims require prior-art review and reproducible evidence.

## Semantic checker prototype

The `rabbit-semantics` crate lowers the implemented Genesis source subset into a compiler-owned typed SSA graph, validates CFG/phi/definition-order invariants, and runs a fixed-point dataflow checker over reachable control flow. Its lower-level model also includes ownership, borrow, region, effect, and capability rules, but the current source language does not yet expose every one of those facilities. It is an executable research prototype, not a production safety guarantee or a mechanized proof. See [Semantic Checker](spec/SEMANTIC_CHECKER.md).

## Architecture documents

- [Independence Charter](spec/INDEPENDENCE_CHARTER.md)
- [Bootstrap and Self-Hosting Roadmap](spec/BOOTSTRAP_AND_SELF_HOSTING.md) — identity, design authority, implementation independence, and quality gates.
- [Execution Model](spec/EXECUTION_MODEL.md) — proposed language-owned execution pipeline, explicit/intent modes, and safety invariants.
- [Computational Foundations](spec/COMPUTATIONAL_FOUNDATIONS.md) — proposed value, memory/resource, concurrency, type, and error semantics.
- [Core Language Minimal](spec/CORE_LANGUAGE_MINIMAL.md) — normative core-0 profile: minimal executable subset with Int/Bool, bindings, control flow, and checked arithmetic.
- [Genesis 2 — Language Expansion](spec/GENESIS_2.md) — proposed normative draft: additive expansion over core-0 adding `fn`, `return`, and the `String` type, selected by the `genesis 2;` profile prefix. The executable implementation additionally provides `Float64`, records, tagged unions, field access, pattern matching, sequences, and `Bytes`, all covered by `tests/conformance/genesis-2.json`.
- [Genesis 3 — Generics and Option/Result](spec/GENESIS_3.md) — proposed normative draft: additive expansion over genesis-2 adding `Option<T>` and `Result<T, E>` generic types with dedicated runtime representation, `Some`/`None`/`Ok`/`Err` construction syntax, and a type-aware `?` unwrap operator. Covered by `tests/conformance/genesis-3.json`.
- [Genesis 4 — Modules](spec/GENESIS_4.md) — proposed normative draft: additive expansion over genesis-3 adding modules with `pub` visibility and bare-name `import`, cycle detection, dependency-order initialization, and snapshot import semantics. Covered by `tests/conformance/genesis-4.json`.
- [Core Language Draft](spec/CORE_LANGUAGE.md) — current narrow syntax and semantic experiment.
- [Conformance Format](spec/CONFORMANCE_FORMAT.md) — machine-readable test format and Genesis 0 profile.
- [Formal Core Semantics](spec/FORMAL_SEMANTICS.md) — formal rules and resolved Genesis 0 decisions; still non-normative outside the executable subset.
- [Research Hypotheses](research/HYPOTHESES.md) — falsifiable research directions, not established results.

## Repository layout

- `spec/` — normative and proposed language/semantics documents.
- `research/` — hypotheses, prior-art notes, algorithm proposals, and experiment protocols.
- `crates/` — `rabbit-core` (dependency-free executable reference interpreter for the core-0, genesis-2, and genesis-3 profiles), `rabbit-eval`, `rabbit-semantics`, and `rabbit-syntax` (temporary Rust bootstrap tooling for the Genesis source subset).
- `tests/` — versioned JSON conformance suites and their schema.

## Genesis non-goals

- Defining RABBIT as a competitor or clone of another language.
- Rejecting established techniques merely to appear novel.
- Claiming universal superiority, speed, or safety without evidence.
- Treating natural-language prompts as executable code without typed contracts and explicit authority.
- Requiring cloud accounts, proprietary model APIs, or network access to compile and run the deterministic core.
- Shipping an unverified compiler or runtime as production-ready.

## Engineering policy

The versioned specification and conformance tests define expected behavior. If implementation and specification disagree, record and resolve the discrepancy. Experimental features must remain clearly marked until their relevant specification, safety, and conformance gates are met.

See [CONTRIBUTING.md](CONTRIBUTING.md) for the implementation, validation, and review workflow.
