# Gate 4 (Filesystem/Process Contract) Independent Technical Review Packet

**Document ID:** G4-REVIEW-PACKET-001  
**Version:** 1.0  
**Date:** 2027-01-01  
**Spec under review:** `spec/RABBITC_ARCHITECTURE_AND_REQUIREMENTS.md` (Sections 7, 7.1, 8)  
**Commit under review:** `581f6fc` on branch `main`  
**Repository:** https://github.com/Rabbit-anon/rabbit.git  

---

## 1. Purpose

Independent technical review input for Gate 4 (D9 prerequisite 4 of 9 — Filesystem/process contract). The reviewer must not be the spec author. Reviewer identity and exact commit SHA must be recorded.

---

## 2. Owner approval status

Gate 4 is **not approved** — architecture proposal status. Project owner approval is required after independent review.

---

## 3. Reviewer mandate

The reviewer should return findings with: **severity, exact section/line, a minimal counterexample, the violated contract, and a proposed correction.**

At minimum, assess:

### Runtime, OS and target boundary (Section 7)

1. Are compiler process APIs (arguments, environment allowlist, I/O streams, exit codes) distinguished from compiler filesystem authority and program runtime APIs?
2. Is the native platform boundary (ABI, system calls, executable format, loader, linker, platform services) distinguished?
3. Is filesystem host contract defined for root containment, path canonicalization, symlink/junction handling, case sensitivity, race behavior, and atomic replacement guarantees?
4. Is the strongest supported guarantee documented per target, with failure behavior when unavailable?
5. Is failed compilation guaranteed not to leave a partial artifact advertised as successful?

### Filesystem host contract and acceptance (Section 7.1)

Before file APIs are stabilized, the host boundary must specify:

6. How an authorized root is represented and canonicalized (Windows drive paths, UNC paths, POSIX paths, platform-specific separators)?
7. Whether symlinks, Windows junctions, and reparse points are followed, rejected, or resolved under a race-resistant policy?
8. Case sensitivity and Unicode normalization behavior for path identity?
9. How path traversal and TOCTOU escapes are prevented when opening source files and creating outputs?
10. How temporary outputs are created, how final replacement is attempted, and what atomicity/durability guarantee is provided?
11. What happens when atomic replacement is unavailable, file is locked, permissions change, disk space exhausted, or process interrupted?
12. Whether an existing successful artifact is preserved after any failed compile or failed replacement?

Required conformance tests:
13. Traversal attempts
14. Symlink/junction escapes
15. Case-colliding paths on supported filesystems
16. Concurrent path substitution (where testable)
17. Interrupted writes
18. Locked destinations
19. Out-of-space simulation (where available)
20. Replacement failure
21. The compiler must never report success for a partial artifact
22. Platform-specific guarantees documented, not generalized across all filesystems

### Security and robustness (Section 8)

23. Bounded source size, token count, nesting depth, AST/IR node count, compile time and memory use with configurable limits and deterministic failure diagnostics?
24. No stack overflow from deeply nested source or malformed input?
25. No path traversal or writes outside explicitly granted output roots?
26. No shell command construction from source-controlled strings?
27. No implicit network access?
28. No deserialization of untrusted compiler artifacts without validation and size limits?
29. Every IR invariant validated before optimization and code generation?
30. Atomic output replacement or equivalent safe write strategy?
31. Compiler crashes, resource exhaustion, invalid source, I/O errors and internal invariant failures distinguishable?

---

## 4. Cross-gate dependencies

| Dependency | Gate | Status |
|------------|------|--------|
| Profile selection | Gate 1 | Owner-approved, pending independent review |
| Capability-based I/O surface | Gate 1 / Gate 2 | Unapproved (dependent) |
| Path canonicalization and containment | Gate 4 (this gate) | — |
| Operation-admission/commit boundary | Gate 6 | Unapproved (dependent) |
| Conformance fixtures for filesystem | Gate 9 | Unapproved |

---

## 5. Reviewer output requirements

1. Reviewer identity (name/handle, affiliation) — must not be the spec author
2. Exact commit SHA reviewed (`581f6fc` on `main`, or noted deviation)
3. Findings list with severity, section/line, counterexample, violated contract, proposed correction
4. Recommendation: Approve Gate 4 / Approve with conditions / Reject

---

## 6. Non-authorization

Gate 4 approval approves only the filesystem/process contract. It does not authorize compiler implementation, seed expansion, runtime implementation, Genesis 2, merge, release, or deployment. D9 requires all 9 gates separately approved before implementation may begin.