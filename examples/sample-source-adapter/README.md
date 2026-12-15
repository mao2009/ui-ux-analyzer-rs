# sample-source-adapter (WinForms Designer)

Real C# Designer sources parsed statically on Linux; no Windows GUI or C#
compiler is needed.

- `clean/CustomerList.Designer.cs` - clean list screen (root contract, strict).
- `violations/ViolationForm.Designer.cs` - missing accessible name, duplicate
  tab index, forbidden TextBox, missing required component/actions, wrong label,
  denied form title, unresolved dynamic text and destructive confirmation.
- `unresolved/UnresolvedForm.Designer.cs` - localized resources and a dynamic
  title that cannot be resolved statically.

Run:

```sh
# all source samples (expect exit 1; strict expects exit 2)
cargo run -p ui-ux-analyzer-cli -- check \
  --contract examples/sample-source-adapter/ui-ux.contract.json
cargo run -p ui-ux-analyzer-cli -- check --strict \
  --contract examples/sample-source-adapter/ui-ux.contract.json

# extract the common UI model from the sources
cargo run -p ui-ux-analyzer-cli -- extract \
  --contract examples/sample-source-adapter/ui-ux.contract.json
```

The adapter reads only `InitializeComponent()`. Comments and string literals
are handled, dynamic expressions become UX-RS-012 unresolved diagnostics, and
event-handler bodies are never assumed.
