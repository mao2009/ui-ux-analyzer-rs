# Limitations

This document is the honest guarantee boundary of the MVP.

## What is guaranteed

- Deterministic analysis for the same inputs and contract.
- Strict contract loading: unknown fields, unsupported versions, invalid globs,
  duplicate IDs and dangling references are rejected.
- Common UI model input (`*.ui.json`) is checked without any GUI framework.
- Adapters are separate crates. The standard adapter is declared UI model
  JSON; the engine has no GUI framework dependency.
- Unresolved analysis is reported as UX-RS-012 and strict mode exits 2.
- Contract weakening of known fields is detected by `diff-contract`.
- Human, JSON and SARIF output contain the same diagnostics.
- Safe reads: path traversal, symlinks (including parent directories), non-
  regular files, oversized files, binary content and invalid UTF-8 are rejected.

## What is not guaranteed

- **Runtime behaviour.** Declared models and static source adapters describe
  declarations. Runtime visibility, data binding, generated controls and actual
  focus order are not observed.
- **Event-handler bodies.** Confirmation dialogs and destructive behaviour are
  not proven from source. A destructive action from a source adapter is
  unresolved unless the model declares evidence.
- **Dynamic UI construction.** Controls created in loops or from data are only
  seen if an adapter can extract them statically.
- **Resource-backed values.** Values resolved at runtime from resource files
  are unresolved, not guessed.
- **Colours.** Only opaque `#RRGGBB` values are compared. Named colours,
  transparency, theme resolution and compositing are unresolved.
- **Full WCAG conformance.** UX-RS-006 computes a contrast ratio only when both
  colours are known; it does not certify accessibility.
- **Semantic text understanding.** Terminology checks are exact/contains
  matching on declared strings.
- **All GUI frameworks.** Only the adapters compiled in by Cargo features and
  listed in the contract are enabled. No Rust GUI adapter is implemented yet;
  WinForms was removed from the standard build in R1.1.
- **Symlinks in the analyzed tree.** Directory collection refuses every
  non-excluded symlink (and non-regular file matching `include`) instead of
  following or silently skipping it. Repositories with unrelated symlinks must
  exclude them in the contract.
- **TOCTOU.** The reader rejects symlinked components, opens the file and
  compares the opened handle's device/inode with the pre-open lstat result on
  Unix. An adversarial concurrent writer with the same OS privileges is still
  not fully defeated (parent directories can change), and a full sandbox is out
  of scope.

## Known adapter limits

The JSON adapter accepts declarations only. It does not verify that a declared
`source-code` or `measured` provenance is true; everything becomes
`declared-model`. Structural model errors are hard errors, JSON parse errors
are UX-RS-012.

A baseline can suppress diagnostics, but suppressed unresolved diagnostics
still fail: exit 1 normally, exit 2 with `--strict`. The contents of a baseline
file are not compared by `diff-contract` (tracked as a follow-up).
