# Executable Semantic Checker — Genesis Semantic Model 0

**Status:** experimental executable model; not a normative language specification.

## Boundary

The checker consumes a typed semantic operation stream through `rabbit-semantic`. It does not add source syntax, and the current parser does not emit this representation. Passing these tests proves only the modeled internal rules, not end-to-end source-language safety.

Rust is the temporary host implementation. RABBIT's rules—not Rust's borrow checker or type semantics—are the authority.

## Ownership and borrowing

- Immutable `Copy` values are duplicable and cannot be moved.
- `Identity` and `Resource` values have one owning place. Move invalidates the source and creates one destination.
- Resources must be explicitly released before their region exits. Release is valid exactly once and only without active borrows.
- Multiple shared borrows may coexist; an exclusive borrow conflicts with every other borrow and cannot be taken on an immutable `Copy` place.
- Reads are allowed during shared borrows, but not exclusive borrows. Writes, moves and release are rejected during any borrow.
- Borrows must end before the borrow region or owner region exits and before program completion.
- Reborrowing, field-sensitive borrowing, variance, pinning and suspension/task operations are not modeled.

## Regions

- Region 0 is root; nested regions are entered and exited lexically.
- A reference from source region S may be stored in destination D only if S is an ancestor of D (S outlives D).
- Explicit copy-out creates a distinct immutable `Copy` value in an active ancestor region.
- Identity and resource values cannot be promoted by copy-out.
- Region exit invalidates local non-resource places. Live resources block exit. Every nested region must be exited, and every resource must be released, before the checked program ends.

## Effects and capabilities

- External calls use a finite Genesis effect set.
- Every call's effect must be declared by the program.
- Each effect maps to one corresponding capability; the capability must be granted and not revoked.
- Effects do not grant authority. Revocation blocks later calls.
- Function call-graph propagation, capability delegation, dynamic policy checks, and multi-step host-operation races are outside this model.

## Diagnostics and evidence

`SemanticError::code()` exposes stable machine-readable codes. Unit tests cover valid and invalid moves, use-after-move, shared/exclusive borrow conflicts, release rules, region escape and copy-out, effect declarations, missing/revoked capabilities, and borrow termination.

## Limitations

This is not a complete borrow checker or production safety guarantee. It does not yet implement source-level typing, parser integration, function call graphs, reference values, cleanup execution, task/suspension semantics, capability delegation, dynamic authorization, preservation/progress proofs, or property-based testing.
