# RABBIT Core Language — Minimal Freeze (Core-0)

**Status:** normative freeze for the initial executable subset.  
**Version:** core-0  
**Profile:** `core-0`

---

## 1. Purpose

This document freezes a minimal, testable core language specification for RABBIT. It defines:

- A concrete grammar (EBNF)
- Types: `Int` (signed 64-bit) and `Bool`
- Expressions, statements, and declarations
- Evaluation rules for a deterministic tree-walking interpreter
- Error semantics with stable phase/code identifiers

This is a deliberately small subset: literals, variables, functions, basic control flow, and a minimal explicit-effects/capability mechanism. It does **not** include intent computation, natural-language-as-code, network access, cloud accounts, or any claim of superiority over other languages.

## 2. Design commitments (from README)

- **Independent identity:** This spec is the authority; implementation language is replaceable.
- **Deterministic core:** no hidden nondeterminism; offline-capable; no hosted services or AI providers required.
- **Strict safety:** effects and authority are explicit; external I/O requires declared capabilities.
- **Evidence before novelty:** no claims without reproducible tests.
- **Non-goals for the Genesis phase:**
  - No natural-language/prompt-as-code execution.
  - No network or cloud-account requirements to build/run core programs.
  - No hidden nondeterminism behind deterministic-looking syntax.
  - No speed claims without benchmarks.

## 3. Source syntax

File extension: `.rt`. A source file is a sequence of declarations followed by a required `sprout main()` entry point.

### Reserved words

```
sprout seed echo let mut if else for in while loop break continue
Int Bool true false
```

### Grammar (EBNF)

```
program       = declaration* "sprout" "main" "(" ")" block ;
declaration   = "seed" identifier ":" type "=" expression ";"
              | "let" "mut" identifier ":" type "=" expression ";"
type          = "Int" | "Bool"
block         = "{" { statement } "}"
statement     = binding ";"
              | assignment ";"
              | output ";"
              | if_statement
              | for_statement
              | while_statement
              | loop_statement
              | "break" ";"
              | "continue" ";"
binding       = "seed" identifier ":" type "=" expression
              | "let" "mut" identifier ":" type "=" expression
assignment    = identifier "=" expression
output        = "echo" "(" expression ")"
if_statement  = "if" expression block [ "else" block ]
for_statement = "for" identifier "in" expression ".." expression block
while_statement = "while" expression block
loop_statement  = "loop" block
expression    = logical_or
logical_or    = logical_and { "||" logical_and }
logical_and   = equality { "&&" equality }
equality      = comparison { ("==" | "!=") comparison }
comparison    = additive { ("<" | "<=" | ">" | ">=") additive }
additive      = multiplicative { ("+" | "-") multiplicative }
multiplicative = unary { ("*" | "/" | "%") unary }
unary         = ("-" | "!") unary | postfix
postfix       = primary { "?" }
primary       = literal | call | identifier | "(" expression ")"
literal       = integer | "true" | "false"
call          = identifier "(" [ argument_list ] ")"
argument_list = expression { "," expression }
identifier    = letter { letter | digit | "_" }
integer       = digit { digit }
```

**Precedence (highest to lowest):**
1. Call, parenthesized expression, literal, identifier
2. Unary `-`, `!` (right-to-left)
3. `*`, `/`, `%` (left)
4. `+`, `-` (left)
5. `<`, `<=`, `>`, `>=` (non-associative)
6. `==`, `!=` (non-associative)
7. `&&` (left, short-circuit)
8. `||` (left, short-circuit)
9. Assignment (right-to-left, statement form only)
10. Postfix `?` (effect check)

## 4. Types

| Type | Values | Notes |
|------|--------|-------|
| `Int` | signed 64-bit two's complement | Checked arithmetic; overflow is a runtime error |
| `Bool` | `true`, `false` | Conditions must be `Bool`; no truthiness |

There are no user-defined types, no functions with parameters in this subset (only `sprout main()`), and no `String`, `Bytes`, or collection types.

## 5. Effects and capabilities (minimal)

### Effect annotation

Every expression has an effect: `Pure` or `IO`. The default is `Pure`. The postfix `?` operator checks that the enclosing context permits the expression's effect.

### Capability declaration

```
capability ReadFile
capability WriteFile
```

A capability is declared at program level. It grants authority for a specific class of operations. No capability-requiring operations exist in core-0; the mechanism is reserved for future expansion. Declaring a capability that is never used is permitted but produces no observable behavior.

### Effect rules

- `Pure` expressions can appear anywhere.
- `IO` expressions require an explicit capability in scope (not implemented in core-0; declaring `IO` on any expression is a type error in core-0).
- The `?` postfix operator propagates effects: `expr ?` has the same effect as `expr` and requires the enclosing context to permit that effect.
- `echo()` is `Pure` in core-0 (writes to stdout only).

**Design decision (flagged for review):** The `?` operator and capability declarations are included in the grammar but have no operational effect in core-0. They are reserved for future expansion. A future version may give `?` semantics for error propagation or effect checking.

## 6. Semantics

### 6.1 Bindings

- `seed` declares an immutable binding. Re-declaring the same name in the same scope is a type error (`DuplicateBinding`).
- `let mut` declares a mutable binding. It can be reassigned with `=`.
- A binding must be defined before use (`UndefinedName`).
- Bindings are block-scoped. A binding in an inner block shadows an outer binding of the same name (this is permitted; shadowing is not a duplicate binding error).
- `seed` bindings cannot be reassigned (`AssignmentToImmutable`).

### 6.2 Expressions

Expressions are evaluated left-to-right. Operators at the same precedence level associate left-to-right, except comparisons and equality which are non-associative (chained comparisons require parentheses).

- Integer arithmetic: `+`, `-`, `*`, `/`, `%` are checked i64 operations. Overflow or division by zero is a runtime error.
- Unary `-` negates; unary `!` negates a `Bool`.
- Comparisons (`<`, `<=`, `>`, `>=`, `==`, `!=`) return `Bool`.
- `&&` and `||` short-circuit.
- Postfix `?` returns the value unchanged (no effect in core-0).

### 6.3 Statements

- `seed x: T = expr;` — evaluates `expr`, binds result to `x`, immutable.
- `let mut x: T = expr;` — evaluates `expr`, binds result to `x`, mutable.
- `x = expr;` — assigns to a mutable binding; type must match; `x` must be declared mutable.
- `echo(expr);` — evaluates `expr`, prints its string representation followed by a newline.
- `if cond { ... } else { ... }` — `cond` must be `Bool`.
- `for x in a .. b { ... }` — half-open range: `a` inclusive, `b` exclusive; `x` is immutable in the body; if `a >= b`, the body does not execute.
- `while cond { ... }` — `cond` must be `Bool`.
- `loop { ... }` — infinite loop; `break` exits, `continue` proceeds to next iteration.
- `break;` — exits the innermost enclosing loop; error outside a loop.
- `continue;` — proceeds to the next iteration of the innermost enclosing loop; error outside a loop.

### 6.4 Evaluation order

Program execution starts at `sprout main()`. Statements execute in source order. Expression operands evaluate left-to-right. The loop variable in a `for` loop is evaluated once before iteration.

## 7. Error semantics

Errors are reported in three phases:

| Phase | When | Example codes |
|-------|------|---------------|
| parse | Lexical or syntactic invalidity | `ParseError` |
| type | Name resolution, type mismatch, invalid construct | `DuplicateBinding`, `UndefinedName`, `AssignmentToImmutable`, `BreakOutsideLoop`, `ContinueOutsideLoop`, `TypeMismatch` |
| runtime | Arithmetic failure, division by zero | `DivisionByZero`, `ArithmeticOverflow` |

### Runtime error conditions

- **DivisionByZero:** integer division or remainder by zero.
- **ArithmeticOverflow:** checked i64 addition, subtraction, multiplication, or unary negation that overflows.

## 8. Conformance format

Conformance cases follow [conformance format v1](CONFORMANCE_FORMAT.md). The suite declares `language_version: "core-0"`. Each case has a stable id, complete source text, and expected result (success with stdout, or error with phase and code).

## 9. Resolved design questions

1. **Shadowing:** Resolved — **permitted**. Inner-scope bindings shadow outer bindings of the same name; shadowing is not a `DuplicateBinding` error. Verified by conformance case `CORE-007` (shadowed `sum` in `for` body does not affect outer binding).
2. **`?` operator:** Resolved — **reserved**. Included in the grammar with no operational effect in core-0; `expr ?` returns the value unchanged. Semantics (error propagation, effect checking) are left to a future profile.
3. **Capability declarations:** Resolved — **reserved**. Capabilities may be declared at program level but are unused in core-0; declaring an unused capability produces no observable behavior. Capability-requiring operations are left to a future profile.
4. **Integer literal range:** Resolved — **`ParseError`**. Parse-time overflow (e.g., `9223372036854775808`) is reported as `ParseError` at parse time, not as a separate code.
5. **`for` loop variable type:** Resolved — **inferred `Int`**. The loop variable infers `Int` from the range bounds; no explicit type annotation is required. The variable is immutable in the body.

## 10. Non-assertion

This document is a specification freeze, not an implementation claim. Conformance is established only by passing the executable test suite in `tests/conformance/core-0.json`.