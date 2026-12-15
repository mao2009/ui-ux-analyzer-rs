//! Framework-independent UI/UX inspection engine.
//!
//! This crate never depends on a GUI adapter. Adapters produce the common UI
//! model and the CLI passes it here for contract rule evaluation.

pub mod baseline;
pub mod diagnostic;
pub mod rules;
pub mod weaken;

use ui_ux_contract::Contract;
use ui_ux_model::adapter::ExtractIssue;
use ui_ux_model::model::Screen;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Default)]
pub struct CheckResult {
    pub diagnostics: Vec<diagnostic::Diagnostic>,
    pub files: usize,
    pub screens: usize,
    pub components: usize,
}

impl CheckResult {
    pub fn has_unresolved(&self) -> bool {
        has_unresolved(&self.diagnostics)
    }
}

pub fn has_unresolved(diagnostics: &[diagnostic::Diagnostic]) -> bool {
    diagnostics
        .iter()
        .any(|diagnostic| diagnostic.precision == diagnostic::Precision::Unresolved)
}

/// Runs every contract rule over the common UI model.
pub fn check_model(
    contract: &Contract,
    screens: &[Screen],
    issues: &[ExtractIssue],
) -> Vec<diagnostic::Diagnostic> {
    rules::evaluate(contract, screens, issues)
}
