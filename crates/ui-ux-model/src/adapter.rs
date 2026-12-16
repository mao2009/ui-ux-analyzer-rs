//! Common adapter API.
//!
//! Adapters convert framework-specific input into the common UI model. They
//! must not implement contract rules; the analyzer owns those.

use std::path::Path;

use crate::model::{ModelError, Screen};
use crate::safefs::FsError;

#[derive(Debug, thiserror::Error)]
pub enum AdapterError {
    #[error(transparent)]
    Fs(#[from] FsError),
    #[error("invalid UI model: {0}")]
    Model(#[from] ModelError),
}

/// The kind of input an adapter consumes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum InputScope {
    /// A declared UI model (for example JSON), not source code.
    DeclaredModel,
    /// Source code that the adapter parses into the common UI model.
    #[default]
    SourceCode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractIssue {
    pub file: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub message: String,
}

#[derive(Debug, Default)]
pub struct Extraction {
    pub screens: Vec<Screen>,
    pub issues: Vec<ExtractIssue>,
    /// Number of input files handled by the adapter driver.
    pub files: usize,
}

impl Extraction {
    pub fn merge(&mut self, other: Extraction) {
        self.screens.extend(other.screens);
        self.issues.extend(other.issues);
        self.files += other.files;
    }

    pub fn issue(&mut self, file: impl Into<String>, message: impl Into<String>) {
        self.issues.push(ExtractIssue {
            file: file.into(),
            line: None,
            column: None,
            message: message.into(),
        });
    }
}

/// A source adapter.
///
/// `framework` must match the contract's framework name (for example
/// `ui-model-json`). `extract` receives a path relative to `root`, which has
/// already been selected by the contract's include/exclude globs.
pub trait Adapter {
    fn framework(&self) -> &'static str;
    fn matches(&self, path: &Path) -> bool;

    /// What this adapter consumes. Defaults to source code.
    fn scope(&self) -> InputScope {
        InputScope::SourceCode
    }

    fn extract(&self, root: &Path, path: &Path) -> Result<Extraction, AdapterError>;
}
