# RABBITC Memory and Resource Model — Gate 2 Normative Specification Proposal

**Status:** revised normative proposal; not approved by the project owner.  
**Gate:** D9 prerequisite 2 of 9 — Memory/resource model.  
**Supersedes:** the initial 300-line proposal on this branch.  
**Review basis:** independent specification review supplied on 2026-12-31; findings G2-01 through G2-12 are tracked in Section 23.  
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
- UseReference(reference-id).
- DefineReference(reference-id, loan-id).
- Call(parameter contracts, actual places).
- Return.
- Break / Continue.
- Propagate.
- Drop(place).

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

### 11.10 Normative transfer procedure

The following procedure fixes the event ordering and the reference-to-loan mapping used by Sections 11.3–11.7.

Each reference variable has a finite provenance set. A direct borrow defines one fresh loan identity. Copying a shared reference copies its provenance set. Moving a mutable reference transfers its provenance set and makes the source reference unavailable. A reborrow defines a fresh child loan whose parent is the source reference's active loan. A permitted returned reference receives the provenance of the single input lifetime named by the function signature.

For every basic block b, the checker computes reference liveness as follows:

    for every block b:
        LIVE_IN[b]  = {}
        LIVE_OUT[b] = {}

    repeat:
        changed = false

        for b in reverse_postorder(CFG):
            out = union(LIVE_IN[s] for each reachable successor s of b)
            live = copy(out)

            for event e in reverse(events[b]):
                if e defines reference r:
                    remove r from live
                if e uses reference r:
                    add r to live

            if out != LIVE_OUT[b] or live != LIVE_IN[b]:
                LIVE_OUT[b] = out
                LIVE_IN[b] = live
                changed = true
    until not changed

The finite reference-variable set and monotone union at successors guarantee termination.

For each event position p, LIVE_AT[p] is the set of references live immediately before or after p, plus references explicitly used by p. The active loan set is:

    ACTIVE_LOANS[p] =
        union(PROVENANCE[r] for each r in LIVE_AT[p])
        union all ancestors of those loans

A parent loan included only because a child is active is marked SUSPENDED for conflicting access through the parent. It remains part of the active ancestry and cannot be discarded while the child is live.

At a reference-definition event, the right-hand-side expression is evaluated first. The old destination reference remains live during that evaluation. The assignment then ends the old destination association and installs the new provenance. A move of a mutable reference transfers provenance; it does not duplicate it.

At a borrow event:
1. Evaluate the borrowed place once.
2. Compute its canonical place and projection path.
3. Check the new borrow against all loans active immediately before the event.
4. Create a fresh loan identity with its parent, if any.
5. Associate the result reference with that loan.
6. Keep the loan active after the event only if the result reference is live after the event or a permitted child/result retains it.

At every access event, determine the access origin:
- Direct owner access.
- Access through a shared reference.
- Access through a mutable reference.
- Access through a child reborrow.

An access through a reference is authorized only by the provenance of that reference. For every other active loan, apply the overlap and conflict rules in Sections 7–9. An access through a suspended parent is rejected if it conflicts with a live child.

At a call event, all actual reference arguments are live for the call. Validate pairwise overlap using parameter access modes before entering the callee. A returned reference may inherit provenance from exactly one declared input lifetime. The caller associates that provenance with the result reference before continuing liveness analysis.

At a return, break, continue or propagation event, use the CFG edge to determine which reference variables remain live. Loans not carried by a live reference or child are ended on that edge. A returned reference is the only permitted way for a loan to cross a function boundary, and it must satisfy Section 10.

The checker MUST use this transfer procedure, or a formally equivalent procedure with identical results on all normative fixtures. It MUST NOT replace the may-live union at branch joins with an intersection.

### 11.9 Algorithmic acceptance criteria

Two conforming compilers given the same source, profile and semantic inputs MUST agree on accept/reject results for the normative fixtures.

Diagnostic wording MAY differ. Diagnostic phase/code and primary source span MUST be stable according to Gate 1/Gate 9 diagnostic contracts.

This algorithm is a proposed implementable model, not a proof that an implementation is sound. Gate 9 must define conformance execution; independent soundness work must examine the algorithm and its implementation.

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

### 14.3 Recursive cleanup

Cleanup MUST release every initialized owned child exactly once.

An implementation MUST NOT require unbounded native call-stack recursion to clean arbitrarily deep values. It MUST use an explicitly bounded strategy, an iterative work structure whose own resource behavior is specified, or reject/limit depth before cleanup can exceed the documented bound.

Cleanup MUST NOT allocate after a fatal allocation failure. The mechanism used for recursive cleanup must therefore have bounded or pre-existing resources.

### 14.4 Resource exhaustion during traversal

If recursive construction or traversal reaches a documented resource limit, it MUST fail before exposing a partially initialized result. Any already initialized owned components are cleaned according to Section 17.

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

Implementation-defined limits MUST be:
- Documented per target/profile.
- Queryable through a specified API before reliance where practical.
- Reported using a stable error category when exceeded.
- Independent of silent truncation or undefined behavior.

Physical allocation size, pointer width, alignment and ABI details remain Gate 5/6 responsibilities. Gate 2 specifies portable abstract behavior.

### 15.7 Arithmetic versus quota

Integer overflow in size arithmetic is distinct from a valid size request that exceeds a resource quota. Both MUST fail before mutating the affected value.

## 16. Assignment and replacement

### 16.1 Transactional replacement

For assignment to an initialized place, the language MUST:
1. Evaluate the destination place once.
2. Evaluate the replacement expression once.
3. Successfully construct and validate the replacement value.
4. Verify borrow, alias and initialization constraints.
5. Commit the replacement.
6. Release the previous value exactly once.
7. Update initialization state.

The exact internal commit sequence MAY vary only if it is observationally equivalent and preserves the guarantees below.

### 16.2 Failure atomicity

If evaluation or construction of the replacement fails before commit:
- The previous destination value remains initialized and unchanged.
- The replacement's successfully initialized components are cleaned.
- No previous destination component is released.
- The assignment does not partially commit.

### 16.3 Partial aggregate replacement

Replacing a field in a partially moved record is permitted only if the destination field is currently unavailable or the operation can safely replace an initialized field under exclusive access.

A successful replacement initializes that field. Whole-record use remains rejected until every field is initialized.

### 16.4 Self-assignment and overlap

If source and destination are the same place, the compiler MUST preserve single ownership and MUST NOT drop the value before it is safely retained or transferred.

If source and destination partially overlap, the operation is rejected in H0 unless the compiler can prove an evaluation and commit sequence that preserves all ownership and initialization invariants.

No implementation may use a raw memory copy to implement non-Copy self-assignment.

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

### 20.12 Fixture K — partial record move

Expected: ACCEPT for access to the remaining initialized field; REJECT for whole-record use until reinitialized.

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

The final whole-record consume is rejected because left has moved.

### 20.13 Fixture L — reinitialize moved field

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

### 20.14 Fixture M — aliased mutable parameters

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

### 20.15 Fixture N — sequence growth while element borrow lives

Expected: REJECT.

    profile RCHP-1;

    sprout attempt_growth(values: &mut Seq<Int>) -> Option<Unit> {
        let item = values.get(0)?;
        let growth_result = values.push(20);
        show(*item);
        return Some(unit);
    }

The shared element loan is collection-wide and prevents structural mutation.

### 20.16 Fixture O — failed sequence growth preserves old state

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

### 20.17 Fixture P — replacement failure preserves destination

Expected: ACCEPT with deterministic injected allocation failure; current remains the original value.

    profile RCHP-1;

    sprout verify_replacement_failure(current: &mut Resource) -> Result<Unit, Error> {
        let result = replace_with_injected_allocation_failure(current);
        assert(result.is_allocation_error());
        assert(current.is_original_resource());
        return Ok(unit);
    }

The helper is a conformance fixture facility. The test asserts transactional replacement and exactly-once ownership.

### 20.18 Fixture Q — cleanup on propagation

Expected: ACCEPT; the owned file resource is released on each recoverable propagation path.

    profile RCHP-1;

    sprout process() -> Result<Unit, Error> {
        let file = open_file()?;
        let data = read_data(&file)?;
        write_output(data)?;
        return Ok(unit);
    }

The exact resource API and error types belong to Gate 1/Gate 4/Gate 6. Gate 2 requires the cleanup behavior.

### 20.19 Fixture R — failed aggregate construction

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

### 20.20 Fixture S — unknown branch loan liveness

Expected: REJECT if a reference is used after the join; ACCEPT if all possible uses precede the join and the reference is dead thereafter.

The fixture set MUST include both forms, with the branch condition not compile-time constant.

### 20.21 Fixture T — loop-carried loan

Expected: deterministic result according to the CFG fixed point. A loan used on a later iteration remains live across the back edge; conflicting mutation in that interval is rejected.

The fixture MUST include both a valid loop whose borrow ends before mutation and an invalid loop carrying a borrow across a conflicting write.

### 20.22 Fixture U — cleanup after break and continue

Expected: ACCEPT; resources owned by scopes exited by break/continue are cleaned in reverse initialization order exactly once.

The fixture MUST instrument cleanup order and verify that resources in scopes not exited remain owned.

### 20.23 Fixture V — fatal native fault

Expected: no assertion of ordinary cleanup. The test must verify only the explicitly specified process/runtime behavior; it MUST NOT require cleanup after an unrecoverable native fault.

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
| G2-01 deterministic borrow algorithm | High | 7, 8, 11 | Independent algorithm review; CFG/loop fixtures |
| G2-02 reborrow/suspension | High | 9, 11 | Nested reborrow and function-boundary review |
| G2-03 partial moves/initialization | High | 4, 5, 17, 20 | State-transition review; construction/cleanup tests |
| G2-04 projection/alias analysis | High | 7, 8, 12 | Overlap relation review; mutable argument fixtures |
| G2-05 lifetime/escape | High | 10, 12 | Lifetime constraint review; Gate 1 syntax reconciliation |
| G2-06 collection invalidation | High | 13, 20 | Seq API reconciliation; invalidation tests |
| G2-07 allocation failure | High | 15, 16, 20 | Failure injection and emergency path review |
| G2-08 cleanup/failure taxonomy | High | 17, 20 | Exit-path and resource integration review |
| G2-09 generic Copy | High | 6 | Gate 1 generic constraint/coherence reconciliation |
| G2-10 assignment replacement | High | 16, 20 | Self/overlap assignment and failure atomicity tests |
| G2-11 recursive storage/cleanup | High | 14, 17 | Deep recursion and bounded cleanup validation |
| G2-12 portable resource limits | Medium | 15, 18 | Gate 5/6 target limit and runtime API reconciliation |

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
- [ ] The borrow-checking algorithm, fixed-point rules, joins, loop behavior and exit behavior are independently reviewed.
- [ ] Reborrowing, suspension and parent resumption are unambiguous.
- [ ] Lifetime constraints and escape rules are reconciled with Gate 1 grammar and type-system rules.
- [ ] Partial move, initialization and cleanup state transitions are unambiguous.
- [ ] Copy and generic constraints are reconciled with Gate 1.
- [ ] Seq.get and collection invalidation are reconciled with Gate 1.
- [ ] Allocation failure, emergency error representation and failure atomicity are operationally specified.
- [ ] Cleanup guarantees distinguish recoverable failures, fatal exhaustion and unrecoverable faults.
- [ ] Recursive storage and cleanup are bounded and do not rely on unbounded native recursion.
- [ ] Every fixture in Section 20 has an agreed executable representation under Gate 9.
- [ ] All 12 independent review findings have a documented disposition and follow-up review.
- [ ] No unresolved critical soundness ambiguity remains.
- [ ] The exact reviewed specification commit is identified.
- [ ] The project owner explicitly approves Gate 2.

Passing this checklist does not authorize compiler implementation until all nine D9 gates are separately approved.

## 26. Current status and non-authorization

**Gate 2 status:** revised proposal; not approved.  
**Independent review status:** one review report supplied; follow-up review of this revision is outstanding.  
**Gate 1 status:** separate proposal; not approved.  
**Implementation:** not authorized.  
**Merge:** not authorized.  
**Release/deployment:** not authorized.  
**Genesis 2:** not authorized.

No compiler, borrow checker, allocator, runtime, standard-library implementation or executable conformance suite is created by this document.

The purpose of this revision is to provide a precise, reviewable semantic contract and concrete counterexamples so that independent reviewers can challenge it before any implementation is authorized.
