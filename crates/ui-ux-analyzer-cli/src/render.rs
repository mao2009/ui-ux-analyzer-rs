//! Output renderers. Structured formats never mix logs into stdout.

use serde_json::json;
use ui_ux_analyzer::diagnostic::{self, Diagnostic};
use ui_ux_analyzer::{CheckResult, VERSION};
use ui_ux_contract::{Contract, Severity};

use crate::adapters::ScopeReport;

/// Machine-readable result of a `check` run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    NoTarget,
    UnsupportedAdapter,
    Pass,
    Unresolved,
    Violations,
}

impl Outcome {
    /// Classifies a completed run. Precedence:
    /// no-target > unsupported-adapter > pass > unresolved > violations.
    ///
    /// `pass` requires the run to be complete: every selected target handled
    /// (`handled == targets` and `unhandled == 0`), no diagnostics, and no
    /// baseline-suppressed unresolved diagnostic. A partially unhandled run
    /// falls through to the diagnostic-based outcomes; unhandled files already
    /// produce UX-RS-012 (unresolved).
    pub fn classify(
        targets: usize,
        handled: usize,
        unhandled: usize,
        diagnostics: &[Diagnostic],
        suppressed_unresolved: usize,
    ) -> Self {
        if targets == 0 {
            return Outcome::NoTarget;
        }
        if handled == 0 {
            return Outcome::UnsupportedAdapter;
        }
        if handled == targets
            && unhandled == 0
            && diagnostics.is_empty()
            && suppressed_unresolved == 0
        {
            return Outcome::Pass;
        }
        if suppressed_unresolved > 0 || ui_ux_analyzer::has_unresolved(diagnostics) {
            return Outcome::Unresolved;
        }
        Outcome::Violations
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::NoTarget => "no-target",
            Outcome::UnsupportedAdapter => "unsupported-adapter",
            Outcome::Pass => "pass",
            Outcome::Unresolved => "unresolved",
            Outcome::Violations => "violations",
        }
    }
}

fn severity_name(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
    }
}

pub fn human(diagnostics: &[Diagnostic]) {
    for diagnostic in diagnostics {
        match (&diagnostic.source_file, diagnostic.line) {
            (Some(file), Some(line)) => {
                print!("{file}:{line}:{}: ", diagnostic.column.unwrap_or(1))
            }
            (Some(file), None) => print!("{file}: "),
            _ => {}
        }
        println!(
            "{}[{}] {}",
            severity_name(diagnostic.severity),
            diagnostic.rule_id,
            diagnostic.message
        );
        if diagnostic.screen_id.is_some() || diagnostic.component_id.is_some() {
            println!(
                "  screen={} component={}",
                diagnostic.screen_id.as_deref().unwrap_or("-"),
                diagnostic.component_id.as_deref().unwrap_or("-")
            );
        }
        if diagnostic.expected.is_some() || diagnostic.actual.is_some() {
            println!(
                "  expected={} actual={}",
                diagnostic.expected.as_deref().unwrap_or("-"),
                diagnostic.actual.as_deref().unwrap_or("-")
            );
        }
        if let Some(remediation) = &diagnostic.remediation {
            println!("  remediation: {remediation}");
        }
    }
}

pub fn json(result: &CheckResult, outcome: Outcome, scope: &ScopeReport, contract: &Contract) {
    let errors = result
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == Severity::Error)
        .count();
    let warnings = result
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == Severity::Warning)
        .count();
    let infos = result
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == Severity::Info)
        .count();
    let unresolved = result
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.precision == diagnostic::Precision::Unresolved)
        .count();
    let declared_frameworks: Vec<&str> = contract
        .frameworks
        .iter()
        .map(|framework| framework.adapter_name())
        .collect();
    let output = json!({
        "tool": "ui-ux-analyzer",
        "version": VERSION,
        "outcome": outcome.as_str(),
        "summary": {
            "files": result.files,
            "targets": scope.targets,
            "handled": result.files,
            "unhandled": scope.unhandled,
            "screens": result.screens,
            "components": result.components,
            "diagnostics": result.diagnostics.len(),
            "errors": errors,
            "warnings": warnings,
            "infos": infos,
            "unresolved": unresolved,
        },
        "scope": {
            "declared": {
                "frameworks": declared_frameworks,
                "include": contract.include,
                "exclude": contract.exclude,
            },
            "available_adapters": scope.available_adapters,
            "observed": {
                "adapters": scope.observed_adapters,
                "declared_model_files": scope.declared_model_files,
                "source_files": scope.source_files,
            },
            "model_scope": scope.model_scope().as_str(),
        },
        "diagnostics": result.diagnostics,
    });
    println!("{}", serde_json::to_string_pretty(&output).unwrap());
}

pub fn sarif(diagnostics: &[Diagnostic]) {
    let rules: Vec<_> = diagnostic::RULES
        .iter()
        .map(|rule| {
            json!({
                "id": rule.id,
                "name": rule.id,
                "shortDescription": {"text": rule.title},
                "fullDescription": {"text": rule.summary},
                "help": {"text": rule.remediation},
                "defaultConfiguration": {
                    "level": sarif_level(rule.default_severity),
                },
            })
        })
        .collect();
    let results: Vec<_> = diagnostics
        .iter()
        .map(|diagnostic| {
            let mut result = json!({
                "ruleId": diagnostic.rule_id,
                "level": sarif_level(diagnostic.severity),
                "message": {"text": diagnostic.message},
                "properties": {
                    "precision": diagnostic.precision,
                    "screenId": diagnostic.screen_id,
                    "componentId": diagnostic.component_id,
                    "contractRef": diagnostic.contract_ref,
                    "expected": diagnostic.expected,
                    "actual": diagnostic.actual,
                },
            });
            if let Some(file) = &diagnostic.source_file {
                let mut physical = json!({
                    "artifactLocation": {"uri": file.replace('\\', "/")},
                });
                if let Some(line) = diagnostic.line {
                    physical["region"] = json!({
                        "startLine": line,
                        "startColumn": diagnostic.column.unwrap_or(1),
                    });
                }
                result["locations"] = json!([{"physicalLocation": physical}]);
            }
            result
        })
        .collect();
    let sarif = json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": {"driver": {
                "name": "ui-ux-analyzer",
                "version": VERSION,
                "informationUri": "https://github.com/mao2009/ui-ux-analyzer-rs",
                "rules": rules,
            }},
            "results": results,
        }],
    });
    println!("{}", serde_json::to_string_pretty(&sarif).unwrap());
}

fn sarif_level(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "note",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui_ux_analyzer::diagnostic::Precision;

    fn unresolved() -> Diagnostic {
        Diagnostic::new(
            "UX-RS-012",
            Severity::Warning,
            "cannot analyze",
            Precision::Unresolved,
        )
    }

    fn violation() -> Diagnostic {
        Diagnostic::new("UX-RS-001", Severity::Error, "bad", Precision::Exact)
    }

    #[test]
    fn no_target_has_the_highest_precedence() {
        assert_eq!(
            Outcome::classify(0, 0, 0, &[unresolved()], 0),
            Outcome::NoTarget
        );
        assert_eq!(
            Outcome::classify(0, 0, 0, &[violation()], 0),
            Outcome::NoTarget
        );
    }

    #[test]
    fn no_target_stays_no_target_when_a_baseline_suppressed_unresolved() {
        assert_eq!(Outcome::classify(0, 0, 0, &[], 1), Outcome::NoTarget);
    }

    #[test]
    fn unsupported_adapter_wins_over_unresolved() {
        assert_eq!(
            Outcome::classify(1, 0, 1, &[unresolved()], 0),
            Outcome::UnsupportedAdapter
        );
    }

    #[test]
    fn clean_run_passes() {
        assert_eq!(Outcome::classify(1, 1, 0, &[], 0), Outcome::Pass);
    }

    #[test]
    fn unresolved_beats_violations() {
        assert_eq!(
            Outcome::classify(1, 1, 0, &[violation(), unresolved()], 0),
            Outcome::Unresolved
        );
        assert_eq!(Outcome::classify(1, 1, 0, &[], 1), Outcome::Unresolved);
    }

    #[test]
    fn violations_are_the_fallback() {
        assert_eq!(
            Outcome::classify(1, 1, 0, &[violation()], 0),
            Outcome::Violations
        );
    }

    #[test]
    fn partially_unhandled_run_never_passes() {
        // One handled model file plus one file no adapter handles.
        assert_eq!(
            Outcome::classify(2, 1, 1, &[unresolved()], 0),
            Outcome::Unresolved
        );
        // Even a diagnostics-free incomplete run is not a pass.
        assert_ne!(Outcome::classify(2, 1, 1, &[], 0), Outcome::Pass);
    }

    #[test]
    fn inconsistent_scope_counts_never_pass() {
        assert_ne!(Outcome::classify(2, 2, 1, &[], 0), Outcome::Pass);
        assert_ne!(Outcome::classify(2, 1, 0, &[], 0), Outcome::Pass);
    }
}
