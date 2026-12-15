//! Schema/loader consistency for contracts and UI models.
//!
//! The schemas are validated with a deliberately small JSON Schema subset
//! checker (the keywords this project's schemas use). This keeps the check
//! dependency-free while still exercising the real example documents.

use std::path::PathBuf;

use serde_json::Value;
use ui_ux_analyzer::model::UiModel;
use ui_ux_contract::Contract;

fn workspace() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> Value {
    let text = std::fs::read_to_string(workspace().join(path)).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn schema() -> Value {
    read("schemas/ui-ux.contract.schema.json")
}

fn ui_schema() -> Value {
    read("schemas/ui-model.schema.json")
}

fn resolve<'a>(root: &'a Value, reference: &str) -> &'a Value {
    let path = reference.strip_prefix("#/").expect("local ref");
    let mut current = root;
    for part in path.split('/') {
        current = current.get(part).unwrap();
    }
    current
}

fn type_matches(instance: &Value, ty: &str) -> bool {
    match ty {
        "object" => instance.is_object(),
        "array" => instance.is_array(),
        "string" => instance.is_string(),
        "integer" => instance.as_i64().is_some() || instance.as_u64().is_some(),
        "number" => instance.is_number(),
        "boolean" => instance.is_boolean(),
        other => panic!("unsupported type {other}"),
    }
}

fn validate(schema: &Value, instance: &Value, root: &Value, path: &str) -> Result<(), String> {
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        return validate(resolve(root, reference), instance, root, path);
    }
    if let Some(expected) = schema.get("enum").and_then(Value::as_array) {
        if !expected.contains(instance) {
            return Err(format!("{path}: {instance} not in enum"));
        }
    }
    if let Some(ty) = schema.get("type").and_then(Value::as_str) {
        if !type_matches(instance, ty) {
            return Err(format!("{path}: expected type {ty}, got {instance}"));
        }
    }
    if let Some(min_length) = schema.get("minLength").and_then(Value::as_u64) {
        if let Some(text) = instance.as_str() {
            if (text.chars().count() as u64) < min_length {
                return Err(format!("{path}: shorter than {min_length}"));
            }
        }
    }
    if let Some(minimum) = schema.get("minimum").and_then(Value::as_f64) {
        if instance.as_f64().unwrap_or(f64::MIN) < minimum {
            return Err(format!("{path}: below minimum {minimum}"));
        }
    }
    if let Some(minimum) = schema.get("exclusiveMinimum").and_then(Value::as_f64) {
        if instance.as_f64().unwrap_or(f64::MIN) <= minimum {
            return Err(format!("{path}: not greater than {minimum}"));
        }
    }
    if let Some(maximum) = schema.get("maximum").and_then(Value::as_f64) {
        if instance.as_f64().unwrap_or(f64::MAX) > maximum {
            return Err(format!("{path}: above maximum {maximum}"));
        }
    }
    if let Some(pattern) = schema.get("pattern").and_then(Value::as_str) {
        let text = instance.as_str().unwrap_or("");
        // Only simple anchored patterns are used in this project's schemas.
        let matched = if pattern == "^#[0-9A-Fa-f]{6}$" {
            text.len() == 7
                && text.starts_with('#')
                && text[1..].chars().all(|c| c.is_ascii_hexdigit())
        } else if pattern == "^UX-RS-[0-9]{3}$" {
            text.len() == 9
                && text.starts_with("UX-RS-")
                && text[6..].chars().all(|c| c.is_ascii_digit())
        } else {
            panic!("unsupported pattern {pattern}");
        };
        if !matched {
            return Err(format!("{path}: {text:?} does not match {pattern}"));
        }
    }
    match instance {
        Value::Object(map) => {
            let props = schema.get("properties").and_then(Value::as_object);
            if let Some(required) = schema.get("required").and_then(Value::as_array) {
                for key in required {
                    let key = key.as_str().unwrap();
                    if !map.contains_key(key) {
                        return Err(format!("{path}: missing required property {key}"));
                    }
                }
            }
            if let Some(names_schema) = schema.get("propertyNames") {
                for key in map.keys() {
                    validate(
                        names_schema,
                        &Value::String(key.clone()),
                        root,
                        &format!("{path}.<propertyName>"),
                    )?;
                }
            }
            let additional = schema.get("additionalProperties");
            for (key, value) in map {
                if let Some(prop_schema) = props.and_then(|props| props.get(key)) {
                    validate(prop_schema, value, root, &format!("{path}.{key}"))?;
                } else {
                    match additional {
                        Some(Value::Bool(false)) => {
                            return Err(format!("{path}: unexpected property {key}"));
                        }
                        Some(extra_schema) if extra_schema.is_object() => {
                            validate(extra_schema, value, root, &format!("{path}.{key}"))?;
                        }
                        _ => {}
                    }
                }
            }
        }
        Value::Array(items) => {
            if let Some(min) = schema.get("minItems").and_then(Value::as_u64) {
                if (items.len() as u64) < min {
                    return Err(format!("{path}: fewer than {min} items"));
                }
            }
            if let Some(item_schema) = schema.get("items") {
                for (index, item) in items.iter().enumerate() {
                    validate(item_schema, item, root, &format!("{path}[{index}]"))?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn validate_contract(path: &str) {
    let schema = schema();
    let instance = read(path);
    validate(&schema, &instance, &schema, path).unwrap_or_else(|error| panic!("{path}: {error}"));
}

#[test]
fn all_contract_examples_match_the_schema() {
    for path in [
        "ui-ux.contract.json",
        "examples/sample-business-ui/ui-ux.contract.json",
        "examples/sample-source-adapter/ui-ux.contract.json",
    ] {
        validate_contract(path);
    }
}

#[test]
fn schema_and_loader_reject_the_same_unknown_field() {
    let mut instance = read("ui-ux.contract.json");
    instance["surprise"] = Value::Bool(true);
    let schema = schema();
    assert!(validate(&schema, &instance, &schema, "contract").is_err());
    assert!(Contract::parse_str(&instance.to_string()).is_err());
}

#[test]
fn schema_and_loader_reject_the_same_unsupported_version() {
    let mut instance = read("ui-ux.contract.json");
    instance["schema_version"] = Value::from(2);
    let schema = schema();
    assert!(validate(&schema, &instance, &schema, "contract").is_err());
    assert!(Contract::parse_str(&instance.to_string()).is_err());
}

#[test]
fn rule_lists_are_consistent() {
    let workspace = workspace();
    let readme = std::fs::read_to_string(workspace.join("README.md")).unwrap();
    let rules_doc = std::fs::read_to_string(workspace.join("docs/rules.md")).unwrap();
    let schema = schema();
    let schema_ids: Vec<&str> = schema["properties"]["exceptions"]["items"]["properties"]["rule"]
        ["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap())
        .collect();
    for rule in ui_ux_analyzer::diagnostic::RULES {
        assert!(readme.contains(rule.id), "README.md lacks {}", rule.id);
        assert!(
            rules_doc.contains(rule.id),
            "docs/rules.md lacks {}",
            rule.id
        );
        assert!(schema_ids.contains(&rule.id), "schema lacks {}", rule.id);
    }
    assert_eq!(schema_ids.len(), ui_ux_analyzer::diagnostic::RULES.len());
}

#[test]
fn ui_models_match_the_schema() {
    let schema = ui_schema();
    for path in [
        "examples/sample-business-ui/clean.ui.json",
        "examples/sample-business-ui/violations.ui.json",
    ] {
        let instance = read(path);
        validate(&schema, &instance, &schema, path)
            .unwrap_or_else(|error| panic!("{path}: {error}"));
        let mut model = UiModel::parse_str(&instance.to_string()).unwrap();
        model.normalize().unwrap();
    }
}

#[test]
fn ui_model_schema_rejects_unknown_fields() {
    let schema = ui_schema();
    let mut instance = read("examples/sample-business-ui/clean.ui.json");
    instance["screens"][0]["components"][0]["surprise"] = Value::Bool(true);
    assert!(validate(&schema, &instance, &schema, "model").is_err());
    assert!(UiModel::parse_str(&instance.to_string()).is_err());
}
