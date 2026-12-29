# Contributing to RABBIT

RABBIT is an experimental language project. Its source grammar and semantics are deliberately limited; do not present proposed architecture or research hypotheses as implemented behavior.

## Before changing code

1. Read the relevant contract in `spec/` and the matching conformance fixture in `tests/conformance/`.
2. Inspect the current parser, compiler, evaluator, and tests before changing interfaces.
3. Preserve Genesis 0 compatibility unless a specification revision explicitly changes it.
4. Treat Genesis 1 features as version-gated by `genesis 1;`.
5. Keep `.rt` as the official source-file extension. `.rabbit` is retained only for compatibility.
6. Rust is temporary bootstrap infrastructure, not part of RABBIT's language identity or permanent toolchain requirements.

## Validate changes

From the repository root. The checked-in rust-toolchain.toml pins the Rust compiler version used by this workspace:

```sh
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

For the declarative Visual Studio Code extension:

```sh
cd editors/vscode
npm test
```

Add positive and negative tests for parser, type, CFG, evaluator, diagnostic, and compatibility changes. When source syntax changes, update the relevant specification and conformance fixtures. When IR structure changes, add malformed-graph tests as well as valid examples.

## Design and safety boundaries

- Do not add source syntax without documenting its versioned semantics.
- Do not weaken validators solely to make a test pass.
- Keep source spans in UTF-8 byte offsets; convert to UTF-16 only at the LSP boundary.
- Do not treat client/tooling validation as compiler validation.
- The current borrow/resource/effect/capability checker is a research prototype, not a production memory-safety or security guarantee.
- Do not claim algorithmic novelty, semantic soundness, or universal performance without prior-art review, formal argument, and reproducible evidence.
- Do not add permanent Rust dependencies to the RABBIT user toolchain.

## Branches and pull requests

- Work on a separate feature/fix branch; do not push implementation commits directly to `main`.
- Keep changes focused and reviewable. Stacked PRs must name their base dependency accurately.
- Record the exact commit SHA and the checks actually run.
- Keep incomplete milestones in draft state and list remaining acceptance gates.
- Do not merge, publish, or deploy without explicit project-owner authorization.
