# RABBIT Genesis 2 — Language Expansion

**Status:** proposed normative draft.  
**Profile:** `genesis-2`  
**Base:** extends `core-0` (`spec/CORE_LANGUAGE_MINIMAL.md`)

---

## 1. Purpose

Genesis 2 extends the core-0 minimal executable subset with the features needed to write nontrivial programs: **functions with parameters and return values**, and the **`String` type**. Everything in core-0 is preserved unchanged; core-0 source must retain its parse, type-check, evaluation, output, and diagnostic behavior under Genesis 2.

This is an additive expansion, not a rewrite. Genesis 2 does not include intent computation, natural-language-as-code, network access, cloud accounts, or hidden nondeterminism.

---

## 2. Versioning and compatibility

- A source unit without a version declaration uses `core-0`.
- `genesis 2;` opts the entire source unit into Genesis 2 and must precede declarations.
- Unknown explicit versions are rejected.
- Core-0 parsing, evaluation, diagnostics, and conformance fixtures must remain unchanged under Genesis 2.
- Genesis 2-only keywords and syntax must not silently change the meaning of valid core-0 source.
- A feature is not considered implemented merely because the parser accepts its syntax. It must pass parsing, type checking, evaluation, diagnostics, and conformance tests.

---

## 3. Reserved words

All core-0 reserved words, plus:

```
fn return String
```

`fn` and `return` are reserved in Genesis 2. `String` is a type name (reserved as a type keyword).

---

## 4. Grammar additions (EBNF, delta to core-0)

```
program       = ["genesis" "2" ";"] declaration* "sprout" "main" "(" ")" block ;
declaration   = core-0-declaration | function-declaration ;
function-declaration = "fn" identifier "(" parameter-list ")" ":" type block ;
parameter-list = [ parameter { "," parameter } ] ;
parameter     = identifier ":" type ;
expression    = core-0-expression | function-call | string-literal ;
function-call = identifier "(" [ argument-list ] ")" ;
string-literal = '"' { string-char } '"' ;
string-char   = /* any character except double-quote and backslash */
              | '\\' '"' | '\\' '\\' | '\\' 'n' | '\\' 't' | '\\' 'r' ;
type          = core-0-type | "String" ;
```

Core-0 type grammar is extended: `type = "Int" | "Bool" | "String"`.

**Precedence (highest to lowest):** unchanged from core-0; function call and string literal are at the same precedence level as call/literal/identifier (precedence level 1).

---

## 5. Types

| Type | Values | Notes |
|------|--------|-------|
| `Int` | signed 64-bit two's complement | Checked arithmetic; overflow is a runtime error |
| `Float` | IEEE-754 double-precision | Float literals; arithmetic and comparison with Int or Float; no implicit Int<->Float conversion |
| `Bool` | `true`, `false` | Conditions must be `Bool`; no truthiness |
| `String` | UTF-8 text | String literals only; concatenation not yet in Genesis 2 |
| `Seq<T>` | homogeneous sequence | Sequence literals `[1, 2, 3]`, postfix indexing, `len` |
| `Bytes` | byte sequence | `bytes(65, 66)`, postfix indexing, `len` |

Genesis 2 as implemented also provides user-defined nominal record and tagged-union types (`record`/`union` declarations), record construction (`new`), field access (`p.x`), and pattern matching (`match` with constructor, record, literal, and wildcard patterns). See Sections 5.1-5.3.

### 5.1 Records

```
record Point { x: Int; y: Int; }
seed p: Point = new Point { x: 3, y: 4 };
```

- A record declaration registers a nominal type with named, typed fields; duplicate record names are a type error (`DuplicateBinding`).
- `new Point { x: 3, y: 4 }` constructs a record value; all declared fields must be provided with matching types (`UnknownField`, `TypeMismatch`).
- `p.x` accesses a field by name; its type is the field's declared type (`UnknownField` for an unknown field).
- Records are compared and printed structurally; `echo(p)` renders `Point { x: 3, y: 4 }`.

### 5.2 Tagged unions

```
union Json { JNull, JNum { value: Int }, JStr { text: String} }
seed v: Json = JNum { value: 41 };
```

- A union declaration registers variants with optional payload fields; variant names are looked up across all declared union types (`UnknownVariant` for an unknown variant).
- Variant construction provides payload fields by name; all fields are required (`TypeMismatch` for missing or extra fields).
- Unit variants construct with empty braces: `JNull {}`.

### 5.3 Pattern matching

```
echo(match v { JNull => 7, JNum(n) => n, _ => 42 });
echo(match p { Point { x: a, y: b } => a + b, _ => 0 });
```

- Match arms are expressions; all arm bodies must share one type (`TypeMismatch`).
- Constructor patterns bind payload fields by position; record patterns bind record fields by name; literal and wildcard patterns match as expected.
- A scrutinee with no matching arm is a runtime error (`NoMatchingArm`).
- Constructor/record patterns must match the declared arity (`TypeMismatch`).

---

## 6. Functions

### 6.1 Declaration

```
fn name(param1: T1, param2: T2, ...) : R { body }
```

- A function declares a name, a parameter list with types, a return type, and a body block.
- The return type may be any type (`Int`, `Float`, `Bool`, `String`, `Seq<T>`, `Bytes`, or a declared record/union type).
- Parameter names are scoped to the function body and shadow outer bindings.
- Duplicate parameter names in the same function are a type error (`DuplicateBinding`).
- Functions are declared at program level (before `sprout main()`).
- A function must be declared before it is called (`UndefinedName`).

### 6.2 Calls

```
name(arg1, arg2, ...)
```

- The number and types of arguments must match the declared parameters (`TypeMismatch`).
- Arguments are evaluated left-to-right before the call.
- A function call is an expression with the type of the function's return type.
- Recursive calls are permitted; the interpreter does not enforce a recursion depth limit (execution budget may still apply).

### 6.3 Return

```
return expression;
```

- `return` is valid only inside a function body (not in `sprout main()` or at program level). Using it outside a function is a parse error (`ParseError`).
- The returned expression's type must match the function's declared return type (`TypeMismatch`).
- `return` ends execution of the function immediately; statements after `return` in the same block are unreachable (type warning, not an error — see Section 9).
- `sprout main()` does not use `return`; its result is the sequence of `echo` outputs.

---

## 7. Strings

### 7.1 Literals

String literals are delimited by double quotes. Supported escape sequences: `\"`, `\\`, `\n`, `\t`, `\r`. An unterminated string literal is a parse error (`ParseError`).

### 7.2 Operations

- `echo(string_expr)` prints the string's text followed by a newline.
- String equality (`==`, `!=`) compares UTF-8 text content.
- No concatenation, indexing, slicing, or conversion between `String` and `Int`/`Bool` in Genesis 2.

---

## 8. Effects and capabilities

Unchanged from core-0: `Pure`/`IO` effect system with reserved capability declarations (unused). `echo(String)` is `Pure`.

The `?` postfix operator unwraps a union-encoded `Option`/`Result` value: `Some { value }` / `Ok { value }` with a single payload field yields the payload; `None` / `Err` raises the runtime error `NoValue`. The operand must have a union type (`TypeMismatch` otherwise); the payload type is checked at runtime since variant payloads are not statically tracked.

---

## 9. Error semantics

Errors are reported in three phases, consistent with core-0:

| Phase | Example codes (new in Genesis 2) |
|-------|----------------------------------|
| parse | `ParseError` (unterminated string, `return` outside function) |
| type | `DuplicateBinding`, `UndefinedName`, `TypeMismatch`, `UnknownType`, `UnknownField`, `UnknownVariant` |
| runtime | `DivisionByZero`, `ArithmeticOverflow`, `NoMatchingArm`, `IndexOutOfBounds` |

New type-error conditions:
- Function parameter type mismatch with argument
- Function return expression type mismatch with declared return type
- `return` outside a function body (parse error)
- Non-`Int`/`Non-`Bool` operands where `Int`/`Bool` required
- Unknown record or union type in an annotation or construction (`UnknownType`)
- Unknown record field or union variant/field (`UnknownField`, `UnknownVariant`)
- Non-homogeneous sequence elements, non-Int index, indexing a non-sequence (`TypeMismatch`)

---

## 10. Conformance format

Conformance cases follow [conformance format v1](CONFORMANCE_FORMAT.md). The suite declares `language_version: "genesis-2"`. Each case has a stable id, complete source text, and expected result.

---

## 11. Open design questions (flagged for review)

1. **`return` unreachable statements:** Statements after `return` in the same block are unreachable. Should unreachable statements be a type error, a warning, or permitted?
2. **String concatenation:** Not yet in Genesis 2. Should `+` be overloaded for `String` concatenation, or a separate function/operator?
3. **Function recursion depth:** No explicit limit in Genesis 2. Should a stack or execution budget limit apply?
4. **`main` return value:** `sprout main()` currently produces output via `echo` only. Should `main` be allowed to return a value?
5. **`genesis 2;` prefix vs. file-based selection:** Profile selection via source prefix is used. Should CLI `--profile` also be supported?

---

## 12. Non-assertion

This document is a proposed specification, not an implementation claim. Conformance is established only by passing the executable test suite in `tests/conformance/genesis-2.json`.
