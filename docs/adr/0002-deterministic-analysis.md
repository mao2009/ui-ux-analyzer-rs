# ADR 0002: Deterministic analysis

- Status: accepted
- Date: 2026-06

## Context

CI and AI agents need reproducible results. Map iteration order, file system
order and parallel execution can change diagnostic order.

## Decision

- Collect files in sorted order.
- Use ordered maps (`BTreeMap`) for contract and model traversal.
- Sort diagnostics by `(rule_id, source_file, line, column, screen_id,
  component_id, message)` and deduplicate by the same identity.
- No LLM, network call or clock-dependent behaviour participates in analysis.
- A CLI test compares two runs byte-for-byte.

## Consequences

Output is stable across runs and platforms. Parallelism, if added later, must
not affect the sorted result.
