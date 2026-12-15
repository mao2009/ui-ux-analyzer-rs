# sample-business-ui

Declared UI models (no GUI framework needed).

- `clean.ui.json` - list x2, edit and view screens that satisfy the root
  contract (strict passes).
- `violations.ui.json` - terminology, token, palette, spacing/font, accessible
  name, contrast, component, action, destructive, keyboard and cross-screen
  violations.

Run:

```sh
# clean (root contract)
cargo run -p ui-ux-analyzer-cli -- check --strict

# violations (expect exit 1)
cargo run -p ui-ux-analyzer-cli -- check \
  --contract examples/sample-business-ui/ui-ux.contract.json

# same diagnostics as JSON / SARIF
cargo run -p ui-ux-analyzer-cli -- check \
  --contract examples/sample-business-ui/ui-ux.contract.json --format json
```
