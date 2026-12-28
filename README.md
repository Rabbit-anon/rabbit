# RABBIT

**RABBIT** is an experimental general-purpose programming language project exploring a hybrid of explicit programming and contract-driven intent computation.

This repository is the implementation home of RABBIT. It is not a language wrapper, prompt collection, or claim that a new paradigm has already been proven.

## Project status

**Genesis / research prototype — not production-ready.**

The repository is initially being built around four deliverables:

1. A precise language definition: grammar, types, effects, evaluation rules, and error semantics.
2. An executable reference implementation: lexer, parser, semantic checks, and deterministic interpreter.
3. A compiler path: typed intermediate representations and a native code-generation backend, introduced only after the semantics are stable.
4. Experimental research: measurable hypotheses, baseline comparisons, reproducible benchmarks, and documented negative results.

Features are considered implemented only when source code and tests demonstrate them.

## Design commitments

- **Hybrid execution:** ordinary explicit code remains predictable; intent computation is expressed through typed contracts and bounded plans.
- **Balanced optimization:** performance, memory, energy, and reliability are treated as a multi-objective problem. Correctness and safety are hard constraints, not weights to trade away.
- **Strict safety:** effects and authority are explicit. External I/O, process execution, filesystem writes, network access, and model/tool invocation require declared capabilities.
- **Deterministic core:** the language's core semantics must be testable without network services or an AI provider.
- **Vendor neutrality:** model providers and cloud platforms are optional adapters, never language-runtime requirements.
- **Evidence before novelty claims:** proposed algorithms must be compared with prior art and strong baselines before being described as original contributions.

## Initial implementation sequence

1. Freeze a minimal, testable core language specification.
2. Implement lexer, parser, AST, diagnostics, and a small interpreter.
3. Add static type checking and explicit effect/capability checking.
4. Define typed HIR and MIR with semantic-preservation invariants.
5. Prototype hybrid plan synthesis behind an experimental boundary.
6. Add native compilation and then a WebAssembly target.
7. Develop AI/agent capabilities as a permissioned standard library and runtime subsystem.

## Repository layout

The implementation is being organized into:

- `spec/` — normative language and semantics documents.
- `research/` — hypotheses, prior-art notes, algorithm proposals, and experiment protocols.
- `crates/` — compiler, runtime, and command-line implementation.
- `tests/` — conformance and regression suites.
- `benchmarks/` — reproducible performance and resource experiments.

## Non-goals for the Genesis phase

- Claiming RABBIT is faster than Rust, C++, Go, or other established languages without benchmark evidence.
- Treating natural-language prompts as executable code without typed contracts and validation.
- Hiding nondeterministic behavior behind apparently deterministic syntax.
- Requiring cloud accounts, proprietary model APIs, or network access to compile and run core programs.
- Shipping an unverified compiler or unsafe runtime as production-ready.

## Contributing and status

The formal specification is authoritative over implementation behavior. If code and specification disagree, the discrepancy must be recorded and resolved with tests. Experimental features must be clearly marked and must not silently become stable language guarantees.

See the files under `spec/` and `research/` as they are added for the evolving Genesis design.
