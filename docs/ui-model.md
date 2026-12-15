# UI model

The common UI intermediate representation (schema:
`schemas/ui-model.schema.json`). Framework adapters convert sources into this
model; the rule engine only sees this model.

```json
{
  "schema_version": 1,
  "screens": [
    {
      "screen_id": "CustomerList",
      "screen_type": "list",
      "source_file": "examples/sample-business-ui/clean.ui.json",
      "components": [
        {
          "component_id": "btnSearch",
          "component_type": "Button",
          "role": "button",
          "visible_text": "検索",
          "accessible_name": "検索",
          "action": "search",
          "tab_index": 2,
          "design_tokens": ["color:primary"],
          "provenance": "declared-model"
        }
      ]
    }
  ]
}
```

## Screen fields

| Field | Meaning |
| --- | --- |
| `screen_id` | Unique screen identifier. |
| `screen_type` | Contract screen type (never inferred from UI appearance). |
| `source_file` | Optional source path for diagnostics. |
| `components` | Flat component list, or nested via `children`. |

## Component fields

`component_id`, `component_type`, `parent_id`, `children`, `role`,
`visible_text`, `accessible_name`, `accessible_description`, `action`,
`design_tokens`, `foreground`, `background`, `spacing`, `font_size`,
`font_family`, `enabled`, `visible`, `tab_index`, `shortcut`,
`destructive_action`, `confirmation`, `source_location`, `provenance`,
`unresolved`.

`confirmation` is `{"declared": bool, "evidence": "..."}`.

`unresolved` entries are `{"attribute": "...", "reason": "..."}` and become
UX-RS-012 diagnostics.

## Normalization

`UiModel::normalize()`:

- flattens `children` into `components` and fills `parent_id`;
- rejects duplicate screen IDs and component IDs;
- rejects unknown parents and parent cycles;
- rejects unsupported `schema_version`.

Structural errors are hard errors (exit 2): the model cannot be analyzed
consistently.

## Provenance

| Value | Meaning |
| --- | --- |
| `source-code` | Read directly from source code. |
| `declared-model` | Declared in a UI model file. The JSON adapter applies this to every component, even when the input claims `source-code` or `measured`. |
| `derived` | Deterministically derived from known information. |
| `measured` | Supplied by an external measurement. |
| `unknown` | Origin unknown. |

`unknown` is never silently promoted by the rule engine. Rules that depend on
provenance (for example confirmation evidence for destructive actions) treat
`source-code` as unresolved unless the confirmation is explicitly declared.

## Evidence is not invented

A delete button does not imply that a confirmation dialog exists. A source
adapter must record `confirmation` as unresolved unless it can prove the
behaviour; only a declared model can provide confirmation evidence.

## Trust boundary of JSON input

A JSON file is a declaration, not an observation. The JSON adapter therefore:

- records `declared-model` provenance for every component;
- replaces any declared `source_file`/`source_location.file` with the real
  input path, so a model cannot select a contract exception;
- reports structural errors as hard errors and parse errors as UX-RS-012.
