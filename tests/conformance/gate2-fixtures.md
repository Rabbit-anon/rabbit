# Gate 2 Conformance Fixtures — Specification (PROPOSED, NOT EVIDENCE)

**Status:** PROPOSED specification draft.  
**Evidence status:** NOT RUN — this file is a specification, not executable conformance evidence. No tests have been executed against these fixtures.  
**Gate:** D9 prerequisite 2 of 9 — Memory/resource model.  
**Depends on:** Gate 1 (RCHP-1) approval for syntax; Gate 6 for runtime limit queries; Gate 9 for executable runner.

---

> THIS FILE DOES NOT ESTABLISH CONFORMANCE. It contains no implementation, no runner, and no test execution results. It is a proposed fixture specification for the project owner and reviewers to evaluate. Passing these fixtures does not approve Gate 2; only explicit project-owner approval does.

---

## 1. Purpose

Gate 2 Section 20 defines semantic fixtures for the memory/resource model. This document maps those Section 20 cases to stable fixture identifiers and documents the conformance-format skeleton (matching `tests/schema/conformance.schema.json` v1). Each fixture maps to a Section 20 case. Exact source syntax is provisional — it requires Gate 1 grammar reconciliation before it can be parsed by the current compiler.

## 2. Fixture format (conformance v1)

Each fixture is a JSON object conforming to `tests/schema/conformance.schema.json`:

```json
{
  "format_version": 1,
  "language_version": "RCHP-1",
  "cases": [
    {
      "id": "G2-FIXTURE-A",
      "source": "...",
      "expected": { "status": "success", "stdout": [...] }
    }
  ]
}
```

- `id`: stable identifier, pattern `^[A-Z][A-Z0-9-]+$`
- `source`: RABBIT source text (provisional syntax pending Gate 1)
- `expected.success`: `{ status: "success", "stdout": string[] }`
- `expected.error`: `{ status: "error", phase: "parse"|"type"|"runtime", code: string }`

## 3. Proposed fixtures (mapped to Gate 2 Section 20)

| Fixture ID | Section 20 case | Expected result | Gate 1 syntax dependency |
|---|---|---|---|
| G2-FIXTURE-A | Fixture A — last-use ends shared loan | ACCEPT | reference syntax (`&`, `&mut`) |
| G2-FIXTURE-B | Fixture B — shared loan live across conditional | REJECT | reference syntax |
| G2-FIXTURE-B2 | Fixture B2 — conditional-only last use | ACCEPT | reference syntax |
| G2-FIXTURE-C | Fixture C — two shared loans | ACCEPT | reference syntax |
| G2-FIXTURE-D | Fixture D — overlapping mutable loans | REJECT | reference syntax |
| G2-FIXTURE-E | Fixture E — disjoint record fields | ACCEPT | record syntax, field projection |
| G2-FIXTURE-F | Fixture F — unknown dynamic indices | REJECT | sequence syntax, dynamic index |
| G2-FIXTURE-G | Fixture G — mutable reborrow suspends parent | ACCEPT | reborrow syntax |
| G2-FIXTURE-H | Fixture H — parent use during child reborrow | REJECT | reborrow syntax |
| G2-FIXTURE-I | Fixture I — reference to local escapes | REJECT | return-reference syntax |
| G2-FIXTURE-J | Fixture J — returned reference tied to input | ACCEPT | lifetime syntax (`<'a>`) |
| G2-FIXTURE-K1 | Fixture K1 — partial record move preserves field | ACCEPT | record field move syntax |
| G2-FIXTURE-K2 | Fixture K2 — whole-record use after partial move | REJECT | record field move syntax |
| G2-FIXTURE-L | Fixture L — reinitialize moved field | ACCEPT | assignment syntax, `Result` type |
| G2-FIXTURE-M | Fixture M — aliased mutable parameters | REJECT | `var` parameter syntax |
| G2-FIXTURE-N | Fixture N — sequence growth while borrow lives | REJECT | `Seq<T>`, `push`, `get` syntax |
| G2-FIXTURE-O | Fixture O — failed growth preserves old state | ACCEPT (injected failure) | allocation-failure injection runner |
| G2-FIXTURE-P | Fixture P — replacement failure preserves destination | ACCEPT (injected failure) | replacement-failure runner |
| G2-FIXTURE-Q | Fixture Q — cleanup on propagation | ACCEPT | file I/O API (`open_file`, etc.) |
| G2-FIXTURE-R | Fixture R — failed aggregate construction | ACCEPT | record construction, failure propagation |
| G2-FIXTURE-S | Fixture S — unknown branch loan liveness | REJECT or ACCEPT | branch condition syntax |
| G2-FIXTURE-T | Fixture T — loop-carried loan | deterministic | loop syntax, borrow syntax |
| G2-FIXTURE-U | Fixture U — cleanup after break/continue | ACCEPT | break/continue syntax |
| G2-FIXTURE-V | Fixture V — fatal native fault | no cleanup assertion | runtime fault behavior |
| G2-FIXTURE-W | Fixture W — correlated branch provenance | REJECT (conservative) | reference assignment syntax |
| G2-FIXTURE-X1 | Fixture X1 — RHS invalidates reserved destination | REJECT | assignment reservation, call aliasing |
| G2-FIXTURE-X2 | Fixture X2 — read-modify-write reserved destination | ACCEPT | assignment syntax |
| G2-FIXTURE-Y | Fixture Y — overwritten reference releases provenance | ACCEPT | reference reassignment syntax |
| G2-FIXTURE-Z | Fixture Z — temporary returned reference live through call | ACCEPT | temporary reference lifetime |

**Note:** The table above contains 27 entries covering all Gate 2 Section 20 cases, including separate K1/K2 partial-move cases and the documented conservative-rejection fixture W. The exact fixture count to standardize is a project-owner / reviewer decision.

## 4. Sample fixture entries (provisional syntax)

```json
{
  "id": "G2-FIXTURE-A",
  "source": "profile RCHP-1;\nsprout main() {\n    var value: Int = 10;\n    let shared = &value;\n    show(*shared);\n    let exclusive = &mut value;\n    *exclusive = 20;\n    show(value);\n}",
  "expected": { "status": "success", "stdout": ["10", "20"] }
}
```

```json
{
  "id": "G2-FIXTURE-D",
  "source": "profile RCHP-1;\nsprout main() {\n    var value: Int = 10;\n    let first = &mut value;\n    let second = &mut value;\n    *first = 11;\n    *second = 12;\n}",
  "expected": { "status": "error", "phase": "type", "code": "BorrowConflict" }
}
```

```json
{
  "id": "G2-FIXTURE-I",
  "source": "profile RCHP-1;\nsprout invalid() -> &Int {\n    var local: Int = 10;\n    return &local;\n}",
  "expected": { "status": "error", "phase": "type", "code": "ReferenceEscape" }
}
```

```json
{
  "id": "G2-FIXTURE-O",
  "source": "profile RCHP-1;\nsprout verify_growth_failure(values: &mut Seq<Int>) -> Result<Unit, Error> {\n    let before = values.len();\n    let result = values.push_with_injected_failure(20);\n    assert(result.is_allocation_error());\n    assert(values.len() == before);\n    return Ok(unit);\n}",
  "expected": { "status": "success", "stdout": [] },
  "setup": { "allocation_failure_injection": true, "injection_point": "sequence_growth" }
}
```

## 5. Capability ownership fixtures (Gate 2 Section 27, Gate 6 reconciliation)

Gate 2 Section 27 defines source-level capability ownership; Gate 6 defines the runtime authority state machine. The following fixtures cover the capability ownership contract shared across both gates:

| Fixture ID | Section 27 case | Expected result | Gate dependency |
|---|---|---|---|
| G2-CAP-MOVE-01 | Moving an access handle preserves identity, does not revoke | ACCEPT | Gate 1 reference syntax, Gate 6 runtime |
| G2-CAP-MOVE-02 | Destroying an access handle does not revoke a live child | ACCEPT | Gate 1, Gate 6 |
| G2-CAP-MOVE-03 | Destroying a revocation handle revokes its authority and descendants | ACCEPT | Gate 1, Gate 6 |
| G2-CAP-MOVE-04 | Explicit revoke followed by destruction is idempotent | ACCEPT | Gate 1, Gate 6 |
| G2-CAP-MOVE-05 | Child revocation leaves the parent valid | ACCEPT | Gate 1, Gate 6 |
| G2-CAP-MOVE-06 | Failed delegation publishes no child, leaves parent unchanged | ACCEPT | Gate 1, Gate 6 |
| G2-CAP-MOVE-07 | Parent record remains available while descendants need ancestor checks | ACCEPT | Gate 1, Gate 6 |
| G2-CAP-MOVE-08 | Metadata exhaustion fails closed | ACCEPT | Gate 6 runtime limits |
| G2-CAP-MOVE-09 | Identity is not reused while any stale reference can exist | ACCEPT | Gate 6 runtime |
| G2-CAP-MOVE-10 | Revocation does not silently destroy an independently owned external resource | ACCEPT | Gate 4, Gate 6 |

## 6. Open items requiring resolution before executable

| Item | Owner | Status |
|---|---|---|
| Reference type, borrow expression, lifetime parameter grammar | Gate 1 | NOT STARTED |
| `Seq<T>`, `Seq.get`, `Seq.push` signatures and syntax | Gate 1 | NOT STARTED |
| `Result<Unit, Error>` type and `?` propagation syntax | Gate 1 | NOT STARTED |
| `var` parameter syntax | Gate 1 | NOT STARTED |
| `show()` output primitive | Gate 1 / standard library | NOT STARTED |
| Allocation-failure injection runner interface | Gate 9 | NOT STARTED |
| File I/O API (`open_file`, `read_data`, `write_output`) | Gate 4 / Gate 6 | NOT STARTED |
| Executable conformance runner | Gate 9 | NOT STARTED |
| Exact fixture count (27 Section 20 cases + capability fixtures) | Project owner / reviewer | NOT STARTED |

## 7. Non-assertion

This draft is **not** conformance evidence. No tests have been run. No compiler accepts this syntax. Gate 2 remains pending full acceptance-criteria completion (Section 25 checklist) even though the project owner has approved Gate 2.

## 8. Acceptance-criteria traceability (Gate 2 Section 25)

The following Section 25 acceptance criteria are addressed by this document:

- [ ] **Section 20 fixtures** — Every fixture in Section 20, including separate K1/K2 partial-move cases and documented conservative-rejection fixture W, has an agreed executable representation under Gate 9. **(Partially: specified here, not yet executable under Gate 9)**
- [ ] **Gate 9 executable representation** — Requires Gate 9 executable conformance runner (not yet approved, D9-blocked).

---

*This document is a preparatory specification. It is not implementation evidence and does not authorize any compiler implementation.*