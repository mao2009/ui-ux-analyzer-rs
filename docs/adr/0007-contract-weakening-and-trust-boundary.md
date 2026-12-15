# ADR 0007: Contract weakening and trust boundary

- Status: accepted
- Date: 2026-06

## Context

An AI agent tasked with fixing a violation can instead relax the contract:
remove a required action, add an exception, lower contrast, add a baseline or
silence a rule.

## Decision

- `diff-contract --trusted A --candidate B` performs a typed comparison and
  reports UX-RS-013 findings (exit 1).
- Cover scope, frameworks, severity, tokens, palette, typography, spacing,
  components, terminology, screen types, mappings, accessibility, destructive
  actions, keyboard, exceptions, protected paths and baseline introduction.
- Exceptions never suppress UX-RS-012.
- Baselines may suppress diagnostics, but strict still exits 2 for suppressed
  unresolved diagnostics.
- Document that a candidate checker + candidate contract change cannot be
  fully defended by contract comparison alone.

## Consequences

The trusted artifact is the pair (checker, contract). A future release could
distribute signed/pinned checkers; the MVP does not build that infrastructure.
