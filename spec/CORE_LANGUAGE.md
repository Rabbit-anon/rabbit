# RABBIT Core Language — Genesis Draft 0

**Status:** experimental, non-normative draft. The implementation must not be treated as stable until conformance tests and a versioned specification exist.

## 1. Design boundary

RABBIT's semantics are independent of its bootstrap implementation. The current Rust parser is a temporary implementation artifact; Rust does not define the source language, type system, memory model, execution representation, or runtime. See the [Independence Charter](INDEPENDENCE_CHARTER.md) and [Execution Model](EXECUTION_MODEL.md).

RABBIT has two distinct computation modes:

- **Explicit computation**: the programmer specifies operations and control flow. Its semantics must be deterministic unless a construct explicitly declares an effect.
- **Intent computation**: the programmer declares a typed goal, constraints, permitted effects, and verification obligations. A planner may choose an implementation only when it can establish that the candidate satisfies the declared contract.

Intent computation is not free-form natural-language execution. Natural language may be used as documentation or an optional authoring aid, but it is not the semantic authority.

## 2. Genesis surface syntax

The initial syntax experiment uses:

```rabbit
sprout main() {
    seed count: Int = 6 * (7 + 1);
    echo(count);
}
```

Reserved words in the current prototype: `sprout`, `seed`, `echo`.

The syntax is deliberately small. It is a parser experiment, not a commitment to final syntax.

## 3. Initial grammar (EBNF)

```ebnf
program      = function ;
function     = "sprout" , identifier , "(" , ")" , block ;
block        = "{" , { statement } , "}" ;
statement    = binding , ";" | output , ";" ;
binding      = "seed" , identifier , ":" , type , "=" , expression ;
output       = "echo" , "(" , expression , ")" ;
type         = "Int" ;
expression   = term , { ("+" | "-") , term } ;
term         = factor , { ("*" | "/") , factor } ;
factor       = integer | identifier | "(" , expression , ")" ;
integer      = digit , { digit } ;
identifier   = letter , { letter | digit | "_" } ;
```

The prototype currently accepts integer literals, identifiers, parentheses, and the four arithmetic operators. It recognizes typed integer bindings and output statements. String values, functions with parameters, control flow, and user-defined types are not yet part of the executable subset.

## 4. Expression semantics

Expressions are evaluated left-to-right. Multiplication and division bind more tightly than addition and subtraction. Operators at the same precedence level associate left-to-right.

For integer values:

- `a + b` is integer addition.
- `a - b` is integer subtraction.
- `a * b` is integer multiplication.
- `a / b` is integer division, truncating toward zero.
- Division by zero is a runtime error.
- `Int` is signed 64-bit two's-complement. Arithmetic is checked on every target; overflow is a runtime `ArithmeticOverflow` failure and never wraps implicitly.

An identifier resolves to the nearest preceding binding in its lexical block. Duplicate bindings in the same block are rejected. Use-before-definition is rejected.

## 5. Type and effect direction

The initial prototype has only `Int`. Future type-system design must define inference, generic constraints, effects, and error types explicitly before they are implemented.

Effects are intended to be visible in function and intent contracts. The default program has no ambient filesystem, network, process, or model authority. Capability acquisition and effect propagation remain specification work, not implemented features.

## 6. Intent computation contract (proposal)

An intent computation is modeled as a contract:

[
mathcal{I} = (X, G, C, A, V)
]

where:

- (X): typed inputs and their invariants;
- (G): typed goal/output relation;
- (C): hard constraints and optimization preferences;
- (A): authority/effect capabilities granted to the computation;
- (V): verification obligations and evidence requirements.

A candidate plan (p) is admissible only if it satisfies the goal relation, all hard constraints, and the authority boundary. Optimization is performed only over the admissible set. If no candidate can be justified, execution must fail closed or request an explicitly designed fallback; it must not silently weaken constraints.

This tuple is a research proposal, not a proven new mathematical result.

## 7. Compatibility and evolution

The parser's current accepted grammar is intentionally narrower than the proposed language. Every syntax or semantic expansion must add positive and negative tests. Breaking grammar or semantic changes require a specification revision and migration note.
