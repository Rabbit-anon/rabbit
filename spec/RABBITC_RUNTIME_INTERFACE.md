# RABBITC Runtime Authority and Resource Interface — Gate 6 Proposal

**Document ID:** RABBITC-G6-RUNTIME-001  
**Version:** 0.1  
**Status:** Draft — not approved  
**Gate:** D9 prerequisite 6 of 9 — Runtime interface contract  
**Dependencies:** Gate 1 compiler-host profile; Gate 2 memory/resource model; Gate 4 filesystem/process contract; Gate 5 ABI contract; Gate 7 seed manifest; Gate 8 reproducible-build design; Gate 9 conformance plan.

> This document specifies a proposed runtime contract. It is not an implementation, a proof of security, or authorization to implement RABBITC. The authority state machine is proposed for technical review and remains subject to Gate 1/2/4/5/9 reconciliation.

## 1. Scope and boundaries

Gate 6 defines runtime-managed authority identity, capability validation, delegation, revocation, metadata lifetime/reclamation, runtime resource limits and the runtime-facing portion of external-resource ownership.

Gate 6 does not define source grammar (Gate 1), source-level ownership/borrowing (Gate 2), path canonicalization or OS containment (Gate 4), machine calling conventions (Gate 5), bootstrap dependencies (Gate 7), reproducibility (Gate 8), or executable fixture serialization (Gate 9).

The runtime MUST be the final enforcement boundary for authority-sensitive operations. Static checking can reject known invalid programs but MUST NOT be treated as the only security enforcement.

## 2. Runtime objects

### 2.1 Access handle

An access handle is a source-visible affine, non-Copy value that names one authority identity and permits a fixed set of operations. It contains no forgeable authority data. Moving the handle preserves identity. Dropping it releases only the handle and does not revoke authority.

### 2.2 Revocation handle

A revocation handle is a source-visible affine, non-Copy value that carries the unique H0 right to revoke one authority and its descendants. There is exactly one live revocation handle per authority in H0. It cannot be copied, serialized, reconstructed from an identity, or delegated.

Explicit revocation consumes no handle but requires exclusive mutable borrowing. Dropping a live revocation handle revokes its authority subtree synchronously before cleanup completes. Dropping an already-revoked handle is a no-op. Moving the handle preserves the revocation right and identity.

This contract intentionally makes revocation-handle destruction security-significant. APIs that create a revocation handle MUST document its deterministic cleanup point.

### 2.3 Authority record

The runtime authority record is not a source-visible object and is not a user-owned heap value. It contains at minimum:
- opaque authority identity;
- state (Active or Revoked);
- immutable parent identity (absent only for a root);
- effective resource scope and operation set;
- delegation constraints and remaining quotas;
- record generation/identity epoch sufficient to prevent stale-identity confusion;
- runtime bookkeeping needed to track children, handles and admitted operations.

The runtime MUST NOT expose raw record addresses or permit user code to manufacture record identities.

## 3. Authority identity

Each authority receives a unique opaque identity. Identity is stable across handle moves and shared borrows. Delegation MUST create a fresh child identity.

Identity MUST NOT be reused while any access handle, revocation handle, descendant record, or admitted operation can still refer to the old authority. If a finite identifier space is exhausted, the runtime MUST fail closed rather than wrap or reuse an identity.

A runtime MAY use an index-plus-generation representation, a monotonic identifier, or another representation with equivalent non-forgeability and non-reuse guarantees. Physical layout is Gate 5/6.

An identity is not a bearer credential by itself. Only a valid runtime-issued handle can present it, and every operation must validate both the handle's authenticity and the referenced record state.

## 4. Authority-record state machine

The externally meaningful authority states are:

- **Active:** authority may authorize operations, subject to all ancestor states, scope and constraints.
- **Revoked:** authority can never authorize a new operation.
- **Reclaimable:** internal lifecycle condition, not a state visible to RABBIT code; the record is revoked or no longer reachable by any live handle/descendant/operation and may be reclaimed.

A newly issued root or delegated child is published only in Active state after all record and handle allocations and validation have succeeded.

Allowed transitions:
- unpublished candidate → Active, atomically at publication;
- Active → Revoked, by explicit revocation or revocation-handle destruction;
- Revoked → Reclaimable, only after all runtime references and descendants are gone;
- Reclaimable → reclaimed storage.

No transition from Revoked to Active is permitted. A failed creation/delegation leaves the candidate unpublished and cleans it without changing any existing record.

## 5. Delegation and lineage

Delegation creates a child record with a distinct identity and immutable parent link. The child scope, operations, lifetime, quotas and delegation permissions MUST be no broader than the parent's effective authority and delegation constraints.

The lineage graph MUST be a tree in H0: each non-root record has exactly one parent, and cycles are impossible. A child cannot outlive ancestor validity. A child may remain active after the parent's access handle is dropped, because the parent authority record is retained independently of that handle.

H0 creates exactly one child access handle and one child revocation handle on successful delegation. Revocation handles are not delegable. If delegation fails, no child record or handle is published and the parent remains unchanged.

The runtime MUST validate the requested child depth before publishing or transferring ownership into the candidate. A child at depth `d + 1` may be published only when `d + 1 <= MAX_AUTHORITY_DEPTH`. The exact API for querying this limit is listed in Section 10.

## 6. Revocation semantics

Revocation of authority A invalidates A and every descendant of A. Revocation is monotonic and idempotent.

The runtime MUST make all affected records observably invalid before reporting successful revocation. Subsequent operation admissions using any affected handle MUST fail with the stable revoked-authority error category.

The runtime MUST NOT require heap allocation to complete revocation. It MUST use an iterative depth-first traversal with a pre-existing, fixed-capacity work stack. Each frame MUST contain an authority-record identity and a bounded cursor for the next child; the traversal MUST NOT push every sibling onto the stack at once. The stack capacity MUST be at least the effective `MAX_AUTHORITY_DEPTH` in frames. Child publication MUST be rejected before commit if the resulting lineage depth would exceed that limit. Because the authority lineage is an acyclic tree and depth is checked before publication, revoking any valid subtree MUST fit the pre-existing stack. Reaching capacity while revoking a valid tree is an invariant violation and MUST take the non-allocating fatal path; it MUST NOT attempt allocation. The runtime MUST provision this capacity before publishing any authority.

H0 has no threads, async tasks or shared-memory mutation. There is therefore no concurrent revocation race in the initial profile. Re-entrant callbacks into RABBIT during authority-sensitive OS calls are prohibited in H0. Once an external operation has crossed its defined commit point, revocation cannot promise cancellation; Gate 4 specifies the commit boundary for each resource operation.

Dropping a revocation handle invokes the same subtree invalidation transition as explicit revocation. It MUST be synchronous, non-allocating, non-reentrant and language-level non-failing.

## 7. Runtime operation admission

Every authority-sensitive operation MUST:
1. validate that the supplied handle is a runtime-issued, live handle;
2. resolve its authority identity without accepting caller-forged identity data;
3. verify the record and every ancestor are Active;
4. verify requested operation, resource scope, constraints and quotas;
5. bind the validated authority to the exact OS/runtime operation under Gate 4's path/handle rules; and
6. return or perform the operation only after admission succeeds.

A revoked, malformed, out-of-scope, exhausted or stale handle MUST fail closed with a stable error category. The runtime MUST NOT silently downgrade to ambient process authority.

The operation-admission check is not by itself a TOCTOU defense. Gate 4 MUST define canonicalization, symlink/mount handling, path traversal resistance and binding to the actual OS handle or equivalent protected resource identity.

## 8. Parent-handle destruction and metadata lifetime

Access-handle destruction releases only that source-level handle. It does not revoke its authority and does not invalidate children. The parent record remains available while any descendant or admitted operation requires ancestor validation.

Revocation-handle destruction revokes the authority subtree before its own cleanup completes. Thus a child cannot be orphaned from revocation merely because the parent's access handle was dropped: the parent revocation handle remains the unique revocation authority, and if it is dropped, the entire subtree is revoked.

A record MUST NOT be reclaimed while any of the following exists:
- its access handle;
- its revocation handle;
- an active descendant whose ancestor chain includes it;
- an admitted operation that has not reached its completion/release boundary; or
- an internal runtime structure that can still dereference the record.

After revocation, descendant invalidation and completion of admitted operations, records may become reclaimable. Metadata may be retained longer than strictly necessary. Safe delayed reclamation is preferred to premature reclamation.

The runtime may use internal counters, tracing, arena generations or other bookkeeping to establish reachability. Such mechanisms are implementation details and MUST NOT create source-visible shared ownership, reference-counted semantics, or a user-observable lifetime extension. If internal bookkeeping is exhausted, new authority issuance/delegation MUST fail before publication; revocation and cleanup MUST remain possible.

## 9. Cleanup and external resources

Authority handles and external resources are distinct ownership domains. Revoking a capability MUST NOT silently duplicate, transfer or destroy a separately owned file/process/socket resource handle.

Gate 4/6 must specify per API whether authority is checked on open only, on every subsequent operation, or both. An already-open resource may remain owned after authority revocation, but any operation requiring revoked authority MUST be denied. Resource close/release remains governed by Gate 2 cleanup semantics and platform limits.

Runtime cleanup MUST be non-allocating for revocation and authority metadata release. It MUST NOT invoke user callbacks. Cleanup order and error precedence follow Gate 2. OS release failures must not restore authority or replace the primary failure; their reporting mechanism must be specified by Gate 4/6.

## 10. Resource-limit queries

All implementation-defined limits that can cause H0 runtime operations to fail MUST be queryable before reliance. The query functions MUST be non-allocating and stable for the process lifetime.

Provisional API:
- `RuntimeLimits.max_owned_depth() -> Int` — Gate 2 owned graph depth.
- `RuntimeLimits.max_authority_depth() -> Int` — maximum root-to-leaf authority lineage depth.
- `RuntimeLimits.max_authority_records() -> Int` — maximum simultaneously retained authority records.
- `RuntimeLimits.max_revocation_work_items() -> Int` — maximum bounded work items guaranteed for revocation traversal.

The runtime MUST expose the effective configured values, not theoretical implementation maxima. Values MUST be positive except that a documented zero may represent a disabled feature. Gate 1 owns source-level declarations; Gate 6 owns the runtime values and behavior. Query failures are not permitted for these fixed process/profile limits.

## 11. Failure atomicity and exhaustion

Authority issuance and delegation are transactions. Before publishing a new Active record or source-visible handle, the runtime MUST secure all required metadata, lineage links, handle storage, cleanup/revocation capacity and quota reservations.

If any prerequisite fails:
- no new authority identity becomes observable;
- no handle is returned;
- the parent record and its handles remain unchanged;
- temporary records and storage are cleaned without allocation; and
- the operation returns a stable resource/authority error.

Revocation MUST remain possible under ordinary heap exhaustion. If the runtime cannot guarantee that property for a candidate authority, it MUST reject that authority's creation/delegation before publication.

Identity exhaustion, record quota exhaustion and revocation-work capacity exhaustion are distinct conditions and MUST have distinct stable error categories. The exact public error type names are Gate 1 decisions.

## 12. Required conformance evidence

Gate 9 must define positive, negative, boundary and failure-injection fixtures for:
- identity stability across moves and borrows;
- identity uniqueness and no stale identity reuse;
- root and nested delegation;
- scope/operation/constraint non-widening;
- atomic delegation failure at each allocation point;
- explicit revocation and idempotence;
- implicit revocation on revocation-handle destruction;
- descendant invalidation after ancestor revocation;
- child revocation without parent revocation;
- parent access-handle destruction while a child remains valid;
- parent metadata retention while descendants remain;
- record reclamation only after handles, descendants and admitted operations are gone;
- operation rejection for revoked ancestors;
- authority metadata and identifier exhaustion;
- revocation completion without allocation;
- external-resource ownership remaining distinct from authority revocation.

A conformance run must record target/profile, configured limits, expected error category and observed result. Tests must include maximum depth and one beyond.

## 13. Open issues and acceptance criteria

Before Gate 6 can be approved:
- Gate 1 must validate reference/lifetime syntax and public API declarations.
- Gate 2 must approve affine handle ownership, borrow modes and cleanup behavior.
- Gate 4 must define path/OS-handle binding, per-operation revalidation and commit points.
- Gate 5 must define ABI representation and calling boundary without exposing forgeable identities.
- Gate 7/8 must pin runtime dependencies and reproducible build inputs.
- Gate 9 must provide executable fixtures and failure injection.
- Independent technical review must challenge identity, revocation, metadata retention/reclamation and exhaustion behavior.
- The exact reviewed commit must be identified and the project owner must explicitly approve Gate 6.

**Current Gate 6 status:** Draft — not approved.  
**Implementation:** not authorized.  
**Merge/release/deployment:** not authorized.  
**Genesis 2:** not authorized.
