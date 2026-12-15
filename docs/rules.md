# Rules

Only implemented rules are listed. `ui-ux-analyzer rules` and the SARIF rule
descriptors are generated from the same registry.

| ID | Title | Guarantee |
| --- | --- | --- |
| UX-RS-001 | Terminology and action wording | Exact/contains matching on declared strings. A required action label must be present unless `icon_only_allowed`. No semantic similarity is inferred. |
| UX-RS-002 | Design token reference | Token references must resolve unambiguously. Token-to-property semantics are not inferred. |
| UX-RS-003 | Colour palette | Token references are resolved first; only opaque `#RRGGBB` values are compared. Named/translucent colours are unresolved. |
| UX-RS-004 | Spacing and typography | Only present, statically resolved values are checked. |
| UX-RS-005 | Accessible name | Only declared accessible names/descriptions are checked. Visible text is not assumed to be an accessible name. |
| UX-RS-006 | Contrast ratio | WCAG 2.x relative-luminance ratio for resolved, opaque `#RRGGBB` pairs. Full WCAG conformance is not claimed. |
| UX-RS-007 | Component rules | Declared component types, not rendered widget behaviour. |
| UX-RS-008 | Action rules | Required/forbidden actions, plus declared order when every ordered action has a tab index. Otherwise unresolved. |
| UX-RS-009 | Destructive action safety | Event-handler behaviour is never assumed. Source-adapter confirmation evidence is unresolved unless declared. |
| UX-RS-010 | Keyboard navigation | Duplicate tab index/shortcut and required shortcuts. Tab index does not prove runtime focus order. |
| UX-RS-011 | Cross-screen consistency | Compares screens that declare the same `screen_type`; screen types are never inferred. |
| UX-RS-012 | Unresolved analysis | Always reported explicitly, including undefined `screen_type`, unmapped/contradictory screen mapping, unknown tokens, parse issues and adapter gaps. strict mode fails closed (exit 2). |
| UX-RS-013 | Contract weakening | Typed comparison of known contract fields. Does not protect against a replaced checker. |

## Severity

Default severity comes from the contract (`severity` map) or the rule default:
UX-RS-012 defaults to `warning`, everything else to `error`.

## Exceptions and baselines

- Contract `exceptions` can suppress a rule for matching paths, except
  UX-RS-012 (unresolved analysis is never hidden by an exception).
- A baseline can suppress diagnostics, but strict mode still fails when a
  suppressed diagnostic was unresolved.

## Determinism

Diagnostics are sorted by `(rule_id, source_file, line, column, screen_id,
component_id, message)` and deduplicated by the same identity. Re-running the
same input produces byte-identical JSON.
