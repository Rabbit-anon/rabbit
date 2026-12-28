# RABBIT Conformance Format v1

**Status:** format specification for the Genesis reference evaluator; language semantics remain draft.  
**Schema:** [conformance.schema.json](../tests/schema/conformance.schema.json)  
**Initial suite:** [genesis-0.json](../tests/conformance/genesis-0.json)

## Purpose

A conformance case is a stable, machine-readable statement of one observable language behavior. A suite declares its format version and target language profile.

## Document structure

- format_version: integer, currently exactly 1.
- language_version: semantic profile under test, initially genesis-0.
- cases: ordered array of test cases.

Each case contains a stable id, complete source text, and exactly one expected result.

Success result:

    {"status":"success","stdout":["14","24"]}

The stdout array contains one exact string per echo statement, in program order. It excludes prompts, diagnostics, and host process metadata.

Error result:

    {"status":"error","phase":"runtime","code":"DivisionByZero"}

Phases are parse, type, and runtime. Codes are stable machine identifiers. Diagnostic wording and byte offsets are not part of v1 conformance. Harnesses compare phase and code, not human-readable message text.

## Genesis 0 reference subset

The reference evaluator supports only the grammar currently implemented by rabbit-syntax: one zero-argument function, Int bindings, echo, integer literals, names, parentheses, and +, -, *, /.

It enforces:
- signed 64-bit Int;
- checked arithmetic with no implicit wrapping;
- division truncating toward zero;
- division-by-zero and overflow runtime diagnostics;
- left-to-right expression evaluation;
- duplicate same-scope binding rejection;
- use-before-definition rejection;
- parse, type, and runtime phases in that order.

The current syntax has no booleans, parameterized functions, effects, capabilities, resources, borrows, regions, tasks, cancellation, or cleanup syntax. Genesis 0 tests must not claim to test those features.

## Versioning

A format-breaking change increments format_version. A semantic change that alters accepted programs or observable outcomes increments language_version or introduces a new named profile. Consumers must reject unknown required format versions rather than silently reinterpret them.

Conformance tests are authoritative only for the profile named by the suite. Passing Genesis 0 tests does not establish conformance to the full RABBIT design or prove type soundness.
