# Genesis 1 State and Control-Flow Semantics

**Status:** proposed normative contract for the next Genesis 1 implementation slices. This document extends the currently implemented Genesis 1 subset without changing Genesis 0. Each feature becomes normative for a compiler release only when its complete implementation and conformance suite are merged through the project's review process.

## 1. Versioning and compatibility

- A source unit without a version declaration uses Genesis 0.
- `genesis 1;` opts the entire source unit into Genesis 1 and must precede declarations.
- Unknown explicit versions are rejected.
- Genesis 0 parsing, evaluation, diagnostics, and existing conformance fixtures must remain unchanged.
- Genesis 1-only keywords and syntax must not silently change the meaning of valid Genesis 0 source.
- A feature is not considered implemented merely because the parser accepts its syntax. It must pass parsing, type checking, typed-IR validation, semantic analysis, evaluation, diagnostics, and conformance tests.

The already implemented Genesis 1 rules for `Bool`, Boolean literals, integer comparisons, `if`/ `else`, and half-open bounded `for` ranges remain in force unless this document explicitly refines them.

## 2. Values, evaluation order, and errors

- `Int` is a signed 64-bit integer.
- Integer arithmetic is checked. Overflow and division by zero are errors; implicit wrapping and saturation are not permitted.
- `Bool` is a distinct type with exactly two values: `true` and `false`.
- No implicit conversion exists between `Int` and `Bool`.
- Expressions evaluate left-to-right unless an operator's short-circuit rule explicitly suppresses evaluation of its right operand.
- A runtime error does not produce a substitute value and does not silently continue as though the operation succeeded.
- Evaluation-budget exhaustion is a resource-limit failure, not a false loop condition, successful termination, or arithmetic error.

## 3. Boolean operators

### 3.1 Operators and precedence

Genesis 1 defines:

| Operator | Meaning | Associativity | Relative precedence |
|---|---|---|---:|
| `!` | logical NOT | prefix | 3 |
| `&&` | logical AND | left | 2 |
| `||` | logical OR | left | 1 |

Parentheses override precedence. Both operands of `&&` and `||` must have type `Bool`; the result is `Bool`. The operand of `!` must have type `Bool`.

### 3.2 Short-circuit behavior

- Evaluate the left operand exactly once.
- For `a && b`, if `a` is false, do not evaluate `b`; the result is false. Otherwise evaluate `b` and return its Boolean value.
- For `a || b`, if `a` is true, do not evaluate `b`; the result is true. Otherwise evaluate `b` and return its Boolean value.
- A skipped right operand has no effects, errors, or resource operations because it is not evaluated.
- Type checking still validates both operands, including a right operand that may be skipped at runtime.

### 3.3 Lowering obligations

Short-circuit operators must lower to control flow (or an equivalent IR construct with identical lazy semantics). An eager binary Boolean instruction is not a valid implementation. The resulting Boolean value must be represented with a correctly validated merge/phi or equivalent. Dominance, predecessor coverage, and statement/operation placement must be checked before evaluation.

## 4. Bindings, mutability, and assignment

### 4.1 Declarations

- `seed name: T = expression;` declares an immutable binding.
- `let mut name: T = expression;` declares a mutable binding.
- The initializer is required and is evaluated exactly once before the binding becomes available.
- The initializer's type must equal the declared type; no implicit conversion is performed.
- A binding's declared type does not change during its lifetime.
- Existing lexical visibility rules apply. A binding is not visible in its own initializer.
- Duplicate visible names and shadowing remain rejected unless a later language revision explicitly changes that rule.

### 4.2 Assignment

- `name = expression;` assigns to an existing mutable binding.
- Assignment to an immutable binding, an unknown binding, or a binding outside its lexical scope is a compile-time error.
- The right-hand expression is evaluated exactly once before the binding's new value becomes current.
- The right-hand expression must have the binding's declared type.
- Assignment is a statement in this version, not an expression; it does not yield a value.
- Assignment is not an implicit declaration and cannot create a new binding.
- The language does not define compound assignment operators in this slice.

### 4.3 Definite initialization and SSA

All declarations in this contract have initializers. Every read must resolve to a definitely initialized reaching definition on every reachable path. The compiler must reject reads for which a definition is absent or only exists on some incoming paths.

Mutable source bindings must be represented as immutable SSA value versions in the typed IR. Each assignment creates a new version; it must not mutate a previously defined SSA value. At control-flow joins and loop headers, the compiler must construct or validate phi nodes with exactly the reachable incoming-edge values. Every operand must satisfy dominance and edge-availability rules.

The semantic analyzer must distinguish a source binding's stable identity and declared mutability from its changing SSA value versions.

## 5. General `while` loops

### 5.1 Syntax

```ebnf
while_statement = "while", expression, block ;
```

Example:

```rabbit
genesis 1;

sprout main() {
    let mut count: Int = 0;
    while count < 3 {
        echo(count);
        count = count + 1;
    }
}
```

### 5.2 Semantics

- The condition must have type `Bool`.
- Evaluate the condition before the first iteration.
- If it is false, execute the body zero times.
- If it is true, execute the body once, then reevaluate the condition before another iteration.
- Each condition evaluation observes the values reaching the loop header after the preceding iteration.
- The condition is evaluated exactly once per loop test.
- The body has a lexical scope recreated for each iteration. Body-local bindings do not survive the back edge.
- Assignments to bindings declared outside the body persist according to their reaching SSA versions.
- A `while` loop may execute indefinitely. The compiler must not assume termination.

## 6. Unconditional `loop`

### 6.1 Syntax

```ebnf
loop_statement = "loop", block ;
```

Example:

```rabbit
genesis 1;

sprout main() {
    loop {
        // A future or enclosing control-flow path must provide an exit.
    }
}
```

### 6.2 Semantics

- The body is entered unconditionally.
- On normal completion of the body, control returns to the loop header.
- The loop has no implicit condition and does not terminate by reaching the end of its body.
- A `break` targeting this loop exits it.
- A loop with no reachable exit is a valid non-terminating control-flow construct; it is not a compile-time error solely because it may not terminate.

## 7. `break` and `continue`

### 7.1 Context and target

- `break;` exits the nearest lexically enclosing loop.
- `continue;` ends the current iteration of the nearest lexically enclosing loop.
- Either statement outside a loop is a compile-time error.
- In nested loops, the target is always the innermost enclosing loop. Labeled loop control is not defined.
- Both are statements and do not produce values.

### 7.2 Control-flow destinations

- In a `while` loop, `continue` transfers to the condition/header test.
- In a bounded `for` loop, `continue` transfers to the latch/increment path before the next header test.
- In an unconditional `loop`, `continue` transfers to the loop header.
- `break` transfers to the corresponding loop exit.
- Statements after an unconditional `break` or `continue` on that path are unreachable and must not execute. Whether unreachable source is a warning or error is a diagnostic-policy decision; it must not change runtime semantics.

### 7.3 Scope and cleanup

Before transferring control out of one or more lexical scopes, the implementation must perform the language-defined scope-exit behavior in innermost-to-outermost order. In the current implementation stage, lexical scope state must be updated consistently and no binding, borrow, region, or resource may escape a scope illegally.

Executable resource destructors/cleanup are not yet implemented. This contract does not invent destructor behavior; resource cleanup semantics must be specified and implemented before resource-owning values are allowed to cross these control-flow exits.

## 8. Boolean output

The existing `echo` operation is extended to accept `Bool` in Genesis 1:

| Value | Output text |
|---|---|
| `true` | `true` |
| `false` | `false` |

Output is lowercase ASCII, with one line per call and no surrounding quotes. Existing integer formatting remains signed base-10 without leading plus signs or unnecessary leading zeroes. Genesis 0 retains its existing accepted types and behavior.

## 9. CFG and typed-IR invariants

Every new source feature must preserve these invariants:

1. Every source statement and executable operation is assigned to a valid owning basic block and a defined source/operation position.
2. Every reachable block has a valid terminator and all referenced targets exist.
3. Branch conditions are typed `Bool`; the interim Genesis 0/PR #16 integer-predicate convention must not leak into Genesis 1 source semantics.
4. Every ordinary value use is dominated by its definition and occurs after that definition within the same block.
5. Every phi has exactly one input for each reachable predecessor edge, with no duplicate, missing, or non-predecessor inputs.
6. Every phi input is available on its corresponding incoming edge and has the phi's type.
7. Loop-carried values are represented by explicit back-edge inputs; no evaluator shortcut may bypass SSA validation.
8. The evaluator executes only operations in blocks reached at runtime and selects phi inputs using the actual predecessor edge.
9. Short-circuit right operands are represented so they cannot execute on skipped paths.
10. Semantic analysis must converge on supported cyclic CFGs using a sound fixed-point strategy; arbitrary path enumeration limits are not a substitute for loop analysis.
11. Scope, ownership, borrow, region, and capability facts must be propagated consistently through branch and loop edges. Unsupported states must be rejected conservatively rather than silently accepted.

## 10. Execution limits and nontermination

- A runtime/evaluator may impose configurable execution budgets for safety and testing.
- Budget exhaustion must be reported distinctly, with a stable diagnostic category and enough context to identify the exhausted resource.
- A budget is not part of the source language's truth or termination semantics.
- Static proof of termination is not required for general `while` or `loop` constructs.
- The reference evaluator currently enforces a fixed limit of 1,000,000 executed basic-block visits per run.
- This implementation limit is not source-language semantics and is not configurable through the current public API.
- Exhaustion is reported as the runtime diagnostic `ExecutionStepLimit`; it never causes a loop to exit normally.
- The evaluator must never reinterpret exhaustion as a normal loop exit.
- The implementation must document which budgets are active, their units, and whether callers can configure them.

## 11. Diagnostics contract

At minimum, the implementation must provide distinct diagnostics for:

- expected `Bool` condition or operand;
- expected `Int` operand where required;
- immutable assignment;
- assignment to an unknown/out-of-scope binding;
- assignment type mismatch;
- invalid or unavailable SSA definition;
- invalid phi predecessor coverage or edge value;
- `break` outside a loop;
- `continue` outside a loop;
- malformed control-flow target or terminator;
- unsupported control-flow/semantic construct;
- checked integer overflow;
- division by zero;
- evaluator execution-budget exhaustion.

Diagnostics should identify the source location when available and must not be silently converted into successful execution. Exact human-readable wording may evolve; machine-consumable diagnostic categories should remain stable within a Genesis profile.

## 12. Complete-pipeline acceptance criteria

A feature is complete only when all applicable stages work together:

1. **Parsing:** valid syntax is accepted and malformed syntax is rejected with source locations.
2. **Type checking:** operand, condition, assignment, and output types are validated before execution.
3. **Typed IR:** values, operations, blocks, source positions, and phi edges are explicit and validated.
4. **Semantic analysis:** dominance, definite initialization, ownership, borrow, region, scope, and capability rules are checked across branches and loops.
5. **Evaluation:** only selected paths execute; values and side effects follow the semantics above.
6. **Diagnostics:** negative programs fail with the intended stable diagnostic category and useful location.
7. **Conformance:** positive, negative, boundary, regression, and adversarial cases are tested end-to-end.

### Required test families

| Feature | Minimum positive coverage | Minimum negative/adversarial coverage |
|---|---|---|
| Boolean operators | precedence, parentheses, nested expressions | non-Bool operands, malformed operator sequences |
| Short circuit | both skip directions, nested short circuit | skipped RHS must not trigger division-by-zero or other runtime failure |
| Mutability | initialization, repeated assignment, branch and loop updates | immutable assignment, type mismatch, invalid scope, missing reaching definition |
| SSA | branch merge, loop-carried update, multiple assignments | non-dominating use, missing/duplicate phi edge, wrong phi type |
| `while` | zero, one, and multiple iterations | non-Bool condition, malformed CFG, budget exhaustion |
| `loop` | explicit break, nested loops, continue | no accidental fallthrough, invalid loop-control target |
| `break`/`continue` | nested and conditional paths, correct scope exits | outside-loop use, incorrect target, skipped statements execute |
| Boolean output | true, false, mixed Int/Bool output | unsupported types, Genesis 0 behavior regression |
| Compatibility | existing Genesis 0 fixtures unchanged | Genesis 1-only syntax rejected in Genesis 0 |

Every new test must exercise the actual source-to-evaluator pipeline where the feature is exposed to source programs. Direct IR tests remain useful for malformed graph invariants, but cannot replace source-level end-to-end tests.

## 13. Implementation sequencing

The following sequence minimizes semantic coupling while preserving reviewability:

1. **Specification and test vocabulary:** review and freeze this contract; define stable diagnostic categories and reusable end-to-end conformance harness cases.
2. **Boolean composition:** implement `!`, `&&`, and `||`, including short-circuit CFG lowering and runtime tests.
3. **Mutable bindings:** implement `seed mut`, assignment, SSA versioning, definite initialization, and branch-join phi construction.
4. **General loops:** implement `while` and `loop`, loop-carried SSA values, and fixed-point semantic analysis.
5. **Loop control:** implement `break` and `continue`, edge routing, and lexical scope-exit validation.
6. **Boolean output:** extend Genesis 1 `echo` to deterministic Boolean formatting.
7. **Cross-feature hardening:** add combined/nested control-flow, ownership/borrow/region adversarial tests and full Genesis 0 regression validation.

Each implementation slice should be a separate draft PR stacked on the prior accepted review branch. Do not merge any PR without explicit approval.

## 14. Bootstrap and implementation boundaries

- Rust is temporary bootstrap infrastructure only.
- No permanent RABBIT user workflow may require writing or installing Rust.
- The eventual compiler, runtime, standard library, package manager, and developer tooling must be implemented in RABBIT as self-hosting milestones are reached.
- Do not claim native code generation, runtime safety guarantees, resource cleanup, or self-hosting until implemented and validated.
- This contract defines language semantics and implementation obligations; it does not claim those features are already implemented.
