//! Adapter selection. Adapter implementations live in their own crates and
//! are enabled with Cargo features; this module only registers them.

use std::path::Path;

use ui_ux_contract::Contract;
use ui_ux_model::adapter::{Adapter, AdapterError, Extraction};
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

/// Extracts every file selected by the contract using enabled adapters.
pub fn extract_all(root: &Path, contract: &Contract) -> Result<Extraction, AdapterError> {
    let files = safefs::collect_files(root, &contract.include, &contract.exclude)?;
    let adapters = enabled();
    let enabled: Vec<&str> = contract
        .frameworks
        .iter()
        .map(|framework| framework.adapter_name())
        .collect();
    let mut extraction = Extraction::default();
    if files.is_empty() {
        extraction.issue(".", "no files matched the contract include globs");
    }
    for file in files {
        let name = file.to_string_lossy().replace('\\', "/");
        match adapters.iter().find(|adapter| adapter.matches(&file)) {
            Some(adapter) => {
                if !enabled.contains(&adapter.framework()) {
                    extraction.issue(
                        &name,
                        format!(
                            "adapter {} is not enabled in the contract",
                            adapter.framework()
                        ),
                    );
                    continue;
                }
                let mut part = adapter.extract(root, &file)?;
                part.files = 1;
                extraction.merge(part);
            }
            None => extraction.issue(
                &name,
                "no adapter handles this file (is its adapter feature enabled?)",
            ),
        }
    }
    Ok(extraction)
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
}
