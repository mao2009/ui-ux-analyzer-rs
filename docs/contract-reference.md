# Contract reference

`ui-ux.contract.json` (schema: `schemas/ui-ux.contract.schema.json`).

The loader rejects unknown fields and unsupported `schema_version` values.

## Top level

| Field | Required | Meaning |
| --- | --- | --- |
| `schema_version` | yes | Must be `1`. |
| `include` | yes | Globs of inspected files, relative to the root. At least one. |
| `exclude` | no | Globs skipped during collection. |
| `frameworks` | yes | Enabled adapters: `ui-model-json`, `winforms`. |
| `tokens` | no | `color`/`spacing`/`font` token maps plus `forbid_raw_values`. |
| `palette` | no | `allowed_colors` (`#RRGGBB`) and `semantic` name -> colour token. |
| `typography` | no | `allowed_sizes`, `denied_families`. |
| `spacing` | no | `allowed` values. |
| `components` | no | `deny` types and `require` entries (optional screen types). |
| `terminology` | no | `deny_terms`, `actions`, `require_consistent_labels`. |
| `screen_types` | no | Map of screen type -> required/forbidden actions and components, `read_only`, `action_order`. |
| `screen_type_map` | no | Glob -> screen type, used by source adapters. |
| `accessibility` | no | `roles_requiring_name`, `roles_requiring_description`, `min_contrast_ratio`. |
| `destructive` | no | `actions`, `require_confirmation`. |
| `keyboard` | no | `unique_tab_index`, `deny_duplicate_shortcuts`, `required_shortcuts`. |
| `severity` | no | Per-rule override (`error`/`warning`/`info`). Keys must be known rule IDs. |
| `exceptions` | no | `rule`, `glob`, `reason`. Never applies to UX-RS-012. |
| `protected_paths` | no | Paths that must not be removed (used by weakening detection). |
| `baseline` | no | Relative path to a baseline file. |

## Validation rules

- `schema_version` must be 1.
- `include` and `frameworks` must not be empty.
- All globs must parse; path globs must be relative and must not contain `..`.
- Denied-term IDs and action IDs must be unique.
- `screen_types.*.required_actions`, `forbidden_actions`, `action_order` must
  reference declared `terminology.actions`.
- An action cannot be both required and forbidden for one screen type.
- `read_only` requires explicit `forbidden_actions` (no implicit policy).
- `palette.semantic` values must resolve to colour tokens.
- `palette.allowed_colors` must be `#RRGGBB`.
- `min_contrast_ratio` must be within 1..=21.
- `severity` keys and `exceptions[].rule` must be known rule IDs.
- `baseline` must be a non-empty relative path.

## Baseline format

```json
{
  "schema_version": 1,
  "entries": [
    {
      "rule_id": "UX-RS-001",
      "screen_id": "CustomerList",
      "component_id": "btnSearch",
      "source_file": "src/CustomerList.Designer.cs",
      "message": "optional exact message",
      "reason": "known legacy wording"
    }
  ]
}
```

Omitted fields match any value (wildcard). An entry is consumed by at most one
diagnostic; unmatched entries are reported as stale. A baseline can suppress
diagnostics, but it cannot produce a clean result for suppressed unresolved
analysis (non-strict exits 1, strict exits 2).
