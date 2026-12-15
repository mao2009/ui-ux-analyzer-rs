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
  "summary": {
    "files": 2, "screens": 5, "components": 21, "diagnostics": 0,
    "errors": 0, "warnings": 0, "infos": 0, "unresolved": 0
  },
  "diagnostics": []
}
```

Each diagnostic contains `rule_id`, `severity`, `message`, optional `screen_id`,
`component_id`, `source_file`, `line`, `column`, `contract_ref`, `expected`,
`actual`, `remediation`, and `precision` (`exact`, `derived`, `heuristic`,
`unresolved`). Absent values are omitted, never fabricated.

## SARIF

SARIF 2.1.0 with one run, rule descriptors for every implemented rule and
results that mirror the JSON diagnostics (same rule IDs and messages). A SARIF
region is emitted only when a line is known; no line/column is fabricated.
