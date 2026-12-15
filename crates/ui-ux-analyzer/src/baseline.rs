//! Baseline handling.
//!
//! A baseline may hide known diagnostics, but it may never make unresolved
//! analysis pass in strict mode: suppressed unresolved diagnostics are counted
//! and strict returns exit code 2.

use serde::{Deserialize, Serialize};

use crate::diagnostic::{Diagnostic, Precision};

pub const BASELINE_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Baseline {
    pub schema_version: u32,
    #[serde(default)]
    pub entries: Vec<BaselineEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaselineEntry {
    pub rule_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl BaselineEntry {
    fn matches(&self, diagnostic: &Diagnostic) -> bool {
        fn wildcard(expected: &Option<String>, actual: &Option<String>) -> bool {
            expected
                .as_ref()
                .map(|value| actual.as_deref() == Some(value.as_str()))
                .unwrap_or(true)
        }
        self.rule_id == diagnostic.rule_id
            && wildcard(&self.screen_id, &diagnostic.screen_id)
            && wildcard(&self.component_id, &diagnostic.component_id)
            && wildcard(&self.source_file, &diagnostic.source_file)
            && wildcard(&self.message, &Some(diagnostic.message.clone()))
    }
}

#[derive(Debug, Default)]
pub struct BaselineOutcome {
    pub suppressed: usize,
    pub suppressed_unresolved: usize,
    pub stale_entries: usize,
}

pub fn apply(baseline: &Baseline, diagnostics: &mut Vec<Diagnostic>) -> BaselineOutcome {
    let mut outcome = BaselineOutcome::default();
    let mut matched = vec![false; baseline.entries.len()];
    let mut kept = Vec::new();
    for diagnostic in diagnostics.drain(..) {
        let hit = baseline
            .entries
            .iter()
            .enumerate()
            .find(|(index, entry)| !matched[*index] && entry.matches(&diagnostic));
        match hit {
            Some((index, _)) => {
                matched[index] = true;
                outcome.suppressed += 1;
                if diagnostic.precision == Precision::Unresolved {
                    outcome.suppressed_unresolved += 1;
                }
            }
            None => kept.push(diagnostic),
        }
    }
    outcome.stale_entries = matched.iter().filter(|hit| !**hit).count();
    *diagnostics = kept;
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Diagnostic;
    use ui_ux_contract::Severity;

    fn baseline(entries: Vec<BaselineEntry>) -> Baseline {
        Baseline {
            schema_version: BASELINE_SCHEMA_VERSION,
            entries,
        }
    }

    #[test]
    fn matching_entry_is_suppressed() {
        let mut diagnostics =
            vec![
                Diagnostic::new("UX-RS-001", Severity::Error, "bad", Precision::Exact)
                    .screen("s1")
                    .component("c1"),
            ];
        let outcome = apply(
            &baseline(vec![BaselineEntry {
                rule_id: "UX-RS-001".into(),
                screen_id: Some("s1".into()),
                component_id: Some("c1".into()),
                source_file: None,
                message: None,
                reason: Some("known".into()),
            }]),
            &mut diagnostics,
        );
        assert_eq!(outcome.suppressed, 1);
        assert!(diagnostics.is_empty());
    }

    #[test]
    fn suppressed_unresolved_is_counted_for_strict() {
        let mut diagnostics = vec![Diagnostic::new(
            "UX-RS-012",
            Severity::Warning,
            "unknown",
            Precision::Unresolved,
        )
        .screen("s1")];
        let outcome = apply(
            &baseline(vec![BaselineEntry {
                rule_id: "UX-RS-012".into(),
                screen_id: Some("s1".into()),
                component_id: None,
                source_file: None,
                message: None,
                reason: None,
            }]),
            &mut diagnostics,
        );
        assert_eq!(outcome.suppressed_unresolved, 1);
    }

    #[test]
    fn omitted_fields_match_any_value() {
        let mut diagnostics =
            vec![
                Diagnostic::new("UX-RS-001", Severity::Error, "bad", Precision::Exact)
                    .screen("s1")
                    .component("c1"),
            ];
        let outcome = apply(
            &baseline(vec![BaselineEntry {
                rule_id: "UX-RS-001".into(),
                screen_id: None,
                component_id: None,
                source_file: None,
                message: None,
                reason: None,
            }]),
            &mut diagnostics,
        );
        assert_eq!(outcome.suppressed, 1);
    }

    #[test]
    fn stale_entries_are_counted() {
        let mut diagnostics = Vec::new();
        let outcome = apply(
            &baseline(vec![BaselineEntry {
                rule_id: "UX-RS-001".into(),
                screen_id: None,
                component_id: None,
                source_file: None,
                message: None,
                reason: None,
            }]),
            &mut diagnostics,
        );
        assert_eq!(outcome.stale_entries, 1);
    }
}
