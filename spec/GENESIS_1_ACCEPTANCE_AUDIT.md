# Genesis 1 Acceptance Audit

**Audit status: NOT READY TO DECLARE STABLE**

**Audited candidate:** PR #24 head `ec501cfb489164b2625829f8f6c461dc16511433` (includes this audit report)  
**Normative contract:** `spec/GENESIS_1_STATE_AND_CONTROL_FLOW.md`  
**Scope:** Genesis 1 source parsing through typed IR, semantic analysis, reference evaluation, diagnostics, and conformance. This is not a release audit for the complete RABBIT language.

## 1. Evidence and branch integrity

The implementation is a stacked draft-PR chain. Every listed CI run checked the exact head SHA shown below and ran `cargo test --workspace`.

| PR | Exact tested head | GitHub Actions | Evaluator | Semantic/compiler | Parser | Total |
|---|---|---|---:|---:|---:|---:|
| #20 Boolean operators | `41b713cb5bb955c642e3e4d3d1308ddcbf358f80` | [#52456245383](https://github.com/Rabbit-anon/rabbit/actions/runs/52456245383) | 23 | 60 | 14 | 97 |
| #21 Mutable bindings | `2ce4e8dbb6490f5d44dfe6d4eda2eb98104654f1` | [#52457460671](https://github.com/Rabbit-anon/rabbit/actions/runs/52457460671) | 32 | 62 | 17 | 111 |
| #22 General loops | `01da103a0d8b0977340151e1d8318cecd6d84050` | [#52457879596](https://github.com/Rabbit-anon/rabbit/actions/runs/52457879596) | 36 | 62 | 20 | 118 |
| #23 Loop control | `fb77b91f360f26a61e9c19ef52085365654ac896` | [#52458860521](https://github.com/Rabbit-anon/rabbit/actions/runs/52458860521) | 44 | 62 | 23 | 129 |
| #24 Boolean output and conformance + audit report | `ec501cfb489164b2625829f8f6c461dc16511433` | [#52460175475](https://github.com/Rabbit-anon/rabbit/actions/runs/52460175475) | 47 | 62 | 23 | 132 |

All five implementation runs and the final PR #24 audit-document run completed successfully with zero failures. The final PR #24 run tested the exact head that contains this audit report. These totals are per-run suite counts, not a count of unique tests across the PR chain.

At audit time, PRs #20–#24 are open, draft, and unmerged. PR #19 remains closed as a duplicate of PR #18. The default branch `main` is at `87e2b51b68d6fc1b9025d84533210376314f408b`. No merge or deployment is part of this work.

## 2. Feature acceptance matrix

| Contract area | Result | Evidence / notes |
|---|---|---|
| Genesis 0 default and explicit Genesis 1 profile | PASS | Parser and evaluator tests; Genesis 0 fixture remains in CI. |
| Genesis 0 keyword compatibility | PASS | New Genesis 1 keywords are retained as Genesis 0 identifiers where permitted; regression tests cover the added words. |
| Distinct Int and Bool types; checked integer arithmetic | PASS | Type and runtime tests cover strict conditions, overflow, and division by zero. |
| Boolean precedence and short-circuiting | PASS | Source-to-evaluator tests cover precedence, nesting, both skipped-RHS directions, and type errors. |
| if/else and bounded half-open for ranges | PASS | Branch, empty/descending range, nested branch, and loop-carried phi tests. |
| Mutable bindings and assignment | PASS | Immutable/unknown/type mismatch errors; repeated assignment; branch and loop SSA versions; RHS runtime timing. |
| while and unconditional loop | PASS | Zero, one, and multiple while iterations; mutable loop-header phis; unconditional loop budget behavior. |
| break and continue | PASS | for/while/loop targets, nested-loop nearest target, conditional edges, scope unwinding, and unreachable-after-control diagnostics. |
| Boolean and integer output | PASS | Lowercase Boolean output and mixed Int/Bool output tests. |
| Execution budget | PASS | Fixed 1,000,000 basic-block-visit limit documented; exhaustion has distinct `ExecutionStepLimit` diagnostic and does not become normal termination. |
| Conformance fixtures | PASS | Genesis 0 and Genesis 1 suites are tested; both fixtures are validated against the committed Draft 2020-12 JSON Schema. |
| CFG dominance and edge-specific phi validation | PASS for tested invariants | Dominance, predecessor coverage, selected-edge execution, and loop-carried phi regressions are covered by tests. |
| Fixed-point semantic analysis on supported cyclic CFGs | PARTIAL | Worklist/fixed-point implementation and finite-domain/adversarial tests exist. The project does not have a mechanized soundness proof; tests are evidence, not a proof. |
| Resource cleanup/destructors | DEFERRED BY CONTRACT | The spec explicitly defers executable cleanup. Resource-owning values must not cross exits until cleanup semantics are implemented. |
| Native code generation and production runtime | OUT OF SCOPE FOR GENESIS 1 ACCEPTANCE | The current executable is a reference evaluator over the typed graph. Native compilation is not implemented. |

## 3. Blocking acceptance gap: typed-IR positions

The normative contract requires every source statement and executable operation to have a valid owning basic block **and a defined source/operation position**. It also requires same-block uses to occur after their definitions.

The current typed graph does not yet fully encode or validate that contract:

- `TypedValue` records `defining_block`, but no explicit definition position.
- `TypedStatement` records `block`, but no statement position or source span.
- `TypedOperation` is nested in a block's operation vector, but has no explicit block/operation-position fields.
- The value validator uses the value vector's global index to approximate same-block definition order. It does not validate explicit per-block operation or statement ordering.
- The syntax AST does not preserve source spans through lowering. Parser diagnostics can report byte offsets, but compiler/type/IR diagnostics generally cannot point back to the originating source expression or statement.

This means CFG block ownership and dominance are checked, but the full source/operation-position invariant and source-aware compiler diagnostics are not yet met.

**Required remediation:** a follow-up compiler/IR slice must add explicit per-block positions for values, statements, and operations; validate uniqueness, ordering, ownership, and same-block use-before-definition; and preserve source spans far enough to attach locations to source-level diagnostics. Add malformed-position and source-location regression tests, then rerun the complete workspace suite on the new exact head.

## 4. Final decision

Genesis 1's planned language features are implemented across the current draft branch chain and the five exact-head workspace test runs are green.

**Do not label Genesis 1 stable yet.** The typed-IR position/source-location gap in section 3 is a blocking acceptance item. The fixed-point analyzer's soundness argument also remains supported by design and tests rather than a mechanized proof; track that as a research assurance limitation rather than claiming it is proven.

The next step is a reviewable follow-up PR for typed-IR positions and source-span propagation. After that PR passes the complete source-to-evaluator and adversarial conformance suite, repeat this audit against its exact head.

## 5. PR #25 follow-up: typed-IR integrity remediation

This section is an additive follow-up to the historical PR #24 audit above. It does not erase or rewrite the original finding: at PR #24 head `ec501cfb489164b2625829f8f6c461dc16511433`, explicit per-block positions and source-span propagation were still missing.

**Remediation candidate:** PR #25, branch `compiler/typed-ir-integrity-source-spans`, head `1070479801b7c2446689daf1398f597a264b7bb9`.

### Remediation evidence

- `TypedValue`, `TypedStatement`, and `TypedOperation` now carry explicit unified block-local positions.
- Positions use separate Entry and Body phases. Values, statements, and operations share one uniqueness/density domain within each block.
- The validator rejects duplicate/colliding positions, non-dense ordinals, invalid phases, same-block use-before-definition, invalid operation ownership, duplicate operation IDs, operation input/output arity and ordering errors, mismatched `Use` outputs, and orphaned/mismatched `Declare` operations.
- Value, statement, and operation vector order is no longer used as the execution-order authority. Evaluator statements and semantic CFG instructions are scheduled by explicit positions.
- Lexer tokens carry half-open byte spans. Program, statement, and expression AST nodes preserve spans. Parser errors retain exact token spans, including zero-width EOF spans and UTF-8-safe character ranges.
- The typed graph retains its source text so span bounds and UTF-8 boundaries can be validated. Source-derived values, statements, operations, and CFG terminators carry source spans; synthetic entities are explicitly marked and do not receive fabricated spans.
- Source spans reach compiler/type errors, semantic diagnostics, and relevant runtime diagnostics, including checked arithmetic failures and execution-budget exhaustion.
- Malformed-IR tests cover duplicate and colliding positions, vector reordering, reordered definitions, use-before-definition, invalid operation ownership, operation input/output inconsistencies, missing spans, reversed/out-of-bounds spans, and invalid UTF-8 boundaries.
- End-to-end tests cover source-to-evaluator behavior, Genesis 0 compatibility, Genesis 1 cross-feature behavior, and source-located diagnostics.

### Exact-head CI evidence

Two PR-triggered GitHub Actions runs succeeded for PR #25 head `1070479801b7c2446689daf1398f597a264b7bb9`:

- [Run #52465475855](https://github.com/Rabbit-anon/rabbit/actions/runs/52465475855)
- [Run #52465485585](https://github.com/Rabbit-anon/rabbit/actions/runs/52465485585)

Both runs checked out merge ref `96eff8b`, which combines the PR #25 head above with its PR #24 base `e66cd1711f0d834bb3519eba69d39d0b64e018a7`. Both ran `cargo test --workspace` and completed successfully:

| Suite | Passed | Failed |
|---|---:|---:|
| Evaluator and conformance | 55 | 0 |
| Semantic/compiler/typed-IR | 90 | 0 |
| Parser/syntax | 27 | 0 |
| **Total** | **172** | **0** |

### Follow-up assessment

The specific typed-IR position and source-location blockers identified in section 3 are implemented and pass the malformed-IR and source-to-evaluator tests on this PR #25 candidate. This closes the implementation gap for this milestone; it does not retroactively change the historical PR #24 audit result.

**Genesis 1 is still not declared stable.** PR #25 remains draft, open, and unmerged. The remediation is pending independent review and explicit acceptance. No merge or deployment has occurred.

The fixed-point analyzer still lacks a mechanized semantic-soundness proof; tests are evidence, not proof. Resource destruction/cleanup remains deferred by the language contract. Native code generation, production runtime, standard library, package manager, and self-hosting remain outside Genesis 1 acceptance and are separate roadmap milestones.


## 6. PR #25 review follow-up: binding-version integrity and runtime operand spans

This section records the remediation of two additional findings raised during review of PR #25. It supplements, and does not replace, the original PR #24 audit or the typed-IR remediation evidence in section 5.

### Review findings addressed

- **P1 — Use/SSA consistency:** Instruction::Use now carries the exact source SSA value as its single operation input. Its output must be a matching ReadBinding for the same name and BindingId. The validator checks that the source is defined before the operation and is the binding version reaching that exact position. Mutable-binding merge phis carry their associated BindingId, and each incoming edge is checked against the binding version reaching the predecessor; only a ReadBinding alias of that exact version is accepted.
- **Adversarial regressions:** rejects_use_when_its_source_is_defined_after_the_operation rejects a read whose source is defined after the Use; rejects_use_of_a_stale_ssa_version_after_assignment rejects a read that points to the pre-assignment value after a newer assignment; rejects_binding_phi_with_stale_predecessor_version rejects a merge phi whose predecessor input is not that binding's current SSA version.
- **P2 — right-operand runtime spans:** arithmetic and comparison right-operand type failures now use the expression's source span, matching the existing left-operand diagnostic behavior.
- **Diagnostic regressions:** malformed typed-graph tests exercise the evaluator's arithmetic and comparison right-operand failure paths directly and assert that each diagnostic retains the expression span.

### Exact-head workspace CI

The implementation checkpoint for this addendum is PR #25 head ba82da0bc87d459ca39c121d8537dfc9c22b0110. GitHub Actions [run #52474668296](https://github.com/Rabbit-anon/rabbit/actions/runs/52474668296) succeeded for that exact head. The workflow checked out merge ref 2b2c24b, combining the PR head with PR #24 base e66cd1711f0d834bb3519eba69d39d0b64e018a7, and ran cargo test --workspace.

| Suite | Passed | Failed |
|---|---:|---:|
| Evaluator and conformance | 57 | 0 |
| Semantic/compiler/typed-IR | 93 | 0 |
| Parser/syntax | 27 | 0 |
| **Total** | **177** | **0** |

The passing run includes all three Use/SSA adversarial tests (including predecessor-edge phi validation) and both right-operand source-span tests. No local Rust/Cargo run is claimed.

### Acceptance status remains unchanged

**Genesis 1 is still not declared stable.** PR #25 remains draft, open, and unmerged pending review by someone other than the PR author and explicit acceptance. The fixed-point analyzer still lacks a mechanized semantic-soundness proof; resource destruction/cleanup remains deferred. No merge or deployment has occurred.


## 7. PR #25 follow-up: exact-head validation after Finding 1 remediation

**Current PR #25 head:** `c646455899ab4dba480558fccab5aef2275a84ce`.

### Finding 1 remediation and regression evidence

The earlier Finding 1 was that a `ReadBinding` could omit its matching `Instruction::Use`, bypassing the current-SSA-version check. The validator now requires every `ReadBinding` output to have exactly one matching `Use` operation, verifies the operation input equals the read's source, and independently validates the current binding version at the operation position. Binding-associated phi nodes carry a `BindingId`; their incoming versions are checked on predecessor edges.

Adversarial tests now reject:

- a stale `ReadBinding` with no corresponding `Use` operation;
- duplicate `Use` operations for one `ReadBinding`;
- a `Use` whose source is defined after the operation;
- a stale SSA source after an intervening assignment;
- a binding-associated phi with a stale predecessor-edge input.

The loop-carried-phi evaluator fixture was corrected to model a mutable binding declaration and backedge assignment, with the phi associated with that binding. The validator was not relaxed to make the fixture pass.

### Exact-head CI evidence

GitHub Actions [run #52525390641](https://github.com/Rabbit-anon/rabbit/actions/runs/52525390641) succeeded for PR #25 head `c646455899ab4dba480558fccab5aef2275a84ce`. The workflow checked out merge commit `9e59af789fda85753a3fa0a26f096486714f79e5`, combining that PR head with PR #24 base `e66cd1711f0d834bb3519eba69d39d0b64e018a7`, and ran the complete `cargo test --workspace` workflow.

| Suite | Passed | Failed |
|---|---:|---:|
| Evaluator and conformance | 57 | 0 |
| Semantic/compiler/typed-IR | 95 | 0 |
| Parser/syntax | 27 | 0 |
| **Total** | **179** | **0** |

This exact-head run includes the new orphaned-read and duplicate-Use regressions, the stale-version tests, the loop-carried-phi evaluator fixture, and the Genesis 0/Genesis 1 conformance suites. No local Cargo run is claimed.

### Repeat static review

The complete PR #25 changed-file set and patch were re-inspected, including the typed-IR validator, evaluator, lexer/parser span propagation, acceptance audit, and typed-IR contract. The Finding 1 invariant is present in both directions: every read must have one Use, and each Use must point to its matching ReadBinding and current binding version. No additional P1/P2 defect was identified in this repeat static review.

This is an assistant-performed static review, not an independent GitHub contributor approval. Formal review by someone other than the PR author is still outstanding.

### Acceptance status remains unchanged

**Genesis 1 is not declared stable or accepted.** PR #25 remains draft, open, and unmerged. The fixed-point analyzer still lacks a mechanized semantic-soundness proof; tests are evidence, not proof. Resource destruction/cleanup remains deferred. No merge or deployment has occurred.


## 8. Current final-gate status (2026-12-29)

This section supersedes earlier checkpoint SHAs and review-status snapshots above. Sections 1–7 are retained as historical audit evidence; their older candidate heads and CI counts are not the current branch state.

**Current PR:** [#25](https://github.com/Rabbit-anon/rabbit/pull/25)  
**Current branch:** `compiler/typed-ir-integrity-source-spans`  
**Current implementation head:** `c646455899ab4dba480558fccab5aef2275a84ce`  
**Current audit-document head before this addendum:** `ac77dc4753edbcb6192e5d38f5c756bb45ec3c5c`

### Verified implementation and test evidence

- Finding 1 is remediated: every `ReadBinding` requires exactly one matching `Use`; the source identity and current reaching SSA version are validated independently of whether a Use is present in malformed input.
- Adversarial coverage includes omitted Use, duplicate Use, stale SSA after assignment, stale predecessor-edge phi input, and invalid source ordering.
- The evaluator loop-carried-phi fixture models its mutable binding and backedge assignment; the validator was not weakened to accommodate the fixture.
- Exact implementation-head run [#52525390641](https://github.com/Rabbit-anon/rabbit/actions/runs/52525390641) passed the complete `cargo test --workspace` suite: evaluator/conformance 57, semantic/compiler/typed-IR 95, parser/syntax 27; **179 passed, 0 failed**.
- The documentation-only current-head run [#52527227390](https://github.com/Rabbit-anon/rabbit/actions/runs/52527227390) also passed `cargo test --workspace` with **179 passed, 0 failed**. It tested PR head `ac77dc4753edbcb6192e5d38f5c756bb45ec3c5c` combined with base `e66cd1711f0d834bb3519eba69d39d0b64e018a7`.
- Repeat assistant static review found no additional P1/P2 defect. This is not an independent contributor review.

### Independent review and acceptance gate

At this audit refresh, GitHub reports **zero submitted PR reviews and zero inline review threads** for PR #25. No reviewer has been requested. The PR author is `Rabbit-anon`; a review submitted by that same account cannot satisfy the independent-review requirement.

The remaining acceptance actions are:
1. A reviewer other than the PR author examines the current PR head and submits a formal GitHub review.
2. Any findings are triaged and fixed; the full workspace suite is rerun against the resulting exact head, followed by another review.
3. The audit is refreshed with the independent review outcome and exact-head CI evidence.
4. The project owner explicitly accepts Genesis 1.

### Final decision

**Audit implementation evidence: COMPLETE FOR THE CURRENT CANDIDATE. Genesis 1 acceptance: BLOCKED.**

The candidate is not accepted and must not be described as stable. The outstanding independent review and explicit owner acceptance are hard gates, not paperwork that can be replaced by assistant self-review or passing CI.

The fixed-point analyzer still lacks a mechanized semantic-soundness proof; tests are evidence, not proof. Resource destruction/cleanup remains deferred by contract. Native code generation, production runtime, standard library, package manager, and self-hosting remain outside Genesis 1 acceptance. PR #25 remains open and draft; no merge or deployment has occurred; `main` remains untouched.


## 9. Repository-wide stacked implementation review (2026-12-29)

This section records the current integrated candidate after a repository-wide review of the Genesis implementation, the evaluator/compiler path, the .rt convention, VS Code support, and the source-location foundation. It supersedes the older candidate SHAs and workflow snapshots in sections 1–8 for the current stack, but it does not supersede the independent-review or owner-acceptance gates.

### Candidate and branch topology

The source-location, semantic, toolchain, and packaging candidate validated in this section is 0ca80ec27ff186f473f4d64382f79216c82d2e0f. It includes the final source-location fixes, the explicit Rust 1.101.0 toolchain with Clippy installed, and the package metadata with no license selected. The audit document is refreshed in a documentation-only commit on top of this verified candidate.

The review confirmed this stacked dependency order:

1. PR #25 — typed-IR integrity and source spans, based on PR #24.
2. PR #26 — simultaneous loop-phi evaluation, based on PR #25.
3. PR #27 — official .rt extension, based on PR #26.
4. PR #28 — declarative VS Code support, based on PR #27.
5. PR #29 — UTF-8-byte to UTF-16 LSP source mapping and diagnostic foundation, based on PR #28.

PRs #25–#29 are still open, draft, and unmerged. main has not been changed. No deployment has occurred.

### Confirmed defects fixed during this review

- Duplicate source-location models: PR #29's parallel source-span/token/AST mapping layer was removed. It now uses the canonical source spans already present on the PR #25 lexer, AST, and typed compiler. This prevents two incompatible span types and two competing AST location sources.
- Line-ending coordinate bug: byte positions on either byte of CRLF previously risked counting the carriage return as a visible UTF-16 column. The source map now handles LF, CRLF, and standalone CR, and maps CRLF bytes consistently to the previous line's content end.
- Diagnostic precision: assignment target tokens retain their own spans. Undefined assignment targets now identify only the target identifier. Type mismatch checks now identify the actual invalid expression/operand across binding initializers, assignments, output, arithmetic, comparisons, Boolean operators, conditions, and range bounds.
- Runtime/semantic resource boundary: both the CFG fixed-point checker and the direct straight-line checker reject an owned Resource still live at function/program return. The test for loop fixed-point convergence now uses a Copy binding, and the ownership join regression uses an Identity binding, so those tests exercise their intended invariants rather than being pre-empted by resource cleanup checks.
- Exclusive-borrow consistency: CopyOut now rejects copying a binding while it has an active exclusive borrow in both checker entry paths.
- Compiler lint and reproducibility: strict Clippy is enforced; a committed Cargo.lock is used with --locked for both Clippy and tests. rust-toolchain.toml pins Rust 1.101.0 and installs Clippy explicitly.
- CI configuration: GitHub Actions are pinned to immutable commit SHAs, use Node 24 for the editor workflow, have read-only repository token permissions, and use an explicit Ubuntu runner image. The VSIX packaging CLI is pinned to @vscode/vsce 4.1.1.
- Editor packaging: VSIX packaging is part of editor CI. No project license has been selected; the repository has no LICENSE file or license package metadata. The packager reports the missing-license warning and still creates the VSIX. This remains an explicit project decision.
- Documentation: stale README, semantic-checker, and abstract-state-analysis statements that described only an integer, single-block evaluator or claimed phi execution was unsupported were corrected. A broken Genesis 1 specification link was repaired.

### Exact-head verification

For the integrated candidate 0ca80ec27ff186f473f4d64382f79216c82d2e0f:

- GitHub Actions workspace runs [#52578805429](https://github.com/Rabbit-anon/rabbit/actions/runs/52578805429) and [#52578808496](https://github.com/Rabbit-anon/rabbit/actions/runs/52578808496) succeeded for the exact integrated candidate. Both installed Rust 1.101.0 with Clippy, passed strict cargo clippy --workspace --all-targets --locked -- -D warnings, and passed cargo test --workspace --locked.
- GitHub Actions VS Code run [#52578808500](https://github.com/Rabbit-anon/rabbit/actions/runs/52578808500) succeeded for the exact integrated candidate. All five Node tests passed, and the workflow built a seven-file VSIX package using the pinned @vscode/vsce 4.1.1 CLI. vsce reports a missing-LICENSE warning because no license has been selected; the warning is not suppressed.
- The implementation candidate's 18 Markdown files were scanned for relative local links; no broken local links were found. The abstract-state-analysis document was subsequently corrected, and its local links are included in the current recheck.
- No local Cargo run is claimed. CI is the available exact-head verification.

The tests covering exact nested AST ranges, undefined-name spans, operand-specific type mismatch spans, and Unicode-aware UTF-16 positions all passed as part of the exact-head workspace run. The four previously stated prerequisites for starting LSP implementation are therefore met. The LSP implementation itself has not started.

### Remaining risks and work not verified

- Independent review: GitHub still reports no submitted formal independent contributor review for PR #25 or this stack. Assistant-performed source inspection and passing CI are not a substitute.
- Pre-1.0 API surface: the public AST/parser model now includes source-location structure. Downstream Rust code that constructs these public AST types directly may need source changes. This API surface needs review before any stable public crate release.
- Licensing: no license has been selected. Do not distribute the repository or VSIX under an assumed MIT or other grant; the packager's missing-license warning remains visible until the project owner decides.
- Dependency security: a committed lockfile makes resolution reproducible; it does not prove dependencies are vulnerability-free. No cargo audit or Dependabot advisory review is claimed.
- Editor behavior: the extension's metadata, grammar, snippets, tests, and VSIX packaging pass. A manual VS Code Extension Host UI session has not been performed.
- Semantic assurance: the abstract dataflow analyzer has no mechanized soundness proof. Tests validate modeled cases, not full language soundness or memory safety.
- Deferred facilities: deterministic resource destruction/cleanup, ownership constructs in RABBIT source syntax, full effects/capabilities in source syntax, native code generation, a production runtime, standard library, package manager, and self-hosting remain outside this milestone.

### Current decision

Implementation/test evidence for the current candidate: PASS. Genesis 1 acceptance: BLOCKED.

Do not describe Genesis 1 as accepted or stable. The stack still requires a formal review by someone other than the PR author, resolution of any review findings with exact-head revalidation, and explicit owner acceptance. PRs #25–#29 remain draft and unmerged; no deployment has occurred; main remains untouched.


## 10. Adversarial parser-boundary and diagnostic propagation follow-up (2026-12-30)

This section extends the integrated candidate record in section 9 through the diagnostic-test stack. It does not change the Genesis 1 acceptance decision.

### PR #36 — exact source ranges for nested diagnostics

- PR: [#36](https://github.com/Rabbit-anon/rabbit/pull/36), draft, open, unmerged; base PR #35.
- Head: `1f9136df993134987153d0072428f2577f299212`.
- Added regressions for nested undefined identifiers, nested type mismatches, assignment RHS type mismatches, immutable assignment targets, and Unicode UTF-8-byte to UTF-16 LSP range conversion.
- Exact PR-head workflow: [run #52691124020](https://github.com/Rabbit-anon/rabbit/actions/runs/52691124020), completed successfully. The PR workflow checked merge commit `0a125c06ac097d4b6012f93ae4fac7efbe41928c`, combining the PR head with base head `2f2e015416c86682f091d2e9245bfab2a0f95b6b`.
- Strict workspace Clippy and locked workspace tests passed. Test summaries: 70 evaluator tests, 1 CLI test, 106 semantic/compiler tests, and 38 syntax tests; **215 passed, 0 failed**.

### PR #37 — adversarial parser error boundaries

- PR: [#37](https://github.com/Rabbit-anon/rabbit/pull/37), draft, open, unmerged; stacked on PR #36.
- Code/test head: `2fc68c3e44044c217162f38db876bbce2d747e0d`.
- Added exact offending-token assertions for malformed profile declarations, function headers, nested expressions, range-loop delimiters, loop bodies, control statements, and trailing tokens.
- Added zero-width EOF assertions for truncated profile declarations, function headers, nested blocks, and function bodies.
- Added full-literal source-span coverage for out-of-range integer literals.
- Added evaluator-boundary tests proving nested-token, EOF, and overflowing-integer lexer spans survive as `ParseError` diagnostic spans.
- The first workflow attempt exposed a test assertion selecting the profile declaration's semicolon rather than the later malformed-statement semicolon. The test marker was corrected to select the final occurrence; no compiler or parser behavior change was made.
- Corrected-code-head workflow: [run #52692719639](https://github.com/Rabbit-anon/rabbit/actions/runs/52692719639), completed successfully. It checked merge commit `7cf83f6`, combining PR code head `2fc68c3e44044c217162f38db876bbce2d747e0d` with PR #36 base head `1f9136df993134987153d0072428f2577f299212`.
- Strict workspace Clippy and locked workspace tests passed. Test summaries: 71 evaluator tests, 1 CLI test, 106 semantic/compiler tests, and 41 syntax tests; **219 passed, 0 failed**.

### Review package status and decision

The current diagnostic-test stack is backed by successful CI, but this is not an independent review. As checked on 2026-12-30, GitHub has no formal review submissions on PR #25, PR #36, or PR #37. A contributor other than the author must review the integrated compiler/IR/source-span behavior, including the full stacked dependency chain, and submit a formal review. Findings must be resolved and the resulting exact head revalidated.

**Current decision: implementation and test evidence for the recorded diagnostic slices is PASS; Genesis 1 acceptance remains BLOCKED.** The project owner has not explicitly accepted Genesis 1. The fixed-point analyzer still lacks a mechanized semantic-soundness proof, resource destruction/cleanup remains deferred by contract, and this finite regression suite is not a substitute for fuzzing or a formal proof. No PR in this follow-up has been merged or deployed. Genesis 2 remains blocked.

## 11. Integrated Genesis 1 candidate refresh (2026-12-30)

This section supersedes the older implementation-head and CI snapshots above for the current integrated candidate. It does not waive the independent-review or owner-acceptance gates.

### Current integrated candidate

- Integrated review PR: [#38](https://github.com/Rabbit-anon/rabbit/pull/38), with follow-up remediation PRs [#39–#45](https://github.com/Rabbit-anon/rabbit/pulls).
- Current tip PR: [#45](https://github.com/Rabbit-anon/rabbit/pull/45), branch `docs/genesis-1-mutable-binding-syntax`.
- Exact integrated head: `774a707a84b0465bfae9db3cb1f3c25367451bf7`.
- PR #38 is based on `main`; PRs #39–#45 are a stacked chain ending at PR #45.
- PRs #38–#45 are all open, draft, and unmerged. No merge or deployment is included in this acceptance work.

### Exact-head CI verification

GitHub Actions [run #52729079404](https://github.com/Rabbit-anon/rabbit/actions/runs/52729079404) completed successfully for exact head `774a707a84b0465bfae9db3cb1f3c25367451bf7`.

The run executed:
- `cargo clippy --workspace --all-targets --locked -- -D warnings` — passed.
- `cargo test --workspace --locked` — passed.

Test results from the workflow log:

| Suite | Passed | Failed |
|---|---:|---:|
| Evaluator and conformance | 73 | 0 |
| CLI extensions | 1 | 0 |
| Semantic/compiler/typed-IR | 109 | 0 |
| Parser/syntax | 44 | 0 |
| **Total** | **227** | **0** |

The Genesis 0 and Genesis 1 conformance suites ran as part of the evaluator/workspace workflow. This is exact-head CI evidence; it is not a formal proof or independent review. The workflow did not run `cargo fmt --all -- --check`, systematic coverage-guided fuzzing, or a mechanized fixed-point soundness proof. No result for those checks is claimed here.

### Independent review gate

GitHub review submissions were checked on each PR in the integrated stack, #38 through #45. All eight PRs currently have zero submitted formal reviews. PR #38 and PR #45 also have zero inline review threads. The earlier external review report dated 2026-12-30 was explicitly inconclusive because its author could not retrieve or inspect the source tree; it does not satisfy this gate.

A reviewer who is not the PR author must inspect the integrated candidate at the exact head above and submit a formal review. Any findings must be fixed and the complete required CI rerun against the resulting exact head. Assistant-performed review, passing CI, or an inconclusive report cannot substitute for this independent review.

### Acceptance decision

**Implementation and exact-head CI evidence: PASS for the recorded candidate. Genesis 1 acceptance: BLOCKED.**

The remaining mandatory gates are:
1. Formal independent contributor review of the integrated source and stacked changes.
2. Resolution of any review findings and exact-head revalidation.
3. Explicit project-owner acceptance after the independent review is complete.

The fixed-point analyzer's lack of a mechanized soundness proof remains an assurance limitation and must not be represented as proven. Resource cleanup remains deferred by the normative contract and is not silently added to Genesis 1 scope. The missing project license, dependency-advisory review, systematic coverage-guided fuzzing, and manual VS Code Extension Host session remain disclosed project-quality follow-ups; this audit does not claim they were completed.

Genesis 1 is not accepted or stable at this point. Genesis 2 remains blocked. No merge, release, or deployment is authorized by this audit.


## 12. Independent dominance oracle remediation (2026-12-30)

This section records the G1-001 test-quality remediation and the production edge case exposed by the new independent oracle. It does not waive the independent-review or owner-acceptance gates.

### PR #47 — independent path-based dominance oracle

- PR: [#47](https://github.com/Rabbit-anon/rabbit/pull/47), branch `test/genesis-1-independent-dominance-oracle`, stacked on PR #45.
- Original oracle/remediation head: `b486ca3999f5be739df0803f39c35127be7e2169`.
- Corrected implementation head: `9e0d31f87465239ba077343d1007ae073ac7afa7`.
- PR #47 replaces the generated-CFG immediate-dominator check that reused production dominator sets with a test-only path-enumeration oracle. It independently derives reachability and dominator sets by intersecting all simple entry-to-block paths, then derives immediate dominators and dominance frontiers from those sets and the CFG edges.
- The oracle compares reachability, complete dominator sets, immediate dominators, and dominance frontiers across deterministic generated CFGs. Explicit adversarial cases cover multiple backedges, an irreducible SCC, nested diamonds, and an unreachable predecessor.
- The oracle is test-only and intentionally bounded to small CFGs; it is not used by production code.

### Failure found and corrected

- Initial exact-head CI [run #52753198772](https://github.com/Rabbit-anon/rabbit/actions/runs/52753198772) failed the generated-CFG dominance test. Clippy passed.
- The disagreement was a real production dominance-frontier edge case, not an oracle defect: the production algorithm skipped all blocks with fewer than two reachable predecessors. A single-predecessor self-loop can still place a block in its own dominance frontier, including an entry block with a self-loop.
- Commit `9e0d31f87465239ba077343d1007ae073ac7afa7` changed the production runner algorithm to process every non-empty reachable predecessor set. The oracle was retained; it was not weakened.

### Exact-head CI verification

GitHub Actions [run #52754871895](https://github.com/Rabbit-anon/rabbit/actions/runs/52754871895) completed successfully for corrected source head `9e0d31f87465239ba077343d1007ae073ac7afa7`. The workflow checked out PR #47's merge commit `3c7cd65f74c122b23699ace65ab370f222e15f44`, combining that head with base `8aebff45941b81a35cec9a168e485b1d4e238691`.

The run executed:
- `cargo clippy --workspace --all-targets --locked -- -D warnings` — passed.
- `cargo test --workspace --locked` — passed.

Test results from the workflow log:

| Suite | Passed | Failed |
|---|---:|---:|
| Evaluator and conformance | 73 | 0 |
| CLI extensions | 1 | 0 |
| Semantic/compiler/typed-IR | 110 | 0 |
| Parser/syntax | 44 | 0 |
| **Total** | **228** | **0** |

Genesis 0 and Genesis 1 conformance suites ran as part of the evaluator/workspace workflow. This run validates the corrected source head. The audit update itself is documentation-only and requires its own exact-head CI result before the refreshed audit commit can be called CI-verified. The workflow does not run `cargo fmt --all -- --check`, systematic coverage-guided fuzzing, or a mechanized fixed-point soundness proof; none is claimed.

### Acceptance decision

**Dominance remediation and exact-head CI: PASS for source head `9e0d31f87465239ba077343d1007ae073ac7afa7`. Genesis 1 acceptance: BLOCKED.**

The independent contributor review and explicit project-owner acceptance gates remain outstanding. The earlier external review remains inconclusive; this remediation and its passing CI do not constitute a formal independent contributor review. The fixed-point analyzer's lack of a mechanized soundness proof, deferred resource cleanup, missing project license, dependency-advisory review, systematic coverage-guided fuzzing, and manual VS Code Extension Host testing remain disclosed limitations/follow-ups. Genesis 2 remains blocked. No merge, release, or deployment is authorized.

## 13. Source-level mutually dependent loop-carried binding regression (2026-12-30)

This section adds source-level coverage for simultaneous loop-carried binding-phi evaluation. It does not change production evaluator behavior, weaken or replace the independent dominance oracle, or alter the Genesis 1 acceptance gates.

### Regression test

- Added to `crates/rabbit-eval/src/lib.rs`:
  `source_level_mutually_dependent_loop_carried_bindings_use_predecessor_snapshot`.
- The test compiles and executes an actual Genesis 1 source program with two mutable loop-carried bindings, `a` and `b`.
- The loop snapshots both old values before assigning either next value:
  - Initial state: `(a, b) = (1, 2)`.
  - After iteration 1: `(a, b) = (2, 11)`.
  - After iteration 2: `(a, b) = (11, 12)`.
- It asserts the public `run(source)` execution path returns output lines `11` and `12`, in that order.
- This exercises the source-to-typed-graph-to-evaluator path for mutually dependent loop-carried bindings. The explicit snapshots ensure the two next-state values depend on the same predecessor iteration rather than sequentially observing one another's newly assigned value.
- The test is regression coverage for simultaneous phi materialization; it is not a formal proof of all phi or SSA semantics.

### Exact-head CI verification

- Source/test commit: `109072455029e411cf7e64141b2295f44f396453`.
- Exact-head GitHub Actions run [#52764213038](https://github.com/Rabbit-anon/rabbit/actions/runs/52764213038) completed successfully for that exact commit.
- Workflow job: `genesis-conformance`; all steps completed successfully.
- Strict workspace Clippy step: passed.
- `cargo test --workspace --locked` and Genesis 0/Genesis 1 conformance step: passed.
- This workflow's successful result is recorded for the source/test commit. No test-count breakdown is asserted here because the available job metadata did not expose the individual suite totals.

### Acceptance status and outstanding limitations

**Source-level regression and exact-head CI: PASS for commit `109072455029e411cf7e64141b2295f44f396453`. Genesis 1 acceptance remains BLOCKED.**

The independent dominance path oracle and its production self-loop frontier correction remain intact. This source-level regression supplements the existing hand-built mutually dependent phi graph tests; it does not replace them.

Formal independent contributor review and explicit project-owner acceptance remain outstanding. The fixed-point analyzer still has no mechanized soundness proof. Systematic coverage-guided fuzzing and manual VS Code Extension Host testing remain outstanding. No Genesis 2 implementation, merge, release, or deployment is authorized by this update.


## 14. Bound left-associative expression complexity (2026-12-30)

This section records remediation for the independent review's Medium-severity finding that long left-associative expressions could bypass the recursive parser nesting limit and overflow recursive compiler/evaluator traversal. It does not change the Genesis 1 acceptance decision.

### Remediation

- Parser change: `crates/rabbit-syntax/src/lib.rs` introduces a per-expression AST-node budget of 256 nodes. The budget counts primary expression nodes and every binary, comparison, and logical operator node, including operators consumed iteratively by the Pratt parser.
- Parenthesized subexpressions share their enclosing expression's budget; nested parentheses cannot reset the limit and evade it.
- Exceeding the budget returns a source-located parse diagnostic: `maximum expression node count of 256 exceeded`.
- The existing recursive parser nesting limit remains in place. The new budget addresses a separate dimension: AST complexity created by iterative operator parsing.
- Because every AST node contributes to the budget, the maximum recursive expression-tree depth passed to compiler lowering is also bounded. The evaluator's recursively evaluated SSA expression chain is bounded by the same source-level limit.
- No compiler or evaluator execution algorithm was changed; oversized source expressions are rejected before recursive lowering or evaluation.

### Regression coverage

- Parser test: `rejects_long_left_associative_expression_chains_with_bounded_diagnostic` generates a 300-term addition chain and verifies a stable bounded parser error with a valid source span.
- End-to-end evaluator test: `rejects_long_left_associative_source_expression_before_recursive_lowering` submits a 10,000-term addition chain through public `run(source)` and verifies a Parse-phase `ParseError`, the expected node-budget diagnostic, and a valid source span. This verifies the input is rejected before compiler lowering/evaluator recursion.

### Commits and validation

- Initial parser and parser regression commit: `b3c7370709462f2705664a6afbff2419d0327b17`.
- Initial end-to-end evaluator regression commit: `8063f941d04fe924e80d092307376dfcabed8966`.
- Initial exact-head CI run [#52770819898](https://github.com/Rabbit-anon/rabbit/actions/runs/52770819898) failed at strict Clippy before tests ran. Clippy's Rust 1.101 lint `manual_repeat_n` required replacing `repeat().take()` in the two tests with `repeat_n()`. No parser/compiler correctness failure was reported by that run.
- Lint correction commits: parser/test `3005d316b68c147384ce1079a2bc3cba5f5cd5dd`; evaluator/test `e451146b09818c2d3ad376c7a8c83eb8275baa40`.
- Final source/test/audit candidate before this evidence refresh: `b47a62fe7ec7f176e2581a959da5d56078b8406b`.
- Exact-head GitHub Actions [run #52771010661](https://github.com/Rabbit-anon/rabbit/actions/runs/52771010661) completed successfully for that exact commit.
- Strict workspace Clippy: passed.
- `cargo test --workspace --locked`: passed, including Genesis 0 and Genesis 1 conformance.
- Suite totals: evaluator/conformance 75 passed; CLI 1 passed; semantic/compiler/typed-IR 110 passed; parser/syntax 45 passed. **231 passed, 0 failed.**
- Both new regressions passed: `rejects_long_left_associative_expression_chains_with_bounded_diagnostic` and `rejects_long_left_associative_source_expression_before_recursive_lowering`.
- The final audit refresh is documentation-only and will receive its own exact-head CI run; do not infer that result from run #52771010661.

### Acceptance

**The identified unbounded left-associative AST-growth path is addressed by a parser-enforced per-expression node budget and source-level regression tests. Genesis 1 acceptance remains BLOCKED pending exact-head CI, independent review of this remediation, completion of outstanding verification follow-ups, and explicit project-owner acceptance.** Systematic coverage-guided fuzzing, manual VS Code Extension Host testing, and a mechanized fixed-point analyzer soundness proof remain outstanding. No Genesis 2 implementation, merge, release, or deployment is authorized.


## 15. Expression-budget boundary and grouping regressions (2026-12-30)

This section records the non-blocking hardening recommended by the follow-up parser review. It does not alter Genesis 1 acceptance status.

### Added tests

Added three parser regressions in `crates/rabbit-syntax/src/lib.rs`:

- `accepts_expression_at_exact_256_node_budget`: constructs 256 AST nodes (128 Boolean literals, 127 logical operators, and one unary operator) and verifies parsing succeeds.
- `rejects_expression_at_first_node_over_256_budget`: constructs 257 AST nodes and verifies a source-located diagnostic stating that the 256-node expression budget was exceeded.
- `parenthesized_expression_cannot_reset_node_budget`: constructs a 255-node expression inside parentheses and adds two nodes outside the parentheses. It verifies the shared enclosing expression budget rejects the resulting 257-node expression. This directly protects against nested grouping resetting the counter.

These tests supplement the existing 300-term parser-chain and 10,000-term public `run(source)` regressions. No production parser behavior or limit was changed in this follow-up.

### Commits and CI

- Boundary and grouping regression commit: `9e80e72cd012bb2d8223f6141e32824dd26b890a`.
- Exact-head CI for this source commit: pending.
- The earlier 231-test result on commit `b47a62fe7ec7f176e2581a959da5d56078b8406b` does not cover these three newly added tests and must not be cited as their validation.

### Acceptance

The follow-up reviewer classified these as non-blocking hardening recommendations and reported no blocking defect in the 256-node remediation. These tests directly cover the exact budget boundary and parenthesized-budget sharing. Genesis 1 remains unaccepted pending independent review/approval gates, outstanding verification work, and explicit owner acceptance. No Genesis 2 implementation, merge, release, or deployment is authorized.


## 16. Independent review finding remediation (2026-12-30)

This section records implementation work on branch `fix/genesis-1-review-findings`, based directly on integrated candidate `79371a0fabdc46b41d697bf20d2a80af4ea23447`. It does not change Genesis 1 acceptance status.

### G1-001 — preserve Genesis 0 arithmetic compatibility without recursive chain growth

- The 256-node expression budget now applies only to explicit Genesis 1 programs. Genesis 0 parsing is not newly rejected at that threshold.
- Long Genesis 0 left-associative arithmetic chains transition to a flat `BinaryChain` AST representation after the threshold. The chain retains source operator order; it does not reassociate arithmetic or change checked-overflow behavior.
- Compiler lowering walks the flat chain iteratively and emits the same ordered typed binary operations.
- Evaluator execution walks the corresponding SSA left spine iteratively, retaining checked arithmetic and intermediate error behavior without one Rust stack frame per term.
- Regression coverage includes Genesis 0 arithmetic chains on both sides of the 256-node threshold and a 10,000-term public `run(source)` evaluation expecting `10000`. Existing Genesis 1 exact-256 acceptance, first-over-budget rejection, and parenthesized-budget-sharing tests remain in place.
- The arithmetic-only Genesis 0 AST node count is odd (`2*n - 1` for `n` integer operands), so an exact 256-node arithmetic expression cannot be constructed in this grammar; the adjacent 255- and 257-node cases are tested instead.

### G1-002 — enforce typed constants and arithmetic invariants

- Integer constants must have type `Int`; Boolean constants must have type `Bool`.
- Binary arithmetic results and both operands must have type `Int`.
- Added malformed-graph regressions for both constant mismatches and Boolean arithmetic, plus a valid integer arithmetic graph.
- Added an evaluator-boundary regression confirming malformed arithmetic IR is rejected during graph validation before runtime evaluation.

### G1-003 — align line-comment editor support

- VS Code language configuration now declares `//` as its line-comment syntax.
- TextMate grammar highlights `//` comments.
- Extension tests verify the grammar and language configuration, and the README now documents the lexer-supported line-comment behavior.
- Block comments and string literals remain unsupported.

### G1-004 — refresh target-independent IR documentation

- Replaced the obsolete single-basic-block/no-phi implementation description with the implemented Genesis 1 CFG and edge-selected phi behavior.
- Clarified that this is a prototype implementation contract, not a complete optimizer IR or native backend.

### Exact-head validation and acceptance

- Remediation branch head at this audit update: pending.
- Exact-head CI for the complete remediation: pending; no test result is inferred from earlier candidate runs.
- Formatting, workspace Clippy, workspace tests, Genesis 0/Genesis 1 conformance, and VS Code extension tests must be checked against the final exact head. The existing conformance workflow does not run `cargo fmt` or the VS Code extension test suite.
- Genesis 1 remains **BLOCKED** pending exact-head validation, genuine independent contributor review of the integrated candidate and remediation, resolution of any further findings, and explicit project-owner acceptance. No Genesis 2 implementation, merge, release, or deployment is authorized.
