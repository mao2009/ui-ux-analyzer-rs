# Trust boundary

## Contract-as-SSOT

The contract defines what is checked. The analyzer treats it as data, never as
code. A candidate change can weaken the contract (remove a required action,
raise an allowed palette, lower contrast, add an exception, add a baseline,
relax severity, ...). `diff-contract --trusted <old> --candidate <new>` reports
these as UX-RS-013 findings and exits 1.

## What weakening detection covers

Typed comparisons of known fields: include/exclude scope, enabled frameworks,
severity, raw-value policy, palette, typography, spacing, denied/required
components, terminology, screen types, mappings, accessibility, destructive
actions, keyboard rules, exceptions, protected paths and baseline introduction.

## What it cannot protect against

If the **checker** and the contract are changed together, comparing two
contracts is not enough: a modified checker can ignore a rule that the contract
still declares. The trusted artifact is therefore the pair (checker, contract).
This MVP does not build a distribution/attestation system for trusted checkers.
Use a pinned released binary or an independently reviewed checker when the
threat model includes a malicious checker change.

## Exceptions and baseline

- Exceptions are explicit, path-scoped contract entries and must include a
  reason. They never suppress UX-RS-012.
- A baseline can hide known diagnostics, but suppressed unresolved
  diagnostics are counted: non-strict exits 1 and strict exits 2. A baseline
  never turns unresolved analysis into a clean (0) pass.

## strict mode

| Situation | Exit |
| --- | --- |
| No diagnostics | 0 |
| Violations only | 1 |
| Any unresolved diagnostic (including suppressed by baseline) | 2 |
| Contract/input error | 2 |

## Reviewer guidance

An independent reviewer should check that a change does not:

- delete or relax a contract constraint without an owner decision;
- widen `include`, add `exclude`, or add exceptions;
- turn an unresolved result into a clean result;
- add a baseline to hide unresolved diagnostics;
- change both the rule implementation and the contract in a way that makes the
  old guarantee disappear.
