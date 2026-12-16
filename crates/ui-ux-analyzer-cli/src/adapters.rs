//! Adapter selection. Adapter implementations live in their own crates and
//! are enabled with Cargo features; this module only registers them.

use std::collections::BTreeSet;
use std::path::Path;

use ui_ux_contract::Contract;
use ui_ux_model::adapter::{Adapter, AdapterError, Extraction, InputScope};
use ui_ux_model::safefs;

pub fn enabled() -> Vec<Box<dyn Adapter>> {
    #[cfg(feature = "adapter-json")]
    {
        vec![Box::new(ui_ux_adapter_json::JsonModelAdapter)]
    }
    #[cfg(not(feature = "adapter-json"))]
    {
        Vec::new()
    }
}

/// Which kind of input the handled files came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelScope {
    None,
    Declared,
    Source,
    Mixed,
}

impl ModelScope {
    pub fn as_str(self) -> &'static str {
        match self {
            ModelScope::None => "none",
            ModelScope::Declared => "declared",
            ModelScope::Source => "source",
            ModelScope::Mixed => "mixed",
        }
    }
}

/// Machine-readable accounting of what the contract selected and what handled it.
#[derive(Debug, Default)]
pub struct ScopeReport {
    /// Files selected by the contract include/exclude globs.
    pub targets: usize,
    /// Selected files that no enabled adapter handled.
    pub unhandled: usize,
    /// Adapter framework names compiled into this build, sorted.
    pub available_adapters: Vec<String>,
    /// Adapter framework names that handled at least one file, sorted.
    pub observed_adapters: Vec<String>,
    /// Handled files consumed by declared-model adapters.
    pub declared_model_files: usize,
    /// Handled files consumed by source-code adapters.
    pub source_files: usize,
}

impl ScopeReport {
    pub fn model_scope(&self) -> ModelScope {
        match (self.declared_model_files, self.source_files) {
            (0, 0) => ModelScope::None,
            (_, 0) => ModelScope::Declared,
            (0, _) => ModelScope::Source,
            _ => ModelScope::Mixed,
        }
    }
}

/// One extraction run: the UI model plus the scope accounting.
#[derive(Debug, Default)]
pub struct Analysis {
    pub extraction: Extraction,
    pub scope: ScopeReport,
}

/// Extracts every file selected by the contract using enabled adapters.
pub fn extract_all(root: &Path, contract: &Contract) -> Result<Analysis, AdapterError> {
    let files = safefs::collect_files(root, &contract.include, &contract.exclude)?;
    let adapters = enabled();
    let enabled_by_contract: Vec<&str> = contract
        .frameworks
        .iter()
        .map(|framework| framework.adapter_name())
        .collect();
    let mut analysis = Analysis::default();
    analysis.scope.targets = files.len();
    analysis.scope.available_adapters = {
        let mut names: Vec<String> = adapters
            .iter()
            .map(|adapter| adapter.framework().to_string())
            .collect();
        names.sort();
        names.dedup();
        names
    };
    if files.is_empty() {
        analysis
            .extraction
            .issue(".", "no files matched the contract include globs");
    }
    let mut observed = BTreeSet::new();
    for file in files {
        let name = file.to_string_lossy().replace('\\', "/");
        match adapters.iter().find(|adapter| adapter.matches(&file)) {
            Some(adapter) => {
                if !enabled_by_contract.contains(&adapter.framework()) {
                    analysis.extraction.issue(
                        &name,
                        format!(
                            "adapter {} is not enabled in the contract",
                            adapter.framework()
                        ),
                    );
                    analysis.scope.unhandled += 1;
                    continue;
                }
                let mut part = adapter.extract(root, &file)?;
                part.files = 1;
                analysis.extraction.merge(part);
                observed.insert(adapter.framework());
                match adapter.scope() {
                    InputScope::DeclaredModel => analysis.scope.declared_model_files += 1,
                    InputScope::SourceCode => analysis.scope.source_files += 1,
                }
            }
            None => {
                analysis.extraction.issue(
                    &name,
                    "no adapter handles this file (is its adapter feature enabled?)",
                );
                analysis.scope.unhandled += 1;
            }
        }
    }
    analysis.scope.observed_adapters = observed
        .into_iter()
        .map(std::string::ToString::to_string)
        .collect();
    Ok(analysis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adapter_framework_names_match_the_contract() {
        #[cfg(feature = "adapter-json")]
        {
            use ui_ux_contract::Framework;
            assert_eq!(
                ui_ux_adapter_json::JsonModelAdapter.framework(),
                Framework::UiModelJson.adapter_name()
            );
        }
    }

    #[test]
    fn model_scope_distinguishes_declared_and_source_files() {
        let mut scope = ScopeReport::default();
        assert_eq!(scope.model_scope(), ModelScope::None);
        scope.declared_model_files = 1;
        assert_eq!(scope.model_scope(), ModelScope::Declared);
        scope.source_files = 1;
        assert_eq!(scope.model_scope(), ModelScope::Mixed);
        scope.declared_model_files = 0;
        assert_eq!(scope.model_scope(), ModelScope::Source);
    }
}
