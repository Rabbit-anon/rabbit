# Gates 7, 8, 9 — Status and Prerequisites

**Date:** 2027-01-01  
**Commit:** 581f6fc on `main`  

---

## Gate 7 — Seed Manifest

**Status:** Not approved as a technical gate.  
**Existing artifact:** `spec/RABBITC_BOOTSTRAP_DECISION_RECORD.md` (RBDR-0001) — D6-D8 approved as **governance decisions only**, not as a technical gate specification.

### What exists
- Bootstrap stages B0-B5 defined in RBDR-0001 and `RABBITC_ARCHITECTURE_AND_REQUIREMENTS.md` Section 6
- Multi-platform target policy approved 2026-12-31
- Bootstrap decision requirements listed in Section 6.1

### What is missing (needed before Gate 7 review packet can be prepared)
- A normative seed manifest specification: exact Rust components, supported profile, pinned toolchain, artifact chain, and retirement mapping
- Gate 7 acceptance criteria checklist
- Independent technical review

### Dependencies
- Gate 1 (compiler-host profile) must be approved first — the seed manifest references the profile the seed supports
- Gate 5 (backend/ABI) must be approved — artifact format and target are Gate 5 concerns
- Gate 8 (reproducible build) must be approved — build inputs and provenance are Gate 8 concerns

---

## Gate 8 — Reproducible-Build Design

**Status:** Not approved as a technical gate.  
**Existing artifact:** `spec/RABBITC_BOOTSTRAP_DECISION_RECORD.md` (RBDR-0001) — D8 approved as **governance decision only**, not as a technical gate specification.  
**Related:** `RABBITC_ARCHITECTURE_AND_REQUIREMENTS.md` Section 6.3 (trust and reproducibility) — architecture proposal, not a frozen gate specification.

### What exists
- Build input pinning, deterministic builds, provenance verification requirements (Section 6.3)
- Bootstrap comparison and artifact hash comparison (B4 stage)
- Clean offline build requirements

### What is missing (needed before Gate 8 review packet can be prepared)
- A normative reproducible-build design specification: deterministic build inputs, normalization rules, provenance verification format, toolchain pinning requirements
- Gate 8 acceptance criteria checklist
- Independent technical review

### Dependencies
- Gate 5 (backend/ABI) — artifact format and versioning
- Gate 6 (runtime interface) — runtime behavior must be reproducible

---

## Gate 9 — Conformance Plan

**Status:** Not approved as a technical gate.  
**Existing artifacts:**
- `tests/conformance/genesis-0.json` — 9 conformance cases (format v1)
- `tests/conformance/genesis-1.json` — 20 conformance cases (format v1)
- `tests/schema/conformance.schema.json` — JSON schema v1
- `tests/conformance/gate2-fixtures.md` — PROPOSED specification (NOT evidence, NOT executable)
- `.github/workflows/conformance.yml` — CI workflow for conformance tests

### What exists
- Conformance format v1 schema
- Genesis 0 and Genesis 1 fixture files
- CI workflow for running conformance tests
- Gate 2 fixtures specification (proposed, not executable)

### What is missing (needed before Gate 9 review packet can be prepared)
- A normative conformance plan specification: complete source-to-native conformance and end-to-end validation matrix
- Executable conformance runner (D9-blocked until all 9 gates approved)
- Gate 2 fixtures turned into executable conformance cases
- Negative, boundary, and cross-profile regression fixtures for all gates
- Acceptance thresholds for conformance

### Dependencies
- Gates 1-8 must be approved first — Gate 9 defines conformance for the approved language
- D9 blocks executable runner implementation until all 9 gates are approved

---

## Prerequisite chain for Gates 7-9

```
Gate 1 (approved, pending review)
    → Gate 7 (seed manifest needs profile)
    → Gate 8 (reproducible build needs backend artifact format)
Gate 5 (backend/ABI, unapproved)
    → Gate 7 (artifact chain)
    → Gate 8 (build inputs)
Gate 6 (runtime interface, unapproved)
    → Gate 8 (runtime reproducibility)
All Gates 1-8
    → Gate 9 (conformance plan for approved language)
    → Executable conformance runner (D9-unblocked)
    → Compiler implementation (D9-unblocked)
```