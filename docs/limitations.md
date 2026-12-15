# Limitations

This document is the honest guarantee boundary of the MVP.

## What is guaranteed

- Deterministic analysis for the same inputs and contract.
- Strict contract loading: unknown fields, unsupported versions, invalid globs,
  duplicate IDs and dangling references are rejected.
- Common UI model input (`*.ui.json`) is checked without any GUI framework.
- A static WinForms Designer (`*.Designer.cs`) reader extracts declared
  controls, text, accessible names, tab index, shortcuts, colours, fonts,
  padding, parent controls and event wiring.
- Unresolved analysis is reported as UX-RS-012 and strict mode exits 2.
- Contract weakening of known fields is detected by `diff-contract`.
- Human, JSON and SARIF output contain the same diagnostics.
- Safe reads: path traversal, symlinks (including parent directories), non-
  regular files, oversized files, binary content and invalid UTF-8 are rejected.

## What is not guaranteed

- **Runtime behaviour.** Designer files and declared models describe static
  declarations. Runtime visibility, data binding, generated controls and actual
  focus order are not observed.
- **Event-handler bodies.** Confirmation dialogs and destructive behaviour are
  not proven from source. A destructive action from a source adapter is
  unresolved unless the model declares evidence.
- **Dynamic UI construction.** Controls created in loops or from data are only
  seen if they appear statically.
- **Localized resources.** `resources.ApplyResources(...)` and
  `resources.GetString(...)` are unresolved, not guessed.
- **Colours.** Only opaque `#RRGGBB` values are compared. Named colours,
  transparency, theme resolution and compositing are unresolved.
- **Full WCAG conformance.** UX-RS-006 computes a contrast ratio only when both
  colours are known; it does not certify accessibility.
- **Semantic text understanding.** Terminology checks are exact/contains
  matching on declared strings.
- **All GUI frameworks.** Only the adapters listed in the contract are enabled.
- **TOCTOU.** The reader rejects symlinked components, opens the file and
  compares the opened handle's device/inode with the pre-open lstat result on
  Unix. An adversarial concurrent writer with the same OS privileges is still
  not fully defeated (parent directories can change), and a full sandbox is out
  of scope.
- **C#/Rust language semantics.** The WinForms reader is a line/statement
  scanner, not a C# compiler.

## Known adapter limits

The WinForms reader:

- only reads `InitializeComponent()`;
- ignores statements it does not model (layout, anchors, data binding);
- maps common control types to roles and infers actions from component
  identifiers using the contract action vocabulary (marked as inferred where it
  affects safety);
- does not parse multi-line expressions with braces inside string literals
  perfectly.

When in doubt it reports unresolved rather than inventing a value.
