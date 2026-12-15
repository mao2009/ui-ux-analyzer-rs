# ui-ux-analyzer-rs

Deterministic UI/UX contract analyzer for AI agents and humans.

It checks a project's UI sources and declared UI models against an owner-defined
UI/UX contract: terminology, design tokens, colours, spacing/typography,
accessible names, contrast, component/action rules, destructive-action safety,
keyboard rules, cross-screen consistency and unresolved analysis.

It does **not** judge aesthetics or UX subjectively, and it does not use an LLM
to interpret UI text.

## Non-goals

- Subjective beauty/usability scoring, screenshots, OCR, GUI automation
- Automatic UI fixes
- Complete dynamic-UI analysis or runtime accessibility guarantees
- Dependency on another Analyzer, MCP server or management server

## Requirements

- Rust 1.89 or newer (MSRV; see `rust-version` in `Cargo.toml`)
- Linux first; the analyzer is a portable CLI (no GUI dependency)

## Build and test

```sh
cargo build --workspace
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

## Quick start

```sh
cargo run -p ui-ux-analyzer-cli -- init
cargo run -p ui-ux-analyzer-cli -- validate-contract
cargo run -p ui-ux-analyzer-cli -- check
cargo run -p ui-ux-analyzer-cli -- check --strict
cargo run -p ui-ux-analyzer-cli -- check --format json
cargo run -p ui-ux-analyzer-cli -- check --format sarif
cargo run -p ui-ux-analyzer-cli -- extract
```

The binary is named `ui-ux-analyzer`.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success, no diagnostics |
| 1 | Violations (or unresolved diagnostics outside strict mode) |
| 2 | Configuration error, unreadable/invalid input, or unresolved analysis in strict mode |

Structured output (JSON/SARIF) is written to stdout only; logs and summaries go
to stderr.

## Contract-as-SSOT

`ui-ux.contract.json` is the single source of truth. The loader rejects unknown
fields, unsupported schema versions, invalid globs, duplicate IDs and dangling
references. A contract entry that is not implemented is never silently treated
as checked: every accepted contract field is either enforced by a rule or
explicitly documented as not enforced.

Schemas: `schemas/ui-ux.contract.schema.json`, `schemas/ui-model.schema.json`.

## Rules

| ID | Rule |
| --- | --- |
| UX-RS-001 | Terminology and action wording |
| UX-RS-002 | Design token reference |
| UX-RS-003 | Colour palette |
| UX-RS-004 | Spacing and typography |
| UX-RS-005 | Accessible name |
| UX-RS-006 | Contrast ratio |
| UX-RS-007 | Component rules |
| UX-RS-008 | Action rules |
| UX-RS-009 | Destructive action safety |
| UX-RS-010 | Keyboard navigation |
| UX-RS-011 | Cross-screen consistency |
| UX-RS-012 | Unresolved analysis |
| UX-RS-013 | Contract weakening |

Only implemented rules are published. Details: `docs/rules.md`.

## Architecture

```text
crates/ui-ux-contract       contract model, strict loader, validation
crates/ui-ux-model          common UI model, adapter API, safe file access
crates/ui-ux-analyzer       rule engine, diagnostics, baseline, weakening
crates/ui-ux-adapter-json   declared UI model JSON adapter
crates/ui-ux-analyzer-cli   CLI, adapter selection, Human/JSON/SARIF output
```

The inspection engine is framework independent and never depends on an
adapter. Adapters are separate crates selected with Cargo features;
`adapter-json` is the default and currently the only implemented adapter.
Rust GUI adapters (Slint/egui/iced) can be added later without touching the
engine; none is implemented yet. WinForms was removed from the standard build in
R1.1 (the implementation remains in git history). See `docs/adr/`.

## Samples

- `examples/sample-business-ui` - list/edit/view screens, clean, violating and
  unresolved declared UI models

## Documentation

- `docs/contract-reference.md` - contract fields
- `docs/ui-model.md` - UI intermediate representation and provenance
- `docs/cli.md` - commands, exit codes, output
- `docs/rules.md` - rule guarantees
- `docs/limitations.md` - what is guaranteed and what is not
- `docs/trust-boundary.md` - contract weakening and checker trust
- `docs/adr/` - architecture decisions

## License

MIT. See `LICENSE`.
