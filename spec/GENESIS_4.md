# RABBIT Genesis 4 — Modules

**Status:** proposed normative draft.
**Profile:** `genesis-4`
**Base:** extends `genesis-3` (`spec/GENESIS_3.md`)

---

## 1. Purpose

Genesis 4 extends genesis-3 with **modules**: named units that group declarations, control which names are visible outside the unit (`pub`), and import public names from other modules (`import`). Everything in genesis-3 is preserved unchanged; genesis-3 source must retain its parse, type-check, evaluation, output, and diagnostic behavior under Genesis 4.

This is an additive expansion, not a rewrite. Genesis 4 does not include traits/impls, references, ownership, or borrowing — those are deferred to later profiles.

---

## 2. Versioning and compatibility

- A source unit without a version declaration uses `core-0`.
- `genesis 4;` opts the entire source unit into Genesis 4 and must precede declarations.
- Unknown explicit versions are rejected.
- Core-0, genesis-2, and genesis-3 parsing, evaluation, diagnostics, and conformance fixtures must remain unchanged under Genesis 4.
- Genesis 4-only syntax must not silently change the meaning of valid genesis-3 source.

---

## 3. Reserved words

All genesis-3 reserved words. `module`, `import`, and `pub` are **contextual identifiers**: they are lexed as ordinary identifiers and only treated as module syntax in declaration position. They remain valid binding names elsewhere (for example `seed module: Int = 1;` is legal).

---

## 4. Grammar additions (EBNF, delta to genesis-3)

```
declaration   = genesis-3-declaration | module-declaration | import-declaration
module-declaration = "module" ident "{" module-item* "}"
module-item   = ["pub"] genesis-3-item | import-declaration
genesis-3-item = binding | function | record | union
import-declaration = "import" ident ";"
```

A `module` declaration may only appear at the top level of a source unit, before `sprout main()`: nested modules and modules inside blocks are rejected. An `import` declaration may appear at the top level or inside a module body, but not inside a block.

---

## 5. Semantics

- **Namespaces.** Each module is a namespace: bindings, functions, records, and unions declared inside it are visible within the module, and visible outside it only if marked `pub` and imported. The implicit top-level unit is the main module; its declarations are visible in `sprout main()` without any import. Conversely, code inside a module can refer to bindings and functions of the main unit without an import.
- **Visibility.** Items are private by default. `pub` exports an item from its module. `pub` on record/union declarations is accepted but has no additional effect: record and union type names are program-wide (nominal, resolved globally).
- **Imports.** `import m;` imports every public item of module `m` into the importing unit by bare name. Imports are not transitive: importing `m` does not import the modules that `m` itself imports. Imported names can be used like locally declared names.
- **Resolution order.** All names are resolved whole-program: the textual position of an `import` relative to other declarations does not matter.
- **Cycles.** Module import cycles are rejected: if module `a` imports `b` and `b` imports `a` (directly or transitively), the program is rejected with `ModuleCycle`.
- **Initialization.** Module-level bindings are initialized when the program starts, in dependency order (modules are initialized before the modules that import them). Binding values may refer to imported functions and to bindings declared earlier in the same module or in the main unit.
- **Values.** Imported bindings are copied by value at import time; later mutation of a `let mut` binding inside its home module is not visible to importers (snapshot semantics).
- **The `?` operator, generics, records, unions, and matching** from genesis-2/genesis-3 work inside modules unchanged.

---

## 6. Errors

| Phase | Code | Condition |
|-------|------|-----------|
| parse | ParseError | `module` without `{`, nested module, `module`/`import` inside a block, malformed module/item syntax |
| type | DuplicateModule | a module name is declared more than once |
| type | UndefinedModule | `import` names a module that does not exist |
| type | ModuleCycle | the module import graph contains a cycle |
| type | AmbiguousImport | the same name is imported from two different modules |
| type | ImportConflict | an imported function name collides with a locally declared function |
| type | DuplicateBinding | a local binding collides with an imported binding |
| type | UndefinedName | a name is used that is neither locally declared nor imported |

---

## 7. Conformance format

Conformance cases follow conformance format v1. The suite declares `language_version: "genesis-4"`.

---

## 8. Open design questions (flagged for review)

1. **Qualified access:** should imports require `m::item` qualification instead of bare names? Bare names are simpler; qualification scales better to large programs.
2. **Re-export:** should `pub import m;` re-export `m`'s public names? Not supported in this draft.
3. **Free variables in module functions:** module functions can see main-unit bindings through the enclosing environment; should they be limited to their own module's names instead?

---

## 9. Non-assertion

This document is a proposed specification, not an implementation claim. Conformance is established only by passing the executable test suite in `tests/conformance/genesis-4.json`.
