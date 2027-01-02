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

## Run the reference evaluator

With a stable Rust toolchain installed:

```sh
cargo run -p rabbit-eval -- examples/hello.rt
cargo run -p rabbit-eval -- -
cargo test --workspace
```

The hyphen reads source from standard input. The evaluator prints one line per echo statement and reports structured phase/code diagnostics on standard error. Genesis 0 remains the default; a source file beginning with `genesis 1;` selects the implemented Genesis 1 profile. The current grammar and conformance fixtures are documented in [Conformance Format](spec/CONFORMANCE_FORMAT.md) and [Genesis 1 State and Control-Flow Semantics](spec/GENESIS_1_STATE_AND_CONTROL_FLOW.md).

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
- [Core Language Draft](spec/CORE_LANGUAGE.md) — current narrow syntax and semantic experiment.
- [Conformance Format](spec/CONFORMANCE_FORMAT.md) — machine-readable test format and Genesis 0 profile.
- [Formal Core Semantics](spec/FORMAL_SEMANTICS.md) — formal rules and resolved Genesis 0 decisions; still non-normative outside the executable subset.
- [Research Hypotheses](research/HYPOTHESES.md) — falsifiable research directions, not established results.

## Repository layout

- `spec/` — normative and proposed language/semantics documents.
- `research/` — hypotheses, prior-art notes, algorithm proposals, and experiment protocols.
- `crates/` — temporary Rust bootstrap parser, typed compiler/semantic analysis, and reference evaluator for the executable Genesis 0/1 subset.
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
