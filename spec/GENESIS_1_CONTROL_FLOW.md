# Genesis 1 Boolean, State, and Structured Control-Flow Semantics

**Status:** normative design decision for the Genesis 1 language profile; implementation is incremental.
**Compatibility:** Genesis 0 remains unchanged and remains the default profile when no version declaration is present.
**Scope:** this document freezes the semantic contract for Boolean expressions, conditional execution, range and general loops, mutable state, loop control, and Boolean output. A feature is not implemented merely because it is specified.

## 1. Profile selection and compatibility

1. A source file without a version declaration is Genesis 0.
2. `genesis 1;` selects Genesis 1 for the entire source file and must appear before the function declaration.
3. A source file must not mix Genesis 0 and Genesis 1 declarations.
4. Genesis 0 parsing, typing, evaluation, output, and diagnostics must remain unchanged. Genesis 1 keywords and syntax must not be silently enabled in Genesis 0.
5. The rules below define the Genesis 1 contract. Implementation status is tracked separately.

## 2. Values, types, and truth

Genesis 1 has two primitive types in this control-flow profile:

- `Int`: signed 64-bit two's-complement integer.
- `Bool`: exactly `true` or `false`.

There is no implicit conversion between `Int` and `Bool`. A condition must have type `Bool`. Integer truthiness is not defined.

Boolean values are immutable values. A Boolean expression produces exactly one Boolean result or a defined runtime failure from evaluating an operand.

## 3. Expression evaluation order

Unless an operator explicitly short-circuits, operands are evaluated exactly once, from left to right. Evaluation order is observable when expressions later gain effects; implementations must not reorder effectful expressions unless equivalence is established.

### 3.1 Integer arithmetic

- `+`, `-`, and `*` perform signed 64-bit checked arithmetic.
- `/` performs signed integer division, truncating toward zero.
- Division by zero produces runtime failure `DivisionByZero`.
- A result outside the signed 64-bit range produces runtime failure `ArithmeticOverflow`.
- Arithmetic never wraps or saturates implicitly.

### 3.2 Integer comparisons

The operators `==`, `!=`, `<`, `<=`, `>`, and `>=` accept two `Int` operands and produce `Bool`. Comparisons use signed ordering and cannot overflow.

Boolean equality and ordering are not part of this profile. For example, `true == false` is a type error until a later language revision explicitly adds Boolean equality.

### 3.3 Boolean operators

Genesis 1 defines prefix `!`, conjunction `&&`, and disjunction `||`.

Precedence, highest to lowest:

1. Parentheses and prefix `!`.
2. `*` and `/`.
3. `+` and `-`.
4. Integer comparisons.
5. `&&`.
6. `||`.

Binary operators associate left-to-right at their own precedence level. Both operands of `&&` and `||` must be statically typed `Bool`, even when short-circuiting means the right operand is not evaluated.

- `left && right`: evaluate left first. If false, return false without evaluating right; otherwise evaluate and return right.
- `left || right`: evaluate left first. If true, return true without evaluating right; otherwise evaluate and return right.

A skipped operand must not execute, fail at runtime, or perform an effect. The compiler must preserve this rule in the CFG; eager binary evaluation is non-conforming.

## 4. Bindings and mutable state

### 4.1 Immutable bindings

The existing `seed name: Type = expression;` declaration creates an immutable lexical binding. Reassignment is a static error.

A binding's initializer is evaluated before the binding becomes visible. A name cannot be read before its declaration. Duplicate declarations in the same lexical scope are rejected.

### 4.2 Mutable bindings

Genesis 1 introduces the explicit declaration form:

```rabbit
let mut count: Int = 0;
count = count + 1;
```

- `let mut` creates a mutable lexical binding.
- Its declared type is fixed for its lifetime.
- The initializer must type-check against the declared type and is evaluated exactly once.
- Assignment evaluates the right-hand side exactly once before updating the binding.
- Assignment is a statement and produces no value.
- Assignment to an immutable binding, an unknown name, or a binding of an incompatible type is a static error.
- Compound assignment operators are excluded.
- Declarations are not hoisted; reads before initialization are rejected.

Each mutation creates a new SSA value version. At a control-flow join, the current value is represented by a phi node with inputs corresponding exactly to reachable predecessor edges. A loop-carried mutable value uses a loop-header phi with a preheader input and appropriate back-edge inputs.

A lexical binding identity and its SSA value versions are distinct: reassignment changes the current value version, not the binding identity.

## 5. Conditional execution

The form `if condition { ... } else { ... }` requires a `Bool` condition.

- The condition is evaluated exactly once on entry.
- Only the selected branch executes.
- Without `else`, the false path proceeds directly to the merge.
- Branch-local bindings are not visible outside their lexical branch.
- A value assigned on only one branch is not definitely assigned after the merge unless a valid prior value exists on every path.
- Mutable values reaching the merge are represented by edge-correct phi nodes.
- Both branches are parsed and type-checked, even if a constant condition appears to select only one.

## 6. Loops

### 6.1 Half-open range loop

The form `for name in start..end { body }` iterates over `[start, end)`.

- `start` and `end` are evaluated exactly once, left-to-right, before the first iteration.
- The loop variable is an immutable `Int), local to the loop body, and receives the current index each iteration.
- If `start >= end`, the body executes zero times.
- The index increases by exactly one after each normally completed iteration.
- The end value is excluded; iteration order is increasing.
- The range does not compute `end - start`.
- `continue` proceeds to the increment and next range test; `break` exits without another iteration.

### 6.2 While loop

The form `while condition { body }` repeats while its condition evaluates to true.

- The condition is evaluated before the first iteration and before every subsequent iteration.
- The condition must have type `Bool`.
- If initially false, the body executes zero times.
- Each condition test evaluates the condition exactly once.
- A runtime failure in the condition terminates the loop with that failure.
- There is no implicit language-level iteration limit. Hosts may impose documented resource limits; exhaustion is reported as a resource-limit failure, never as normal termination.

### 6.3 Unbounded loop

The form `loop { body }` repeats indefinitely unless control leaves through `break`, a propagated runtime failure, or process termination. It has no implicit condition or language-level iteration limit. Host resource limits remain permitted and must be reported explicitly.

### 6.4 Loop control

- `break;` exits the nearest lexically enclosing loop.
- `continue;` skips the rest of the current iteration and transfers to the loop continuation: the condition test for `while`, increment/test for `for`, and body entry for `loop`.
- Either statement outside a loop is a static error.
- In nested loops, both target the innermost enclosing loop.
- Transfers leave all scopes exited by the edge. Scope-exit checks and deterministic resource cleanup must apply to these edges, not only ordinary fallthrough.
- A `break` edge reaches the loop exit and participates in required phi nodes. A `continue` edge reaches the correct continuation block and participates in loop dataflow.

## 7. Output

Genesis 1 `echo(expression);` accepts `Int` and `Bool`.

- `Int) is rendered as base-10 signed decimal, without grouping or a leading plus sign.
- `true` and `false` are rendered as lowercase ASCII text.
- Each `echo` emits exactly one line terminated by the host's standard line separator.
- Output order follows dynamic statement execution. Unselected branches and skipped short-circuit operands emit nothing.

This describes standard output behavior; it does not grant general filesystem or network capabilities.

## 8. CFG, SSA, and semantic-analysis obligations

A conforming implementation must preserve these invariants:

1. Basic-block identities are unique and all branch targets exist.
2. Every ordinary SSA use is dominated by its definition and follows it when in the same block.
3. Every phi has exactly one input for each reachable predecessor edge, with no duplicate or non-predecessor input.
4. Each phi input is available on its corresponding incoming edge.
5. Loop-header phis include all reachable incoming edges, including preheader and back edges.
6. Branch conditions are typed `Bool` values available at the branch terminator.
7. Short-circuit operators lower to control flow that skips the right operand when required.
8. Assignment creates a new SSA version; every use sees the path-correct current version.
9. Definite initialization, ownership, borrow, region, scope, and capability analyses account for every reachable control-flow edge.
10. `break` and `continue` do not bypass scope-exit or cleanup obligations.
11. Evaluation executes only the selected path and selects phi inputs using the actual predecessor edge.
12. Unreachable blocks do not create false predecessor inputs or make invalid values available.

A graph rejected by validation must not be evaluated.

## 9. Diagnostics and failure behavior

Implementations expose stable structured diagnostic codes, not message text alone. At minimum, conformance distinguishes:

- `ExpectedBoolCondition`: a non-Bool is used as a condition.
- `TypeMismatch`: an operand or assignment has an incompatible type.
- `ImmutableAssignment`: assignment targets an immutable binding.
- `UndefinedName`: a name is not defined at the use site.
- `UseBeforeDefinition`: a binding is read before initialization.
- `DuplicateBinding`: a binding is redeclared in the same scope.
- `BreakOutsideLoop` and `ContinueOutsideLoop`.
- `DivisionByZero` and `ArithmeticOverflow`.
- `InvalidControlFlow` and `InvalidTypedGraph`.
- `ResourceLimitExceeded`: a documented host execution limit is reached.

Implementations may add more specific codes but must not collapse distinct static and runtime failures into an ambiguous result.

## 10. Acceptance and conformance gates

A feature is accepted only when all applicable stages pass:

1. **Parsing:** Genesis 1 accepts valid syntax; Genesis 0 rejects new syntax; malformed syntax has stable diagnostics.
2. **Type checking:** positive and negative tests cover operands, conditions, assignments, and control transfers.
3. **Typed IR:** lowering emits explicit typed values, blocks, operations, and source locations; malformed graphs are rejected.
4. **Semantic analysis:** dominance, definite initialization, ownership/borrow/region/scope, and capability checks cover branch and loop edges.
5. **Evaluation:** execution matches evaluation order, short-circuit behavior, branch selection, loop behavior, and output.
6. **Diagnostics:** static errors and runtime failures have stable codes and useful source locations.
7. **Conformance:** machine-readable positive, negative, boundary, and regression fixtures run in CI.
8. **Compatibility:** the existing Genesis 0 conformance corpus and behavior remain unchanged.

Adversarial tests include nested branches and loops, zero- and one-iteration loops, negative bounds, equal/reversed endpoints, near-limit integer bounds, loop-carried mutations, assignment on only one branch, short-circuit operands that would otherwise divide by zero, break/continue from nested scopes, malformed phi edges, unreachable predecessors, and resource-limit exhaustion.

No feature is complete merely because syntax parses or a hand-constructed IR graph passes isolated unit tests. Source-to-execution tests must exercise the complete pipeline.

## 11. Deferred features

Floating-point types, Boolean ordering/equality, compound assignment, labelled multi-level loop control, exceptions, generators, async suspension, user-defined operators, and implicit numeric conversions are outside this Genesis 1 profile unless separately specified.

## 12. Implementation status

This document freezes the intended Genesis 1 semantic contract; it does not claim all features are implemented. Short-circuit operators, mutable bindings and assignment, `while`, `loop`, `break`, `continue`, and Boolean output require implementation and complete-pipeline conformance before they can be advertised as supported.
