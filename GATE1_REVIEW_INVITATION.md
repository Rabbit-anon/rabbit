# Gate 1 (RCHP-1) — Independent Technical Review Invitation

**Repository:** https://github.com/Rabbit-anon/rabbit.git  
**Review packet:** `GATE1_REVIEW_PACKET.md`  
**Spec under review:** `spec/RABBITC_COMPILER_HOST_PROFILE.md`  
**Commit under review:** `575e2e2` on branch `main`  
**Review packet date:** 2027-01-01  

---

## Role needed: Independent technical reviewer

We are seeking an **independent technical reviewer** to perform the Gate 1 (RCHP-1 — Compiler-host Language Profile) independent technical review.

**Eligibility:** The reviewer must **not** be the spec author. The spec author/proponent cannot serve as the independent reviewer (conflict of interest). The reviewer's identity and the exact commit SHA reviewed must be recorded.

## What is being reviewed

The full Gate 1 proposal in `spec/RABBITC_COMPILER_HOST_PROFILE.md` at commit `575e2e2` on branch `main`. The review packet (Section 2) maps each of 28 sections to its status: specified, owner-approved, open items, or proposed. Sections with open items include H0 function/type-system contracts (5), text/byte/collection contracts (6), remaining Gate 1 specification work (11), and conformance fixtures (12).

Owner-approved decisions (packet Section 3) are settled and should not be re-litigated unless a technical error is found — e.g., H0/H1 boundary, `profile RCHP-1;` syntax, `--profile` CLI spelling, checked Int arithmetic, IEEE Float64, `let`/`var` bindings, exhaustive matching, restricted generics/traits, and more.

## Reviewer mandate (packet Section 4)

At minimum, assess:

1. **EBNF grammar** (Section 25): unambiguous, bounded lookahead, consistent with lexical rules; generic-call vs. comparison operators, record construction, match, if blocks, pattern parsing.
2. **Type system soundness** (Sections 17–18): H0 types, inference, generic constraints, trait coherence, orphan rules, exhaustive matching — sound and implementable?
3. **Numeric portability** (Sections 13.2, 13.3, 17): checked Int and IEEE Float64 portable and fully testable across approved targets?
4. **Text/Bytes implementability** (Sections 6, 15.4, 19.2): implementable without hidden compiler-only privileges?
5. **Gate 2 compatibility** (Sections 5, 13.5, 13.7, 28): var parameters, mutation, Seq.get, recursive types, error propagation reconcilable without weakening safety?
6. **Gate 3 compatibility** (Sections 20, 22): module visibility, trait coherence, deterministic diagnostics, project compilation consistent with Gate 3?
7. **Gate 4/6 compatibility** (Sections 7, 19.3): capability-based I/O signatures implementable without violating Gate 4/6 authority boundaries?
8. **Conformance coverage** (Sections 9, 21.3): positive, negative, boundary, and Genesis 0/1 regression cases? Unresolved dependencies isolated to Gates 2–9?

## Gate 1 acceptance criteria (packet Section 5)

Gate 1 is ready for owner approval only when **all** are true:

- [ ] The H0/H1 boundary is coherent and implementable.
- [ ] All H0 syntax and semantics are specified or explicitly delegated to a named prerequisite gate with no ambiguity about ownership.
- [ ] No H0 feature depends on an unspecified compiler-only privilege.
- [ ] The profile can express a multi-module compiler, its AST/IR structures, diagnostics and tests.
- [ ] Profile selection and compatibility are explicit.
- [ ] Conformance fixtures and negative/boundary test requirements are defined.
- [ ] The technical review has no unresolved blocking issue.

## What the reviewer must produce (packet Section 9)

1. **Reviewer identity** (name/handle, organizational affiliation if any).
2. **Exact commit SHA reviewed** (must be `575e2e2` on `main`, or a noted deviation).
3. **Findings list** — each finding: severity, exact section/line, a minimal counterexample, the violated contract, and a proposed correction.
4. **Disposition of each acceptance criterion** in Section 5 (PASS / FAIL / BLOCKED / NOT RUN).
5. **Recommendation**: Approve Gate 1 as a whole / Approve with conditions / Reject.

## What Gate 1 approval does NOT authorize (packet Section 8)

Gate 1 approval approves **only** the language capability contract. It does not authorize RABBITC compiler implementation, seed expansion, runtime/standard-library implementation, Genesis 2, merge, release, or deployment. D9 remains in force: all nine technical gates require separate reviewable specifications, technical review, and explicit project-owner approval before RABBITC implementation may begin.

## How to respond

If you are able to serve as the independent reviewer, please confirm:

1. Your identity and affiliation (if any).
2. That you are not the spec author and have no conflict of interest.
3. Your availability and expected review timeframe.

Upon confirmation, you will be given access to the repository at commit `575e2e2` on branch `main` and the full review packet. Your written review findings (per Section 9 above) are the deliverable.

---

*End of invitation.*
