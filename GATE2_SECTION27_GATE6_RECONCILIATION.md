# Gate 2 Section 27 ↔ Gate 6 Reconciliation — Capability Ownership and Runtime Authority

**Status:** Reconciliation analysis document.  
**Evidence status:** NOT evidence of approval or implementation. This document identifies alignment, gaps, and required actions for reconciling Gate 2 Section 27 (capability ownership and revocation compatibility amendment) with Gate 6 (runtime authority and resource interface).  
**Dependencies:** Gate 1 (reference/lifetime syntax), Gate 2 (Section 27), Gate 4 (filesystem/process), Gate 6 (runtime interface), Gate 9 (conformance).

---

## 1. Purpose

Gate 2 Section 27 defines source-level ownership and cleanup obligations for access handles, authority records, and revocation handles. Gate 6 defines the concrete runtime representation, authority-record state machine, identity format, delegation, revocation algorithm, and operation admission boundary. This document reconciles the two specifications and identifies unresolved cross-gate work required before Gate 6 can be approved.

## 2. Entity mapping

| Gate 2 Section 27 concept | Gate 6 concept | Alignment status |
|---|---|---|
| Access handle — affine, non-Copy value permitting operations within one authority | Access handle — source-visible affine, non-Copy value naming one authority identity | **Aligned** |
| Authority record — runtime-managed state with opaque identity, scope, operations, constraints, parent identity, validity | Authority record — contains opaque authority identity, state (Active/Revoked), parent identity, resource scope, delegation constraints, quotas | **Aligned** |
| Revocation handle — affine, non-Copy value carrying exclusive right to revoke one authority and descendants | Revocation handle — source-visible affine, non-Copy value carrying unique H0 right to revoke one authority and descendants | **Aligned** |
| Moving transfers ownership obligation without changing identity | Moving preserves identity; no forgeable authority data | **Aligned** |
| Destroying access handle does not revoke | Access-handle destruction releases only that handle; does not revoke | **Aligned** |
| Destroying revocation handle synchronously revokes subtree | Revocation-handle destruction revokes subtree synchronously before cleanup completes | **Aligned** |
| Revocation is monotonic and idempotent | Revocation is monotonic and idempotent; Active → Revoked → Reclaimable | **Aligned** |
| Child scope/operations are subsets of parent | Delegation: child scope, operations, constraints no broader than parent | **Aligned** |
| Lineage is acyclic tree; depth checked before publication | Lineage graph is a tree; child at depth d+1 published only when d+1 <= MAX_AUTHORITY_DEPTH | **Aligned** |
| Revocation handle destruction is non-allocating, synchronous, non-reentrant, language-level non-failing | Revocation uses iterative DFS with pre-existing fixed-capacity work stack; non-allocating | **Aligned** |
| External resources separate from authority; revocation does not destroy owned resources | Authority handles and external resources distinct; revoking authority does not destroy separately owned resources | **Aligned** |

## 3. Gaps and unresolved cross-gate work

### 3.1 Gate 1 must validate reference/lifetime syntax and capability signatures

Gate 2 Section 27.2 specifies parameter modes `&'a T` (shared borrow) and `&'a mut T` (exclusive mutable borrow). Gate 1 Section 28 (capability-reference syntax reconciliation) adopts these forms provisionally, but:

- Gate 1 grammar validation of apostrophe-prefixed lifetime identifiers is outstanding (Gate 1 Section 25.7).
- Capability standard-library signatures (`IO.write_stdout<'a>`, `IO.read_file<'a>`, `Authority.revoke<'a>`) are provisional in Gate 1 Section 28 and require Gate 1 grammar review.
- Runtime limit query declarations (`RuntimeLimits.max_owned_depth`, `max_authority_depth`, `max_authority_records`, `max_revocation_work_items`) appear in both Gate 2 Section 29 and Gate 6 Section 10 and Gate 1 Section 28 — spelling must be consistent across all three.

**Required:** Gate 1 must complete grammar validation and freeze capability signatures before Gate 6 can be approved (Gate 6 Section 13: "Gate 1 must validate reference/lifetime syntax and public API declarations").

### 3.2 Gate 2 must approve affine handle ownership, borrow modes, and cleanup behavior

Gate 2 Section 27 defines these semantically, but Gate 2 itself remains pending full acceptance-criteria completion (Section 25 checklist items requiring independent review):

- [ ] Borrow-checking algorithm independently reviewed (G2 finding disposition outstanding)
- [ ] Lifetime constraints and escape rules reconciled with Gate 1 grammar
- [ ] Copy and generic constraints reconciled with Gate 1
- [ ] Seq.get and collection invalidation reconciled with Gate 1
- [ ] Recursive cleanup has documented maximum graph depth and pre-existing fixed-capacity work stack (Section 28/29 specify this; implementation not authorized)
- [ ] All 12 independent review findings have documented disposition

**Required:** Gate 2 acceptance criteria must be completed before Gate 6 can approve handle/borrow semantics (Gate 6 Section 13: "Gate 2 must approve affine handle ownership, borrow modes and cleanup behavior").

### 3.3 Gate 4 must define path/OS-handle binding and per-operation revalidation

Gate 2 Section 27.5 and Gate 6 Section 9 state that external resources are separate from authority, and Gate 4/6 must specify per-API whether authority is checked on open only or on every operation. Gate 6 Section 7 step 5 binds authority to the OS operation under Gate 4's path/handle rules. Gate 4 is unapproved.

**Required:** Gate 4 must define canonicalization, symlink/mount handling, path traversal resistance, and operation-admission/commit boundary (Gate 6 Section 8 notes operation admission is not by itself a TOCTOU defense).

### 3.4 Gate 5 must define ABI representation without exposing forgeable identities

Gate 6 Section 3 states identity MUST NOT be forgeable and raw record addresses MUST NOT be exposed. Gate 5 (backend/ABI) is unapproved and must define how opaque authority identities are represented at the ABI boundary without leakage.

**Required:** Gate 5 must define ABI representation and calling boundary without exposing forgeable identities (Gate 6 Section 13).

### 3.5 Gate 6 runtime limit query spelling must match Gate 2 Section 29 and Gate 1 Section 28

Gate 2 Section 29 names `RuntimeLimits.max_owned_depth() -> Int` as the public API. Gate 6 Section 10 lists four queries. Gate 1 Section 28 lists the same four. All three must use identical spelling and semantics before any gate can be approved.

**Required:** Cross-gate spelling consistency for `RuntimeLimits` query API names, return types, and stability guarantees.

### 3.6 Revocation work stack capacity

Gate 2 Section 28 requires rejected candidate construction to be bounded by `MAX_OWNED_DEPTH` with no allocation during cleanup. Gate 6 Section 6 requires revocation to use a pre-existing fixed-capacity work stack with capacity at least `MAX_AUTHORITY_DEPTH`. These are independent limits (owned-graph depth vs. authority lineage depth) and must both be provisioned before any authority is published.

**Required:** Gate 6 runtime must provision both `MAX_OWNED_DEPTH`-bounded cleanup capacity and `MAX_AUTHORITY_DEPTH`-bounded revocation work stack before publishing any authority. Gate 1 must expose both via `RuntimeLimits` queries.

### 3.7 Conformance fixtures under Gate 9

Gate 2 Section 27.7 lists 10 capability ownership fixtures. Gate 6 Section 12 lists 17 required conformance evidence areas. These must be turned into executable fixtures by Gate 9, which is unapproved. `tests/conformance/gate2-fixtures.md` (this repo) specifies the fixtures but is not executable evidence.

**Required:** Gate 9 must define executable fixtures covering all Section 27.7 and Section 12 cases, including failure injection at allocation points.

## 4. Required actions before Gate 6 approval

| # | Action | Owner gate | Status |
|---|---|---|---|
| 1 | Gate 1 completes grammar validation of `&`, `&mut`, `<'a>` lifetime syntax and freezes capability signatures | Gate 1 | NOT STARTED |
| 2 | Gate 2 completes acceptance criteria Section 25 (all 13 checkboxes; independent review findings disposed) | Gate 2 | IN PROCESS (owner approved; independent review outstanding) |
| 3 | Gate 2 Section 29 `max_owned_depth()` spelling reconciled with Gate 6 Section 10 and Gate 1 Section 28 | Gate 1 / Gate 2 / Gate 6 | NOT STARTED |
| 4 | Gate 4 defines path/OS-handle binding, per-operation revalidation, commit points | Gate 4 | NOT STARTED |
| 5 | Gate 5 defines ABI representation without forgeable identity exposure | Gate 5 | NOT STARTED |
| 6 | Gate 7/8 pin runtime dependencies and reproducible build inputs | Gate 7 / Gate 8 | NOT STARTED |
| 7 | Gate 9 provides executable fixtures and failure injection for all Section 27.7 and Section 12 cases | Gate 9 | NOT STARTED |
| 8 | Independent technical review of identity, revocation, metadata retention/reclamation, exhaustion behavior | Independent reviewer | NOT STARTED |
| 9 | Project owner explicitly approves Gate 6 | Project owner | NOT STARTED |

## 5. Non-assertion

This document is analysis only. It is not implementation evidence, not a proof of security, and not authorization to implement RABBITC. D9 still blocks RABBITC implementation until all nine technical gates are separately approved.