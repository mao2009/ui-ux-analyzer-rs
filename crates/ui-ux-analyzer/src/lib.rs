//! Framework-independent UI/UX inspection engine.

pub mod adapter;
pub mod baseline;
pub mod diagnostic;
pub mod model;
pub mod rules;
pub mod safefs;
pub mod weaken;

use std::path::Path;

use ui_ux_contract::{Contract, Framework};

use crate::adapter::Extraction;
use crate::diagnostic::Diagnostic;
use crate::model::UiModel;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, thiserror::Error)]
pub enum AnalyzerError {
    #[error(transparent)]
    Fs(#[from] safefs::FsError),
    #[error("UI model is invalid: {0}")]
    Model(#[from] model::ModelError),
}

#[derive(Debug, Default)]
pub struct CheckResult {
    pub diagnostics: Vec<Diagnostic>,
    pub files: usize,
    pub screens: usize,
    pub components: usize,
}

impl CheckResult {
    pub fn has_unresolved(&self) -> bool {
        has_unresolved(&self.diagnostics)
    }
}

pub fn has_unresolved(diagnostics: &[Diagnostic]) -> bool {
    diagnostics
        .iter()
        .any(|diagnostic| diagnostic.precision == diagnostic::Precision::Unresolved)
}

/// Extracts the common UI model from every file selected by the contract.
pub fn extract(root: &Path, contract: &Contract) -> Result<Extraction, AnalyzerError> {
    let files = safefs::collect_files(root, &contract.include, &contract.exclude)?;
    let mut extraction = Extraction::default();
    if files.is_empty() {
        extraction.issues.push(adapter::ExtractIssue {
            file: ".".into(),
            line: None,
            column: None,
            message: "no files matched the contract include globs".into(),
        });
    }
    for file in files {
        let name = file.to_string_lossy().replace('\\', "/");
        extraction.files += 1;
        if name.ends_with(".ui.json") {
            if !contract.frameworks.contains(&Framework::UiModelJson) {
                extraction.issues.push(adapter::ExtractIssue {
                    file: name,
                    line: None,
                    column: None,
                    message: "ui-model-json adapter is not enabled in the contract".into(),
                });
                continue;
            }
            extraction.merge(adapter::json_model::extract(root, &file)?);
        } else if name.ends_with(".Designer.cs") {
            if !contract.frameworks.contains(&Framework::Winforms) {
                extraction.issues.push(adapter::ExtractIssue {
                    file: name,
                    line: None,
                    column: None,
                    message: "winforms adapter is not enabled in the contract".into(),
                });
                continue;
            }
            extraction.merge(adapter::winforms::extract(root, &file, contract)?);
        } else {
            extraction.issues.push(adapter::ExtractIssue {
                file: name,
                line: None,
                column: None,
                message: "no adapter handles this file".into(),
            });
        }
    }
    Ok(extraction)
}

/// Runs extraction and all rules.
pub fn check(root: &Path, contract: &Contract) -> Result<CheckResult, AnalyzerError> {
    let extraction = extract(root, contract)?;
    let diagnostics = rules::evaluate(contract, &extraction.screens, &extraction.issues);
    Ok(CheckResult {
        diagnostics,
        files: extraction.files,
        screens: extraction.screens.len(),
        components: extraction
            .screens
            .iter()
            .map(|screen| screen.components.len())
            .sum(),
    })
}

/// Wraps extracted screens as a UI model for `extract --format json`.
pub fn model_from_screens(screens: Vec<model::Screen>) -> UiModel {
    UiModel {
        schema_version: model::UI_MODEL_SCHEMA_VERSION,
        screens,
    }
}
