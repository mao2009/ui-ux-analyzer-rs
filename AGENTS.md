# AGENTS.md

Repository-specific instructions for coding agents working on ui-ux-analyzer-rs.

## Source of truth

- `ui-ux.contract.json` is the UI/UX contract. Do not weaken it to make a check
  pass. Fix the UI or record an explicit owner decision.
- `docs/adr/` records design decisions. Update an ADR instead of silently
  changing a documented guarantee.
- `schemas/` must stay consistent with the Rust model and loader. Update both in
  the same change, and keep the schema tests passing.

## Required checks

Run before proposing a change:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p ui-ux-analyzer-cli -- validate-contract
cargo run -p ui-ux-analyzer-cli -- check --strict
```

MSRV is 1.89 (`rust-version` in `Cargo.toml`). Do not add a dependency that
requires a newer Rust without an owner decision.

## Module boundaries (Rust First)

- `ui-ux-analyzer` must never depend on an adapter crate.
- `ui-ux-adapter-*` crates depend on `ui-ux-model` only (never on the engine or
  on each other).
- Framework-specific parsing belongs in a `ui-ux-adapter-*` crate that depends
  only on `ui-ux-model`, never in the engine or CLI. The CLI only selects
  adapters.
- Adapter selection uses Cargo features (`adapter-json` is the default).
- Do not create empty future-adapter crates.
- WinForms is not part of the standard build (R1.1). Do not reintroduce it
  without an owner decision; the code is in git history at `04bf322`.

## Implementation rules

- Deterministic output: sort diagnostics and never depend on HashMap order.
- Never fabricate an attribute that the source does not contain. Record
  unresolved analysis instead.
- Never treat "cannot analyze" as clean. strict mode fails closed with exit 2.
- Keep the engine framework independent; framework specifics belong in a
  `ui-ux-adapter-*` crate that depends only on `ui-ux-model`.
- Input sources are read-only. Use `safefs` for reads (path traversal, symlink,
  file type and size checks).
- Minimal dependencies. Do not add an abstraction for a single use.
- Do not copy code from other Analyzer repositories; reuse conventions only.

## Git and reviews

- Work on a branch, not `main`. One Issue / one branch / one PR by default.
- Never force-push or rewrite another session's work.
- Independent review is required before merge. Reviewers are read-only.
- Do not merge a PR without owner approval or an explicit delegation.
