# Gate 1 (RCHP-1) Independent Technical Review Packet

**Document ID:** G1-REVIEW-PACKET-001  
**Version:** 1.0  
**Date:** 2027-01-01  
**Spec under review:** `spec/RABBITC_COMPILER_HOST_PROFILE.md`  
**Commit under review:** `575e2e2` on branch `main`  
**Repository:** https://github.com/Rabbit-anon/rabbit.git  

---

## 1. Purpose

This packet is the review input for an **independent technical reviewer** assessing Gate 1 (RCHP-1 — Compiler-host Language Profile) for completeness, internal consistency, implementability, compatibility with Genesis 0/1, and cross-gate interface completeness.

**The reviewer must not be the spec author.** The spec author/proponent cannot serve as the independent reviewer. The reviewer's identity and the exact commit SHA reviewed must be recorded.

---

## 2. What is being reviewed

The full Gate 1 proposal in `spec/RABBITC_COMPILER_HOST_PROFILE.md` at commit `575e2e2`, including:

| Section | Topic | Status |
|---------|-------|--------|
| 1 | Purpose and authority | Specified |
| 2 | Verified baseline and capability gap | Specified |
| 3 | Design principles | Specified |
| 4 | Proposed capability profile (H0/H1/H2 boundary) | Specified; owner-approved priorities |
| 4.1 | Priority consistency resolution | Owner-approved (2026-12-31) |
| 5 | Function and type-system contract to specify | Open items |
| 6 | Text, byte and collection contract to specify | Open items |
| 7 | Error model and standard-library surface | Specified (surface proposed) |
| 8 | Profile selection and compatibility | Owner-approved decisions |
| 9 | Conformance and acceptance requirements | Specified |
| 10 | Explicitly deferred to other D9 gates | Specified |
| 11 | Remaining Gate 1 specification work | **Open items list** |
| 12 | Status and non-authorization | Specified |
| 13–15 | Standing authorization decisions | Owner-approved (2026-12-31) |
| 16 | Updated Gate 1 status | Specified |
| 17 | Float64 and numeric conversion details | Owner-approved |
| 18 | Normative H0 type-system and declaration rules | Specified |
| 19 | H0 standard-library surface contract | Proposed signatures |
| 20 | H0 local project and deterministic module workflow | Proposed |
| 21 | Diagnostics, profile selection and conformance contracts | Specified |
| 22 | Gate 1 completeness checklist | Specified (cross-reference table) |
| 23 | Final Gate 1 specification review notes | Owner-approved consistency pass |
| 24 | Gate 1 proposal readiness assessment | Assessment: ready for review |
| 25 | Provisional H0 grammar profile | EBNF grammar proposed |
| 26 | H0 standard-library signature baseline | Proposed signatures |
| 27 | Independent technical review brief | This packet |
| 28 | Gate 2 capability-reference syntax reconciliation | Provisional amendment |

---

## 3. Owner-approved decisions (already settled)

The following decisions are **already approved by the project owner** and should not be re-litigated by the reviewer unless they find a technical error:

- Minimum generics and exhaustive pattern matching promoted to H0 (2026-12-31)
- Separate `String` and `Bytes` types as H0 capabilities, with explicit conversions and byte-level access (2026-12-31)
- Maps and sets deferred to H1 (2026-12-31)
- `profile RCHP-1;` as provisional source-declaration syntax (2026-12-31)
- `--profile` as CLI option spelling (2026-12-31)
- H0 type inference rules (Section 13.1)
- Numeric types: `Int`, `Bool`, `Float64`; Float64 = IEEE 754 binary64 (Section 13.2)
- Checked integer arithmetic with `Int64.MIN / -1` overflow error (Section 13.3)
- Boolean conditions require `Bool`; no truthiness (Section 13.4)
- `let` immutable / `var` mutable bindings (Section 13.5)
- Declarations private by default; `pub` explicit (Section 13.6)
- Record construction by named fields; no positional construction (Section 13.7)
- No implicit `null`; `Option<T>` / `Result<T,E>` with exhaustive matching (Section 13.8)
- Restricted generics and traits: explicit constraints, no HKT, no specialization, no blanket impls (Section 13.9)
- Named constructors; no user-defined destructors in H0 (Section 13.10)
- Concurrency deferred to H2; macros/execution deferred beyond H0 (Section 13.11)
- External conformance runner initially; package manager deferred beyond H0 (Section 13.12)
- Operator overloading excluded from H0 (Section 15.1)
- Named-function declaration and call rules (Section 15.2)
- Exhaustive matching boundary rules (Section 15.3)
- String/Bytes operations rules (Section 15.4)
- H1 map/set determinism boundary (Section 15.5)
- Float64 evaluation details (Section 17)
- Normative H0 type-system rules (Section 18)
- Consistency pass items (Section 23)

---

## 4. Reviewer mandate (per Section 27)

The reviewer should return findings with: **severity, exact section/line, a minimal counterexample, the violated contract, and a proposed correction.**

At minimum, assess:

1. **EBNF grammar** (Section 25): Is it unambiguous, implementable with bounded lookahead, and consistent with lexical rules? Specifically: generic-call parsing vs. comparison operators, record construction, match, if blocks, pattern parsing.
2. **Type system soundness** (Sections 17–18): Do H0 types, inference, generic constraints, trait coherence, orphan rules, and exhaustive matching form a sound and implementable static type system?
3. **Numeric portability** (Sections 13.2, 13.3, 17): Is checked Int and IEEE Float64 behavior portable and fully testable across approved targets?
4. **Text/Bytes implementability** (Sections 6, 15.4, 19.2): Are String/Bytes semantics and the proposed public API implementable without hidden compiler-only privileges?
5. **Gate 2 compatibility** (Sections 5, 13.5, 13.7, 28): Can var parameters, mutation, Seq.get, recursive types, and error propagation be reconciled cleanly with Gate 2 without weakening safety?
6. **Gate 3 compatibility** (Sections 20, 22): Are module visibility, trait coherence, deterministic diagnostics, and project compilation consistent with Gate 3?
7. **Gate 4/6 compatibility** (Sections 7, 19.3): Can capability-based I/O signatures be implemented without violating Gate 4/6 authority boundaries?
8. **Conformance coverage** (Sections 9, 21.3): Do all H0 requirements have positive, negative, boundary, and Genesis 0/1 regression conformance cases? Are unresolved dependencies accurately isolated to Gates 2–9?

---

## 5. Gate 1 acceptance criteria (per Section 24)

Gate 1 is ready for owner approval only when **all** of the following are true:

- [ ] The H0/H1 boundary is coherent and implementable.
- [ ] All H0 syntax and semantics are specified or explicitly delegated to a named prerequisite gate with no ambiguity about ownership.
- [ ] No H0 feature depends on an unspecified compiler-only privilege.
- [ ] The profile can express a multi-module compiler, its AST/IR structures, diagnostics and tests.
- [ ] Profile selection and compatibility are explicit.
- [ ] Conformance fixtures and negative/boundary test requirements are defined.
- [ ] The technical review has no unresolved blocking issue.

---

## 6. Open specification items (per Section 11)

These items require normative answers or explicit cross-gate ownership before Gate 1 can be approved as a whole:

1. Complete grammar and typing rules for H0 functions, records, tagged unions, constructors, traits, generic constraints, and exhaustive matching.
2. Define trait identity, implementation coherence across modules, permitted implementation locations, and deterministic generic constraint resolution.
3. Specify exact `Float64` operations, NaN and signed-zero comparisons, rounding, conversions, formatting, and conformance vectors.
4. Specify all checked integer operations and named wrapping operation names, including the `Int64.MIN / -1` remainder edge case.
5. Freeze the `String`/`Bytes` standard API names and error types, including byte length, scalar operations, UTF-8 slicing, conversion, and allocation/view behavior delegated to Gate 2.
6. Specify mutability syntax for parameters and aggregate fields without pre-empting Gate 2 ownership, aliasing, or lifetime rules.
7. Specify constructor grammar and the enforceable boundary for type invariants.
8. Define exact `Result` propagation syntax, standard error taxonomy, panic boundary, and interaction with runtime failures in Gate 6.
9. Define H0 standard-library module names and signatures for text, bytes, sequences, diagnostics, I/O, and process-independent test fixtures.
10. Define profile versioning, CLI parsing, diagnostic phase/code identifiers, source/CLI conflict fixtures, unknown-profile fixtures, and backward-compatibility fixtures.
11. Specify the H0 local-project manifest/build layout needed for deterministic imports without a package manager; module identity and resolution remain Gate 3.
12. Complete negative, boundary, compatibility, and end-to-end conformance fixtures.

---

## 7. Cross-gate dependencies (per Sections 10, 22, 26)

Gate 1 explicitly defers to other gates. The reviewer should confirm these dependencies are accurately isolated, not silently assumed:

| Area | Gate 1 contract | Cross-gate dependency still required |
|------|----------------|-------------------------------------|
| Type system | Nominal types, syntax-directed inference, explicit function signatures, no implicit conversions | Gate 5 data layout |
| Functions | Named direct calls, no overloads, left-to-right argument evaluation, definite return | Gate 2 stack/resource limits |
| Generics/traits | Explicit constraints, conservative orphan/coherence rule, no overlap/blanket impls | Gate 3 package/module identity |
| Pattern matching | Exhaustive finite-domain matching, guard/wildcard rules, no fallthrough | Gate 1 conformance |
| Numeric | Checked Int, named wrapping ops, binary64 IEEE contract and explicit conversions | Gate 5 representation; Gate 6 runtime failure |
| Text/bytes | Valid UTF-8 String, arbitrary Bytes, explicit conversions, no normalization | Gate 2 ownership/borrowing |
| Mutability | let/var binding and field rules, definite initialization | Gate 2 aliasing/lifetimes |
| Errors | Option/Result and explicit `?` propagation | Gate 2 cleanup; Gate 6 runtime translation |
| Standard library | Seq, text, bytes, diagnostics and capability-based I/O surface | Gates 2, 4 and 6 |
| Local project | Manifested source roots and deterministic imports | Gate 3 resolution; Gate 4 path safety |
| Diagnostics | Stable phases/codes, deterministic order and spans | Gate 3 graph order |
| Conformance | Versioned hermetic external fixtures | Gate 9 native conformance plan |

---

## 8. Non-authorization reminder

Gate 1 approval approves **only** the language capability contract. It does **not** authorize:

- RABBITC compiler implementation
- Seed expansion
- Runtime/standard-library implementation
- Genesis 2
- Merge, release, or deployment

D9 remains in force: all nine technical gates require separate reviewable specifications, technical review, and explicit project-owner approval before RABBITC implementation may begin.

---

## 9. Reviewer output requirements

The reviewer must produce:

1. **Reviewer identity** (name/handle, organizational affiliation if any)
2. **Exact commit SHA reviewed** (must be `575e2e2` on `main`, or a noted deviation)
3. **Findings list** with severity, section/line, counterexample, violated contract, proposed correction
4. **Disposition of each acceptance criterion** in Section 5 (PASS / FAIL / BLOCKED / NOT RUN)
5. **Recommendation**: Approve Gate 1 as a whole / Approve with conditions / Reject

---

## 10. Spec location

Full spec: `spec/RABBITC_COMPILER_HOST_PROFILE.md` at commit `575e2e2` on branch `main` in https://github.com/Rabbit-anon/rabbit.git

---

*End of review packet.*