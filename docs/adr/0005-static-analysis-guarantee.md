# ADR 0005: Static analysis guarantee boundary

- Status: accepted
- Date: 2026-06

## Context

Claiming "the UI is accessible" or "the destructive action is confirmed" from a
static designer file would be false.

## Decision

Guarantee only what is statically observable:

- declared attributes and their literals;
- deterministic derivations (contrast ratio, duplicate tab index, action sets);
- explicit unresolved diagnostics when a value cannot be determined.

Never guarantee runtime state, event-handler behaviour, dynamic UI, theme
resolution or full WCAG conformance. `strict` fails closed (exit 2) on
unresolved analysis.

## Consequences

- The tool is honest but conservative: strict may fail on projects that are
  actually fine at runtime.
- Projects can declare evidence in the UI model where static source is
  insufficient.
