# ADR 0001: Contract-as-SSOT

- Status: accepted
- Date: 2026-06

## Context

UI/UX rules differ per product, industry and audience. Hard-coding them would
make the tool opinionated and unusable across projects. An AI agent can also
"fix" a violation by weakening the rule instead of the UI.

## Decision

`ui-ux.contract.json` is the single source of truth. It is data, strictly
loaded (unknown fields rejected), validated (globs, duplicate IDs, references)
and diffable against a trusted version. The analyzer never invents a rule that
the contract does not declare.

## Consequences

- Projects own their rules and can change them without a code change.
- Contract weakening becomes a first-class detection target (UX-RS-013).
- The contract and the checker must both be trusted; see ADR 0007.
