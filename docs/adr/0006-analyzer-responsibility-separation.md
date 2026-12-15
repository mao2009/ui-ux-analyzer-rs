# ADR 0006: Analyzer responsibility separation

- Status: accepted
- Date: 2026-06

## Context

The owner maintains several Analyzer projects. Overlap would duplicate rules
and create conflicting verdicts.

## Decision

| Project | Responsibility |
| --- | --- |
| architecture-analyzer-rs | Module structure, dependencies, design rules, banned APIs |
| documentation-analyzer-rs | UI specification documents, update obligations, document consistency |
| knowledge-base-rs | Rationale, owner decisions, verified specs, open questions, past failures |
| ui-ux-analyzer-rs | UI source/model structure, operation rules, wording, tokens, mechanical accessibility, cross-screen consistency |

Integration is loose: CLI, JSON, SARIF and explicit contract files. This MVP
does not create a shared server, required dependency or management platform.

## Consequences

UI/UX checks stay independent and usable alone. Cross-analyzer integration can
be added later without coupling.
