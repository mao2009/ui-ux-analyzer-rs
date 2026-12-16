# CLI

Binary: `ui-ux-analyzer` (`cargo run -p ui-ux-analyzer-cli -- ...`).

## Commands

| Command | Purpose |
| --- | --- |
| `init [--contract PATH] [--force]` | Write a starter contract. Refuses to overwrite without `--force`. |
| `validate-contract [--contract PATH]` | Load and validate a contract (strict loader). |
| `check [--contract PATH] [--root DIR] [--format human\|json\|sarif] [--strict]` | Analyze sources/models. |
| `explain RULE_ID` | Rule summary, guarantee and remediation. |
| `rules [--format human\|json]` | List implemented rules (SARIF is rejected). |
| `extract [--contract PATH] [--root DIR] [--format json]` | Emit the common UI model from sources (only JSON is supported). |
| `diff-contract --trusted PATH --candidate PATH [--format human\|json\|sarif]` | Detect contract weakening (UX-RS-013). |

`--root` defaults to the current directory. `--contract` defaults to
`ui-ux.contract.json` in the current directory.

Adapter selection is a build-time Cargo feature. The default build enables
`adapter-json`. `cargo build -p ui-ux-analyzer-cli --no-default-features`
produces a CLI with no adapter; it reports that no adapter handles the selected
files instead of silently succeeding. A contract that names a framework whose
adapter is not compiled in is also reported.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success, no diagnostics |
| 1 | Violations; `diff-contract` findings; `extract` with unresolved issues |
| 2 | Contract/input error, unsafe/unreadable file, or strict unresolved analysis |

`check --strict` returns 2 when any UX-RS-012 unresolved diagnostic exists,
including one suppressed by a baseline. A baseline that suppresses an
unresolved diagnostic still yields exit 1 in non-strict mode. If the contract
matches no files, `check` reports UX-RS-012 instead of returning 0.

Exit code 2 has two distinct shapes:

- Configuration, input, adapter and filesystem errors are written to stderr
  only, emit no JSON, and can never be reported as `outcome: "no-target"`.
- Strict unresolved analysis exits 2 after the normal output has already been
  rendered, so a JSON outcome may have been printed. With no selected files
  and `--strict`, that outcome is `no-target`: the UX-RS-012 diagnostic is
  still what makes strict fail.

## stdout / stderr

- stdout: Human diagnostics, JSON, SARIF, extracted UI model, rule lists.
- stderr: summaries, progress, warnings about stale baseline entries and
  unresolved extraction issues.

JSON and SARIF stdout never contain log lines.

## JSON output

```json
{
  "tool": "ui-ux-analyzer",
  "version": "0.1.0",
  "outcome": "pass",
  "summary": {
    "files": 2, "targets": 2, "handled": 2, "unhandled": 0,
    "screens": 5, "components": 21, "diagnostics": 0,
    "errors": 0, "warnings": 0, "infos": 0, "unresolved": 0
  },
  "scope": {
    "declared": {
      "frameworks": ["ui-model-json"],
      "include": ["**/*.ui.json"],
      "exclude": ["target/**"]
    },
    "available_adapters": ["ui-model-json"],
    "observed": {
      "adapters": ["ui-model-json"],
      "declared_model_files": 2,
      "source_files": 0
    },
    "model_scope": "declared"
  },
  "diagnostics": []
}
```

`outcome` is the machine-readable result of `check`. Precedence, highest first:

| Outcome | Meaning |
| --- | --- |
| `no-target` | The contract selected zero files (`summary.targets == 0`). |
| `unsupported-adapter` | Files were selected but none was handled (`targets > 0`, `handled == 0`). |
| `pass` | No diagnostics and no baseline-suppressed unresolved analysis. |
| `unresolved` | At least one unresolved diagnostic remains, or one was suppressed by a baseline. |
| `violations` | Diagnostics remain and none is unresolved. |

An empty stdout is never `no-target`; `no-target` only appears as an explicit
`outcome` value in a JSON document. Configuration, IO, adapter and filesystem
errors exit 2 on stderr without JSON, so they cannot be mistaken for
`no-target`. Strict unresolved analysis is different: it exits 2 after the
normal output, so `check --strict --format json` may print `no-target` before
returning 2 when the contract selected no files.

`summary.files` is kept for backward compatibility and counts files handled by
an adapter (same as `summary.handled`). `summary.targets` counts files selected
by the contract include/exclude globs; `summary.unhandled` is
`targets - handled` (no adapter for the file, or its adapter is not enabled by
the contract).

`scope` describes declared versus observed input:

- `declared`: the contract's frameworks, include globs and exclude globs.
- `available_adapters`: adapters compiled into this build.
- `observed`: adapters that handled at least one file, plus how many handled
  files came from declared-model adapters and from source-code adapters.
- `model_scope`: `none` (nothing handled), `declared` (only declared models),
  `source` (only source code) or `mixed` (both).

Each diagnostic contains `rule_id`, `severity`, `message`, optional `screen_id`,
`component_id`, `source_file`, `line`, `column`, `contract_ref`, `expected`,
`actual`, `remediation`, and `precision` (`exact`, `derived`, `heuristic`,
`unresolved`). Absent values are omitted, never fabricated.

## SARIF

SARIF 2.1.0 with one run, rule descriptors for every implemented rule and
results that mirror the JSON diagnostics (same rule IDs and messages). A SARIF
region is emitted only when a line is known; no line/column is fabricated.
