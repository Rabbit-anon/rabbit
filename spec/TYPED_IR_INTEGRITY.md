# Typed-IR Integrity and Source-Location Contract

**Status: normative integrity contract; implementation is present in the separate draft PR #25. Exact-head workspace evidence and the historical remediation record are maintained in `spec/GENESIS_1_ACCEPTANCE_AUDIT.md`.**

**Parent milestone:** Genesis 1 implementation and conformance (draft PR #24).  
**Scope:** parser/AST metadata, compiler-owned typed IR, graph validation, diagnostics, evaluator integration, and adversarial tests.

## 1. Purpose and acceptance boundary

Genesis 1's current feature suite is green, but the acceptance audit identified a structural gap: the typed graph does not encode explicit per-block positions for all executable entities, and source locations are discarded before compiler diagnostics can report them.

This milestone closes that gap without changing Genesis 0 or Genesis 1 source syntax and without weakening any existing validator. It is a separate implementation slice stacked on PR #24. A green test count alone is insufficient: the malformed-IR tests below must demonstrate that the validator rejects invalid graphs.

## 2. Position model

### 2.1 One block-local ordering domain

Introduce a typed `BlockPosition` represented by a phase and ordinal:

- `Entry(ordinal)`: block-entry definitions, including phi values.
- `Body(ordinal)`: ordinary values, semantic operations, and source statements in execution order.

The pair `(phase, ordinal)` is the position identity. It is unique across **all** values, operations, and statements owned by the same basic block, not merely unique within each collection. Ordinals are dense from zero within each phase. This makes cross-category ordering checks unambiguous while allowing phi nodes to remain block-entry definitions even when their incoming values are discovered later during lowering.

Positions are local to a block. A position in one block is never compared numerically with a position in another block; cross-block availability continues to be governed by dominance and phi-edge rules.

### 2.2 Required metadata

Every executable typed entity must carry:

- **Typed value:** owning block (already present), explicit `BlockPosition`, source span, and an explicit source-derived/synthetic marker.
- **Typed statement:** owning block, explicit `BlockPosition`, source span, and source-derived/synthetic marker.
- **Typed operation:** owning block, explicit `BlockPosition`, source span, and source-derived/synthetic marker.
- **Typed CFG terminator:** source span and source-derived/synthetic marker so `if`, loop, `break`, and `continue` control transfers retain their originating syntax.

The graph retains the original source text (or an equivalent immutable source-map owner) so the validator can verify both byte bounds and UTF-8 character boundaries. Synthetic values, operations, and terminators must have no fabricated source span and must be explicitly marked synthetic.

A typed operation's block must agree with the containing `TypedBasicBlock`. The containing vector's order is not authoritative; the explicit position is authoritative. The evaluator must execute statements in validated position order, not incidental vector insertion order.

### 2.3 Definition-before-use

For a same-block ordinary SSA use, require:

`definition.position < use.position`

Apply this rule to:

- value operands (binary, comparison, logical NOT, binding-read aliases);
- operation inputs;
- statement value references;
- branch conditions at the terminator position.

For cross-block ordinary uses, retain dominance validation. For phi inputs, validate the value on its incoming predecessor edge using the existing predecessor/dominance contract; do not apply the phi's entry position as an ordinary body use.

## 3. Structural validation

`TypedSemanticGraph::validate_values` (or a dedicated validator invoked by it) must reject:

1. duplicate block IDs and unknown owning blocks;
2. duplicate `(phase, ordinal)` positions within a block, including collisions across entity categories;
3. gaps or out-of-range ordinals where dense positions are required;
4. non-entry positions for phi definitions and entry positions for non-phi entities;
5. same-block use-before-definition based on explicit positions;
6. statements whose declared block differs from their value's valid execution context;
7. operations whose declared block differs from their containing block;
8. duplicate operation IDs;
9. operation inputs that are unknown, non-dominating, or defined at/after the operation position in the same block;
10. operation outputs that are unknown, not defined by the operation's block, defined at/after the operation, or inconsistently declared;
11. operation-kind/input/output arity or type mismatches;
12. missing source spans on source-derived values, statements, and operations.

Validation must not rely on the order of `graph.values`, `graph.statements`, or `block.operations` vectors to infer execution order. Reordering a vector while preserving explicit positions must preserve validation and evaluator behavior; changing a position to violate order must be rejected.

## 4. Operation contracts

Define an explicit, exhaustive mapping from each `Instruction` variant to its allowed input count, output behavior, and type/ownership constraints. The mapping must be checked in one place and tested for every variant.

- Operations with no value result must have no `output_value`.
- Operations that produce a value must identify exactly one output, and that output must be owned by the same block and positioned after all inputs.
- A `Use` operation must have exactly one input: the source SSA value recorded by its `ReadBinding` output. The output's binding identity and name must match the operation.
- The `Use` source must be available before the operation and must be the current SSA version of that binding at the operation's position. Determine the reaching version from the latest preceding in-block binding/assignment statement, otherwise from the closest dominating binding definition or a binding-associated phi.
- A phi used as a mutable binding version must carry that binding's `BindingId`; a phi for a different binding is not a valid current version.
- Every incoming edge of a binding-associated phi must carry the current version of that binding at the end of its predecessor block. A `ReadBinding` alias is accepted only when it names the same binding and its source is exactly that current version.
- Each declared operation input must be represented by the instruction's actual semantic operands; unused or omitted input references are invalid.
- Duplicate input references are permitted only where the instruction semantics genuinely allow them (for example, a same-value binary expression); they must not be silently deduplicated.
- Unknown or unsupported instruction variants must fail closed.

Do not infer operation semantics from debug strings or enum names.

## 5. Source-span model

### 5.1 Representation

Add a shared `SourceSpan { start_byte, end_byte }` with a half-open byte range `[start_byte, end_byte)`. Require `start_byte <= end_byte <= source.len()` and UTF-8 character-boundary validity before slicing or rendering.

Tokens preserve start and end byte offsets. Parse errors preserve a span (or a zero-width span at EOF). AST program, statement, and expression nodes preserve their source spans. Parent expression spans cover their complete syntactic expression, including operators and delimiters where applicable.

### 5.2 Propagation

Preserve the originating span through:

`source -> tokens -> AST -> typed values/statements/operations/CFG terminators -> compiler, semantic, and runtime diagnostics`

Generated IR entities that have no direct source construct (for example, compiler-generated phi nodes and synthetic control-flow operations) must be marked as synthetic rather than assigned a fabricated source range. When a diagnostic concerns a generated entity, use the closest originating source span only when that relationship is explicitly retained; otherwise report no source span and identify the synthetic entity.

### 5.3 Diagnostics

Compiler/type/IR diagnostics must expose an optional source span. Parser diagnostics must preserve their exact token/error span. Evaluator runtime diagnostics should retain the originating span for source-derived operations and expressions when the failure can be attributed to them.

Keep stable diagnostic codes and existing phase classifications. Adding source metadata must not change diagnostic code selection or Genesis 0 output semantics. Line/column rendering may be derived from the original source at the CLI boundary; byte spans remain the canonical stored representation.

## 6. Required malformed-IR tests

Construct graphs directly and assert stable validator error variants/codes for at least:

- duplicate value positions in one block;
- value/statement position collision;
- operation/statement position collision;
- non-dense or invalid position ordinal;
- phi placed in the body phase;
- phi placed in the entry block, which has no runtime predecessor on initial entry;
- non-phi value placed in the entry phase;
- same-block operand defined after its user despite a lower vector index;
- same-block statement referencing a value defined later;
- same-block operation input defined after the operation;
- `Use` source defined after the `Use` operation;
- `Use` referencing a stale binding SSA version after an intervening assignment;
- `Use` input inconsistent with the output `ReadBinding.source`;
- binding-associated phi input stale for its predecessor edge;
- operation attached to the wrong block;
- duplicate operation identity;
- operation input omitted from or inconsistent with its instruction;
- operation output absent, unexpected, wrong-block, or ordered before its inputs;
- source-derived AST/IR node with a missing span;
- reversed, out-of-bounds, or non-UTF-8-boundary source span.

Include positive tests proving that vector reordering does not alter behavior when positions remain valid, and that phi values are accepted as block-entry definitions with edge-correct incoming values.

## 7. Source-location tests

Test token start/end spans, nested expression spans, statement spans, and EOF diagnostics. Test propagation for Genesis 0 and Genesis 1, including nested branches, loops, assignments, short-circuit expressions, and Boolean output.

For representative failures (undefined name, type mismatch, invalid assignment, malformed IR, division by zero, and overflow), assert the expected source span or explicitly documented absence for synthetic/runtime cases. Ensure Unicode preceding a diagnostic does not corrupt byte offsets or panic span rendering.

## 8. End-to-end acceptance

The draft PR is complete only when all of the following are true:

- Existing Genesis 0 conformance fixtures and behavior remain unchanged.
- Existing Genesis 1 language-feature tests remain green.
- All malformed-IR and source-span tests above are present and pass.
- The evaluator consumes validated statement positions deterministically.
- The complete source-to-evaluator pipeline preserves source spans and emits location-aware diagnostics.
- `cargo test --workspace` passes on the exact final PR head.
- The PR description records the exact tested head SHA, workflow run, and suite counts.
- The acceptance audit is updated with the new evidence, and no remaining position/source-span blocker is mislabeled as passed.

## 9. Non-goals

This milestone does not implement native code generation, a production runtime, standard library, package manager, self-hosted compiler, resource destructors, or a mechanized proof of semantic soundness. It must not claim those outcomes.

It does not change the Genesis 1 language contract, introduce new source syntax, relax dominance/phi validation, or declare Genesis 1 stable merely because the workspace suite passes.

## 10. Implementation sequence

1. Add the shared position/span data types and parser token/AST span preservation.
2. Thread spans through compiler lowering and typed IR; assign deterministic block-local positions.
3. Implement exhaustive graph/operation validation and location-bearing diagnostics.
4. Make evaluator statement scheduling use validated positions.
5. Add adversarial malformed-IR and end-to-end location/conformance tests.
6. Run the full workspace suite, inspect the final diff independently, and update the Genesis 1 acceptance audit with exact-head evidence.

Each step should be a focused commit within this draft PR. Any requirement not implemented and verified remains explicitly open.
