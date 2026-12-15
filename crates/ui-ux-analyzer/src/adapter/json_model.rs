//! Adapter for declared UI model JSON files.

use std::path::Path;

use crate::adapter::{ExtractIssue, Extraction};
use crate::model::{Provenance, UiModel};
use crate::safefs;

/// Parses a `*.ui.json` file. A parse failure is reported as an extraction
/// issue (UX-RS-012), while a structurally invalid model is a hard error.
pub fn extract(root: &Path, relative: &Path) -> Result<Extraction, crate::AnalyzerError> {
    let text = safefs::read_text(root, relative, safefs::DEFAULT_MAX_BYTES)
        .map_err(crate::AnalyzerError::Fs)?;
    let mut model: UiModel = match UiModel::parse_str(&text) {
        Ok(model) => model,
        Err(error) => {
            return Ok(Extraction {
                files: 0,
                screens: Vec::new(),
                issues: vec![ExtractIssue {
                    file: relative.display().to_string(),
                    line: Some(error.line() as u32),
                    column: Some(error.column() as u32),
                    message: format!("UI model JSON parse error: {error}"),
                }],
            });
        }
    };
    model.normalize().map_err(crate::AnalyzerError::Model)?;
    let file = relative.to_string_lossy().replace('\\', "/");
    for screen in &mut model.screens {
        // The real input path always wins: a model-declared source_file must
        // not be able to select a contract exception.
        screen.source_file = Some(file.clone());
        for component in &mut screen.components {
            if let Some(location) = &mut component.source_location {
                location.file = file.clone();
            }
            if component.provenance == Provenance::Unknown {
                component.provenance = Provenance::DeclaredModel;
            }
        }
    }
    Ok(Extraction {
        files: 0,
        screens: model.screens,
        issues: Vec::new(),
    })
}
