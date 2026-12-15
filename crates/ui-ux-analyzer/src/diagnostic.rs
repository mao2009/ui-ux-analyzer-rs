//! Diagnostic model, rule registry and deterministic ordering.

use serde::{Deserialize, Serialize};
use ui_ux_contract::Severity;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Precision {
    /// Directly observed in the input.
    Exact,
    /// Deterministically derived from observed values.
    Derived,
    /// Based on an explicit naming/mapping convention.
    Heuristic,
    /// The analyzer could not determine the answer.
    Unresolved,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub rule_id: String,
    pub severity: Severity,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actual: Option<String>,
    pub precision: Precision,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
}

impl Diagnostic {
    pub fn new(
        rule_id: &str,
        severity: Severity,
        message: impl Into<String>,
        precision: Precision,
    ) -> Self {
        let remediation = rule(rule_id).map(|info| info.remediation.to_string());
        Self {
            rule_id: rule_id.to_string(),
            severity,
            message: message.into(),
            screen_id: None,
            component_id: None,
            source_file: None,
            line: None,
            column: None,
            contract_ref: None,
            expected: None,
            actual: None,
            precision,
            remediation,
        }
    }

    pub fn screen(mut self, screen_id: &str) -> Self {
        self.screen_id = Some(screen_id.to_string());
        self
    }

    pub fn component(mut self, component_id: &str) -> Self {
        self.component_id = Some(component_id.to_string());
        self
    }

    pub fn location(mut self, file: Option<&str>, line: Option<u32>, column: Option<u32>) -> Self {
        self.source_file = file.map(str::to_string);
        self.line = line;
        self.column = column;
        self
    }

    pub fn contract_ref(mut self, reference: &str) -> Self {
        self.contract_ref = Some(reference.to_string());
        self
    }

    pub fn expect(mut self, expected: &str) -> Self {
        self.expected = Some(expected.to_string());
        self
    }

    pub fn actual(mut self, actual: &str) -> Self {
        self.actual = Some(actual.to_string());
        self
    }

    /// Stable identity used for baselines.
    pub fn fingerprint(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}",
            self.rule_id,
            self.source_file.as_deref().unwrap_or(""),
            self.screen_id.as_deref().unwrap_or(""),
            self.component_id.as_deref().unwrap_or(""),
            self.message,
        )
    }

    pub fn sort_key(&self) -> (String, String, u32, u32, String, String, String) {
        (
            self.rule_id.clone(),
            self.source_file.clone().unwrap_or_default(),
            self.line.unwrap_or(0),
            self.column.unwrap_or(0),
            self.screen_id.clone().unwrap_or_default(),
            self.component_id.clone().unwrap_or_default(),
            self.message.clone(),
        )
    }
}

pub fn sort_diagnostics(diagnostics: &mut [Diagnostic]) {
    diagnostics.sort_by_key(Diagnostic::sort_key);
}

pub struct RuleInfo {
    pub id: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub remediation: &'static str,
    pub default_severity: Severity,
    pub guarantee: &'static str,
}

pub const RULES: &[RuleInfo] = &[
    RuleInfo {
        id: "UX-RS-001",
        title: "Terminology and action wording",
        summary: "Denied terms, expected action labels and inconsistent labels for the same action.",
        remediation: "Use the wording declared in the contract's terminology section.",
        default_severity: Severity::Error,
        guarantee: "Exact or contains matching on declared strings only. No semantic similarity is inferred.",
    },
    RuleInfo {
        id: "UX-RS-002",
        title: "Design token reference",
        summary: "A component references an undefined or ambiguous design token, or a raw value when the contract forbids raw values.",
        remediation: "Reference an existing token as <kind>:<id>, or add the token to the contract.",
        default_severity: Severity::Error,
        guarantee: "Token references that resolve unambiguously are checked. Token-to-property semantics are not inferred.",
    },
    RuleInfo {
        id: "UX-RS-003",
        title: "Colour palette",
        summary: "A resolved raw colour is outside the allowed palette.",
        remediation: "Use an allowed colour or a semantic colour token.",
        default_severity: Severity::Error,
        guarantee: "Only opaque #RRGGBB values are compared. Named or translucent colours are unresolved.",
    },
    RuleInfo {
        id: "UX-RS-004",
        title: "Spacing and typography",
        summary: "Spacing, font size or font family is outside the contract's allowed values.",
        remediation: "Use the allowed spacing, font size and font family values.",
        default_severity: Severity::Error,
        guarantee: "Only attributes that are present and statically resolved are checked.",
    },
    RuleInfo {
        id: "UX-RS-005",
        title: "Accessible name",
        summary: "A role that requires an accessible name or description does not declare one.",
        remediation: "Declare an accessible name/description for the component.",
        default_severity: Severity::Error,
        guarantee: "Only declared accessible names are checked; visible text is not assumed to be an accessible name.",
    },
    RuleInfo {
        id: "UX-RS-006",
        title: "Contrast ratio",
        summary: "Foreground and background are both known and the WCAG contrast ratio is below the contract minimum.",
        remediation: "Increase the contrast between foreground and background.",
        default_severity: Severity::Error,
        guarantee: "Computes the WCAG 2.x relative luminance ratio for opaque #RRGGBB pairs only. Full WCAG conformance is not claimed.",
    },
    RuleInfo {
        id: "UX-RS-007",
        title: "Component rules",
        summary: "A denied component is used, or a required component is missing.",
        remediation: "Follow the component rules for the screen type or replace the component.",
        default_severity: Severity::Error,
        guarantee: "Checks declared component types, not rendered widget behaviour.",
    },
    RuleInfo {
        id: "UX-RS-008",
        title: "Action rules",
        summary: "A required action is missing, a forbidden action is present, or the declared action order is violated.",
        remediation: "Add or remove the action, or fix its order.",
        default_severity: Severity::Error,
        guarantee: "Action order is only checked when every ordered action has a tab index; otherwise it is unresolved.",
    },
    RuleInfo {
        id: "UX-RS-009",
        title: "Destructive action safety",
        summary: "A destructive action has no declared confirmation.",
        remediation: "Declare a confirmation for the destructive action.",
        default_severity: Severity::Error,
        guarantee: "Event-handler behaviour is never assumed. Source-adapter evidence is reported as unresolved unless declared.",
    },
    RuleInfo {
        id: "UX-RS-010",
        title: "Keyboard navigation",
        summary: "Duplicate tab index or shortcut, or a required shortcut is missing.",
        remediation: "Make tab order and shortcuts unique and provide required shortcuts.",
        default_severity: Severity::Error,
        guarantee: "Tab indices do not prove the runtime focus order.",
    },
    RuleInfo {
        id: "UX-RS-011",
        title: "Cross-screen consistency",
        summary: "Screens of the same type disagree on actions, labels or component usage.",
        remediation: "Align screens of the same type with the contract and with each other.",
        default_severity: Severity::Error,
        guarantee: "Compares screens that declare the same screen_type. Does not infer screen types.",
    },
    RuleInfo {
        id: "UX-RS-012",
        title: "Unresolved analysis",
        summary: "The analyzer could not determine an attribute, or a source construct is unsupported.",
        remediation: "Resolve the construct, declare the attribute explicitly, or mark it in the contract.",
        default_severity: Severity::Warning,
        guarantee: "Reported explicitly. strict mode fails closed instead of treating it as clean.",
    },
    RuleInfo {
        id: "UX-RS-013",
        title: "Contract weakening",
        summary: "The candidate contract removes or relaxes a constraint present in the trusted contract.",
        remediation: "Restore the trusted constraint or record the weakening as an explicit owner decision.",
        default_severity: Severity::Error,
        guarantee: "Detects typed weakenings of known fields. Unknown fields are rejected by the loader.",
    },
];

pub fn rule(id: &str) -> Option<&'static RuleInfo> {
    RULES.iter().find(|info| info.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_ids_are_unique() {
        let mut ids: Vec<_> = RULES.iter().map(|info| info.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), RULES.len());
    }

    #[test]
    fn sorting_is_deterministic() {
        let a = Diagnostic::new("UX-RS-002", Severity::Error, "b", Precision::Exact);
        let b = Diagnostic::new("UX-RS-001", Severity::Error, "a", Precision::Exact);
        let mut items = vec![a, b];
        sort_diagnostics(&mut items);
        assert_eq!(items[0].rule_id, "UX-RS-001");
    }
}
