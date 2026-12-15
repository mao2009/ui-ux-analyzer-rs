//! UI/UX contract model (Contract-as-SSOT).
//!
//! The contract is the single source of truth for every UI/UX rule this tool
//! checks. The loader is intentionally strict: unknown fields, unsupported
//! schema versions, invalid globs, duplicate ids and dangling references are
//! rejected instead of being silently ignored.

use std::collections::BTreeMap;

use glob::Pattern;
use serde::{Deserialize, Serialize};

pub const SUPPORTED_SCHEMA_VERSION: u32 = 1;

/// Rules that exist in this MVP. IDs are part of the public contract.
pub const KNOWN_RULE_IDS: &[&str] = &[
    "UX-RS-001",
    "UX-RS-002",
    "UX-RS-003",
    "UX-RS-004",
    "UX-RS-005",
    "UX-RS-006",
    "UX-RS-007",
    "UX-RS-008",
    "UX-RS-009",
    "UX-RS-010",
    "UX-RS-011",
    "UX-RS-012",
    "UX-RS-013",
];

#[derive(Debug, thiserror::Error)]
pub enum ContractError {
    #[error("contract JSON is invalid: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported schema_version {0}; this build supports {SUPPORTED_SCHEMA_VERSION}")]
    UnsupportedSchemaVersion(u32),
    #[error("invalid glob in {field}: {pattern:?} ({reason})")]
    InvalidGlob {
        field: String,
        pattern: String,
        reason: String,
    },
    #[error("duplicate id {id:?} in {kind}")]
    DuplicateId { kind: String, id: String },
    #[error("unknown reference {id:?} from {referenced_by}")]
    UnknownReference { id: String, referenced_by: String },
    #[error("invalid contract value at {path}: {message}")]
    InvalidValue { path: String, message: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Framework {
    Winforms,
    UiModelJson,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn rank(self) -> u8 {
        match self {
            Severity::Info => 1,
            Severity::Warning => 2,
            Severity::Error => 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub schema_version: u32,
    /// Globs of files that are inspected, relative to the contract root.
    pub include: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
    /// Adapters that are enabled. An empty list is rejected.
    pub frameworks: Vec<Framework>,
    #[serde(default)]
    pub tokens: Tokens,
    #[serde(default)]
    pub palette: Palette,
    #[serde(default)]
    pub typography: Typography,
    #[serde(default)]
    pub spacing: Spacing,
    #[serde(default)]
    pub components: ComponentRules,
    #[serde(default)]
    pub terminology: Terminology,
    #[serde(default)]
    pub screen_types: BTreeMap<String, ScreenTypeRules>,
    /// Maps source paths to screen types (used by source adapters).
    #[serde(default)]
    pub screen_type_map: Vec<ScreenTypeMapping>,
    #[serde(default)]
    pub accessibility: Accessibility,
    #[serde(default)]
    pub destructive: DestructiveRules,
    #[serde(default)]
    pub keyboard: KeyboardRules,
    /// Per-rule severity overrides. Keys must be known rule ids.
    #[serde(default)]
    pub severity: BTreeMap<String, Severity>,
    #[serde(default)]
    pub exceptions: Vec<Exception>,
    #[serde(default)]
    pub protected_paths: Vec<String>,
    /// Optional baseline file (relative to the contract root).
    #[serde(default)]
    pub baseline: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tokens {
    #[serde(default)]
    pub color: BTreeMap<String, TokenValue>,
    #[serde(default)]
    pub spacing: BTreeMap<String, TokenValue>,
    #[serde(default)]
    pub font: BTreeMap<String, TokenValue>,
    /// When true, raw values for colour/spacing/font are violations.
    #[serde(default)]
    pub forbid_raw_values: bool,
}

impl Tokens {
    pub fn kinds(&self) -> [(&'static str, &BTreeMap<String, TokenValue>); 3] {
        [
            ("color", &self.color),
            ("spacing", &self.spacing),
            ("font", &self.font),
        ]
    }

    /// Resolves `kind:id` or a bare id. Bare ids must be unambiguous.
    pub fn resolve(&self, reference: &str) -> Result<(&'static str, &TokenValue), String> {
        if let Some((kind, id)) = reference.split_once(':') {
            let map = match kind {
                "color" => &self.color,
                "spacing" => &self.spacing,
                "font" => &self.font,
                _ => return Err(format!("unknown token kind {kind:?}")),
            };
            return map
                .get(id)
                .map(|value| (kind_to_static(kind), value))
                .ok_or_else(|| format!("unknown token {reference:?}"));
        }
        let mut found = Vec::new();
        for (kind, map) in self.kinds() {
            if let Some(value) = map.get(reference) {
                found.push((kind, value));
            }
        }
        match found.len() {
            1 => Ok(found[0]),
            0 => Err(format!("unknown token {reference:?}")),
            _ => Err(format!("ambiguous token {reference:?}; use <kind>:<id>")),
        }
    }
}

fn kind_to_static(kind: &str) -> &'static str {
    match kind {
        "color" => "color",
        "spacing" => "spacing",
        _ => "font",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TokenValue {
    pub value: String,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    /// Allowed raw colours as `#RRGGBB`. Empty means "not checked".
    #[serde(default)]
    pub allowed_colors: Vec<String>,
    /// Semantic name -> colour token id.
    #[serde(default)]
    pub semantic: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Typography {
    #[serde(default)]
    pub allowed_sizes: Vec<f64>,
    #[serde(default)]
    pub denied_families: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spacing {
    #[serde(default)]
    pub allowed: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentRules {
    #[serde(default)]
    pub deny: Vec<String>,
    #[serde(default)]
    pub require: Vec<RequiredComponent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequiredComponent {
    pub component: String,
    #[serde(default)]
    pub screen_types: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terminology {
    #[serde(default)]
    pub deny_terms: Vec<DeniedTerm>,
    #[serde(default)]
    pub actions: Vec<ActionLabel>,
    /// When true, one action must use one label across all screens.
    #[serde(default)]
    pub require_consistent_labels: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeniedTerm {
    pub id: String,
    pub term: String,
    #[serde(default)]
    pub replacement: Option<String>,
    /// `exact` (default) or `contains`.
    #[serde(default)]
    pub match_mode: MatchMode,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MatchMode {
    #[default]
    Exact,
    Contains,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionLabel {
    pub action: String,
    pub label: String,
    #[serde(default)]
    pub screen_types: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenTypeRules {
    #[serde(default)]
    pub required_actions: Vec<String>,
    #[serde(default)]
    pub forbidden_actions: Vec<String>,
    #[serde(default)]
    pub required_components: Vec<String>,
    #[serde(default)]
    pub forbidden_components: Vec<String>,
    /// Declares the screen as read-only. `forbidden_actions` must be explicit.
    #[serde(default)]
    pub read_only: bool,
    #[serde(default)]
    pub action_order: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenTypeMapping {
    pub glob: String,
    pub screen_type: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Accessibility {
    #[serde(default)]
    pub roles_requiring_name: Vec<String>,
    #[serde(default)]
    pub roles_requiring_description: Vec<String>,
    #[serde(default)]
    pub min_contrast_ratio: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DestructiveRules {
    #[serde(default)]
    pub actions: Vec<String>,
    #[serde(default)]
    pub require_confirmation: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyboardRules {
    #[serde(default)]
    pub unique_tab_index: bool,
    #[serde(default)]
    pub deny_duplicate_shortcuts: bool,
    #[serde(default)]
    pub required_shortcuts: Vec<ShortcutRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShortcutRule {
    pub screen_type: String,
    pub key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exception {
    pub rule: String,
    pub glob: String,
    pub reason: String,
}

impl Contract {
    pub fn parse_str(text: &str) -> Result<Self, ContractError> {
        let contract: Contract = serde_json::from_str(text)?;
        contract.validate()?;
        Ok(contract)
    }

    pub fn validate(&self) -> Result<(), ContractError> {
        if self.schema_version != SUPPORTED_SCHEMA_VERSION {
            return Err(ContractError::UnsupportedSchemaVersion(self.schema_version));
        }
        if self.include.is_empty() {
            return Err(ContractError::InvalidValue {
                path: "include".into(),
                message: "at least one include glob is required".into(),
            });
        }
        if self.frameworks.is_empty() {
            return Err(ContractError::InvalidValue {
                path: "frameworks".into(),
                message: "at least one framework is required".into(),
            });
        }
        for (field, patterns) in [("include", &self.include), ("exclude", &self.exclude)] {
            for pattern in patterns {
                validate_path_glob(field, pattern)?;
            }
        }
        for exception in &self.exceptions {
            validate_path_glob("exceptions[].glob", &exception.glob)?;
            if !KNOWN_RULE_IDS.contains(&exception.rule.as_str()) {
                return Err(ContractError::UnknownReference {
                    id: exception.rule.clone(),
                    referenced_by: "exceptions[].rule".into(),
                });
            }
            if exception.reason.trim().is_empty() {
                return Err(ContractError::InvalidValue {
                    path: format!("exceptions[{}].reason", exception.rule),
                    message: "reason must not be empty".into(),
                });
            }
        }
        for path in &self.protected_paths {
            validate_path_glob("protected_paths", path)?;
        }
        for rule in self.severity.keys() {
            if !KNOWN_RULE_IDS.contains(&rule.as_str()) {
                return Err(ContractError::UnknownReference {
                    id: rule.clone(),
                    referenced_by: "severity".into(),
                });
            }
        }
        for color in &self.palette.allowed_colors {
            if parse_hex_color(color).is_none() {
                return Err(ContractError::InvalidValue {
                    path: "palette.allowed_colors".into(),
                    message: format!("{color:?} is not #RRGGBB"),
                });
            }
        }
        for (semantic, token) in &self.palette.semantic {
            let (kind, _) =
                self.tokens
                    .resolve(token)
                    .map_err(|message| ContractError::UnknownReference {
                        id: format!("{semantic} -> {token} ({message})"),
                        referenced_by: "palette.semantic".into(),
                    })?;
            if kind != "color" {
                return Err(ContractError::InvalidValue {
                    path: format!("palette.semantic.{semantic}"),
                    message: format!("{token:?} is not a color token"),
                });
            }
        }
        if let Some(ratio) = self.accessibility.min_contrast_ratio {
            if !(1.0..=21.0).contains(&ratio) {
                return Err(ContractError::InvalidValue {
                    path: "accessibility.min_contrast_ratio".into(),
                    message: "must be within 1.0..=21.0".into(),
                });
            }
        }
        for size in &self.typography.allowed_sizes {
            if !size.is_finite() || *size <= 0.0 {
                return Err(ContractError::InvalidValue {
                    path: "typography.allowed_sizes".into(),
                    message: format!("{size} is not a positive finite number"),
                });
            }
        }
        let mut term_ids = std::collections::BTreeSet::new();
        for term in &self.terminology.deny_terms {
            if !term_ids.insert(term.id.clone()) {
                return Err(ContractError::DuplicateId {
                    kind: "terminology.deny_terms".into(),
                    id: term.id.clone(),
                });
            }
            if term.term.is_empty() {
                return Err(ContractError::InvalidValue {
                    path: format!("terminology.deny_terms.{}", term.id),
                    message: "term must not be empty".into(),
                });
            }
        }
        let mut action_ids = std::collections::BTreeSet::new();
        for action in &self.terminology.actions {
            if !action_ids.insert(action.action.clone()) {
                return Err(ContractError::DuplicateId {
                    kind: "terminology.actions".into(),
                    id: action.action.clone(),
                });
            }
            for screen_type in &action.screen_types {
                self.require_screen_type(screen_type, "terminology.actions[].screen_types")?;
            }
        }
        for (screen_type, rules) in &self.screen_types {
            for action in rules
                .required_actions
                .iter()
                .chain(&rules.forbidden_actions)
                .chain(&rules.action_order)
            {
                if !action_ids.contains(action) {
                    return Err(ContractError::UnknownReference {
                        id: action.clone(),
                        referenced_by: format!("screen_types.{screen_type}"),
                    });
                }
            }
            for action in &rules.required_actions {
                if rules.forbidden_actions.contains(action) {
                    return Err(ContractError::InvalidValue {
                        path: format!("screen_types.{screen_type}"),
                        message: format!("action {action:?} is both required and forbidden"),
                    });
                }
            }
            if rules.read_only && rules.forbidden_actions.is_empty() {
                return Err(ContractError::InvalidValue {
                    path: format!("screen_types.{screen_type}"),
                    message: "read_only requires explicit forbidden_actions".into(),
                });
            }
            let mut seen = std::collections::BTreeSet::new();
            for action in &rules.action_order {
                if !seen.insert(action) {
                    return Err(ContractError::DuplicateId {
                        kind: format!("screen_types.{screen_type}.action_order"),
                        id: action.clone(),
                    });
                }
            }
        }
        for mapping in &self.screen_type_map {
            validate_path_glob("screen_type_map[].glob", &mapping.glob)?;
            self.require_screen_type(&mapping.screen_type, "screen_type_map[].screen_type")?;
        }
        for required in &self.components.require {
            for screen_type in &required.screen_types {
                self.require_screen_type(screen_type, "components.require[].screen_types")?;
            }
        }
        for shortcut in &self.keyboard.required_shortcuts {
            self.require_screen_type(&shortcut.screen_type, "keyboard.required_shortcuts")?;
            if shortcut.key.trim().is_empty() {
                return Err(ContractError::InvalidValue {
                    path: "keyboard.required_shortcuts[].key".into(),
                    message: "key must not be empty".into(),
                });
            }
        }
        if let Some(baseline) = &self.baseline {
            if baseline.is_empty() || std::path::Path::new(baseline).is_absolute() {
                return Err(ContractError::InvalidValue {
                    path: "baseline".into(),
                    message: "must be a non-empty relative path".into(),
                });
            }
        }
        Ok(())
    }

    pub fn require_screen_type(&self, id: &str, referenced_by: &str) -> Result<(), ContractError> {
        if self.screen_types.contains_key(id) {
            Ok(())
        } else {
            Err(ContractError::UnknownReference {
                id: id.to_string(),
                referenced_by: referenced_by.to_string(),
            })
        }
    }

    pub fn severity_for(&self, rule: &str) -> Severity {
        self.severity.get(rule).copied().unwrap_or(match rule {
            "UX-RS-012" => Severity::Warning,
            _ => Severity::Error,
        })
    }

    /// True when an exception covers `rule` for `path`.
    pub fn is_excepted(&self, rule: &str, path: &str) -> Option<&Exception> {
        self.exceptions.iter().find(|exception| {
            exception.rule == rule
                && Pattern::new(&exception.glob)
                    .map(|pattern| pattern.matches_path(std::path::Path::new(path)))
                    .unwrap_or(false)
        })
    }

    pub fn screen_type_for_path(&self, path: &str) -> Option<&str> {
        self.screen_type_map
            .iter()
            .find(|mapping| {
                Pattern::new(&mapping.glob)
                    .map(|pattern| pattern.matches_path(std::path::Path::new(path)))
                    .unwrap_or(false)
            })
            .map(|mapping| mapping.screen_type.as_str())
    }
}

/// Path globs must be relative and must not escape the analysis root.
fn validate_path_glob(field: &str, pattern: &str) -> Result<(), ContractError> {
    validate_glob(field, pattern)?;
    let escapes = pattern.starts_with('/')
        || pattern.starts_with('\\')
        || pattern.split(['/', '\\']).any(|part| part == "..");
    if escapes {
        return Err(ContractError::InvalidGlob {
            field: field.to_string(),
            pattern: pattern.to_string(),
            reason: "path globs must be relative and must not contain '..'".into(),
        });
    }
    Ok(())
}

fn validate_glob(field: &str, pattern: &str) -> Result<(), ContractError> {
    Pattern::new(pattern)
        .map(|_| ())
        .map_err(|error| ContractError::InvalidGlob {
            field: field.to_string(),
            pattern: pattern.to_string(),
            reason: error.to_string(),
        })
}

/// Parses `#RRGGBB` (opaque only). Returns `(r, g, b)`.
pub fn parse_hex_color(value: &str) -> Option<(u8, u8, u8)> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((r, g, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL: &str = r#"{
        "schema_version": 1,
        "include": ["**/*.ui.json"],
        "frameworks": ["ui-model-json"]
    }"#;

    #[test]
    fn minimal_contract_parses() {
        let contract = Contract::parse_str(MINIMAL).unwrap();
        assert_eq!(contract.schema_version, 1);
        assert!(contract.frameworks.contains(&Framework::UiModelJson));
    }

    #[test]
    fn unsupported_schema_version_is_rejected() {
        let text = MINIMAL.replace("\"schema_version\": 1", "\"schema_version\": 2");
        assert!(matches!(
            Contract::parse_str(&text),
            Err(ContractError::UnsupportedSchemaVersion(2))
        ));
    }

    #[test]
    fn unknown_field_is_rejected() {
        let text = MINIMAL.replace("}", ", \"surprise\": true }");
        assert!(matches!(
            Contract::parse_str(&text),
            Err(ContractError::Json(_))
        ));
    }

    #[test]
    fn missing_required_field_is_rejected() {
        let text = r#"{"schema_version":1,"frameworks":["ui-model-json"]}"#;
        assert!(matches!(
            Contract::parse_str(text),
            Err(ContractError::Json(_))
        ));
    }

    #[test]
    fn invalid_glob_is_rejected() {
        let text = MINIMAL.replace("**/*.ui.json", "[");
        assert!(matches!(
            Contract::parse_str(&text),
            Err(ContractError::InvalidGlob { .. })
        ));
    }

    #[test]
    fn duplicate_deny_term_id_is_rejected() {
        let text = MINIMAL.replace(
            "\"frameworks\"",
            "\"terminology\":{\"deny_terms\":[{\"id\":\"a\",\"term\":\"x\"},{\"id\":\"a\",\"term\":\"y\"}]},\"frameworks\"",
        );
        assert!(matches!(
            Contract::parse_str(&text),
            Err(ContractError::DuplicateId { .. })
        ));
    }

    #[test]
    fn dangling_token_reference_is_rejected() {
        let text = MINIMAL.replace(
            "\"frameworks\"",
            "\"palette\":{\"semantic\":{\"fg\":\"color:missing\"}},\"frameworks\"",
        );
        assert!(matches!(
            Contract::parse_str(&text),
            Err(ContractError::UnknownReference { .. })
        ));
    }

    #[test]
    fn dangling_screen_type_is_rejected() {
        let text = MINIMAL.replace(
            "\"frameworks\"",
            "\"screen_type_map\":[{\"glob\":\"**/*.cs\",\"screen_type\":\"nope\"}],\"frameworks\"",
        );
        assert!(matches!(
            Contract::parse_str(&text),
            Err(ContractError::UnknownReference { .. })
        ));
    }

    #[test]
    fn read_only_without_forbidden_actions_is_rejected() {
        let text = MINIMAL.replace(
            "\"frameworks\"",
            "\"terminology\":{\"actions\":[{\"action\":\"edit\",\"label\":\"Edit\"}]},\"screen_types\":{\"view\":{\"read_only\":true}},\"frameworks\"",
        );
        assert!(matches!(
            Contract::parse_str(&text),
            Err(ContractError::InvalidValue { .. })
        ));
    }

    #[test]
    fn token_resolution_is_deterministic() {
        let mut tokens = Tokens::default();
        tokens.color.insert(
            "primary".into(),
            TokenValue {
                value: "#000000".into(),
                description: None,
            },
        );
        assert_eq!(tokens.resolve("primary").unwrap().0, "color");
        assert_eq!(tokens.resolve("color:primary").unwrap().0, "color");
        assert!(tokens.resolve("missing").is_err());
    }

    #[test]
    fn hex_color_parsing() {
        assert_eq!(parse_hex_color("#0B5FFF"), Some((11, 95, 255)));
        assert_eq!(parse_hex_color("#FFF"), None);
        assert_eq!(parse_hex_color("red"), None);
    }
}
