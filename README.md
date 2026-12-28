# RABBIT

**RABBIT** is an independent, experimental general-purpose programming language and computational system. Its identity is defined by its own semantics, execution model, type/effect rules, safety guarantees, and developer-facing behavior—not by the language used to bootstrap its compiler.

RABBIT explores a hybrid of explicit programming and typed, contract-constrained intent computation. This is a research direction, not a claim that a new paradigm or algorithm has already been proven.

## Project status

**Genesis / research prototype — not production-ready.**

The current executable artifacts are a Rust-based lexer/parser, a reference evaluator for the Genesis integer subset, and an experimental semantic operation checker. Rust is temporary implementation infrastructure: it is not required by RABBIT programs and does not define the source language, type system, memory model, runtime, compiler architecture, or long-term implementation language.

The semantic checker currently operates on an internal typed operation model. It is not connected to the source parser, so its tests do not establish end-to-end source-language safety.

## Run the Genesis 0 reference evaluator

With a stable Rust toolchain installed:

```sh
cargo run -p rabbit-eval -- path/to/program.rabbit
cargo run -p rabbit-eval -- -
cargo test --workspace
```

The hyphen reads source from standard input. The evaluator prints one line per echo statement and reports structured phase/code diagnostics on standard error. It supports only the syntax listed in [Conformance Format](spec/CONFORMANCE_FORMAT.md).

## Design commitments

- **Independent identity:** RABBIT's specification is the authority. Bootstrap language and backend choices are replaceable implementation decisions.
- **Hybrid execution:** explicit computation remains predictable; intent computation is bounded by typed contracts, constraints, permissions, and verification obligations.
- **Balanced optimization:** latency, memory, energy, and reliability are considered together. Correctness and safety are hard constraints.
- **Strict safety:** effects and authority are explicit. External I/O, process execution, filesystem writes, network access, and model/tool invocation require declared capabilities.
- **Deterministic core:** the language core must be testable offline without hosted services or AI providers.
- **Vendor neutrality:** model providers and cloud platforms are optional adapters.
- **Evidence before novelty:** new names do not establish originality. Research claims require prior-art review and reproducible evidence.

## Architecture documents

- [Independence Charter](spec/INDEPENDENCE_CHARTER.md)
- [Bootstrap and Self-Hosting Roadmap](spec/BOOTSTRAP_AND_SELF_HOSTING.md)
- [Execution Model](spec/EXECUTION_MODEL.md)
- [Computational Foundations](spec/COMPUTATIONAL_FOUNDATIONS.md)
- [Core Language Draft](spec/CORE_LANGUAGE.md)
- [Formal Core Semantics](spec/FORMAL_SEMANTICS.md)
- [Executable Semantic Checker Model](spec/SEMANTIC_CHECKER_MODEL.md)
- [Conformance Format](spec/CONFORMANCE_FORMAT.md)
- [Research Hypotheses](research/HYPOTHESES.md)

## Repository layout

- `spec/` — normative and proposed language/semantics documents.
- `research/` — hypotheses, prior-art notes, algorithm proposals, and experiment protocols.
- `crates/` — temporary Rust bootstrap parser, evaluator, and semantic checker.
- `tests/` — versioned conformance suites and schemas.
- `benchmarks/` — reproducible performance and resource experiments.

## Genesis non-goals

- Defining RABBIT as a competitor or clone of another language.
- Rejecting established techniques merely to appear novel.
- Claiming universal superiority, speed, or safety without evidence.
- Treating natural-language prompts as executable code without typed contracts and explicit authority.
- Requiring cloud accounts, proprietary model APIs, or network access to compile and run the deterministic core.
- Shipping an unverified compiler or runtime as production-ready.

## Engineering policy

The versioned specification and conformance tests define expected behavior. If implementation and specification disagree, record and resolve the discrepancy. Features are implemented only when source code and tests demonstrate them. A design document is not an implementation.
