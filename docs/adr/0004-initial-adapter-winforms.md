# ADR 0004: Initial source adapter - WinForms Designer

- Status: superseded by ADR 0008 (R1.1). The WinForms adapter is no longer part of the standard build; the code is preserved in git history at `04bf322`.
- Date: 2026-06

## Context

Candidate frameworks were C# WinForms, Rust egui/iced, Slint and HTML/CSS.
The MVP needs at least one real-source adapter that works on Linux without a
GUI runtime.

## Decision

Implement the WinForms Designer reader first.

Reasons:

- Designer files declare controls and properties statically.
- Text, Name, TabIndex, AccessibleName, colours, fonts, padding and event wiring
  are readable without a C# compiler or Windows GUI.
- Business applications benefit most from the check.
- A line/statement scanner can be small and dependency-free.

HTML and Rust GUI adapters are deferred. The reader only handles
`InitializeComponent()`, ignores comments and string false positives, and marks
dynamic values unresolved.

## Consequences

- Real-source verification is possible on Linux.
- Runtime behaviour and event-handler bodies remain unanalyzed (unresolved).
- The adapter is a scanner, not a C# compiler; see `docs/limitations.md`.
