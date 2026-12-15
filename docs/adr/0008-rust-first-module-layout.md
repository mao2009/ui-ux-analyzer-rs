# ADR 0008: Rust First module layout and adapter selection

- Status: accepted (R1.1)
- Date: 2026-06
- Supersedes: ADR 0004 for the standard build

## Context

R1.1 owner policy is Rust First, Linux First, with a framework-independent
rule engine. The initial MVP carried a WinForms adapter inside
`ui-ux-analyzer`, which mixed framework-specific parsing with the engine and
kept a GUI platform that is no longer a standard target. Review findings
UX-R1-01..11 also asked for clearer trust boundaries and module separation.

## Decision

Workspace:

```text
ui-ux-contract       contract model, strict loader, validation
ui-ux-model          common UI model, adapter API, safe file access
ui-ux-analyzer       rule engine, diagnostics, baseline, weakening
ui-ux-adapter-json   declared UI model JSON adapter
ui-ux-analyzer-cli   CLI, adapter selection, output
```

Dependency direction:

- contract: serde/serde_json/thiserror/glob only.
- model: serde/serde_json/thiserror/glob only (no contract, no adapter).
- analyzer: contract + model. It never depends on an adapter.
- adapter-json: model only. Adapters never depend on the analyzer or on each
  other.
- CLI: contract + model + analyzer + enabled adapter crates.

Adapter selection uses Cargo features. `adapter-json` is the default and the
only implemented adapter. No dynamic plugin ABI, registry or download
mechanism is introduced.

WinForms is removed from the standard build. Its implementation and tests
remain in git history at `04bf322` and can be restored from there. No empty
future-adapter crate is created. ADR 0004 is superseded.

Rust GUI adapters (Slint/egui/iced) are not implemented in this round: there is
no available target project with Rust GUI source, and framework syntax will not
be guessed. A future adapter must be its own crate, depend only on the model
crate, and be based on official syntax or real source.

## Consequences

- The engine builds and tests without any GUI framework or adapter.
- `cargo build --no-default-features` produces a CLI with no adapter; running
  it reports that no adapter handles the selected files instead of succeeding.
- WinForms users lose the built-in adapter in this line; the history SHA is the
  documented recovery point.
- Adding an adapter is additive and does not change the engine.
