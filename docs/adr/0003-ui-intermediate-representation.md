# ADR 0003: UI intermediate representation

- Status: accepted
- Date: 2026-06

## Context

Each GUI framework has a different source format. Rules should not be written
per framework, and the engine should be usable without any GUI framework.

## Decision

Adapters convert framework input into a common UI model
(`schemas/ui-model.schema.json`). The rule engine consumes only that model.
Declared JSON UI models are a first-class input (`ui-model-json` adapter).

Every component carries `provenance` and a list of `unresolved` attributes.
Missing information is recorded as unresolved, never guessed.

## Consequences

- New frameworks only need an adapter.
- Tests can exercise all rules with JSON models.
- Adapters must be honest about what they cannot extract.
