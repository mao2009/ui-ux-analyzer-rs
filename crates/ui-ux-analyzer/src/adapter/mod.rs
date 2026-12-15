//! Source adapters: convert framework-specific input into the common UI model.

pub mod json_model;
pub mod winforms;

use crate::model::Screen;

#[derive(Debug, Clone)]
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
    pub files: usize,
}

impl Extraction {
    pub fn merge(&mut self, other: Extraction) {
        self.screens.extend(other.screens);
        self.issues.extend(other.issues);
        self.files += other.files;
    }
}
