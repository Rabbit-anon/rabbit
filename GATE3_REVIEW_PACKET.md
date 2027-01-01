# Gate 3 (Module/Import Contract) Independent Technical Review Packet

**Document ID:** G3-REVIEW-PACKET-001  
**Version:** 1.0  
**Date:** 2027-01-01  
**Spec under review:** `spec/RABBITC_ARCHITECTURE_AND_REQUIREMENT.md` (Sections 4.1, 5, 13.4)  
**Commit under review:** `581f6fc` on branch `main`  
**Repository:** https://github.com/Rabbit-anon/rabbit.git  

---

## 1. Purpose

Independent technical review input for Gate 3 (D9 prerequisite 3 of 9 — Module/import contract). The reviewer must not be the spec author. Reviewer identity and exact commit SHA must be recorded.

---

## 2. Owner approval status

Gate 3 is **not approved** — architecture proposal status. Project owner approval is required after independent review.

---

## 3. Reviewer mandate

The reviewer should return findings with: **severity, exact section/line, a minimal counterexample, the violated contract, and a proposed correction.**

At minimum, assess:

### Module identity and resolution (Section 4.1)

1. Is module identity defined independently of source spelling (binding identity must not be represented solely by source spelling)?
2. Is import resolution deterministic using an explicit search path and project manifest?
3. Are duplicate module identities, missing modules, disallowed import cycles, and path escapes detected?
4. Is the exact dependency graph recorded in the build manifest?
5. Is source discovery explicit (root list or manifest) without inferring project membership from arbitrary directory enumeration?
6. Are paths canonicalized and validated before opening files, rejecting traversal outside allowed roots?
7. Is case-sensitivity and Unicode normalization behavior defined for module names and paths before stabilization?
8. Is diagnostic ordering deterministic when parsing/resolving multiple source units fails?
9. Is phase order correct: source discovery → lexing/parsing → module graph resolution → declaration collection/name resolution?

### Language capability requirements (Section 5)

10. Is the module/import system P0 (compiler-host blocker) correctly prioritized?
11. Are module identity, visibility, import syntax, deterministic resolution, cycles, and duplicate definitions specified as required contracts?
12. Is the module system treated as a language prerequisite, not present in Genesis 1?

### Open decisions (Section 13.4)

13. Is module identity, import syntax, visibility, and cycle policy identified as an open decision requiring explicit resolution?

---

## 4. Cross-gate dependencies

| Dependency | Gate | Status |
|------------|------|--------|
| Profile selection and CLI | Gate 1 | Owner-approved, pending independent review |
| Visibility and `pub` rules | Gate 1 | Owner-approved |
| Trait coherence across modules | Gate 1 / Gate 2 | Unapproved (dependent) |
| Path containment and symlink handling | Gate 4 | Unapproved |
| Deterministic graph ordering for diagnostics | Gate 1 | Specified |
| Conformance fixtures for modules | Gate 9 | Unapproved |

---

## 5. Reviewer output requirements

1. Reviewer identity (name/handle, affiliation) — must not be the spec author
2. Exact commit SHA reviewed (`581f6fc` on `main`, or noted deviation)
3. Findings list with severity, section/line, counterexample, violated contract, proposed correction
4. Recommendation: Approve Gate 3 / Approve with conditions / Reject

---

## 6. Non-authorization

Gate 3 approval approves only the module/import contract. It does not authorize compiler implementation, seed expansion, runtime implementation, Genesis 2, merge, release, or deployment. D9 requires all 9 gates separately approved before implementation may begin.