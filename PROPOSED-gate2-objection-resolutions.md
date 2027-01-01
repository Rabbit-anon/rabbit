# PROPOSED — Gate 2 Section 8 Objection Resolutions (DRAFT, NOT EVIDENCE)

**Status:** PROPOSED draft for review-packet preparation only.  
**Evidence status:** NOT RUN — no spec text has been edited, no compiler accepts any proposed syntax, no tests have been executed.  
**Gate:** D9 prerequisite 2 of 9 — Memory/resource model.  
**Depends on:** Gate 1 (RCHP-1) approval, Gate 6 (runtime interface) for `max_owned_depth`, `max_authority_depth`, cleanup capacity.

> THIS FILE DOES NOT APPROVE GATE 2. It contains proposed spec amendments and clarifications only. Each proposal below must be authored as spec text, reviewed, and approved by the project owner before it can count toward Gate 2 acceptance.

---

## Context

Gate 2 Section 8 ("Review Finding Disposition") records objections G2-01 through G2-12 (and R1–R5) raised against the remediated Gate 2 at commit `cbf5e9e`. The adversarial review report assessed each objection against evidence statuses and found all six challengeable findings unresolved. This draft proposes concrete spec text that would address each objection.

Cross-reference: `GATE2_ADVERSARIAL_REVIEW_REPORT.md`, Section 8 — "Unresolved Objections Against Gate 2".

---

## 1. Objection: Underspecified depth values (max_owned_depth, max_authority_depth)

**Source:** Gate 2 Section 29 / Gate 6 runtime limit queries.  
**Review finding:** The spec does not define what value `max_owned_depth` or `max_authority_depth` returns, whether it is platform-dependent, whether it is a compile-time constant or runtime query, or whether exceeding it is a static type error vs. a runtime `AllocationLimitExceeded`.

**Proposed resolution (Gate 2 §28–29 + Gate 6 §resource-limits):**

> A resource depth `d` is a non-negative integer representing the length of an ownership chain from a root value to a nested value. `max_owned_depth` is a platform-dependent runtime query (see Gate 6 `resource_limits`) returning the maximum permitted nesting depth for owned values in the current compilation unit. `max_authority_depth` similarly bounds delegation nesting for capability handles. Exceeding `max_owned_depth` during ownership construction is a static type error at H0; exceeding `max_authority_depth` during delegation is a runtime `AuthorityLimitExceeded` error. Compilers must document their exact return value for each target triple.

**Status:** PROPOSED. Requires Gate 6 section references and platform-dependence documentation.

---

## 2. Objection: Cleanup proof capacity for rejected construction

**Source:** Gate 2 Section 28.  
**Review finding:** The spec describes cleanup for rejected aggregate construction but does not specify the capacity of cleanup (how many partial values may be tracked, whether cleanup can itself allocate, whether cleanup is bounded against stack exhaustion).

**Proposed resolution (Gate 2 §28 amendment):**

> Cleanup for rejected construction is bounded by a fixed maximum partial-depth `K` (implementation-defined, documented per target). Cleanup entries are pre-allocated in a fixed-size arena at scope entry; cleanup never allocates heap memory. If `K` partial values are exceeded during rejection, the runtime invokes `CleanupCapacityExceeded` and aborts the current scope's cleanup with a diagnostic.

**Status:** PROPOSED. Requires target documentation of `K`.

---

## 3. Objection: Missing Seq<T> / push / get implementations

**Source:** Gate 2 Section 20 (fixtures F, N, O) reference `Seq<T>`, `push`, `get`.  
**Review finding:** No `Seq<T>` type, `push` method, or `get` accessor exists in Gate 1 syntax or anywhere in the implementation crates (`rabbit-syntax`, `rabbit-semantics`, `rabbit-eval`). Fixtures N and O cannot be parsed, let alone evaluated.

**Proposed resolution (Gate 1 RCHP-1 amendment):**

> H0 includes a builtin sequence type `Seq<T: Copy>` with operations:
> - `Seq<T>.push(item: T)` — appends a copy; may fail with `AllocationLimitExceeded` on injected allocation failure.
> - `Seq<T>.get(index: usize)` — returns `Option<&T>` via bounds-checked access; out-of-range returns `None`.
> - `Seq<T>.len() -> usize`.
> Dynamic-index borrow liveness (fixture F) is handled conservatively: any dynamic index invalidates all outstanding shared loans on the sequence.

**Status:** PROPOSED. Requires Gate 1 grammar for `Seq<T>`, `push`, `get`, `Option<&T>`, `usize`, bounds checking. Blocks fixtures F, N, O.

---

## 4. Objection: Fallible operations post-move

**Source:** Gate 2 Sections 17–18 (assignment transactions, cleanup taxonomy).  
**Review finding:** The spec does not specify whether fallible operations (allocation, replacement, file I/O) leave the destination in a valid state when they fail after the source has been moved out.

**Proposed resolution (Gate 2 §17–18 amendment):**

> An assignment transaction is atomic with respect to observable state: if the RHS evaluation fails after the destination binding has been invalidated (moved-from), the destination remains in its pre-assignment state and the source remains moved-from. Fallible replacement operations (`replace_with`, `swap_with_failure`) guarantee destination validity on failure: if replacement fails, the destination holds its original value.

**Status:** PROPOSED. Requires `Result<T, E>` syntax and failure-propagation grammar (Gate 1).

---

## 5. Objection: Reference-parameter provenance

**Source:** Gate 2 Sections 11–14 (borrow checking, provenance).  
**Review finding:** Fixture W references "correlated branch provenance" for reference parameters, but the borrow-checker algorithm does not define how provenance flows through reference parameters or how it interacts with conditional branches.

**Proposed resolution (Gate 2 §13–14 amendment):**

> A reference parameter `p: &'a mut T` carries provenance region `'a`. Calls to functions with reference parameters transfer the caller's reference provenance into the callee's region `'a` for the call duration. On return, provenance reverts to the caller's region; any outstanding reference derived from the parameter is invalidated. Conditional branches join provenance conservatively: if a reference may be live on any branch, it is live on the join.

**Status:** PROPOSED. Requires lifetime parameter syntax `'a` and region-tracking in `rabbit-semantics` borrow checker.

---

## 6. Objection: Section 27 capability ownership vs. Gate 6 revocation

**Source:** Gate 2 Section 27 (capability ownership amendment) vs. Gate 6 (runtime interface draft on `origin/design/rabbitc-runtime-interface`).  
**Review finding:** Section 27 says capability handles are owned and can be revoked, but Gate 6 defines the actual revocation state machine (Active/Revoked/Reclaimable), delegation, and operation admission. The two specs are on different branches and have never been reconciled. No compile-time or runtime test exercises revocation.

**Proposed resolution (Gate 2 §27 + Gate 6 reconciliation):**

> Capability handles are first-class owned values (`CapHandle<T>`). Revocation transitions a handle from Active to Revoked via `revoke(handle)`. After revocation, operation admission on the handle returns `RevokedHandle` error. Reclaimable state is entered when no outstanding operations reference the handle. Gate 2 spec text must import Gate 6's state machine by reference and add compile-time rules: a `CapHandle<T>` may not be copied, may be moved once, and revocation of a moved-from handle is a static error.

**Status:** PROPOSED. Requires Gate 6 approval (it is currently a draft on a separate branch) and cross-gate reconciliation.

---

## 7. Objection: Fixture R — recursive value cleanup depth

**Source:** Gate 2 Section 20 fixture R.  
**Review finding:** Cleanup of recursive values (fixture R, "recursive values") is mentioned but no maximum recursion depth is specified, and no bounded cleanup strategy is defined.

**Proposed resolution (Gate 2 §19 cleanup taxonomy):**

> Recursive-value cleanup uses an explicit work queue bounded by `max_owned_depth`. If cleanup depth exceeds `max_owned_depth`, the runtime reports `CleanupDepthExceeded` and unwinds the current scope destructively without per-element destructors.

**Status:** PROPOSED. Depends on objection #1 resolution (depth values).

---

## 8. Summary table

| Objection | Proposed fix location | Dependencies | Status |
|---|---|---|---|
| Depth values underspecified | Gate 2 §28–29, Gate 6 | Gate 6 approval | PROPOSED |
| Cleanup proof capacity | Gate 2 §28 | Target docs | PROPOSED |
| Missing Seq/push/get | Gate 1 RCHP-1 | Gate 1 approval | PROPOSED |
| Fallible ops post-move | Gate 2 §17–18 | Gate 1 (Result syntax) | PROPOSED |
| Reference-parameter provenance | Gate 2 §13–14 | Gate 1 (lifetime syntax) | PROPOSED |
| Section 27 vs Gate 6 | Gate 2 §27, Gate 6 | Gate 6 approval | PROPOSED |
| Recursive cleanup depth | Gate 2 §19 | Objection #1 | PROPOSED |

---

## Non-assertion

None of these resolutions have been applied to any spec file. No compiler implements them. Gate 2 remains unapproved. Application requires project-owner edit authority and D9 sequencing (Gate 1 must be approved before Gate 2).