//! Adapter for declared UI model JSON files (`*.ui.json`).
//!
//! Everything in this input is a declaration. The adapter therefore records
//! `declared-model` provenance even when the input claims `source-code` or
//! `measured`: a JSON file cannot prove that the analyzer measured anything.
//! The real input path always wins over a declared `source_file`, so a model
//! cannot select a contract exception.

use std::path::Path;

use ui_ux_model::adapter::{Adapter, AdapterError, ExtractIssue, Extraction, InputScope};
use ui_ux_model::model::{Provenance, UiModel};
use ui_ux_model::safefs;

#[derive(Debug, Default, Clone, Copy)]
pub struct JsonModelAdapter;

impl Adapter for JsonModelAdapter {
    fn framework(&self) -> &'static str {
        "ui-model-json"
    }

    fn matches(&self, path: &Path) -> bool {
        path.to_string_lossy().ends_with(".ui.json")
    }

    fn scope(&self) -> InputScope {
        InputScope::DeclaredModel
    }

    fn extract(&self, root: &Path, path: &Path) -> Result<Extraction, AdapterError> {
        let text = safefs::read_text(root, path, safefs::DEFAULT_MAX_BYTES)?;
        convert(&text, &path.to_string_lossy().replace('\\', "/"))
    }
}

/// Converts UI model JSON text into an extraction result.
pub fn convert(text: &str, file: &str) -> Result<Extraction, AdapterError> {
    let mut model: UiModel = match UiModel::parse_str(text) {
        Ok(model) => model,
        Err(error) => {
            return Ok(Extraction {
                files: 0,
                screens: Vec::new(),
                issues: vec![ExtractIssue {
                    file: file.to_string(),
                    line: Some(error.line() as u32),
                    column: Some(error.column() as u32),
                    message: format!("UI model JSON parse error: {error}"),
                }],
            });
        }
    };
    model.normalize()?;
    if model.screens.is_empty() {
        return Ok(Extraction {
            files: 0,
            screens: Vec::new(),
            issues: vec![ExtractIssue {
                file: file.to_string(),
                line: None,
                column: None,
                message: "UI model declares no screens; nothing would be inspected".into(),
            }],
        });
    }
    for screen in &mut model.screens {
        screen.source_file = Some(file.to_string());
        for component in &mut screen.components {
            if let Some(location) = &mut component.source_location {
                location.file = file.to_string();
            }
            component.provenance = Provenance::DeclaredModel;
        }
    }
    Ok(Extraction {
        files: 0,
        screens: model.screens,
        issues: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: &str = r#"{"schema_version":1,"screens":[{"screen_id":"S","screen_type":"list","source_file":"legacy/old.ui.json","components":[
        {"component_id":"btn","component_type":"Button","provenance":"source-code","source_location":{"file":"legacy/old.ui.json","line":3,"column":1}}]}]}"#;

    #[test]
    fn json_adapter_declares_a_model_scope() {
        assert_eq!(JsonModelAdapter.scope(), InputScope::DeclaredModel);
    }

    #[test]
    fn declared_provenance_and_paths_are_not_trusted() {
        let extraction = convert(MODEL, "real/model.ui.json").unwrap();
        let screen = &extraction.screens[0];
        assert_eq!(screen.source_file.as_deref(), Some("real/model.ui.json"));
        let component = &screen.components[0];
        assert_eq!(component.provenance, Provenance::DeclaredModel);
        assert_eq!(
            component.source_location.as_ref().unwrap().file,
            "real/model.ui.json"
        );
        assert_eq!(component.source_location.as_ref().unwrap().line, 3);
    }

    #[test]
    fn parse_error_becomes_an_issue_not_a_panic() {
        let extraction = convert("{not json", "bad.ui.json").unwrap();
        assert!(extraction.screens.is_empty());
        assert_eq!(extraction.issues.len(), 1);
        assert!(extraction.issues[0].message.contains("parse error"));
    }

    #[test]
    fn empty_model_is_unresolved_but_an_empty_screen_is_valid() {
        let extraction = convert(r#"{"schema_version":1,"screens":[]}"#, "empty.ui.json").unwrap();
        assert!(extraction.screens.is_empty());
        assert_eq!(extraction.issues.len(), 1);
        assert!(extraction.issues[0].message.contains("no screens"));

        let extraction = convert(
            r#"{"schema_version":1,"screens":[{"screen_id":"S","screen_type":"list","components":[]}]}"#,
            "screen.ui.json",
        )
        .unwrap();
        assert_eq!(extraction.screens.len(), 1);
        assert!(extraction.issues.is_empty());
    }

    #[test]
    fn structural_error_is_hard() {
        let error = convert(
            r#"{"schema_version":1,"screens":[{"screen_id":"S","screen_type":"list","components":[
                {"component_id":"a","component_type":"Panel","parent_id":"missing"}]}]}"#,
            "bad.ui.json",
        )
        .unwrap_err();
        assert!(matches!(error, AdapterError::Model(_)));
    }
}
