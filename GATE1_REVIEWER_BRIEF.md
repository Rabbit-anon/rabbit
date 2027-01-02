# Gate 1 (RCHP-1) — Independent Technical Reviewer Brief

**Repository:** https://github.com/Rabbit-anon/rabbit.git  
**Review packet:** `GATE1_REVIEW_PACKET.md`  
**Invitation:** `GATE1_REVIEW_INVITATION.md`  
**Spec under review:** `spec/RABBITC_COMPILER_HOST_PROFILE.md`  
**Commit under review:** `575e2e2` on branch `main`  

---

## 1. Who you are (eligibility)

You are an **independent technical reviewer** for Gate 1 (RCHP-1 — Compiler-host Language Profile).

**You must NOT be the spec author.** The spec author/proponent cannot serve as the independent reviewer. Your identity and the exact commit SHA you reviewed must be recorded in your written report.

No affiliation with the Rabbit project authorship is required or expected. Relevant experience: programming language design, compiler implementation, type systems, formal semantics, or software verification.

---

## 2. What you are reviewing

The full Gate 1 proposal in `spec/RABBITC_COMPILER_HOST_PROFILE.md` at commit `575e2e2` on branch `main`. The review packet (`GATE1_REVIEW_PACKET.md`, Section 2) maps each of 28 sections to a status:

| Status | Meaning |
|--------|---------|
| Specified | Section content is complete in the spec |
| Owner-approved | Decisions settled by the project owner; do not re-litigate unless you find a technical error |
| Proposed | Draft content open for your assessment |
| Open items | Normative answers still needed before Gate 1 approval |

Sections with **open items** include H0 function/type-system contracts (§5), text/byte/collection contracts (§6), remaining Gate 1 specification work (§11), and conformance fixtures (§12).

Owner-approved decisions (packet §3) are settled — e.g., H0/H1 boundary, `profile RCHP-1;` syntax, `--profile` CLI spelling, checked Int arithmetic, IEEE Float64, `let`/`var` bindings, exhaustive matching, restricted generics/traits.

---

## 3. Your mandate (packet §4)

At minimum, assess:

| # | Area | Spec sections | Key questions |
|---|------|--------------|---------------|
| 1 | EBNF grammar | §25 | Unambiguous? Bounded lookahead? Consistent with lexical rules? Generic-call vs. comparison operators, record construction, match, if blocks, pattern parsing. |
| 2 | Type system soundness | §17–18 | H0 types, inference, generic constraints, trait coherence, orphan rules, exhaustive matching — sound and implementable? |
| 3 | Numeric portability | §13.2, §13.3, §17 | Checked Int and IEEE Float64 portable and fully testable across approved targets? |
| 4 | Text/Bytes implementability | §6, §15.4, §19.2 | Implementable without hidden compiler-only privileges? |
| 5 | Gate 2 compatibility | §5, §13.5, §13.7, §28 | Var parameters, mutation, Seq.get, recursive types, error propagation reconcilable without weakening safety? |
| 6 | Gate 3 compatibility | §20, §22 | Module visibility, trait coherence, deterministic diagnostics, project compilation consistent with Gate 3? |
| 7 | Gate 4/6 compatibility | §7, §19.3 | Capability-based I/O signatures implementable without violating Gate 4/6 authority boundaries? |
| 8 | Conformance coverage | §9, §21.3 | Positive, negative, boundary, and Genesis 0/1 regression cases? Unresolved dependencies isolated to Gates 2–9? |

Cross-gate dependencies (packet §7) must be accurately isolated, not silently assumed.

---

## 4. Gate 1 acceptance criteria (packet §5)

Gate 1 is ready for owner approval only when **all** are true:

- [ ] The H0/H1 boundary is coherent and implementable.
- [ ] All H0 syntax and semantics are specified or explicitly delegated to a named prerequisite gate with no ambiguity about ownership.
- [ ] No H0 feature depends on an unspecified compiler-only privilege.
- [ ] The profile can express a multi-module compiler, its AST/IR structures, diagnostics and tests.
- [ ] Profile selection and compatibility are explicit.
- [ ] Conformance fixtures and negative/boundary test requirements are defined.
- [ ] The technical review has no unresolved blocking issue.

For each criterion, record PASS / FAIL / BLOCKED / NOT RUN.

---

## 5. What Gate 1 approval does NOT authorize (packet §8)

Gate 1 approval approves **only** the language capability contract. It does not authorize:

- RABBITC compiler implementation
- Seed expansion
- Runtime/standard-library implementation
- Genesis 2
- Merge, release, or deployment

D9 remains in force: all nine technical gates require separate reviewable specifications, technical review, and explicit project-owner approval before RABBITC implementation may begin.

---

## 6. Your deliverable (packet §9)

You must produce a written report containing:

1. **Reviewer identity** — name/handle, organizational affiliation if any.
2. **Exact commit SHA reviewed** — must be `575e2e2` on `main`, or a noted deviation.
3. **Findings list** — each finding: severity, exact section/line, a minimal counterexample, the violated contract, and a proposed correction.
4. **Disposition of each acceptance criterion** in Section 5 (PASS / FAIL / BLOCKED / NOT RUN).
5. **Recommendation** — Approve Gate 1 as a whole / Approve with conditions / Reject.

Use the template in `GATE1_REVIEW_FINDINGS_TEMPLATE.md` if helpful.

---

## 7. How to submit

Submit your written report to the project owner (GitHub: Rabbit-anon, repo: https://github.com/Rabbit-anon/rabbit.git). There is no deadline imposed by this brief; the project owner will acknowledge receipt and next steps.

---

## 8. Reference files in the repository

- `GATE1_REVIEW_PACKET.md` — full review packet (authoritative)
- `GATE1_REVIEW_INVITATION.md` — invitation summary
- `GATE1_REVIEW_FINDINGS_TEMPLATE.md` — structured findings template
- `spec/RABBITC_COMPILER_HOST_PROFILE.md` — spec under review (commit `575e2e2`, branch `main`)
- `spec/GATE1_REVIEW_PACKET.md` / `GATE1_REVIEW_PACKET.md` locations may vary; see repository root

---

*End of reviewer brief.*
