# Genesis 1 Boolean and Structured Control-Flow Semantics

**Status:** initial Genesis 1 implementation contract. Genesis 0 remains unchanged. The rules in this document are normative for the implemented Genesis 1 subset only; features not listed remain unsupported.

## 1. Explicit profile selection

Genesis 0 remains the default when no version declaration is present:

\`\`\`rabbit
sprout main() {
    seed count: Int = 3;
    echo(count);
}
\`\`\`

Genesis 1 source begins with \`genesis 1;\`:

\`\`\`rabbit
genesis 1;
sprout main() {
    if 2 < 3 {
        echo(7);
    } else {
        echo(9);
    }
}
\`\`\`

The declaration applies to the entire source unit and must precede the function. Unknown explicit profile versions are rejected. Genesis 0 does not gain Boolean literals, comparisons, \`if\`, or \`for\` by implication.

## 2. Boolean values and conditions

- \`Bool\` is a distinct type from \`Int\`.
- The literals are \`true\` and \`false\`.
- A binding declares its type explicitly: \`seed ready: Bool = true;\`.
- A conditional condition must have type \`Bool\`. Integers are never implicitly converted to truth values.
- The initial comparison operators are \`==\`, \`!=\`, \`<\`, \`<=\`, \`>\`, and \`>=\`. They accept two \`Int\` operands and produce \`Bool\`.
- Comparisons have lower precedence than arithmetic. Chained comparisons such as \`a < b < c\` are rejected; use an explicit future Boolean-composition feature instead.
- Arithmetic remains checked signed 64-bit integer arithmetic.
- Boolean values may be bound and used as conditions. The initial \`echo\` operation remains Int-only.

Logical composition (\`and\`/\`or\`/negation), Boolean equality, assignment, and implicit conversions are not part of this slice.

## 3. Conditional statement

Grammar:

\`\`\`ebnf
if_statement = "if", expression, block, [ "else", block ] ;
\`\`\`

Semantics:

1. Evaluate the condition exactly once.
2. Reject the program before execution if the condition is not Bool.
3. Execute exactly one arm: the then block when true, otherwise the else block if present.
4. If no else block exists and the condition is false, continue after the conditional.
5. Each arm has a lexical scope. Bindings introduced in an arm do not escape it.
6. The condition and all expressions preserve the specified left-to-right evaluation order.

There is no implicit fallthrough from the then arm into the else arm.

## 4. Bounded range loop

Grammar:

\`\`\`ebnf
for_statement = "for", identifier, "in", expression, "..", expression, block ;
\`\`\`

Example:

\`\`\`rabbit
genesis 1;
sprout main() {
    for index in 0..4 {
        echo(index);
    }
}
\`\`\`

Semantics:

- Both bounds must have type Int and are evaluated exactly once, start first and end second.
- The range is half-open: start is included; end is excluded.
- The loop variable is an immutable Int binding, visible only inside the loop body. Shadowing an already visible binding is rejected in this slice.
- The body executes while the current index is less than the evaluated end bound.
- The index advances by one using checked Int arithmetic.
- If start is greater than or equal to end, the body executes zero times.
- The loop body is a lexical scope recreated on each iteration. Its local bindings do not survive the back edge.
- The loop is finite for every valid pair of signed 64-bit bounds. Given the half-open upper bound, the increment cannot overflow: an increment is only performed while the current value is strictly below an Int end bound.

The first Genesis 1 loop form is deliberately a bounded range loop. General \`while\`/infinite loops, \`break\`, \`continue\`, mutable bindings, and assignment are deferred until their state-transition and cleanup semantics are separately specified.

## 5. Typed CFG lowering contract

- Each source statement is assigned to exactly one basic block.
- An \`if\` lowers to a Bool-conditioned Branch, distinct arm blocks, and a join block.
- A range loop lowers to a preheader, header, body, latch, and exit. The header owns an Int phi for the induction variable and a Bool comparison against the captured end bound.
- The phi has exactly one input for each reachable header predecessor: the initial value from the preheader and the next index from the latch.
- The evaluator selects the phi input using the actual incoming edge and evaluates only that input.
- Source lowering must pass dominance, phi-edge, statement-block, and fixed-point semantic validation before evaluation.
- The evaluator executes only statements belonging to the block reached at runtime.

The reference evaluator has a one-million-basic-block execution guard. This is an implementation safety limit, not a source-level loop-count limit.

## 6. Explicit exclusions

This contract does not define short-circuit Boolean operators, mutable state, general while loops, break/continue, functions with parameters, return values, or side-effecting loop bounds. These require their own semantics and tests; they must not be inferred from implementation details.
