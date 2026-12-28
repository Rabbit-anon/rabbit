# RABBIT Research Hypotheses

**Status:** hypotheses only. No performance or novelty claim is established by this document.

## H1 — Contract-constrained hybrid planning

For selected workloads, a planner that searches only among candidates satisfying explicit semantic, resource, and authority constraints may improve a developer-selected objective compared with a fixed implementation.

**Falsification:** the planner does not outperform a strong static baseline on pre-registered workloads, or the verification/search overhead erases the benefit.

## H2 — Multi-objective resource selection

A planner that preserves a Pareto set over latency, peak memory, energy, and reliability risk may make better trade-offs than a single weighted score when workload priorities vary.

**Falsification:** Pareto selection adds complexity without improving decisions or reproducibility over a well-tuned scalar baseline.

## H3 — Semantic adaptation guard

A runtime guard combining static proof obligations with runtime precondition checks may permit safe adaptation in a bounded subset of programs.

**Falsification:** guard overhead is prohibitive, or the guard cannot establish stronger guarantees than existing compiler/runtime techniques.

## H4 — Typed delegation contracts

Typed task inputs/outputs, explicit capabilities, budgets, and verification obligations may reduce invalid tool use and task-completion errors in agent workflows.

**Falsification:** a carefully configured baseline agent system performs equally well or better at similar cost.

## Required research discipline

For each hypothesis:

1. Identify the closest prior art before claiming novelty.
2. Define workload, baseline, metrics, and exclusion criteria before experiments.
3. Include correctness checks and adversarial/negative cases.
4. Record hardware, compiler flags, dependency versions, raw data, and variance.
5. Publish regressions and inconclusive outcomes.
6. Separate measured results from interpretation.

Potential overlapping fields include compiler cost models, query optimization, superoptimization, effect systems, capability security, proof-carrying code, scheduling, multi-agent planning, and provenance systems.
