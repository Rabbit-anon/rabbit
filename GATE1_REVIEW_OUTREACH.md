# Gate 1 (RCHP-1) — Outreach Template for Independent Reviewers

Copy and customize this message when contacting a potential independent technical reviewer.

---

## Subject

Independent technical review requested: RABBIT Gate 1 (RCHP-1 Compiler-host Language Profile)

---

## Body

Hi [Name],

I'm reaching out because we need an **independent technical reviewer** for Gate 1 (RCHP-1 — Compiler-host Language Profile) of the RABBIT programming language project, and your background in [PL design / compilers / type systems / formal methods] makes you a good fit.

### What we need

An independent review of the Gate 1 language capability profile, documented in `spec/RABBITC_COMPILER_HOST_PROFILE.md` at commit `575e2e2` on branch `main` of https://github.com/Rabbit-anon/rabbit.git.

**Independence requirement:** You must not be the spec author or affiliated with the spec author's work on this project. Your identity and the exact commit SHA you review must be recorded in your written report.

### What you'd assess

The review packet covers eight areas: EBNF grammar implementability, type system soundness, numeric portability (checked Int + IEEE Float64), Text/Bytes implementability, and compatibility with Gates 2/3/4/6, plus conformance coverage. The full mandate is in `GATE1_REVIEW_PACKET.md`.

### Your deliverable

A short written report with:
1. Your name/handle and affiliation (if any)
2. The exact commit SHA reviewed
3. A findings list (severity, section/line, minimal counterexample, violated contract, proposed correction)
4. A disposition (PASS/FAIL/BLOCKED/NOT RUN) for each of 7 acceptance criteria
5. A recommendation: approve / approve with conditions / reject

### Time commitment

I estimate 2–6 hours depending on how deeply you engage with the open items (H0 function/type-system contracts, text/byte/collection contracts, remaining specification work, conformance fixtures).

### Materials

- Reviewer brief: `GATE1_REVIEWER_BRIEF.md`
- Full review packet: `GATE1_REVIEW_PACKET.md`
- Findings template: `GATE1_REVIEW_FINDINGS_TEMPLATE.md`
- Spec under review: `spec/RABBITC_COMPILER_HOST_PROFILE.md` @ commit `575e2e2`, branch `main`

### Next steps

If you're interested, let me know and I'll send you direct access to the repository and materials. There's no firm deadline; we can work around your schedule.

Thank you,

[Your name / Rabbit-anon]
Project owner, RABBIT
https://github.com/Rabbit-anon/rabbit.git

---

*End of outreach template.*
