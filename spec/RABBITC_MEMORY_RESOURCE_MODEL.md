# RABBITC Memory and Resource Model — Gate 2 Normative Specification Proposal

**Status:** revised normative proposal; project-owner approved on 2027-01-01; pending full acceptance-criteria completion (Section 25 checklist items requiring independent technical review remain outstanding).  
**Gate:** D9 prerequisite 2 of 9 — Memory/resource model.  
**Supersedes:** the initial 300-line proposal on this branch.  
**Review basis:** independent specification review supplied on 2026-12-31; findings G2-01 through G2-12 are tracked in Section 23; follow-up review of this revision is outstanding.  
**Dependencies:** Gate 1 remains a separate, unapproved proposal. Gate 3–6 and Gate 9 remain unapproved.

> This document is a proposed language contract, not an implementation, a proof of soundness, or authorization to implement RABBITC. All rules marked normative become binding only if Gate 2 is approved by the project owner and reconciled with the other gates.

## 1. Authority, scope and non-goals

### 1.1 Scope

This specification defines the abstract ownership, initialization, borrowing, lifetime, mutation, allocation-failure, cleanup and resource-limit semantics required by the proposed RABBIT compiler-host profile.

It applies to ordinary safe RABBIT programs. It must not grant the compiler privileged memory operations unavailable to ordinary programs using the same profile.

The contract is target-independent. It does not depend on Rust, C, a particular allocator, host pointer width, physical object layout, register allocation or a particular operating system.

### 1.2 Authority boundary

Approval of this document would satisfy only D9 prerequisite Gate 2. It would not approve Gate 1, any other technical gate, compiler implementation, seed expansion, runtime implementation, Genesis 2, merge, release or deployment.

D9 remains unchanged: all nine technical gates require reviewable specifications, technical review and explicit project-owner approval before RABBITC implementation may begin.

### 1.3 Normative language

The words MUST, MUST NOT, REQUIRED, SHALL, SHALL NOT, SHOULD, SHOULD NOT and MAY are normative.

An implementation conforms only if it implements every applicable MUST and MUST NOT rule. An implementation-defined choice is permitted only where this specification explicitly labels it implementation-defined and requires the choice to be documented and observable as specified.

### 1.4 H0 restrictions proposed here

To make the first safe subset implementable, this proposal deliberately restricts expressiveness:

- No raw pointers, pointer arithmetic, unsafe blocks, unchecked casts to references or FFI.
- No user-defined destructors, finalizers or cleanup callbacks.
- No shared ownership, reference counting, tracing garbage collection or cyclic owned graphs.
- No concurrency, threads, async tasks, atomics or shared-memory mutation.
- No references stored in heap-allocated records, enums, sequences, maps or sets.
- No references returned from a function unless the return lifetime is explicitly tied to exactly one input reference lifetime.
- No mutable reference may be copied.
- No interior-mutability primitive.
- No user-defined Copy implementation.
- No partial move from sequence elements or enum payloads in H0; whole-value move is required for those forms.
- No promise of recovery from arbitrary native faults or native stack overflow.

These restrictions are safety boundaries, not temporary implementation shortcuts. Relaxing one requires a separately reviewed specification change.

## 2. Abstract machine and semantic vocabulary

### 2.1 Storage locations and places

A **storage location** is an abstract region that can hold a value. Its physical representation is unspecified by Gate 2.

A **place** identifies a storage location or a sublocation. A place consists of a root plus zero or more projections.

The H0 projection forms are:

- Local binding projection.
- Named record-field projection.
- Constant sequence-index projection.
- Dynamic sequence-index projection.
- Dereference projection through a valid reference.

A place expression MUST be evaluated exactly once, in source order, before the operation that consumes it. Exact target addressing and layout belong to Gate 5.

### 2.2 Values and ownership

An **owned value** is a value for which one logical owner is responsible for eventual cleanup.

A **non-Copy value** has affine ownership: it MAY be consumed at most once. A move transfers the ownership obligation and makes the source place unavailable until valid reinitialization.

A **Copy value** can be duplicated only under the rules in Section 6. Copy creates an independent value and does not transfer the source ownership obligation.

A **borrow** grants temporary access to an owned place without transferring ownership.

### 2.3 References

A **shared reference** grants read-only access to its referent for its lifetime.

A **mutable reference** grants exclusive read/write access to its referent for its lifetime.

A reference MUST never be usable outside the lifetime of its referent. Safe code MUST NOT construct a reference from an integer, raw address, unvalidated external pointer or uninitialized storage.

### 2.4 Resource

A **resource** is an owned value or runtime-managed capacity whose release is required when ownership ends. Examples include sequence backing storage and file handles. Gate 2 defines general ownership; Gate 4 and Gate 6 define filesystem and runtime mechanisms.

### 2.5 Evaluation point and control-flow graph

A function body is analyzed as a finite control-flow graph (CFG). Each expression evaluation, place access, borrow, move, initialization, assignment, call, return and control transfer is represented as an ordered event.

A CFG edge represents a possible transfer of control. The compiler MUST include edges for both reachable outcomes of a conditional unless constant evaluation proves one outcome unreachable under the language's specified compile-time rules.

## 3. Ownership model

### 3.1 Single-owner invariant

At every program point, each initialized non-Copy owned value MUST have exactly one logical owner.

Ownership may be transferred by move. It MUST NOT be duplicated by assignment, argument passing, return, pattern matching or aggregate construction.

A borrow does not create a second owner.

### 3.2 Parameter passing

H0 parameter modes are:

1. **Value parameter:** receives a value. A Copy argument is copied. A non-Copy argument is moved into the callee.
2. **Shared-reference parameter:** receives a shared reference and creates or forwards a shared loan for the call's permitted lifetime.
3. **Mutable-reference parameter:** receives an exclusive mutable reference and creates or forwards a mutable loan for the call's permitted lifetime.
4. **var parameter:** is shorthand for an exclusive mutable-reference parameter. It MUST obey exactly the same aliasing and lifetime rules as an explicit mutable-reference parameter.

The exact surface syntax for reference parameter types remains subject to Gate 1 grammar reconciliation. Gate 2 does not silently freeze parser syntax.

A call with two mutable parameters MUST be rejected if their actual argument places may overlap. A mutable and shared parameter pair MUST also be rejected if their places may overlap. The check occurs at the call site before control enters the callee.

### 3.3 Expression ownership

An expression producing a non-Copy value has one ownership result. A consuming context transfers that result to its destination. A non-consuming context MUST borrow or use a Copy value.

The language MUST NOT silently deep-copy a non-Copy value.

### 3.4 Return

Returning a non-Copy value transfers ownership to the caller. The returned value is not cleaned up by the callee after transfer.

Returning a reference is permitted only under Section 10. A reference to a local binding, temporary, stack frame, or shorter-lived aggregate component MUST be rejected.

## 4. Initialization-state model

### 4.1 State per place

The compiler MUST track initialization state for every owned binding and every independently movable record field.

The abstract states are:

- **Uninitialized:** no valid value is present.
- **Initialized:** a complete valid value is present and owned.
- **Partially initialized:** an aggregate has some initialized fields and some uninitialized fields.
- **Partially moved:** an aggregate has at least one moved field and at least one initialized field.
- **Moved:** ownership has transferred; the source place is unavailable.
- **Reinitialized:** a previously unavailable place has been successfully initialized again. This is operationally Initialized for subsequent checks.

The compiler MAY represent these states with a tree of per-field bits or an equivalent representation, but observable acceptance and rejection MUST match this specification.

### 4.2 Reads and borrows

A read, shared borrow or mutable borrow of a place MUST be rejected unless the selected place is initialized.

Reading a whole aggregate requires every field to be initialized. Reading an unaffected field of a partially moved record is permitted if that field remains initialized and no borrow conflict exists.

### 4.3 Moves

Moving a complete binding changes that binding to Moved.

Moving a record field changes that field to Moved and the containing record to Partially moved unless no initialized fields remain.

H0 permits field-level moves from records only. Moving an enum value or sequence element is a whole-value operation. Moving a field from an enum payload or an element from a sequence is rejected in H0.

A move MUST be rejected if the place is borrowed by a conflicting live loan.

### 4.4 Reinitialization

A moved or uninitialized binding MAY be reinitialized by a successful assignment or declaration initialization.

A moved record field MAY be reinitialized independently. After successful reinitialization, the field becomes Initialized. The containing record becomes Initialized only when every required field is initialized.

Reinitialization MUST NOT evaluate a destination place more than once.

### 4.5 Branch joins

At a CFG join, initialization states are merged conservatively.

For each place:
- Initialized on every incoming reachable edge => Initialized.
- Uninitialized or Moved on every incoming reachable edge => unavailable (the exact unavailable state is retained when identical).
- Initialized on some edges and unavailable on others => not definitely initialized.
- Different field states => retain the field-wise union of possible states, and permit a read only if initialized on every incoming reachable edge.

A read after a join MUST be rejected unless the place is definitely initialized on every reachable path to that read.

Unreachable predecessors do not contribute to the join.

### 4.6 Aggregate construction

Record construction evaluates field expressions in declared field order unless Gate 1 specifies a different deterministic order. Each successfully constructed field becomes owned by the in-progress aggregate.

If a later field expression fails, already initialized fields are cleaned in reverse initialization order. Fields not yet initialized are not cleaned.

The aggregate becomes fully initialized and transferable only after all required fields have been initialized and validation has succeeded.

### 4.7 Sequence construction

A sequence implementation MUST track which elements have been successfully initialized. For a construction process that initializes elements in order, the initialized prefix length is sufficient. If an operation can initialize non-contiguous positions, the implementation MUST use an equivalent exact initialization map.

If element construction fails, initialized elements are cleaned exactly once in reverse initialization order. Uninitialized slots are never read or cleaned.

## 5. Move semantics and partial moves

### 5.1 Move contexts

A non-Copy value is moved when used as:
- A value argument.
- A return value.
- A field initializer that consumes the expression.
- A consuming assignment source.
- A whole-value pattern binding that takes ownership.
- An explicit move expression, if Gate 1 retains such syntax.

The compiler MUST diagnose use-after-move and double move.

### 5.2 Partial record moves

After moving one field from a record:
- The moved field is unavailable.
- Other initialized fields remain independently readable, borrowable or movable.
- Whole-record read, borrow, move, return or value argument is rejected until all fields are reinitialized.
- Cleanup releases only fields that remain initialized and owned.
- Reinitializing the moved field restores the record's full initialization state when all fields are initialized.

### 5.3 Pattern matching

Matching a non-Copy value by value consumes it unless the pattern explicitly borrows it under the approved Gate 1 syntax.

A pattern MUST NOT implicitly duplicate a non-Copy payload.

H0 pattern matching MUST NOT partially move enum payload fields. A pattern that would partially move a payload is rejected.

### 5.4 No hidden copies

Compiler-generated temporaries MAY transfer ownership, but MUST NOT duplicate a non-Copy resource. Any compiler lowering that creates a temporary must preserve exactly one owner and a defined cleanup point.

## 6. Copy semantics

### 6.1 Primitive Copy set

The proposed H0 Copy set is exactly:
- Int
- Bool
- Float64
- Unit

This set is proposed for Gate 2 approval and must be reconciled with Gate 1's type specification.

### 6.2 Compiler-recognized property

Copy is a compiler-recognized type property, not a user-implementable trait in H0.

User code MUST NOT declare, override or forge Copy behavior.

A generic operation that duplicates a value of type T MUST require a compiler-recognized Copy constraint on T.

### 6.3 Aggregate Copy

H0 records and tagged unions are Copy only if every stored field/payload type is Copy and the aggregate contains no owning resource or mutable reference.

The compiler MUST derive this property structurally and deterministically. A programmer MUST NOT opt a non-Copy aggregate into Copy.

### 6.4 References

A shared reference MAY be copied. Copying a shared reference creates another shared handle to the same referent and does not duplicate ownership.

A mutable reference is non-Copy and MUST be moved when transferred. It MUST NOT be duplicated.

Reference types are invariant in H0; there is no reference subtyping or implicit lifetime shortening conversion in the type system. A permitted reborrow is a distinct operation governed by Section 9.

### 6.5 Generic constraints

A generic function that copies T MUST state the Copy constraint explicitly. Generic code without that constraint MUST treat T as non-Copy.

There is no automatic user-defined Copy derivation beyond the compiler's structural rule. Generic trait coherence and exact constraint syntax remain subject to Gate 1 review.

## 7. Place projections and overlap

### 7.1 Canonical place

A place is represented as:

**root binding + ordered projection sequence**

The compiler MUST preserve this identity through name resolution, type checking, borrow checking and lowering.

### 7.2 Projection overlap relation

The H0 overlap relation is conservative:

| Projection relationship | Result |
|---|---|
| Same root and identical projection path | Overlap |
| One path is a prefix of the other | Overlap |
| Distinct named fields of the same record | Disjoint |
| Same constant sequence index | Overlap |
| Different constant sequence indices | Disjoint only while the same sequence allocation and index interpretation are proven |
| Any dynamic index | Overlap with every index of the same sequence |
| Unknown projection | Overlap |
| Dereference through unrelated/unknown reference provenance | Overlap |
| Distinct roots proven to be distinct local owners | Disjoint |

A projection is not disjoint merely because two source expressions look different. The compiler MUST prove the rule using canonical place identity.

### 7.3 Enum payload projections

An enum payload projection is associated with a specific variant. Access to a payload requires proof that the active variant is the matching variant.

H0 does not permit simultaneous independent mutable borrows of payloads from different variants. Variant changes require exclusive access to the whole enum and invalidate all payload references.

### 7.4 Dynamic indices

Two dynamic sequence-index projections are overlapping unless the compiler has a sound proof that their evaluated indices differ and that the sequence storage identity is unchanged.

H0 does not require theorem proving or general arithmetic reasoning for index disjointness. Unknown means overlapping.

### 7.5 Call arguments

Before a call, the compiler MUST evaluate arguments once, left-to-right, then validate all borrow and alias constraints before transferring control to the callee.

If two mutable actual arguments overlap, reject the call. If one mutable and one shared actual argument overlap, reject the call. If two shared actual arguments overlap, accept unless another type or lifetime rule rejects them.

The callee's parameter modes are part of its checked signature and cannot be weakened at the call site.

## 8. Borrow kinds and access rules

### 8.1 Shared borrow

A shared loan permits reads through that reference. It prohibits:
- Writes to overlapping places.
- Moves from overlapping places.
- Mutable borrowing of overlapping places.
- Structural mutation that may invalidate the referent.

Multiple shared loans to overlapping places are permitted.

### 8.2 Mutable borrow

A mutable loan permits reads and writes through that reference. While active, it prohibits every other access to overlapping storage except accesses performed through that mutable reference or a valid child reborrow.

A second overlapping mutable loan is rejected.

A shared loan overlapping a mutable loan is rejected.

### 8.3 Access through an owner while borrowed

While a shared loan is live, the owner may not mutate, move, replace or structurally invalidate the borrowed place. Reads through the owner MAY be permitted only if they do not violate the language's alias model; for H0, all reads MUST be through shared access or the existing shared reference once any shared loan to that place is active.

While a mutable loan is live, all owner access to the overlapping place is prohibited.

This rule avoids simultaneous direct-owner and reference access with ambiguous aliasing.

### 8.4 No interior mutability

H0 has no safe interior-mutability primitive. Mutation requires an exclusive mutable borrow or exclusive direct ownership with no conflicting loans.

## 9. Reborrowing and loan suspension

### 9.1 Parent and child loans

A reborrow creates a child loan derived from an existing reference. Each child loan MUST record:
- Parent loan identity.
- Borrowed place/projection.
- Shared or mutable access kind.
- Creation point.
- Last-use-derived end point.
- Lifetime constraints inherited from its parent.

### 9.2 Mutable reborrow

A mutable reborrow from a mutable reference suspends the parent for every overlapping place while the child is live.

The parent MUST NOT be read, written, moved, passed, returned or reborrowed in a conflicting way while suspended.

After the child loan ends, the parent becomes usable again if its own lifetime remains live and it has not otherwise been invalidated.

### 9.3 Shared reborrow

A shared reborrow from a shared reference creates another shared child loan.

A shared reborrow from a mutable reference suspends conflicting mutable access through the parent for the child's live interval. The parent becomes usable again after the shared child ends.

### 9.4 Mutable reborrow from shared

A mutable reborrow from a shared reference is rejected.

### 9.5 Child lifetime

A child loan MUST NOT outlive its parent. Its region is constrained to be a subset of the parent's region.

Passing a child reference to a function is permitted only if the callee's declared lifetime contract does not allow the child to escape the parent region.

### 9.6 Nested reborrows

Nested reborrows form a parent-child tree. A parent is suspended whenever any live descendant requires conflicting access. A descendant cannot resume a parent while another conflicting descendant remains live.

The checker MUST reject cycles in loan ancestry; a loan cannot be its own ancestor.

### 9.7 Reborrow through projections

A reborrow through a field inherits the parent's root and adds the field projection. Disjoint field rules in Section 7 apply. Reborrowing through dynamic indices remains conservative.

## 10. Lifetime model and reference escape

### 10.1 Lifetime regions

Each reference has a statically known region. A region is a set of CFG points at which the reference may be used.

H0 lifetime checking is based on reference liveness and explicit signature constraints, not on a promise that every reference lives until the end of its lexical block.

A reference may become dead after its last possible use. Its associated loan ends after that use, subject to parent/child and control-flow constraints.

### 10.2 Explicit signature relationships

When a function returns a reference, its signature MUST identify exactly one input reference lifetime from which the result is derived.

If the compiler cannot prove a unique source lifetime, the function is rejected. H0 does not infer a returned reference relationship from arbitrary control-flow or data-dependent selection among multiple input lifetimes.

A function MUST NOT return a reference to:
- A local binding.
- A temporary.
- A value owned by the callee.
- A stack frame that ends on return.
- A sequence element whose storage may be invalidated before the returned reference's permitted end.

### 10.3 Outlives constraints

The notation and grammar for lifetime parameters are owned by Gate 1. Semantically, a constraint A: B means every point at which a reference with lifetime B may be used is also within the valid region of A.

The compiler MUST solve a finite set of region inclusion constraints. It MUST reject an unsatisfied or ambiguous constraint rather than guessing.

### 10.4 H0 lifetime restrictions

To keep the first model finite and auditable:
- References are not stored in heap-allocated aggregates or sequences.
- H0 user-defined record and enum fields cannot have reference types. The compiler-provided Option<&T> result of Seq.get is a transient wrapper: it MAY be held in a local binding and pattern-matched, but MUST NOT be stored in a user-defined aggregate, global, sequence or other heap-allocated value.
- H0 does not support lifetime variance or subtyping.
- H0 generic types cannot capture a lifetime parameter in stored fields.
- A returned reference is tied to exactly one declared input reference lifetime.
- Multiple input references may be accepted, but a returned reference cannot ambiguously select among them.
- No reference may outlive its owner or parent loan.

These are deliberate H0 restrictions. Supporting reference-bearing aggregates, closures, function values or general lifetime variance requires a later specification.

### 10.5 Local last-use rule

For a local reference variable, its loan is live at a program point if the variable's value may be used at that point or on a reachable continuation before being overwritten or leaving scope.

A reference that is never used after its creation does not keep a loan live beyond the borrow expression's required evaluation.

The precise CFG dataflow algorithm is defined in Section 11.

## 11. Deterministic borrow-checking algorithm

### 11.1 Required analysis representation

The checker MUST operate on a typed, explicit control-flow representation after name resolution and type checking but before target-specific lowering.

Each CFG block contains ordered events. At minimum, events distinguish:
- Read(place, access-origin).
- Write(place, access-origin).
- Move(place, access-origin).
- Initialize(place).
- BorrowShared(loan-id, place, parent-loan?).
- BorrowMutable(loan-id, place, parent-loan?).
- CreateReferenceValue(value-id, provenance).
- UseReferenceValue(value-id).
- DefineReference(reference-id, value-id).
- MoveReference(source-id, destination-id).
- CopySharedReference(source-id, destination-id).
- DefineReferenceWrapper(wrapper-id, contained-reference-values).
- ReserveAssignment(reservation-id, canonical-place).
- CommitAssignment(reservation-id).
- ReleaseAssignmentReservation(reservation-id).
- Call(parameter contracts, actual values/places).
- Return.
- Break / Continue.
- Propagate.
- Drop(place).
- EndTemporary(value-id).

The implementation MAY use a richer intermediate representation, but it MUST preserve equivalent information.

### 11.2 Deterministic CFG construction

The compiler MUST build CFG blocks in deterministic source order. Each conditional has edges for every semantically possible branch. Loops have explicit back edges. Return, break, continue and propagation have explicit exit edges to their destinations or function exit.

No borrow decision may depend on hash-table iteration order, memory addresses, thread scheduling or nondeterministic traversal.

### 11.3 Reference liveness

Let USE[b] be the reference variables used in block b before any definition in b. Let DEF[b] be reference variables defined in b.

The checker computes:

- LIVE_OUT[b] = union of LIVE_IN[s] for every reachable successor s of b.
- LIVE_IN[b] = USE[b] union (LIVE_OUT[b] minus DEF[b]).

The equations are iterated to a least fixed point over the finite CFG. The initial sets are empty. Blocks are processed in deterministic reverse postorder; repeated passes continue until no set changes.

Because the domain is finite and each update only adds members to a finite set, the iteration terminates.

A reference variable's live interval is the set of CFG points at which it is live under this analysis. The loan associated with the reference is active from its creation through every point in that interval. If a reference is assigned a different loan, the old loan is no longer associated with that variable after the definition, but remains active if another live reference or child loan still carries it.

### 11.4 Loan provenance

Every reference value MUST have statically known provenance:
- A fresh borrow of a place.
- A reborrow derived from a parent loan.
- A permitted function result tied to one declared input lifetime.

H0 forbids references from unknown provenance. A merge of references with different provenances is permitted only if all incoming values are valid for the merged region and the resulting loan set is the conservative union. If provenance cannot be represented without ambiguity, reject the program.

### 11.5 Loan liveness

The checker computes the active loan set at each CFG point from live reference variables and their provenance, plus live descendants of active loans.

At a branch join, the active loan set is the union of loans that may be live on any reachable incoming path. This is a may-live analysis: a loan is retained if at least one reachable path carries it.

At a loop header, the fixed-point computation includes back-edge liveness. A loan that may be carried into another iteration remains active wherever the analysis says its reference may be used.

### 11.6 Conflict checking

For every access event, the checker compares its place with every active loan place using Section 7's overlap relation.

- Read conflicts with an overlapping mutable loan unless the read is through that loan or a permitted child.
- Write conflicts with any overlapping shared loan and any overlapping mutable loan not authorizing the access.
- Move conflicts with any overlapping live loan.
- New shared borrow conflicts with overlapping mutable loans.
- New mutable borrow conflicts with every overlapping live loan.
- Structural collection mutation conflicts with every live element/storage loan as specified in Section 13.
- A parent loan access conflicts while a child reborrow suspends that parent.

An access through a reference is authorized only by that reference's active loan or a valid descendant relationship. A variable name alone does not grant access.

### 11.7 Loan termination

A loan ends when all reference values carrying it are dead, all child loans have ended, and no permitted returned reference or call contract keeps it live.

At return, break, continue and propagation, the checker follows the explicit CFG exit edge. Loans whose reference values cannot be used beyond that edge end there. A loan cannot be carried out of a function except through an explicitly permitted returned reference tied to an input lifetime.

### 11.8 Unreachable code

A block proven unreachable by the language's specified compile-time control-flow rules does not contribute to liveness joins. The compiler MAY still parse and type-check unreachable source according to Gate 1 rules. It MUST NOT use a runtime condition as proof of unreachability.

### 11.9 Algorithmic acceptance criteria

Two conforming compilers given the same source, profile and semantic inputs MUST agree on accept/reject results for the normative fixtures, including the documented conservative rejections in Section 11.13.

Diagnostic wording MAY differ. Diagnostic phase/code and primary source span MUST be stable according to Gate 1/Gate 9 diagnostic contracts.

This algorithm is a proposed implementable model, not a proof that an implementation is sound. Gate 9 must define conformance execution; independent soundness work must examine the algorithm and its implementation.

### 11.10 Normative event and loan-transfer procedure

The checker MUST analyze ordered events at the exact program point where they occur. LIVE_AT[p] means the set of reference values that may be used immediately before or after event p, together with any reference values explicitly consumed by p. A definition kills the old destination association only after its RHS has been evaluated.

At a borrow event:

1. Evaluate the borrowed place once.
2. Compute its canonical root and projection path.
3. Check the new loan against every loan active immediately before the event, applying the parent/child exception only to a valid reborrow from that parent.
4. Create a loan identity for this static borrow site in the current function analysis, with its parent identity if any. Repeated dynamic executions of a borrow site in a loop are conservatively represented by that site's abstract loan identity.
5. Create a reference value carrying that loan's provenance.
6. Keep the loan active while any reference value carrying it or any live descendant requires it.

A parent loan included because a child is active remains in the active ancestry and is marked suspended for conflicting access through the parent. A child access is authorized only through that child or a valid descendant. No general exemption is granted to unrelated overlapping loans.

At every access event, determine the access origin: direct owner, shared reference, mutable reference, or child reborrow. An access through a reference is authorized only by the provenance of that reference. For every other active loan, apply the overlap and conflict rules in Sections 7–9.

At a call event, every reference-valued actual argument and every temporary used to construct it remains live for the complete call. Validate all pairwise alias constraints before entering the callee. A returned reference receives only the provenance permitted by the callee's declared input-lifetime contract. The caller MUST create a result reference value before continuing analysis.

At assignment, the destination is reserved before RHS evaluation as specified in Section 16. The reservation is checked against active loans and blocks every operation that could invalidate or redirect the canonical destination until commit or rollback. The RHS is evaluated once under that reservation. A reservation MUST be released on every recoverable exit.

At return, break, continue or propagation, the checker follows the corresponding CFG edge. A reference value remains live across the edge only if it can be used on a reachable continuation or is transferred through a permitted return/call contract. All other loans end only after their last carrying reference value and every child loan have ended.

### 11.11 Forward reference-provenance dataflow

Reference liveness alone is not sufficient. The checker MUST separately compute reaching provenance for reference values and reference variables.

The forward dataflow state at each CFG point contains:

- PROVENANCE_AT[p]: a mapping from each currently defined reference value/variable to a finite set of possible loan identities.
- DEFINITELY_DEFINED_AT[p]: the set of reference variables/values defined on every reachable path to p.
- Wrapper provenance for transient reference-bearing values such as Option<&T>.

The entry state contains no defined local reference values. Transfer is performed in source event order:

- A fresh borrow creates a new loan identity and defines the result reference with the singleton provenance set containing that loan.
- A shared-reference copy defines the destination with the source's current provenance set; it does not change the source.
- A mutable-reference move transfers the source provenance set to the destination and marks the source unavailable.
- A reference assignment evaluates its RHS first, then kills the destination's old association and installs exactly the RHS provenance set. The old loan remains active only if another live reference value, wrapper or descendant still carries it.
- A conditional definition contributes its provenance only along the edge on which that definition reaches the join.
- A permitted function result receives the provenance set associated with the single input lifetime named by the function contract.
- Some(reference) carries the contained reference provenance; None carries the empty set. Pattern extraction transfers the contained provenance to the extracted reference value.
- An unsupported or unknown provenance source is rejected; it MUST NOT be replaced with an empty set.

At a CFG join, possible provenance sets are unioned for each reference value that reaches the join. Definite-definition state is intersected across reachable incoming edges. A use is rejected unless the reference is definitely defined on every path reaching that use. The provenance union therefore represents all possible reaching definitions, not stale definitions killed on every incoming path.

The analysis iterates to a least fixed point over the finite CFG and finite static loan/value identity sets. Loops include back-edge transfer. A conforming implementation MUST produce the same provenance result independent of traversal order.

A new unconditional definition kills the prior destination association at that event. It MUST NOT retain the old loan merely because the old loan appeared in a predecessor's provenance set. The old loan remains active only when another currently live value or descendant still carries it.

### 11.12 Temporary reference-value identity and liveness

Every expression that produces, contains, copies, moves, returns, unwraps or passes a reference MUST have a compiler-visible reference-value identity, even when no source-level local variable receives it.

This includes at least:

- Direct borrow expressions.
- Reborrow expressions.
- Function-call results.
- References passed directly as call arguments.
- Temporary shared reborrows.
- References extracted from Option<&T>.
- References used inside compound expressions.
- References transferred through permitted return expressions.

A temporary identity has a creation event, provenance, parent-loan ancestry, use events and an end point. A temporary used as a call argument remains live through the complete call. A temporary used in a compound expression remains live through the complete expression evaluation unless a more precise last-use point is proven. A reference-bearing wrapper carries the identities/provenance of its contained references until extraction, overwrite or wrapper death.

Temporary identities participate in the same liveness and provenance analyses as named references. The compiler MUST NOT end a loan merely because its reference has no source-level variable name.

At each temporary's end event, its value association is removed. The underlying loan ends only if no other live reference value or child loan retains it.

### 11.13 Completeness boundary of H0 may-live analysis

The H0 algorithm is intentionally path-insensitive at joins. It unions all loans that may be live on any reachable incoming path and MUST NOT replace that union with an intersection.

This choice is a soundness-oriented conservative restriction, not a claim of complete acceptance for every program that is safe on each individual execution path. It can reject a program when a branch condition correlates a reference's provenance with a later mutation on the opposite branch, even though no concrete execution performs a conflicting access.

Such rejection is an intentional H0 false positive. It MUST be deterministic and MUST be documented as a conservative rejection rather than diagnosed as proof that every concrete path is unsafe. Path-sensitive refinement is outside this proposal and requires a separately reviewed change.

The conformance suite MUST include a correlated-branch example that is safe on every concrete path but is rejected by the may-live union. This fixture documents the H0 completeness boundary; it does not weaken any memory-safety rule.
## 12. Function calls and reference contracts

### 12.1 Signature contracts

Every reference parameter and reference return MUST have an explicit lifetime relationship in the checked function signature, using syntax finalized by Gate 1.

A function body MUST be checked against its declared contract. The caller MUST rely only on that contract.

### 12.2 Mutable parameters

A var parameter is an exclusive mutable loan for the duration of the call. It MUST NOT alias any other live reference or mutable argument in a conflicting way.

A callee cannot retain a var parameter reference after return unless the signature explicitly returns a reference tied to that input lifetime and the language permits that form.

### 12.3 Calls with shared parameters

Multiple shared parameters may refer to overlapping places.

A shared parameter cannot be used to mutate its referent. The callee cannot manufacture mutable access from a shared parameter.

### 12.4 Return references

A returned reference MUST be tied to one explicit input lifetime. The callee MUST prove that every returned path returns a reference derived from that input and that no returned path refers to a local or temporary.

If the function has multiple possible input origins and no single declared input lifetime safely covers the return, reject it in H0.

### 12.5 No hidden retention

A function MUST NOT store a reference in global state, heap storage, a sequence, an aggregate field or an opaque runtime location. Such behavior is outside H0.

## 13. Sequence, string and byte-buffer borrowing

### 13.1 Sequence ownership

A Seq<T> value owns its element storage and every initialized non-Copy element. Moving a sequence transfers the descriptor and its entire element-storage ownership as one value.

A sequence does not expose stable physical element addresses as a language guarantee.

### 13.2 Seq.get

The proposed H0 contract for Seq.get is borrowed read access:
- A successful get returns an optional shared reference to the selected initialized element.
- The reference is tied to the borrow of the sequence.
- An out-of-range index returns None and creates no element reference.
- The operation does not copy or move T.
- The returned reference cannot be stored in a heap aggregate or sequence.
- The exact signature and syntax require Gate 1 reconciliation.

### 13.3 Collection-wide loan

For H0, any reference returned from Seq.get creates a shared loan against the sequence's storage as a whole, not merely one element.

While any such loan is live, the sequence cannot be structurally mutated, moved, replaced, cleared, removed from, grown, shrunk or destroyed.

This conservative rule avoids relying on physical capacity or allocator behavior.

### 13.4 Sequence operation matrix

| Operation | Required access | Allowed while shared element loan live? |
|---|---|---|
| len / is_empty | Shared read | Yes |
| get | Shared read | Yes |
| Read through returned reference | Existing shared loan | Yes |
| push | Exclusive structural access | No |
| set | Exclusive structural access | No |
| remove / take | Exclusive structural access | No |
| clear | Exclusive structural access | No |
| reserve / shrink | Exclusive structural access | No |
| Mutable element access | Exclusive access | No |
| Move whole sequence | Exclusive ownership, no live loans | No |
| Destroy sequence | Exclusive ownership, no live loans | No |
| Iterate by shared references | Shared collection loan | Yes, with other shared reads |
| Iterate mutably | Exclusive collection loan | No other access |

### 13.5 Ownership transfer from a sequence

Removing or taking an element is a separate ownership-transfer operation. It requires exclusive access to the sequence and invalidates no live reference because such references are forbidden during the operation.

A failed removal leaves the sequence unchanged.

### 13.6 Strings and Bytes

String and Bytes follow the same general borrow and invalidation model as sequences unless Gate 1 specifies an immutable operation.

String is immutable in H0. A shared String view may be borrowed for reading. Any operation that creates new storage returns a new owned value or an explicit allocation error.

Bytes mutation requires exclusive access. A live shared byte view prevents mutation, relocation, replacement or destruction of the underlying Bytes value.

## 14. Recursive and dynamically sized values

### 14.1 Finite semantic size

A record or tagged union MUST have finite semantic size. A direct recursive field that requires the containing value inline is rejected.

A dynamically sized container such as Seq<T> MAY form an indirection boundary if its abstract descriptor has finite size independent of the number or recursive depth of elements.

### 14.2 Ownership graph

H0 owned values form an acyclic ownership graph. A value may own child values through fields or containers, but a child cannot own an ancestor and no safe operation can create a cycle of owning edges.

Shared references may temporarily point into an owned graph subject to lifetime rules, but references cannot be stored in that graph in H0.

### 14.3 Recursive cleanup and bounded work storage

Cleanup MUST release every initialized owned child exactly once and MUST NOT require unbounded native call-stack recursion.

H0 requires an iterative depth-first cleanup algorithm with a pre-existing, fixed-capacity work stack. The stack MUST be provisioned before ordinary execution can exhaust the allocator and MUST NOT grow during cleanup.

Each work-stack frame MUST contain only the current owned node identity and a bounded continuation cursor identifying the next child to visit. A sequence frame MUST visit elements incrementally; it MUST NOT push every element onto the work stack at once. Record/enum frames MUST visit initialized fields/payloads in reverse successful initialization order.

The profile MUST define a maximum owned-graph depth, MAX_OWNED_DEPTH, and the maximum cleanup frame size. The cleanup work-stack capacity MUST be at least MAX_OWNED_DEPTH frames. An implementation-defined value is permitted only if it is documented and queryable through the mandatory API in Section 15.6.

Every operation that constructs, attaches, replaces or otherwise increases an owned-graph depth MUST validate the resulting depth before commit. If the operation would exceed MAX_OWNED_DEPTH, it MUST fail before exposing the deeper graph; already initialized temporary components are cleaned using the existing bounded work stack.

Because H0 ownership graphs are acyclic and depth is checked before commit, a valid owned graph cannot require more than MAX_OWNED_DEPTH cleanup frames. Reaching work-stack capacity while cleaning a valid graph is an implementation invariant violation, not an ordinary recoverable allocation error. The runtime MUST take its specified non-allocating fatal path and MUST NOT attempt to allocate a larger stack.

Cleanup MUST NOT allocate after fatal allocation failure. Resource-release operations used by this algorithm MUST be non-allocating and non-reentrant.

### 14.4 Resource exhaustion during traversal

If recursive construction or traversal reaches a documented resource limit, it MUST fail before exposing a partially initialized result. Any already initialized owned components are cleaned using the pre-existing bounded cleanup work stack. An operation MUST NOT commit an owned graph whose depth exceeds MAX_OWNED_DEPTH.

## 15. Allocation and resource limits

### 15.1 Allocation-capable operations

The specification and standard library MUST identify every public operation that may allocate, including sequence creation/growth, string/byte conversion, formatting, compiler data-structure growth and runtime metadata operations visible to user code.

An operation that may allocate MUST document its failure result or fatal behavior.

### 15.2 Failure categories

The language distinguishes:
1. **Size arithmetic overflow:** requested size computation cannot be represented.
2. **Language/profile maximum exceeded:** a documented maximum is exceeded.
3. **Allocator failure:** the runtime cannot obtain required storage.
4. **Resource quota exhaustion:** a configured abstract resource budget is exhausted.
5. **Stack/resource exhaustion:** execution cannot safely continue within its defined resource budget.
6. **Fatal runtime exhaustion:** no safe recoverable path remains.

These categories MUST NOT be conflated with bounds errors, invalid UTF-8 or ordinary user errors.

### 15.3 Non-allocating error representation

Allocation failure MUST be reported using a fixed-size, non-allocating error representation or a non-allocating fatal path.

Constructing the error MUST NOT require another heap allocation. Error formatting MAY allocate only when explicitly requested and MUST have its own failure behavior.

### 15.4 Emergency reserve

A runtime MAY reserve a bounded emergency region for fatal diagnostics or essential cleanup metadata. If it does, the reserve:
- MUST be acquired before ordinary execution can exhaust it.
- MUST NOT be available to ordinary allocations.
- MUST have a fixed documented maximum.
- MUST not be replenished by an allocation that may itself fail.
- MUST be used only for its documented emergency purpose.

The existence of a reserve does not guarantee recovery from arbitrary exhaustion or native faults.

### 15.5 Strong failure atomicity for collection growth

For push, reserve or any operation that grows sequence storage:
- The original sequence remains valid if allocation fails.
- Its length, element order and initialized elements remain unchanged.
- No original element is moved or dropped before the replacement storage is secured and the operation can commit.
- If the new element has not been committed, ownership remains with the caller.
- Temporary storage is released without allocation.
- The operation returns the documented non-allocating error or enters the specified fatal path.

### 15.6 Portable abstract limits

The language MUST define which resource limits are language-guaranteed and which are implementation-defined.

Every implementation-defined limit that affects whether a valid H0 operation can succeed MUST be documented per target/profile and MUST be queryable before the operation is attempted. Queryability is mandatory, not optional or merely preferred. A query MUST return the effective limit for the current process/profile and MUST NOT itself allocate or fail for lack of heap memory.

Gate 1 and Gate 6 MUST specify the public names, result types and availability of the query API. At minimum, the API MUST expose the effective maximum owned-graph depth. Gate 6 MUST additionally expose authority/delegation depth and metadata quotas if those limits can cause an operation to fail.

Every exceeded limit MUST be reported using a stable error category. Implementations MUST NOT silently truncate, wrap, or substitute a different limit. Physical allocation size, pointer width, alignment and ABI details remain Gate 5/6 responsibilities. Gate 2 specifies portable abstract behavior.

### 15.7 Arithmetic versus quota

Integer overflow in size arithmetic is distinct from a valid size request that exceeds a resource quota. Both MUST fail before mutating the affected value.

## 16. Assignment and replacement

### 16.1 Assignment transaction and destination reservation

Assignment MUST be treated as a transaction. Evaluating a destination place does not grant permission to let the replacement expression invalidate or redirect that place.

For every assignment, the compiler MUST perform these steps in this order:

1. Evaluate the destination expression exactly once, including each base and index expression in the language-defined order.
2. Convert the result to a canonical abstract place handle: root identity plus evaluated projection values. The handle is not a promise that a physical address remains stable.
3. Before evaluating the replacement expression, validate destination initialization state, type compatibility, existing loans, aliasing and write permission. Reject the assignment before RHS evaluation if these checks fail.
4. Establish an internal assignment reservation for the destination. The reservation is a compiler analysis capability, not a source-visible reference and cannot escape.
5. Evaluate the replacement expression exactly once while the reservation remains active.
6. If RHS evaluation succeeds, verify that the reservation is still valid and that the replacement is fully initialized and type-correct.
7. Commit the replacement as one non-failing ownership/state transition. The commit MUST identify the same abstract place captured in step 2.
8. Release the previous destination value exactly once, after the replacement is secured.
9. Release the reservation and publish the resulting initialization state.

The reservation MUST be established before the RHS. Checking only after RHS evaluation is insufficient.

For an initialized destination, reservation preserves the old value until commit. For an uninitialized or moved destination, it reserves the selected storage path without inventing an old value. A failed RHS leaves an uninitialized/moved destination unavailable and leaves every other pre-existing value unchanged.

### 16.2 Reservation access and invalidation rules

While an assignment reservation is active:

- Reads of the old destination value needed by the RHS MAY be permitted through direct owner access, subject to all other live-loan rules. This permits ordinary read-modify-write expressions such as x = x + 1.
- Writes, moves, replacement assignments, mutable borrows and any operation that can invalidate or redirect the reserved destination MUST be rejected.
- A shared borrow of the reserved destination MUST be rejected in H0. The reservation is not a shared reference and cannot be converted into one.
- Disjoint projections MAY be accessed only when Section 7 proves them disjoint and the operation cannot invalidate the reserved root or projection.
- If the destination is an element of a sequence, the reservation also protects the sequence's structural identity and index interpretation. Growth, removal, reordering, replacement of the sequence storage, or any other structural mutation of that sequence MUST be rejected until commit or rollback.
- Calls made during RHS evaluation MUST be checked against their reference/var parameter contracts and any statically known effects on the reserved place. A call that may write, move, replace or structurally invalidate the reservation MUST be rejected. If the compiler cannot prove that the call preserves the reservation, it MUST reject the call during that RHS.
- An indirect operation through another alias is subject to the same rules. Source-level indirection MUST NOT bypass a reservation.

For a destination projection through a dynamic index, the evaluated index value is captured in the abstract place handle. The reservation protects the selected element and the collection structure; it does not retain a raw pointer that could become stale after relocation.

### 16.3 Failure atomicity and rollback

If RHS evaluation, replacement construction or validation fails before commit:

- An initialized previous destination remains initialized and unchanged.
- An uninitialized or moved destination remains unavailable.
- Successfully initialized RHS temporaries and replacement components are cleaned exactly once in reverse initialization order.
- No previous destination component is released.
- The reservation is released on every recoverable exit, including error propagation.
- The assignment does not partially commit.

The reservation itself MUST NOT require allocation. It is compile-time/runtime operation state whose representation is covered by the compiler's bounded evaluation/cleanup resources.

### 16.4 Partial aggregate replacement

Replacing a field in a partially moved record is permitted only when the selected field is currently unavailable, or when it is initialized and the reservation can be established under exclusive access.

A successful replacement initializes that field. Whole-record use remains rejected until every field is initialized.

A field reservation does not authorize access to overlapping whole-record places. Disjoint fields may be accessed only under the proof rules in Sections 7 and 16.2.

### 16.5 Self-assignment and overlapping source/destination

A Copy value may be read from the reserved destination to construct its replacement.

A non-Copy value MUST NOT be moved out of an initialized destination while that same destination is reserved for replacement. H0 MUST reject non-Copy self-move assignment rather than create an ownership gap.

If source and destination partially overlap, the operation is rejected in H0 unless the compiler proves that the source read/move, destination reservation, commit and cleanup preserve every ownership and initialization invariant. A move from a disjoint field MAY be permitted when the canonical projection relation proves disjointness and the field initialization state is updated transactionally.

No implementation may use a raw memory copy to implement non-Copy assignment, self-assignment or replacement.

## 17. Deterministic cleanup and failure taxonomy

### 17.1 Cleanup order

On an ordinary scope exit, owned locals are cleaned in reverse successful initialization order.

Within an aggregate, initialized fields are cleaned in reverse successful initialization order. For fully initialized records where construction order is the declared field order, cleanup is reverse field initialization order.

A move transfers the cleanup obligation and suppresses cleanup in the source.

### 17.2 Control-flow exits

Cleanup guarantees:

| Exit category | Required behavior |
|---|---|
| Normal block exit | Clean all initialized owned locals leaving scope |
| Return | Clean locals not transferred by the return |
| Break | Clean locals in scopes exited by the break |
| Continue | Clean locals in scopes exited by the continue |
| Result/Option propagation with ? | Clean locals in scopes exited before propagation |
| Recoverable operation error | Clean temporaries and locals whose scopes are exited; preserve values covered by failure-atomicity rules |
| Aggregate/sequence construction failure | Clean only successfully initialized components |
| Explicit process termination | No ordinary cleanup guarantee |
| Fatal OOM | Only the specified non-allocating emergency cleanup is guaranteed |
| Unrecoverable native fault | No cleanup guarantee |
| Native stack overflow | No ordinary cleanup guarantee unless separately proven by the target runtime contract |

### 17.3 Cleanup does not execute user code

H0 cleanup is compiler/runtime generated. It MUST NOT invoke user-defined destructors, finalizers, callbacks or arbitrary RABBIT code.

This avoids reentrancy and secondary user-code failure during cleanup.

### 17.4 Cleanup failure

Ordinary ownership cleanup MUST be non-failing at the language level. If a platform resource release can fail, the runtime records or reports that failure through a separately specified mechanism without restoring ownership or replacing the primary failure.

A secondary cleanup failure MUST NOT silently replace the primary operation error.

### 17.5 External resources

Gate 2 requires one logical owner and deterministic cleanup semantics for external resources. Gate 4 specifies filesystem/process authority and Gate 6 specifies runtime integration. Those gates MUST use the same ownership transfer, failure and cleanup rules.

No external-resource API may promise stronger cleanup behavior than the platform/runtime can provide.

## 18. Stack, recursion and execution resource behavior

### 18.1 No arbitrary stack-overflow recovery promise

The language does not promise recovery from arbitrary native stack overflow. A runtime MAY detect a configured recursion or stack budget before native exhaustion and return a recoverable resource error.

### 18.2 Explicit bounded traversal

Compiler/runtime algorithms that process untrusted or arbitrarily deep source structures SHOULD use explicit work stacks or enforce deterministic depth limits rather than relying on unbounded host recursion.

### 18.3 Resource budget categories

At minimum, the implementation must distinguish:
- Source and token count.
- Parser nesting.
- AST/type/IR node count.
- Sequence length and capacity.
- Allocation bytes or allocation quota.
- Call recursion/stack budget.
- Recursive cleanup/traversal budget.

The exact values are implementation-defined per target unless a later language edition establishes portable minimums. The API and error categories MUST be deterministic.

## 19. Reference and native implementation obligations

### 19.1 Semantic equivalence

A reference interpreter and a native implementation MUST agree on:
- Ownership acceptance/rejection.
- Initialization and move diagnostics.
- Borrow and lifetime acceptance/rejection.
- Collection invalidation.
- Observable allocation/resource error categories where the fixture controls the failure.
- Cleanup order where externally observable.
- Program output and exit status for accepted fixtures.

### 19.2 No target escape

A backend MUST NOT use target-specific pointer width, register behavior, allocator behavior or object layout to relax a source-level ownership rule.

A backend MUST NOT introduce a dangling reference, duplicate owner, double cleanup or use of uninitialized storage for a source program accepted by the front end.

### 19.3 Implementation validation

Required future implementation evidence includes:
- Instrumented ownership-state assertions.
- Allocation-failure injection at every allocation point in covered operations.
- Randomized CFG and loop generation for borrow-checker testing.
- Differential reference/native tests.
- Fuzzing of partial initialization and cleanup.
- Sanitizer or instrumented allocator runs where supported.
- Repeated-compilation diagnostic determinism checks.

These tests are necessary evidence but are not a formal proof.

## 20. Normative conformance fixture format

### 20.1 Fixture requirements

Each fixture MUST declare:
- Unique stable fixture identifier.
- Required profile.
- One or more source files.
- Expected result: ACCEPT or REJECT.
- For ACCEPT: expected output, exit status and any controlled runtime failure result.
- For REJECT: stable diagnostic phase/code and primary source span.
- Optional setup controlling deterministic allocation-failure injection or resource limits.

The exact serialized fixture format is owned by Gate 9. The examples below define semantic expectations, not a claim that an executable runner or compiler currently exists.

### 20.2 Fixture A — last-use ends shared loan

Expected: ACCEPT.

    profile RCHP-1;

    sprout main() -> Unit {
        var value: Int = 10;
        let shared = &value;
        show(*shared);
        let exclusive = &mut value;
        *exclusive = 20;
        show(value);
    }

The shared reference's last use precedes the mutable borrow. The loan ends after that last use.

### 20.3 Fixture B — shared loan remains live across conditional

Expected: REJECT.

    profile RCHP-1;

    sprout main() -> Unit {
        var value: Int = 10;
        let shared = &value;

        if condition() {
            show(*shared);
        }

        let exclusive = &mut value;
        *exclusive = 20;
        show(*shared);
    }

The later use after the conditional keeps the shared loan live across the join. The mutable borrow conflicts.

### Additional fixture B2 — conditional-only last use

Expected: ACCEPT.

    profile RCHP-1;

    sprout main() -> Unit {
        var value: Int = 10;
        let shared = &value;

        if condition() {
            show(*shared);
        }

        let exclusive = &mut value;
        *exclusive = 20;
        show(value);
    }

The reference may be used in the conditional branch, but it has no use after the join. Its loan ends after its last possible use in the branch. The mutable borrow after the join is therefore accepted. The condition is not a compile-time constant.

### 20.4 Fixture C — two shared loans

Expected: ACCEPT.

    profile RCHP-1;

    sprout main() -> Unit {
        let value: Int = 10;
        let first = &value;
        let second = &value;
        show(*first);
        show(*second);
    }

### 20.5 Fixture D — overlapping mutable loans

Expected: REJECT.

    profile RCHP-1;

    sprout main() -> Unit {
        var value: Int = 10;
        let first = &mut value;
        let second = &mut value;
        *first = 11;
        *second = 12;
    }

### 20.6 Fixture E — disjoint record fields

Expected: ACCEPT, assuming Gate 1 record syntax and field projection rules match.

    profile RCHP-1;

    record Pair {
        left: Int;
        right: Int;
    }

    sprout main() -> Unit {
        var pair = new Pair { left: 1, right: 2 };
        let left_ref = &mut pair.left;
        let right_ref = &mut pair.right;
        *left_ref = 10;
        *right_ref = 20;
    }

Distinct named fields of the same record are disjoint. A borrow of the whole Pair would overlap both fields.

### 20.7 Fixture F — unknown dynamic indices

Expected: REJECT.

    profile RCHP-1;

    sprout main() -> Unit {
        var values = make_values();
        let first = &mut values[index_a()];
        let second = &mut values[index_b()];
        *first = 1;
        *second = 2;
    }

The checker cannot prove the dynamic indices differ. The second mutable borrow conflicts.

### 20.8 Fixture G — mutable reborrow suspends parent

Expected: ACCEPT.

    profile RCHP-1;

    sprout main() -> Unit {
        var value: Int = 10;
        let parent = &mut value;
        {
            let child = &mut *parent;
            *child = 20;
        }
        *parent = 30;
    }

The parent is suspended while child is live and resumes after child ends.

### 20.9 Fixture H — parent use during child reborrow

Expected: REJECT.

    profile RCHP-1;

    sprout main() -> Unit {
        var value: Int = 10;
        let parent = &mut value;
        let child = &mut *parent;
        *parent = 20;
        *child = 30;
    }

The parent is suspended while the child loan is live.

### 20.10 Fixture I — reference to local escapes

Expected: REJECT.

    profile RCHP-1;

    sprout invalid() -> &Int {
        var local: Int = 10;
        return &local;
    }

The referent lifetime ends when the function returns.

### 20.11 Fixture J — returned reference tied to input

Expected: ACCEPT if the explicit Gate 1 lifetime syntax declares the output tied to the input.

    profile RCHP-1;

    sprout identity<'a>(value: &'a Int) -> &'a Int {
        return value;
    }

The signature names exactly one source lifetime.

### 20.12 Fixture K1 — partial record move preserves remaining field

Expected: ACCEPT.

    profile RCHP-1;

    record Pair {
        left: String;
        right: String;
    }

    sprout main() -> Unit {
        let pair = make_pair();
        let left_value = pair.left;
        show(pair.right);
        consume(left_value);
    }

The left field is moved. The independently initialized right field remains readable. The moved value is consumed separately.

### 20.13 Fixture K2 — whole-record use after partial move

Expected: REJECT.

    profile RCHP-1;

    record Pair {
        left: String;
        right: String;
    }

    sprout main() -> Unit {
        let pair = make_pair();
        let left_value = pair.left;
        show(pair.right);
        consume(pair);
    }

The whole-record consume is rejected because left has moved and has not been reinitialized.

### 20.14 Fixture L — reinitialize moved field

Expected: ACCEPT if construction succeeds and all other fields remain initialized.

    profile RCHP-1;

    record Pair {
        left: String;
        right: String;
    }

    sprout main() -> Result<Unit, Error> {
        var pair = make_pair()?;
        let old_left = pair.left;
        pair.left = make_string()?;
        consume(pair);
        return Ok(unit);
    }

After successful replacement, both fields are initialized and the record can be consumed.

### 20.15 Fixture M — aliased mutable parameters

Expected: REJECT at call site.

    profile RCHP-1;

    sprout update(var first: Int, var second: Int) -> Unit {
        first = 10;
        second = 20;
    }

    sprout main() -> Unit {
        var value: Int = 0;
        update(value, value);
    }

The two actual arguments overlap.

### 20.16 Fixture N — sequence growth while element borrow lives

Expected: REJECT.

    profile RCHP-1;

    sprout attempt_growth(values: &mut Seq<Int>) -> Option<Unit> {
        let item = values.get(0)?;
        let growth_result = values.push(20);
        show(*item);
        return Some(unit);
    }

The shared element loan is collection-wide and prevents structural mutation.

### 20.17 Fixture O — failed sequence growth preserves old state

Expected: ACCEPT with deterministic injected allocation failure; operation returns the documented allocation error and the sequence remains unchanged.

    profile RCHP-1;

    sprout verify_growth_failure(values: &mut Seq<Int>) -> Result<Unit, Error> {
        let before = values.len();
        let result = values.push_with_injected_failure(20);
        assert(result.is_allocation_error());
        assert(values.len() == before);
        match values.get(0) {
            Some(value) => assert(*value == 10),
            None => return Err(Error::FixtureFailure)
        }
        return Ok(unit);
    }

The injected-failure helper is a conformance-runner facility, not a required ordinary-user standard-library API. Gate 9 must define its fixture representation.

### 20.18 Fixture P — replacement failure preserves destination

Expected: ACCEPT with deterministic injected allocation failure; current remains the original value.

    profile RCHP-1;

    sprout verify_replacement_failure(current: &mut Resource) -> Result<Unit, Error> {
        let result = replace_with_injected_allocation_failure(current);
        assert(result.is_allocation_error());
        assert(current.is_original_resource());
        return Ok(unit);
    }

The helper is a conformance fixture facility. The test asserts transactional replacement and exactly-once ownership.

### 20.19 Fixture Q — cleanup on propagation

Expected: ACCEPT; the owned file resource is released on each recoverable propagation path.

    profile RCHP-1;

    sprout process() -> Result<Unit, Error> {
        let file = open_file()?;
        let data = read_data(&file)?;
        write_output(data)?;
        return Ok(unit);
    }

The exact resource API and error types belong to Gate 1/Gate 4/Gate 6. Gate 2 requires the cleanup behavior.

### 20.20 Fixture R — failed aggregate construction

Expected: ACCEPT; initialized fields are cleaned exactly once, and uninitialized fields are not touched.

    profile RCHP-1;

    record Pair {
        left: Resource;
        right: Resource;
    }

    sprout build() -> Result<Pair, Error> {
        return Ok(new Pair {
            left: make_resource()?,
            right: make_resource_with_failure()?
        });
    }

The fixture runner MUST instrument cleanup events and verify reverse initialization order.

### 20.21 Fixture S — unknown branch loan liveness

Expected: REJECT if a reference is used after the join; ACCEPT if all possible uses precede the join and the reference is dead thereafter.

The fixture set MUST include both forms, with the branch condition not compile-time constant.

### 20.22 Fixture T — loop-carried loan

Expected: deterministic result according to the CFG fixed point. A loan used on a later iteration remains live across the back edge; conflicting mutation in that interval is rejected.

The fixture MUST include both a valid loop whose borrow ends before mutation and an invalid loop carrying a borrow across a conflicting write.

### 20.23 Fixture U — cleanup after break and continue

Expected: ACCEPT; resources owned by scopes exited by break/continue are cleaned in reverse initialization order exactly once.

The fixture MUST instrument cleanup order and verify that resources in scopes not exited remain owned.

### 20.24 Fixture V — fatal native fault

Expected: no assertion of ordinary cleanup. The test must verify only the explicitly specified process/runtime behavior; it MUST NOT require cleanup after an unrecoverable native fault.

### 20.25 Fixture W — correlated branch provenance (documented conservative rejection)

Expected: REJECT by the H0 path-insensitive may-live algorithm, even though each concrete execution path is non-conflicting.

    profile RCHP-1;

    sprout main() -> Unit {
        var a: Int = 1;
        var b: Int = 2;
        let condition_value = condition();
        var reference: &Int = &a;

        if condition_value {
            reference = &a;
        } else {
            reference = &b;
        }

        if condition_value {
            b = 3;
        } else {
            a = 4;
        }

        show(*reference);
    }

The first branch correlates the selected reference with the value that is not mutated by the second branch. The H0 may-live union loses that correlation and conservatively retains both possible loans at the mutation join. A conforming implementation rejects this fixture. This rejection is a documented precision limitation, not a claim that a concrete execution necessarily contains an aliasing violation.


### 20.26 Fixture X1 — RHS attempts to invalidate reserved sequence destination

Expected: REJECT.

    profile RCHP-1;

    sprout append_and_return(values: &mut Seq<Int>) -> Int {
        values.push(9);
        return 5;
    }

    sprout main() -> Unit {
        var values = make_values();
        values[0] = append_and_return(&mut values);
    }

The destination element and sequence structure are reserved before RHS evaluation. Passing the same sequence to a mutable parameter would structurally mutate the reserved owner and MUST be rejected before the callee executes.

### 20.27 Fixture X2 — read-modify-write of reserved destination

Expected: ACCEPT.

    profile RCHP-1;

    sprout main() -> Unit {
        var value: Int = 10;
        value = value + 1;
        show(value);
    }

The RHS reads the old value through direct owner access. The reservation prevents conflicting mutation but does not prohibit this read.

### 20.28 Fixture Y — overwritten reference releases obsolete provenance

Expected: ACCEPT.

    profile RCHP-1;

    sprout main() -> Unit {
        var a: Int = 1;
        var b: Int = 2;
        let first = &a;
        var selected = first;
        selected = &b;
        let exclusive = &mut a;
        *exclusive = 3;
        show(*selected);
    }

After selected is overwritten, its association with the loan of a is killed. The old loan is not retained unless another live reference value or child still carries it. The mutable borrow of a is therefore accepted.

### 20.29 Fixture Z — temporary returned reference remains live through call

Expected: ACCEPT.

    profile RCHP-1;

    sprout identity<'a>(value: &'a Int) -> &'a Int {
        return value;
    }

    sprout consume(value: &Int) -> Unit {
        show(*value);
    }

    sprout main() -> Unit {
        var value: Int = 10;
        consume(identity(&value));
        let exclusive = &mut value;
        *exclusive = 20;
    }

The temporary reference returned by identity remains live for the complete consume call. Its loan ends after the call because no reference value carries it beyond that point. The subsequent mutable borrow is accepted.

## 21. Soundness obligations and limits of evidence

A safe implementation must preserve at least these invariants:

1. **Ownership uniqueness:** no non-Copy owned resource has multiple independent owners.
2. **Initialization safety:** every read and borrow refers to initialized storage.
3. **Move safety:** moved-from storage is unavailable until valid reinitialization.
4. **Borrow safety:** conflicting overlapping loans do not coexist.
5. **Lifetime safety:** every reference remains valid throughout every permitted use.
6. **Invalidation safety:** storage cannot be invalidated while a reference to it remains usable.
7. **Cleanup safety:** every owned resource is released at most once.
8. **Failure safety:** recoverable failures preserve the specified ownership and initialization invariants.

The formal statement to be established is preservation: if a program state satisfies the ownership, initialization, loan and lifetime invariants and one safe execution step occurs, the resulting state also satisfies those invariants.

This document does not provide a complete formal proof. A proof requires:
- A complete abstract machine.
- Formal typing and state-transition rules.
- A proof of preservation for every operation.
- A proof that the borrow-checker algorithm enforces those rules.
- A correspondence argument between abstract semantics and each implementation/backend.

Tests, fuzzing, sanitizers and differential execution are evidence but are not substitutes for that proof.

## 22. Cross-gate responsibilities

| Topic | Gate 2 responsibility | Other gate |
|---|---|---|
| Reference types and borrow semantics | Abstract ownership/lifetime rules | Gate 1 grammar and typing integration |
| var parameter aliasing | Exclusive-loan rule | Gate 1 parameter syntax |
| Seq.get | Borrow/invalidation contract | Gate 1 API signature |
| Module/package identity | No cross-module lifetime escape | Gate 3 identity and imports |
| Filesystem path/resource authority | General ownership and cleanup | Gate 4 capabilities and path safety |
| Object layout and physical size | Abstract finite-size validity | Gate 5 target layout |
| Allocation and runtime services | Language-visible failure guarantees | Gate 6 runtime interface |
| Seed implementation | No seed-specific memory privilege | Gate 7 seed manifest |
| Reproducible ownership diagnostics | Semantic determinism | Gate 8 build reproducibility |
| Executable fixture format and full source-to-native validation | Semantic test obligations | Gate 9 conformance plan |

No gate may silently redefine another gate's contract. Cross-gate conflicts must be resolved in both specifications before either dependent gate is approved.

## 23. Independent review finding disposition

This table maps the supplied review to the normative sections added in this revision. A mapping is not evidence that the finding has been accepted as resolved by the reviewer.

| Finding | Severity in review | Proposed resolution sections | Remaining evidence required |
|---|---|---|---|
| G2-01 deterministic borrow algorithm | High | 7, 8, 11, 20 | Independent algorithm review; CFG/loop fixtures; explicit H0 completeness boundary |
| G2-02 reborrow/suspension | High | 9, 11, 20 | Nested reborrow, temporary identity and function-boundary review |
| G2-03 partial moves/initialization | High | 4, 5, 17, 20 | State-transition review; construction/cleanup tests |
| G2-04 projection/alias analysis | High | 7, 8, 12 | Overlap relation review; mutable argument fixtures |
| G2-05 lifetime/escape | High | 10, 11, 12 | Lifetime/provenance dataflow review; Gate 1 syntax reconciliation |
| G2-06 collection invalidation | High | 13, 20 | Seq API reconciliation; invalidation tests |
| G2-07 allocation failure | High | 15, 16, 20 | Failure injection and emergency path review |
| G2-08 cleanup/failure taxonomy | High | 17, 20 | Exit-path and resource integration review |
| G2-09 generic Copy | High | 6 | Gate 1 generic constraint/coherence reconciliation |
| G2-10 assignment replacement | High | 11, 16, 20 | Destination reservation, alias/invalidation analysis, self/overlap assignment and failure atomicity tests |
| G2-11 recursive storage/cleanup | High | 14, 17, 20 | Validate depth limit, fixed work-stack capacity and fatal invariant behavior |
| G2-12 portable resource limits | Medium | 15, 18 | Gate 5/6 target limit and runtime API reconciliation |


### 23.2 Follow-up review findings supplied on 2026-12-31

A follow-up review report identified findings G2-R1 through G2-R5 against commit 1ae65a979979e15d15f9366f9b3ce99bd859449c. The report's verdict was Request changes. The report was supplied to the project outside GitHub; its author identity, qualifications and independence are not authenticated by this repository record. The dispositions below record the specification changes made in response, not reviewer acceptance or proof of resolution.

| Finding | Review severity | Response in this revision | Evidence still required |
|---|---|---|---|
| G2-R1 assignment destination can be invalidated during RHS evaluation | High | Sections 11.1, 11.10 and 16.1–16.3 add pre-RHS destination validation, an assignment reservation, invalidation/effect restrictions, and rollback rules. Fixtures X1 and X2 cover invalidating mutation and read-modify-write. | Independent follow-up review of reservation semantics, especially indirect calls, dynamic sequence indices and every recoverable exit. |
| G2-R2 may-live unions reject path-correlated safe programs | Medium | Section 11.13 explicitly documents path-insensitive false positives as an intentional H0 completeness restriction. Fixture W records the conservative rejection. | Owner acceptance of this expressiveness limitation and independent confirmation that the rejection cannot create an unsound acceptance. |
| G2-R3 reference provenance lacks a complete reaching-definition transfer model | Medium | Section 11.11 defines forward provenance state, definite-definition joins, kill/gen behavior, moves, copies, wrappers, returns and loop fixed points. Fixture Y covers overwritten provenance. | Independent review of the transfer equations and adversarial branch/loop tests under Gate 9. |
| G2-R4 nested/overlapping assignment failure atomicity is underspecified | Medium | Sections 16.3–16.5 define rollback, partial aggregate replacement, self-move rejection and overlap constraints. | Independent review and executable nested/overlap/failure-injection fixtures under Gate 9. |
| G2-R5 temporary reference values may escape loan accounting | Medium | Section 11.12 requires identities and liveness for unnamed reference-valued expressions and wrappers. Fixture Z covers a returned temporary passed directly to a call. | Independent review of temporary lifetime boundaries, nested calls, wrappers and returned references. |

The same report also questioned whether recursive cleanup has a defined bounded-work exhaustion behavior. Sections 14.3–14.4 now require a profile-defined maximum owned-graph depth and a pre-existing fixed-capacity iterative cleanup stack. Independent review and target/runtime reconciliation remain required.

None of these changes closes the Gate 2 review. Every response remains provisional until a reviewer examines the revised exact commit and the project owner explicitly approves Gate 2.

### 23.1 Deliberate restrictions used to close ambiguity

This revision chooses conservative H0 restrictions instead of leaving underspecified behavior:
- Collection loans are collection-wide.
- Dynamic-index projections overlap conservatively.
- References cannot be stored in heap aggregates or sequences.
- Returned references are tied to exactly one explicit input lifetime.
- No lifetime variance or reference subtyping.
- No enum-payload or sequence-element partial moves.
- No user-defined destructors or interior mutability.
- No recovery promise for arbitrary native faults or stack overflow.
- Recursive cleanup cannot rely on unbounded native recursion or allocation after fatal OOM.

These restrictions may be challenged by reviewers, but they are explicit and testable.

## 24. Open decisions and Gate 1 reconciliation register

The following matters remain intentionally open pending the relevant gate owners and technical review:

1. Exact reference type, borrow expression and lifetime parameter grammar — Gate 1.
2. Exact signature and spelling of Seq.get, Seq.take and mutable sequence access — Gate 1.
3. Exact syntax for generic Copy constraints — Gate 1.
4. Whether H0 permits references as function return values using explicit lifetime parameters — this document proposes yes under Section 10; Gate 1 must reconcile.
5. Exact Result/Option error types for allocation and resource failures — Gate 1/Gate 6.
6. Exact resource-limit query API and runtime configuration — Gate 1/Gate 6.
7. Exact filesystem handle ownership API — Gate 4/Gate 6.
8. Exact conformance fixture serialization and failure injection interface — Gate 9.
9. Formal proof method and trusted computing base — separate assurance work; not implied by Gate 2 approval.

An open syntax/API item MUST NOT be treated as permission for an implementation to invent a compiler-only construct. Until reconciled, examples are semantic pseudocode and the affected surface remains provisional.

## 25. Gate 2 acceptance criteria

Gate 2 may be presented for project-owner approval only when all of the following are true:

- [ ] Every rule in Sections 1–19 is internally consistent and normative where marked.
- [ ] The abstract place model and overlap relation are independently reviewed.
- [ ] The borrow-checking algorithm, fixed-point rules, joins, loop behavior, exit behavior, reaching-provenance transfer and temporary-reference liveness are independently reviewed.
- [ ] The H0 may-live algorithm's documented conservative false-positive boundary is accepted explicitly.
- [ ] Reborrowing, suspension and parent resumption are unambiguous.
- [ ] Lifetime constraints and escape rules are reconciled with Gate 1 grammar and type-system rules.
- [ ] Partial move, initialization and cleanup state transitions are unambiguous.
- [ ] Copy and generic constraints are reconciled with Gate 1.
- [ ] Seq.get and collection invalidation are reconciled with Gate 1.
- [ ] Allocation failure, emergency error representation and failure atomicity are operationally specified.
- [ ] Assignment reservations prevent RHS invalidation of captured destinations and are released on every recoverable exit.
- [ ] Recursive cleanup has a documented maximum graph depth and a pre-existing fixed-capacity work stack with defined exhaustion behavior.
- [ ] Cleanup guarantees distinguish recoverable failures, fatal exhaustion and unrecoverable faults.
- [ ] Recursive storage and cleanup are bounded and do not rely on unbounded native recursion.
- [ ] Every fixture in Section 20, including separate K1/K2 partial-move cases and documented conservative-rejection fixture W, has an agreed executable representation under Gate 9.
- [ ] All 12 independent review findings have a documented disposition and follow-up review.
- [ ] No unresolved critical soundness ambiguity remains.
- [ ] The exact reviewed specification commit is identified.
- [ ] The project owner explicitly approves Gate 2.

Passing this checklist does not authorize compiler implementation until all nine D9 gates are separately approved.

## 26. Current status and non-authorization

**Gate 2 status:** revised normative proposal; project-owner approved on 2027-01-01; pending full acceptance-criteria completion (Section 25 checklist items requiring independent technical review remain outstanding).  
**Independent review status:** one review report supplied; follow-up review of this revision is outstanding.  
**Gate 1 status:** separate proposal; not approved.  
**Implementation:** not authorized.  
**Merge:** not authorized.  
**Release/deployment:** not authorized.  
**Genesis 2:** not authorized.

No compiler, borrow checker, allocator, runtime, standard-library implementation or executable conformance suite is created by this document.

The purpose of this revision is to provide a precise, reviewable semantic contract and concrete counterexamples so that independent reviewers can challenge it before any implementation is authorized.


## 27. Capability ownership and revocation compatibility amendment

**Amendment ID:** RPIA-G2-001  
**Version:** 0.2  
**Status:** proposed normative amendment; not approved.  
**Supersedes:** conflicting provisional capability-handle lifetime wording in the standalone RPIA-G2-001 v0.1 draft.  
**Dependencies:** Gate 1 reference syntax; Gate 4 operating-system enforcement; Gate 6 authority identity, revocation and metadata lifecycle; Gate 9 conformance.

This section is normative only if Gate 2 is approved. It defines source-level ownership and cleanup obligations. Gate 6 defines the concrete runtime representation and state transitions.

### 27.1 Three distinct entities

The language MUST distinguish:

1. **Access handle:** an affine, non-Copy value permitting operations within one authority.
2. **Authority record:** runtime-managed state identified by an opaque authority identity; it records scope, operations, constraints, parent identity and validity.
3. **Revocation handle:** an affine, non-Copy value carrying the exclusive program-visible right to revoke one authority and its descendants.

An access handle is not a revocation handle. Destroying an access handle MUST NOT, by itself, revoke the authority. Destroying a live revocation handle MUST revoke its authority subtree before the handle's cleanup completes.

### 27.2 Ownership and borrowing

Access handles and revocation handles MUST be non-Copy and affine. They MUST NOT implement user-defined Copy, implicit cloning, serialization or identity reconstruction.

Moving either handle transfers the handle's ownership obligation without changing the referenced authority identity. A move MUST NOT create a second handle or alter the authority record.

Operations that only exercise granted authority MUST accept a shared reference to the access handle. They MUST NOT consume the handle by value. Revocation MUST require an exclusive mutable reference to the revocation handle.

The exact source syntax is defined by Gate 1. The semantic parameter modes are:
- `&'a T`: shared borrow for lifetime `'a`.
- `&'a mut T`: exclusive mutable borrow for lifetime `'a`.

No operation may retain either borrow beyond its declared call lifetime unless a separately approved API contract explicitly permits a returned reference tied to that input lifetime.

### 27.3 Delegation

Delegation MUST be explicit and atomic. Successful delegation creates:
- one child authority record with a fresh identity;
- one child access handle; and
- exactly one child revocation handle.

The child's scope, operations, constraints, lifetime and delegation rights MUST be subsets of the parent's effective authority. A child cannot widen authority through nested delegation. The parent-child relation MUST be acyclic and immutable after publication.

If any allocation, validation, quota or depth check fails, no child authority or handle may become observable, the parent remains unchanged, and all unpublished temporary state is cleaned. The caller retains ownership of any input values not explicitly moved by the failed call.

H0 MUST NOT support copying, splitting or duplicating a revocation handle. Transfer of revocation authority to another task, thread or process is outside H0.

### 27.4 Destruction and revocation

Destroying an access handle releases only that handle. It does not revoke the authority and does not invalidate independently held descendant access handles.

Destroying a live revocation handle MUST synchronously revoke its authority and every descendant before the handle's cleanup completes. Explicit revocation is idempotent: after successful explicit revocation, later destruction of the same revocation handle performs no additional state transition.

Revocation is monotonic. Once an authority is revoked, it MUST never become valid again. A moved handle cannot evade revocation because identity belongs to the authority record, not to the source-level handle.

A revocation operation MUST fail closed. It MUST NOT report success until the runtime has made the authority and all descendants observably invalid to subsequent operation admissions. Already committed operating-system operations cannot be promised cancellation; Gate 4 and Gate 6 define the operation-admission/commit boundary.

A parent access handle may be destroyed while a child remains valid, provided the child's authority and revocation handle remain valid. The parent authority record MUST remain available for ancestor-validity checks until no live descendant or in-flight operation can depend on it. The parent revocation handle, if still live, retains the ability to revoke the entire subtree.

### 27.5 Cleanup ordering and failure behavior

Revocation-handle cleanup is a security-critical, non-allocating operation. It MUST NOT invoke user code, perform arbitrary callbacks, or fail at the language level. The runtime MUST reserve or otherwise guarantee the metadata/work capacity required to complete revocation before publishing the handle.

The runtime MUST NOT reclaim an authority record while:
- its revocation handle remains live;
- any access handle or descendant requires its validity state;
- any admitted operation may still refer to it; or
- any runtime lineage structure still references it.

If runtime metadata cannot be safely reclaimed, it MAY be retained longer. Reclamation MUST never precede invalidation or create identity reuse while a stale handle, descendant or in-flight operation can refer to the old identity.

External resources are separate owned resources. Revoking authority prevents future authorized operations; it does not silently duplicate, destroy or transfer the ownership of an already opened resource. Gate 4/6 MUST specify whether each operation revalidates authority and how open OS handles are treated.

### 27.6 Required Gate 6 contract

Gate 6 MUST define the authority-record state machine, identity format and non-reuse rule, ancestor validation, subtree revocation algorithm, handle-drop behavior, operation admission boundary, metadata exhaustion behavior, and safe reclamation. Gate 6 MUST NOT rely on source-level reference counting or shared ownership.

### 27.7 Conformance fixtures

Gate 9 MUST define executable fixtures covering at least:
- moving an access handle preserves identity and does not revoke;
- destroying an access handle does not revoke a live child;
- destroying a revocation handle revokes its authority and descendants;
- explicit revoke followed by destruction is idempotent;
- child revocation leaves the parent valid;
- failed delegation publishes no child and leaves the parent unchanged;
- a parent record remains available while descendants need ancestor checks;
- metadata exhaustion fails closed;
- identity is not reused while any stale reference can exist;
- revocation does not silently destroy an independently owned external resource.

### 27.8 Amendment precedence and unresolved cross-gate work

This amendment supersedes any earlier provisional statement that parent-handle destruction alone determines child validity. It does not supersede the general ownership, borrow, lifetime, cleanup or resource-limit rules in Sections 1–26.

Gate 1 must add and validate the reference syntax and update capability signatures. Gate 6 must define the runtime state machine. Gate 4 must define OS-handle binding and TOCTOU-resistant operation enforcement. Gate 9 must turn the fixtures into executable conformance cases.

No implementation, merge, release, deployment or Genesis 2 work is authorized by this amendment.


## 28. Cleanup capacity for rejected construction

Section 14.3's fixed-capacity stack guarantee applies to valid committed owned graphs, but rejected candidate construction MUST also be bounded. The following ordering is REQUIRED and takes precedence over any interpretation that attaches an over-depth child before checking the resulting depth.

Before an operation transfers ownership of a child into a candidate parent, it MUST compute the candidate resulting depth from the already-valid child depth and the candidate parent's own nesting contribution. If the resulting depth would exceed `MAX_OWNED_DEPTH`, the operation MUST reject before attaching or moving the child.

On rejection:
- the child remains owned by its original owner and is not part of the candidate parent;
- any independently initialized candidate-parent components are cleaned as a graph whose depth is at most `MAX_OWNED_DEPTH`;
- no cleanup traversal may need a frame for a graph that was never committed;
- no allocation is permitted during cleanup; and
- the operation leaves all pre-existing values unchanged.

If construction has already moved an input component before the depth can be known, that construction order is non-conforming. Implementations MUST arrange validation before ownership transfer, or use an equivalent reservation protocol that guarantees the input remains independently cleanable.

Gate 9 MUST include:
1. construction at exactly `MAX_OWNED_DEPTH` succeeds;
2. construction one level beyond the limit is rejected before child attachment;
3. rejection cleans candidate components exactly once;
4. the original child remains valid and usable after rejection; and
5. failure injection at every pre-commit allocation point preserves these invariants.

This rule closes only the specification's ordering ambiguity. It is not implementation evidence.

## 29. Mandatory maximum-depth query

The maximum owned-graph depth is an implementation-defined, per-target/profile limit and MUST be queryable before constructing a graph whose depth may approach the limit.

The public API name is provisionally `RuntimeLimits.max_owned_depth() -> Int`. It MUST return a positive value, MUST be stable for the lifetime of the process, MUST NOT allocate, and MUST report the same effective value used by the runtime's construction and cleanup checks.

Gate 1 owns the final public spelling and type declaration. Gate 6 owns runtime implementation and target-specific values. If either gate changes the API spelling, it MUST preserve these semantics and update this document before Gate 2 approval.
