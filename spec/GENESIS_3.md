# RABBIT Genesis 3 — Generics and Option/Result

**Status:** proposed normative draft.  
**Profile:** `genesis-3`  
**Base:** extends `genesis-2` (`spec/GENESIS_2.md`)

---

## 1. Purpose

Genesis 3 extends genesis-2 with **parametric polymorphism**: `Option<T>` and `Result<T, E>` as first-class generic types, with dedicated `Value::Option`/`Value::Result` runtime representation, construction syntax (`Some`, `None`, `Ok`, `Err`), and a type-aware `?` unwrap operator. Everything in genesis-2 is preserved unchanged; genesis-2 source must retain its parse, type-check, evaluation, output, and diagnostic behavior under Genesis 3.

This is an additive expansion, not a rewrite. Genesis 3 does not include modules, traits/impls, references, ownership, or borrowing — those are deferred to later profiles.

---

## 2. Versioning and compatibility

- A source unit without a version declaration uses `core-0`.
- `genesis 3;` opts the entire source unit into Genesis 3 and must precede declarations.
- Unknown explicit versions are rejected.
- Core-0 and genesis-2 parsing, evaluation, diagnostics, and conformance fixtures must remain unchanged under Genesis 3.
- Genesis 3-only keywords and syntax must not silently change the meaning of valid genesis-2 source.
- A feature is not considered implemented merely because the parser accepts its syntax. It must pass parsing, type checking, evaluation, diagnostics, and conformance tests.

---

## 3. Reserved words

All genesis-2 reserved words, plus:

```
Option Result Some None Ok Err
```

`Option` and `Result` are reserved as type keywords (used in type annotations). `Some`, `None`, `Ok`, `Err` are reserved as constructors (used in expressions).

---

## 4. Grammar additions (EBNF, delta to genesis-2)

```
type          = core-2-type | "Option" "<" type ">" | "Result" "<" type "," type ">"
core-2-type   = "Int" | "Float" | "Bool" | "String" | "Seq" "<" type ">" | "Bytes" | "Unit" | "Record" | "Union" | <declared record/union name>
expression    = genesis-2-expression | option-construct | result-construct
option-construct = "Some" "(" expression ")" | "None"
result-construct = "Ok" "(" expression ")" | "Err" "(" expression ")"
```

Core-2 type grammar is extended: `type = ... | "Option" "<" type ">" | "Result" "<" type "," type ">"`.

**Precedence (highest to lowest):** unchanged from genesis-2; `Some(...)`, `None`, `Ok(...)`, `Err(...)` are primary expressions (same precedence as literals and identifiers).

---

## 5. Types

| Type | Values | Notes |
|------|--------|-------|
| `Option<T>` | `Some(T)` or `None` | Optional value of type `T` |
| `Result<T, E>` | `Ok(T)` or `Err(E)` | Successful value of type `T` or error of type `E` |

`T` and `E` may be any type: `Int`, `Float`, `Bool`, `String`, `Seq<U>`, `Bytes`, `Unit`, a declared record/union type, or another `Option`/`Result` (nesting is permitted).

Type names are resolved nominally: `Option<Int>` and `Result<Int, String>` are distinct types; `Option<Int>` is not interchangeable with `Option<Float>`.

---

## 6. Construction

```
seed x: Option<Int> = Some(42);
seed y: Option<Int> = None;
seed z: Result<String, Int> = Ok("hello");
seed w: Result<String, Int> = Err(42);
```

- `Some(expr)` constructs `Option<T>` where `T` is the type of `expr`.
- `None` constructs `Option<T>` for any `T`; the type parameter is inferred from context (annotation or expected type).
- `Ok(expr)` constructs `Result<T, E>` where `T` is the type of `expr`; `E` is inferred from context.
- `Err(expr)` constructs `Result<T, E>` where `E` is the type of `expr`; `T` is inferred from context.
- If the type parameter cannot be inferred from context, it is a type error (`UnknownType` or `TypeMismatch`).

---

## 7. The `?` operator (type-aware unwrap)

```
seed value: Option<Int> = Some(7);
seed unwrapped: Int = value ?;   // yields 7
```

- `expr ?` where `expr` has type `Option<T>` yields a value of type `T`. At runtime, `Some(v)` yields `v`; `None` raises the runtime error `NoValue`.
- `expr ?` where `expr` has type `Result<T, E>` yields a value of type `T`. At runtime, `Ok(v)` yields `v`; `Err(e)` raises the runtime error `NoValue` carrying `e`.
- The operand of `?` must have type `Option<T>` or `Result<T, E>` for some `T`/`E`; otherwise it is a type error (`TypeMismatch`).
- `?` is only valid inside a function body (not in `sprout main()`), matching the existing `return` restriction.
- The union-encoded `?` from genesis-2 (operating on `Some { value }`/`None`/`Ok { value }`/`Err` union variants) continues to work as before; genesis-3 `?` is the statically typed counterpart.

---

## 8. Functions

Function parameter types and return types may be `Option<T>` or `Result<T, E>`. A function returning `Result<T, E>` may use `?` to unwrap `Result` operands and propagate errors.

```
fn divide(a: Int, b: Int): Result<Int, String> {
    if b == 0 { Err("division by zero") } else { Ok(a / b) }
}
```

---

## 9. Error semantics

Errors are reported in three phases, consistent with genesis-2:

| Phase | Example codes (new in Genesis 3) |
|-------|----------------------------------|
| parse | `ParseError` (malformed `<` `>` type syntax, `?` outside function) |
| type | `TypeMismatch` (generic type parameter mismatch, `?` on non-optional/non-result type, undetermined type parameter) |
| runtime | `NoValue` (`None` or `Err` unwrapped with `?`) |

New type-error conditions:
- `?` operand is not `Option<T>` or `Result<T, E>` (`TypeMismatch`)
- Generic type parameter cannot be inferred from context (`TypeMismatch` or `UnknownType`)
- Mismatched type arguments in a generic type annotation (`TypeMismatch`)

---

## 10. Conformance format

Conformance cases follow [conformance format v1](CONFORMANCE_FORMAT.md). The suite declares `language_version: "genesis-3"`. Each case has a stable id, complete source text, and expected result.

---

## 11. Open design questions (flagged for review)

1. **Type parameter inference:** `None` and `Err(e)` require the missing type parameter to be inferred from context. Should unannotated `None` at program level be rejected when inference is ambiguous?
2. **`?` error propagation:** Should `Err(e)` unwrapped with `?` propagate `e` as a function return error, or raise `NoValue`? Currently `NoValue`.
3. **Nested generics:** `Option<Result<Int, String>>` is permitted by the grammar; should there be a nesting depth limit?

---

## 12. Non-assertion

This document is a proposed specification, not an implementation claim. Conformance is established only by passing the executable test suite in `tests/conformance/genesis-3.json`.
