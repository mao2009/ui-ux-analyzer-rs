//! Framework-independent UI intermediate representation (UI model).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

pub const UI_MODEL_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("unsupported UI model schema_version {0}")]
    UnsupportedSchemaVersion(u32),
    #[error("screen {screen:?} has duplicate component id {component:?}")]
    DuplicateComponent { screen: String, component: String },
    #[error("screen {screen:?} component {component:?} declares parent {parent:?} but is nested under {nested:?}")]
    ConflictingParent {
        screen: String,
        component: String,
        parent: String,
        nested: String,
    },
    #[error("screen {screen:?} component {component:?} references unknown parent {parent:?}")]
    UnknownParent {
        screen: String,
        component: String,
        parent: String,
    },
    #[error("screen {screen:?} has a parent cycle at component {component:?}")]
    ParentCycle { screen: String, component: String },
    #[error("screen id {0:?} is duplicated")]
    DuplicateScreen(String),
    #[error("screen {0:?} has an empty screen_id")]
    EmptyScreenId(String),
    #[error("component id must not be empty in screen {0:?}")]
    EmptyComponentId(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiModel {
    pub schema_version: u32,
    pub screens: Vec<Screen>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Screen {
    pub screen_id: String,
    pub screen_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_file: Option<String>,
    #[serde(default)]
    pub components: Vec<Component>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    pub component_id: String,
    pub component_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Component>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessible_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessible_description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub design_tokens: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foreground: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab_index: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destructive_action: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmation: Option<Confirmation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
    #[serde(default)]
    pub provenance: Provenance,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved: Vec<Unresolved>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Confirmation {
    pub declared: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceLocation {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unresolved {
    pub attribute: String,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Provenance {
    /// Read directly from source code.
    SourceCode,
    /// Declared in a UI model input file.
    DeclaredModel,
    /// Deterministically derived from other known information.
    Derived,
    /// Supplied by an external measurement.
    Measured,
    /// The origin is not known.
    #[default]
    Unknown,
}

impl UiModel {
    pub fn from_screens(screens: Vec<Screen>) -> Self {
        Self {
            schema_version: UI_MODEL_SCHEMA_VERSION,
            screens,
        }
    }

    pub fn parse_str(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// Flattens nested `children` into `screens[].components[]`, filling in
    /// `parent_id`, and rejects duplicate ids, dangling parents and cycles.
    pub fn normalize(&mut self) -> Result<(), ModelError> {
        if self.schema_version != UI_MODEL_SCHEMA_VERSION {
            return Err(ModelError::UnsupportedSchemaVersion(self.schema_version));
        }
        let mut screen_ids = BTreeSet::new();
        for screen in &mut self.screens {
            if screen.screen_id.is_empty() {
                return Err(ModelError::EmptyScreenId(screen.screen_id.clone()));
            }
            if !screen_ids.insert(screen.screen_id.clone()) {
                return Err(ModelError::DuplicateScreen(screen.screen_id.clone()));
            }
            let mut flat = Vec::new();
            for component in std::mem::take(&mut screen.components) {
                flatten(component, None, &screen.screen_id, &mut flat)?;
            }
            for component in &flat {
                if component.component_id.is_empty() {
                    return Err(ModelError::EmptyComponentId(screen.screen_id.clone()));
                }
            }
            let mut ids = BTreeSet::new();
            for component in &flat {
                if !ids.insert(component.component_id.clone()) {
                    return Err(ModelError::DuplicateComponent {
                        screen: screen.screen_id.clone(),
                        component: component.component_id.clone(),
                    });
                }
            }
            let by_id: BTreeMap<&str, &Component> = flat
                .iter()
                .map(|component| (component.component_id.as_str(), component))
                .collect();
            for component in &flat {
                if let Some(parent) = &component.parent_id {
                    if !by_id.contains_key(parent.as_str()) {
                        return Err(ModelError::UnknownParent {
                            screen: screen.screen_id.clone(),
                            component: component.component_id.clone(),
                            parent: parent.clone(),
                        });
                    }
                }
            }
            for component in &flat {
                let mut seen = BTreeSet::new();
                let mut cursor = Some(component.component_id.as_str());
                while let Some(id) = cursor {
                    if !seen.insert(id) {
                        return Err(ModelError::ParentCycle {
                            screen: screen.screen_id.clone(),
                            component: component.component_id.clone(),
                        });
                    }
                    cursor = by_id.get(id).and_then(|item| item.parent_id.as_deref());
                }
            }
            screen.components = flat;
        }
        Ok(())
    }
}

fn flatten(
    mut component: Component,
    parent: Option<&str>,
    screen_id: &str,
    out: &mut Vec<Component>,
) -> Result<(), ModelError> {
    match (&component.parent_id, parent) {
        (Some(explicit), Some(nested)) if explicit != nested => {
            return Err(ModelError::ConflictingParent {
                screen: screen_id.to_string(),
                component: component.component_id.clone(),
                parent: explicit.clone(),
                nested: nested.to_string(),
            });
        }
        (None, Some(nested)) => component.parent_id = Some(nested.to_string()),
        _ => {}
    }
    let children = std::mem::take(&mut component.children);
    let id = component.component_id.clone();
    out.push(component);
    for child in children {
        flatten(child, Some(&id), screen_id, out)?;
    }
    Ok(())
}

impl Screen {
    pub fn component(&self, id: &str) -> Option<&Component> {
        self.components.iter().find(|item| item.component_id == id)
    }

    pub fn actions(&self) -> BTreeSet<&str> {
        self.components
            .iter()
            .filter_map(|component| component.action.as_deref())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> UiModel {
        let mut model = UiModel::parse_str(text).unwrap();
        model.normalize().unwrap();
        model
    }

    #[test]
    fn nested_children_are_flattened_with_parent_ids() {
        let model = parse(
            r#"{"schema_version":1,"screens":[{"screen_id":"s1","screen_type":"list","components":[
                {"component_id":"panel","component_type":"Panel","children":[
                    {"component_id":"btn","component_type":"Button"}]}]}]}"#,
        );
        let components = &model.screens[0].components;
        assert_eq!(components.len(), 2);
        assert_eq!(components[1].parent_id.as_deref(), Some("panel"));
    }

    #[test]
    fn duplicate_component_is_rejected() {
        let mut model = UiModel::parse_str(
            r#"{"schema_version":1,"screens":[{"screen_id":"s1","screen_type":"list","components":[
                {"component_id":"a","component_type":"Button"},{"component_id":"a","component_type":"Label"}]}]}"#,
        )
        .unwrap();
        assert!(matches!(
            model.normalize(),
            Err(ModelError::DuplicateComponent { .. })
        ));
    }

    #[test]
    fn unknown_parent_is_rejected() {
        let mut model = UiModel::parse_str(
            r#"{"schema_version":1,"screens":[{"screen_id":"s1","screen_type":"list","components":[
                {"component_id":"a","component_type":"Button","parent_id":"missing"}]}]}"#,
        )
        .unwrap();
        assert!(matches!(
            model.normalize(),
            Err(ModelError::UnknownParent { .. })
        ));
    }

    #[test]
    fn parent_cycle_is_rejected() {
        let mut model = UiModel::parse_str(
            r#"{"schema_version":1,"screens":[{"screen_id":"s1","screen_type":"list","components":[
                {"component_id":"a","component_type":"Panel","parent_id":"b"},
                {"component_id":"b","component_type":"Panel","parent_id":"a"}]}]}"#,
        )
        .unwrap();
        assert!(matches!(
            model.normalize(),
            Err(ModelError::ParentCycle { .. })
        ));
    }

    #[test]
    fn conflicting_explicit_parent_is_rejected() {
        let mut model = UiModel::parse_str(
            r#"{"schema_version":1,"screens":[{"screen_id":"s1","screen_type":"list","components":[
                {"component_id":"panel","component_type":"Panel","children":[
                    {"component_id":"btn","component_type":"Button","parent_id":"other"}]},
                {"component_id":"other","component_type":"Panel"}]}]}"#,
        )
        .unwrap();
        assert!(matches!(
            model.normalize(),
            Err(ModelError::ConflictingParent { .. })
        ));
    }

    #[test]
    fn unknown_field_is_rejected() {
        assert!(UiModel::parse_str(r#"{"schema_version":1,"screens":[],"extra":1}"#).is_err());
    }
}
