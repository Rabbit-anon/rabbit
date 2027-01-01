# RABBITC Gate 2 — Adversarial Review Report

**Review type:** Independent adversarial specification review (Gate 2: Memory and Resource Model)  
**D9 prerequisite:** Gate 2 of 9  
**Reviewed artifact:** `spec/RABBITC_MEMORY_RESOURCE_MODEL.md`  
**Reviewed commit:** `cbf5e9e573dd1debaed0fccde40d2346f0998c8a` ("Align Gate 2 with Gate 1 and bounded Gate 6 revocation")  
**Branch:** `origin/design/rabbitc-memory-resource-model-rev3` (NOT `gate2-spec-remediation`, which does not exist)  
**Parent commit:** `c0816225d02d3769d94912de8f4c3b8c8a356531` (`origin/design/rabbitc-host-profile`)  
**Root commit:** `87e2b51b68d6fc1b9025d84533210376314f408b` (local `main`, README.md only)  
**Review date:** 2027-01-01  
**Reviewer:** Claude Opus 5.6 (principal engineering agent, RABBIT project)  
**Evidence statuses used:** PASS / FAIL / BLOCKED / NOT RUN / PROPOSED / REVIEW REQUIRED / OWNER APPROVAL REQUIRED

---

## 1. Review mandate and limitations

This review is conducted under the authority delegated in Part IV, Section 4 of the project governance:

> You may: prepare technical review packets, perform adversarial reviews, identify whether acceptance criteria are demonstrably satisfied, recommend approval or rejection, record evidence and unresolved objections, recommend the next milestone.

> You may not: invent project-owner approval; treat your own implementation as independent technical review; approve a gate simply because its document is complete; override D9; treat missing evidence as passing; treat a GitHub PR being ready for review as approval; treat AI-generated review as independent human review.

**Boundaries observed:**

- This report does **not** approve Gate 2. Only the project owner may approve a gate.
- This report does **not** authorize compiler implementation. D9 requires all nine gates to be separately approved before any RABBITC implementation may begin.
- This report does **not** treat the specification author's own finding dispositions (G2-R1 through G2-R5) as proof of resolution. The specification itself states: "its author identity, qualifications and independence are not authenticated by this repository record."
- This report does **not** treat missing evidence as passing. Where a claimed remediation lacks executable evidence, it is recorded as NOT RUN, BLOCKED, or REVIEW REQUIRED — never PASS.

**Scope:** The six reported Gate 2 remediations (F01, F03, F04, F05, F06, F07), cross-gate dependencies (Gate 1, Gate 6, Gates 3–5), the 17 proposed conformance fixtures, and the Section 25 acceptance criteria checklist.

---

## 2. Reviewed artifacts inventory

| Artifact | Location | Status |
|---|---|---|
| `spec/RABBITC_MEMORY_RESOURCE_MODEL.md` | `cbf5e9e` on `rabbitc-memory-resource-model-rev3` | Present (93.5 KB, 1,751 lines added in one commit over `host-profile`) |
| `spec/RABBITC_COMPILER_HOST_PROFILE.md` | `c081622` on `rabbitc-host-profile` | Present (Gate 1, unapproved) |
| `spec/RABBITC_ARCHITECTURE_AND_REQUIREMENTS.md` | `cbf5e9e` | Present (Gates 3–5, unapproved) |
| `spec/RABBITC_BOOTSTRAP_DECISION_RECORD.md` | `cbf5e9e` | Present (RBDR-0001, D1–D9 governance only) |
| `spec/RABBITC_RUNTIME_INTERFACE.md` | `391139a` on `rabbitc-runtime-interface` | Present on a **different** branch; absent from `cbf5e9e` |
| `tests/conformance/gate2-fixtures.md` | **absent from all branches** | **Does not exist** |
| `tests/conformance/genesis-0.json` | `cbf5e9e` | Present (9 cases, genesis-0) |
| `tests/conformance/genesis-1.json` | `cbf5e9e` | Present (20 cases, genesis-1) |
| `tests/schema/conformance.schema.json` | `cbf5e9e` | Present (format v1) |

**Critical branch discrepancy:** The user's report states the work is on `gate2-spec-remediation` starting at `87e2b51`. That branch does not exist — neither locally nor on `origin`. Local `main` at `87e2b51` contains only `README.md`. The reviewed commit `cbf5e9e` lives on `origin/design/rabbitc-memory-resource-model-rev3`, whose parent is `c081622` (`rabbitc-host-profile`), not `87e2b51`. The reported branch, base commit, and file layout do not match the repository.

---

## 3. Adversarial review of the six reported remediations

### F01 — Complete owning-root depth validation

**Claimed remediation:** Sections 14.3–14.4, 27–29 define `MAX_OWNED_DEPTH`, pre-commit depth checks, and a mandatory `RuntimeLimits.max_owned_depth() -> Int` query.

**What the spec actually says:**
- Section 14.3: "The profile MUST define a maximum owned-graph depth, MAX_OWNED_DEPTH, and the maximum cleanup frame size. The cleanup work-stack capacity MUST be at least MAX_OWNED_DEPTH frames."
- Section 14.4: "If recursive construction or traversal reaches a documented resource limit, it MUST fail before exposing a partially initialized result."
- Section 28: "Before an operation transfers ownership of a child into a candidate parent, it MUST compute the candidate resulting depth ... If the resulting depth would exceed MAX_OWNED_DEPTH, the operation MUST reject before attaching or moving the child."
- Section 29: The public API name is provisionally `RuntimeLimits.max_owned_depth() -> Int`. "Gate 1 owns the final public spelling and type declaration."

**Independent challenge:**

| Objection | Evidence |
|---|---|
| `MAX_OWNED_DEPTH` is not assigned a concrete value anywhere in the spec. It is "implementation-defined" with no portable minimum specified. | Section 14.3: "An implementation-defined value is permitted only if it is documented and queryable." |
| The depth validation rule in Section 28 applies to "candidate parent" construction, but the spec does not define how depth is computed for arbitrary record/enum/sequence nesting combinations. No formal depth-computation function is given. | Section 28 describes the check but not the computation. |
| Section 29 states `RuntimeLimits.max_owned_depth() -> Int` is the "public API name" but also says "Gate 1 owns the final public spelling and type declaration." The API spelling is therefore not frozen by Gate 2. | Section 29 last paragraph. |
| No implementation exists. The Rust seed compiler does not implement `Seq`, owned-graph depth tracking, or any cleanup work stack. | Phase 0 reconnaissance: rabbit-syntax/rabbit-semantics/rabbit-eval implement only Int/Bool bindings, echo, Genesis 0/1 control flow. |
| The conformance fixture for this (Section 20, Gate 9 items 1–5) references an executable runner and failure-injection interface that do not exist. | `tests/conformance/gate2-fixtures.md` absent; no runner exists. |

**Evidence status:** NOT RUN (no implementation, no fixtures, no concrete depth value, API spelling unfrozen)

**Demonstrably satisfied?** No. The spec defines the *shape* of depth validation but not a complete, checkable contract: no concrete `MAX_OWNED_DEPTH`, no depth-computation function, no implementation, no executable fixtures.

---

### F03 — Cleanup-stack capacity proof

**Claimed remediation:** Sections 14.3, 14.4, 17.4, and 27.5 define a fixed-capacity iterative cleanup work stack, non-allocating cleanup, and fatal invariant behavior on capacity exhaustion.

**What the spec actually says:**
- Section 14.3: "H0 requires an iterative depth-first cleanup algorithm with a pre-existing, fixed-capacity work stack. The stack MUST be provisioned before ordinary execution can exhaust the allocator and MUST NOT grow during cleanup." "Reaching work-stack capacity while cleaning a valid graph is an implementation invariant violation, not an ordinary recoverable allocation error."
- Section 14.4: "Any already initialized owned components are cleaned using the pre-existing bounded cleanup work stack."
- Section 27.5: "Revocation-handle cleanup is a security-critical, non-allocating operation. ... The runtime MUST reserve or otherwise guarantee the metadata/work capacity required to complete revocation before publishing the handle."

**Independent challenge:**

| Objection | Evidence |
|---|---|
| No proof is provided that the fixed-capacity stack is sufficient for all valid H0 graphs. The spec asserts it ("Because H0 ownership graphs are acyclic and depth is checked before commit, a valid owned graph cannot require more than MAX_OWNED_DEPTH cleanup frames") but provides no inductive proof, no frame-size bound, and no accounting for sequence frames that "visit elements incrementally" versus pushing all at once. | Section 14.3 contains an assertion, not a proof. Section 21 explicitly states: "This document does not provide a complete formal proof." |
| "Sequence frame MUST visit elements incrementally; it MUST NOT push every element onto the work stack at once" — but no cursor representation, no bounded cursor width, and no worst-case frame count is specified. | Section 14.3. |
| The distinction between "invariant violation (fatal)" and "recoverable allocation error" is not operationalized. No error category, no API, no test fixture distinguishes them. | Sections 15.2, 17.4 list categories but do not map cleanup-stack exhaustion to one. |
| No implementation exists to measure or prove stack capacity. | Phase 0 reconnaissance. |
| Section 21: "Tests, fuzzing, sanitizers and differential execution are evidence but are not substitutes for that proof." | Section 21. |

**Evidence status:** REVIEW REQUIRED (spec asserts sufficiency without proof; no implementation evidence; no formal proof artifact)

**Demonstrably satisfied?** No. The claim of a "capacity proof" is not substantiated by any proof artifact in the reviewed commit. The spec contains an assertion plus a statement that no complete formal proof exists.

---

### F04 — Resource-limit query APIs

**Claimed remediation:** Sections 15.6, 15.8, and 29 define mandatory query APIs (`RuntimeLimits.max_owned_depth()` and Gate 6 additions).

**What the spec actually says:**
- Section 15.6: "Every implementation-defined limit that affects whether a valid H0 operation can succeed MUST be documented per target/profile and MUST be queryable before the operation is attempted. Queryability is mandatory, not optional or merely preferred."
- Section 15.8: "At minimum, the API MUST expose the effective maximum owned-graph depth. Gate 6 MUST additionally expose authority/delegation depth and metadata quotas if those limits can cause an operation to fail."
- Section 29: "`RuntimeLimits.max_owned_depth() -> Int` ... MUST return a positive value, MUST be stable for the lifetime of the process, MUST NOT allocate."

**Independent challenge:**

| Objection | Evidence |
|---|---|
| Gate 2 defers the final API spelling to Gate 1 ("Gate 1 owns the final public spelling and type declaration"). Gate 2 cannot approve a query API whose spelling it does not own. | Section 29. |
| Gate 6's additional queries (`max_authority_depth`, `max_authority_records`, `max_revocation_work_items`) live in the Gate 6 spec on a different branch (`rabbitc-runtime-interface`, commit `391139a`), not in the reviewed Gate 2 commit. Cross-gate consistency cannot be verified from `cbf5e9e` alone. | Gate 6 spec Section 10; branch inventory. |
| No implementation of any query API exists. | Phase 0 reconnaissance. |
| "Queryability is mandatory" is asserted but no mechanism enforces it. No conformance fixture tests query API presence or correctness. | `gate2-fixtures.md` absent. |
| Section 15.6 requires limits to be "documented per target/profile," but no target/profile documentation exists. | No target documentation in repo. |

**Evidence status:** REVIEW REQUIRED (API spelling deferred to Gate 1; Gate 6 queries on separate branch; no implementation; no target/profile documentation)

**Demonstrably satisfied?** No. The query API contract is incomplete within Gate 2 itself (spelling owned by Gate 1, additional limits owned by Gate 6 on another branch).

---

### F05 — Ownership-preserving Seq.push failure

**Claimed remediation:** Sections 15.5 and 20.17 define strong failure atomicity for sequence growth: original sequence remains valid on allocation failure, no element moved/dropped before commit, ownership remains with caller.

**What the spec actually says:**
- Section 15.5: "For push, reserve or any operation that grows sequence storage: The original sequence remains valid if allocation fails. Its length, element order and initialized elements remain unchanged. No original element is moved or dropped before the replacement storage is secured... If the new element has not been committed, ownership remains with the caller."
- Section 20.17 (Fixture O): "Expected: ACCEPT with deterministic injected allocation failure; operation returns the documented allocation error and the sequence remains unchanged." References `values.push_with_injected_failure(20)` — described as "a conformance-runner facility, not a required ordinary-user standard-library API."

**Independent challenge:**

| Objection | Evidence |
|---|---|
| `Seq<T>` does not exist in the implemented language. The Rust seed supports only `Int`/`Bool` bindings. No `Seq` type, no `push` method, no allocation-failure injection hook exists in source. | Phase 0 reconnaissance (rabbit-syntax, rabbit-semantics, rabbit-eval). |
| `push_with_injected_failure` is explicitly "a conformance-runner facility, not a required ordinary-user standard-library API" — but no conformance runner exists. | Section 20.17 last paragraph; `gate2-fixtures.md` absent. |
| Section 15.5 describes strong failure atomicity for *allocation* failure, but does not address failure atomicity when `push` fails for other reasons (quota exhaustion, depth limit, type mismatch). | Section 15.5 is allocation-scoped. |
| No executable fixture verifies this behavior. Section 20 states: "The examples below define semantic expectations, not a claim that an executable runner or compiler currently exists." | Section 20.1. |

**Evidence status:** NOT RUN (no Seq type, no push, no injection facility, no runner, no fixtures)

**Demonstrably satisfied?** No. This is a specification sketch for a feature that does not exist in the implementation, with no executable conformance evidence.

---

### F06 — Fallible operations after source moves

**Claimed remediation:** Sections 4.4 (reinitialization), 5 (moves), 16 (assignment transaction) define move semantics, reinitialization, and failure atomicity for assignments.

**What the spec actually says:**
- Section 4.3: "A move MUST be rejected if the place is borrowed by a conflicting live loan."
- Section 4.4: "A moved or uninitialized binding MAY be reinitialized by a successful assignment or declaration initialization."
- Section 5.1: "The compiler MUST diagnose use-after-move and double move."
- Section 16.1–16.3: Assignment as a transaction with destination reservation, pre-RHS validation, rollback on failure.
- Section 16.5: "A non-Copy value MUST NOT be moved out of an initialized destination while that same destination is reserved for replacement. H0 MUST reject non-Copy self-move assignment."

**Independent challenge:**

| Objection | Evidence |
|---|---|
| "Fallible operations after source moves" is not a defined concept in the spec. Sections 4–5 and 16 define moves and assignment, but do not define what happens when a *fallible operation* (one that can return an error) is performed on or after a moved value. No error-propagation-through-move rules are given. | Sections 4–5, 16 do not address fallible operations post-move. |
| Section 4.4 says reinitialization "MAY" be permitted — permissive, not normative. No mandatory rule defines when reinitialization after a move is required vs. allowed. | Section 4.4 uses "MAY". |
| Section 16's reservation model applies to assignment, but the spec does not define how a reservation interacts with a fallible RHS that itself performs moves (e.g., moving a value into a fallible constructor that then fails). | Section 16.3 covers RHS failure but not nested moves within fallible constructors. |
| No source-level move syntax exists in the parser (`&mut`, `var`, move expressions are "subject to Gate 1 grammar reconciliation"). | Section 3.2; Section 24 item 1. |
| No implementation, no fixtures. | Phase 0 reconnaissance; `gate2-fixtures.md` absent. |

**Evidence status:** NOT RUN (concept not formally defined; no move syntax; no implementation; no fixtures)

**Demonstrably satisfied?** No. The finding claims a remediation for "fallible operations after source moves," but the spec does not formally define this interaction at all.

---

### F07 — Reference-parameter provenance

**Claimed remediation:** Sections 3.2 (parameter passing), 11.4–11.12 (loan provenance, reference-value identity, temporary liveness) define provenance tracking for references.

**What the spec actually says:**
- Section 3.2: H0 parameter modes include shared-reference and mutable-reference (`var`) parameters. "The exact surface syntax for reference parameter types remains subject to Gate 1 grammar reconciliation."
- Section 11.4: "Every reference value MUST have statically known provenance: a fresh borrow of a place; a reborrow derived from a parent loan; a permitted function result tied to one declared input lifetime."
- Section 11.11: Forward reference-provenance dataflow with PROVENANCE_AT[p], DEFINITELY_DEFINED_AT[p], wrapper provenance.
- Section 11.12: "Every expression that produces, contains, copies, moves, returns, unwraps or passes a reference MUST have a compiler-visible reference-value identity."

**Independent challenge:**

| Objection | Evidence |
|---|---|
| Reference parameter syntax is "subject to Gate 1 grammar reconciliation" and is not frozen by Gate 2. Gate 2 cannot approve provenance rules for syntax it does not own. | Section 3.2 last paragraph; Section 24 item 1. |
| Section 11.11's provenance transfer rules (copy, move, kill/gen) are defined at the CFG event level, but no connection is made to source-level reference parameters. The spec does not show how a `var` parameter's provenance flows through a call boundary. | Section 11.11 defines transfer functions but not call-boundary provenance for parameters. |
| Section 12.5: "A function MUST NOT store a reference in global state, heap storage, a sequence, an aggregate field or an opaque runtime location." But no mechanism enforces this at the type level; it is a syntactic restriction with no stated enforcement rule. | Section 12.5. |
| No implementation of reference parameters exists in the parser or semantic checker. | Phase 0 reconnaissance. |
| Fixture Y (Section 20.28) covers overwritten reference provenance but relies on syntax (`let first = &a; selected = &b;`) that the parser does not implement. | Section 20.28; parser inventory. |

**Evidence status:** REVIEW REQUIRED (provenance model defined at CFG level but not connected to source-level parameter syntax; syntax owned by Gate 1; no implementation)

**Demonstrably satisfied?** No. Provenance tracking is specified for the internal CFG model but not for source-level reference parameters, whose syntax and typing remain Gate 1's responsibility.

---

## 4. Cross-gate dependency review

### Gate 1 → Gate 2 dependency (BLOCKING)

Gate 2 repeatedly defers to Gate 1:
- Section 3.2: reference parameter syntax "subject to Gate 1 grammar reconciliation"
- Section 10.3: lifetime notation and grammar "owned by Gate 1"
- Section 24 items 1–4: reference grammar, Seq.get signature, Copy constraint syntax, returned-reference lifetime syntax — all Gate 1
- Section 29: `max_owned_depth` API spelling — "Gate 1 owns the final public spelling"

Gate 1 (RCHP-1, commit `c081622`) is itself **unapproved**. Therefore Gate 2 cannot be cleanly approved in isolation. This is acknowledged by Gate 2's own Section 1.2 ("Approval of this document would satisfy only D9 prerequisite Gate 2... Gate 1 remains a separate, unapproved proposal") and Section 25 (acceptance criteria include "Lifetime constraints and escape rules are reconciled with Gate 1 grammar and type-system rules").

**Status:** BLOCKED on Gate 1 approval.

### Gate 6 → Gate 2 dependency

Gate 2 Section 27 (Capability ownership and revocation amendment) depends on Gate 6:
- Section 27.6: "Gate 6 MUST define the authority-record state machine, identity format and non-reuse rule, ancestor validation, subtree revocation algorithm, handle-drop behavior, operation admission boundary, metadata exhaustion behavior, and safe reclamation."
- Section 27: Gate 2 defines "source-level ownership and cleanup obligations. Gate 6 defines the concrete runtime representation and state transitions."

Gate 6 (`RABBITC_RUNTIME_INTERFACE.md`, commit `391139a`) is on a **different branch** from the reviewed Gate 2 commit and is itself a **draft, not approved**.

**Status:** BLOCKED on Gate 6; cross-branch inconsistency risk (Gate 2 rev3 does not contain Gate 6 text).

### Gates 3–5

- Gate 3 (module/import): present only in `RABBITC_ARCHITECTURE_AND_REQUIREMENTS.md` (unapproved architecture proposal). No dedicated spec.
- Gate 4 (filesystem/process): same — only in architecture proposal.
- Gate 5 (backend/ABI): D1–D5 governance approvals exist (RBDR-0001), but no backend/ABI specification; no target documentation; no assembler/linker pins.

**Status:** All three unapproved; no reviewable specifications exist for Gates 3–5.

---

## 5. Conformance fixtures review (the 17 claimed fixtures)

**Claim:** The user's report states 17 proposed conformance fixtures in `tests/conformance/gate2-fixtures.md`.

**Finding:** `tests/conformance/gate2-fixtures.md` does not exist on any branch — local or remote. It is absent from `cbf5e9e`, `c081622`, `391139a`, and all other remote branches.

The only conformance fixtures present are:
- `tests/conformance/genesis-0.json` — 9 cases (genesis-0)
- `tests/conformance/genesis-1.json` — 20 cases (genesis-1)

**Implication:** The 17 fixtures cannot be reviewed because they do not exist. Furthermore, Gate 2 Section 20 itself states its fixtures "define semantic expectations, not a claim that an executable runner or compiler currently exists." Even if the file existed, Section 20 fixtures are explicitly not implementation evidence.

**Evidence status:** NOT RUN (file absent); the claim of 17 fixtures is unverifiable from the repository.

---

## 6. Acceptance criteria checklist (Gate 2 Section 25) — adversarial verification

Gate 2 Section 25 lists 13 checkboxes required before presenting Gate 2 for owner approval. My assessment:

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Every rule in Sections 1–19 internally consistent and normative where marked | REVIEW REQUIRED | Internal review not performed by an independent party; cross-references to unowned Gate 1/Gate 6 items create inconsistencies |
| 2 | Abstract place model and overlap relation independently reviewed | REVIEW REQUIRED | G2-04 disposition exists but reviewer unauthenticated |
| 3 | Borrow-checking algorithm, fixed-point rules, joins, loops, exit behavior, provenance, temporary liveness independently reviewed | REVIEW REQUIRED | G2-01, G2-R3 dispositions; reviewer unauthenticated; no proof artifact |
| 4 | H0 may-live algorithm's conservative false-positive boundary explicitly accepted | NOT RUN | No owner acceptance recorded; Section 11.13 documents it but no acceptance evidence |
| 5 | Reborrowing, suspension, parent resumption unambiguous | REVIEW REQUIRED | G2-02 disposition; Section 9 defined but no source syntax to bind to |
| 6 | Lifetime constraints and escape rules reconciled with Gate 1 | BLOCKED | Gate 1 unapproved; syntax not frozen |
| 7 | Partial move, initialization, cleanup state transitions unambiguous | REVIEW REQUIRED | Sections 4–5, 17 defined but not implemented or tested |
| 8 | Copy and generic constraints reconciled with Gate 1 | BLOCKED | Gate 1 unapproved; Section 6 defers generic constraint syntax to Gate 1 |
| 9 | Seq.get and collection invalidation reconciled with Gate 1 | BLOCKED | Gate 1 unapproved; Seq type does not exist in implementation |
| 10 | Allocation failure, emergency error representation, failure atomicity operationally specified | REVIEW REQUIRED | Sections 15–16 specify but do not implement; no failure-injection runner |
| 11 | Assignment reservations prevent RHS invalidation; released on every recoverable exit | REVIEW REQUIRED | Section 16 defines but does not implement; Fixtures X1/X2/P not executable |
| 12 | Recursive cleanup has max graph depth, fixed-capacity stack, defined exhaustion behavior | REVIEW REQUIRED | Sections 14, 28 define but no proof, no implementation, no concrete depth value |
| 13 | Cleanup guarantees distinguish recoverable failures, fatal exhaustion, unrecoverable faults | REVIEW REQUIRED | Section 17 distinguishes but does not implement |
| 14 | Recursive storage and cleanup bounded; no unbounded native recursion | REVIEW REQUIRED | Section 14.3 asserts but does not prove |
| 15 | Every fixture in Section 20 has agreed executable representation under Gate 9 | NOT RUN | `gate2-fixtures.md` absent; Section 20.1 states fixtures are not implementation claims |
| 16 | All 12 independent review findings have documented disposition and follow-up review | REVIEW REQUIRED | Dispositions exist (G2-R1..R5 follow-up) but reviewer unauthenticated; follow-up review outstanding per Section 26 |
| 17 | No unresolved critical soundness ambiguity remains | NOT RUN | Cannot be determined without independent review |
| 18 | Exact reviewed specification commit identified | PASS | `cbf5e9e573dd1debaed0fccde40d2346f0998c8a` |
| 19 | Project owner explicitly approves Gate 2 | OWNER APPROVAL REQUIRED | Not yet done |

**Overall:** Of 19 criteria, only 1 is PASS (commit identification). 1 is OWNER APPROVAL REQUIRED (by definition, not yet done). The remaining 17 are REVIEW REQUIRED, BLOCKED, or NOT RUN.

---

## 7. Summary of findings vs. reported remediations

| Reported finding | Claimed status | Independent assessment | Evidence status |
|---|---|---|---|
| F01: Complete owning-root depth validation | Addressed | Partially specified; no concrete depth value, no depth-computation function, no implementation, no fixtures | NOT RUN |
| F03: Cleanup-stack capacity proof | Addressed | Asserted but not proven; no formal proof artifact; no frame bound; no implementation | REVIEW REQUIRED |
| F04: Resource-limit query APIs | Addressed | API spelling deferred to Gate 1; Gate 6 queries on separate branch; no implementation | REVIEW REQUIRED |
| F05: Ownership-preserving Seq.push failure | Addressed | Seq type and push do not exist; no injection facility; no runner; no fixtures | NOT RUN |
| F06: Fallible operations after source moves | Addressed | Concept not formally defined in spec; no move syntax; no implementation | NOT RUN |
| F07: Reference-parameter provenance | Addressed | CFG-level provenance defined; source-level parameter syntax not owned by Gate 2; no implementation | REVIEW REQUIRED |

---

## 8. Unresolved objections and gaps

1. **Branch mismatch:** `gate2-spec-remediation` does not exist. The reviewed commit `cbf5e9e` is on `rabbitc-memory-resource-model-rev3`, whose parent is `c081622` (`rabbitc-host-profile`), not `87e2b51`. The user's reported work location, base commit, and branch are inaccurate.

2. **Missing fixtures:** `tests/conformance/gate2-fixtures.md` (17 claimed fixtures) does not exist anywhere in the repository.

3. **Spec describes unimplemented features:** Gate 2 specifies `Seq<T>`, `push`, `get`, references, `Result<Unit, Error>`, `open_file`, `read_data`, `write_output`, allocation-failure injection, and cleanup stacks. None exist in the Rust seed compiler (which supports only Int/Bool bindings, echo, Genesis 0/1 control flow).

4. **Unauthenticated independent review:** The G2-R1 through G2-R5 follow-up review dispositions are recorded in Section 23.2, but the specification itself states the reviewer's "author identity, qualifications and independence are not authenticated by this repository record." Follow-up review of the rev3 revision is "outstanding" per Section 26.

5. **Cross-gate fragmentation:** `RABBITC_RUNTIME_INTERFACE.md` (Gate 6) exists only on `rabbitc-runtime-interface` (`391139a`), not on the reviewed Gate 2 commit. Gate 2 Section 27 depends on Gate 6 definitions that are not in the reviewed artifact.

6. **No executable conformance runner:** Section 20.1 explicitly states its fixtures "define semantic expectations, not a claim that an executable runner or compiler currently exists." No runner exists.

7. **Gate 2 depends on unapproved Gate 1:** Multiple sections defer syntax, API spelling, and lifetime grammar to Gate 1, which is unapproved.

---

## 9. Overall determination

**Gate 2 is NOT approved.** It fails multiple mandatory D9 criteria:

- No reviewable specification that is complete and self-contained (depends on Gate 1 and Gate 6 artifacts not in the reviewed commit).
- No independent technical review with authenticated reviewer (G2-R1..R5 unauthenticated; follow-up review outstanding).
- No explicit project-owner approval.
- Missing evidence treated as not-passing (per review mandate): 17 of 19 Section 25 criteria are not PASS.
- The 17 claimed conformance fixtures do not exist.

**Recommendation:** REJECT Gate 2 for approval at this time. The following must be resolved before re-submission:

1. Consolidate all six Gate 2 files onto a single, reviewable branch (the reported `gate2-spec-remediation` branch does not exist; create it or identify the correct base).
2. Produce `tests/conformance/gate2-fixtures.md` with the 17 fixtures, tied to an executable conformance runner (Gate 9 responsibility).
3. Obtain Gate 1 (RCHP-1) approval, since Gate 2 depends on Gate 1 for reference syntax, lifetime grammar, Copy constraints, and query API spelling.
4. Reconcile Gate 2 Section 27 with Gate 6 (currently on a separate branch, itself a draft).
5. Complete an authenticated independent technical review of the revised Gate 2 specification; record the reviewer's identity, qualifications, and the exact reviewed commit SHA.
6. Address each objection in Section 8 with concrete specification text or implementation evidence.
7. Provide a formal proof or convincing argument for cleanup-stack capacity sufficiency (F03), or explicitly document the limitation as Section 21 does for soundness generally.

**Next milestone recommendation:** After the above are resolved, re-submit Gate 2 with the exact reviewed commit SHA, the independent review packet, and evidence for each Section 25 criterion. Do not begin compiler implementation until all nine D9 gates are separately approved (D9 is a sequencing rule, not implementation authorization).

---

**Reviewer attestation:** This review was conducted solely from the repository contents at the commits listed above. No project-owner approval is asserted or implied. No implementation was performed by the reviewer. AI-generated review is not independent human review; this report recommends, but does not authorize, any project-owner decision.