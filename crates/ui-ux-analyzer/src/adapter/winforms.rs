//! WinForms Designer (`*.Designer.cs`) adapter.
//!
//! This is deliberately a *static* reader of the designer file. It does not
//! run C#, does not resolve event-handler bodies and does not follow localized
//! resources. Anything it cannot determine is recorded as unresolved instead
//! of being guessed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ui_ux_contract::Contract;

use crate::adapter::{ExtractIssue, Extraction};
use crate::model::{Component, Provenance, Screen, SourceLocation, Unresolved};
use crate::safefs;

pub fn extract(
    root: &Path,
    relative: &Path,
    contract: &Contract,
) -> Result<Extraction, crate::AnalyzerError> {
    let text = safefs::read_text(root, relative, safefs::DEFAULT_MAX_BYTES)
        .map_err(crate::AnalyzerError::Fs)?;
    Ok(parse_designer(
        &text,
        &relative.to_string_lossy().replace('\\', "/"),
        contract,
    ))
}

#[derive(Debug, Clone)]
struct Statement {
    text: String,
    line: u32,
    column: u32,
}

pub fn parse_designer(text: &str, file: &str, contract: &Contract) -> Extraction {
    let stripped = strip_comments(text);
    let mut issues = Vec::new();
    let (body, body_offset) = match initialize_component_body(&stripped) {
        Some(body) => body,
        None => {
            return Extraction {
                files: 0,
                screens: Vec::new(),
                issues: vec![ExtractIssue {
                    file: file.to_string(),
                    line: None,
                    column: None,
                    message:
                        "InitializeComponent() was not found; this is not a supported designer file"
                            .into(),
                }],
            };
        }
    };
    let (base_line, base_column) = line_col_at(&stripped, body_offset);
    let statements = split_statements(body, base_line, base_column);

    // Form-level Name/Text are resolved before components so screen_id is stable.
    let mut form_name: Option<String> = None;
    let mut form_text: Option<String> = None;
    for statement in &statements {
        if let Some((id, prop, value)) = assignment(&statement.text) {
            if id.is_empty() {
                if prop == "Name" {
                    form_name = as_string(&value);
                } else if prop == "Text" {
                    form_text = as_string(&value);
                }
            }
        }
    }
    let stem = Path::new(file)
        .file_name()
        .map(|name| name.to_string_lossy().replace(".Designer.cs", ""))
        .unwrap_or_else(|| "form".to_string());
    let screen_id = form_name.clone().unwrap_or(stem);
    let screen_type = contract
        .screen_type_for_path(file)
        .unwrap_or("unknown")
        .to_string();
    if screen_type == "unknown" {
        issues.push(ExtractIssue {
            file: file.to_string(),
            line: None,
            column: None,
            message: "screen_type is unmapped; add a screen_type_map entry to the contract".into(),
        });
    }

    let mut components: BTreeMap<String, Component> = BTreeMap::new();
    let mut parents: BTreeMap<String, String> = BTreeMap::new();
    let mut referenced: BTreeSet<String> = BTreeSet::new();
    for statement in &statements {
        if let Some((id, _, _)) = assignment(&statement.text) {
            if !id.is_empty() {
                referenced.insert(id);
            }
        }
        if let Some((parent, child)) = controls_add(&statement.text) {
            referenced.insert(child);
            if let Some(parent) = parent {
                referenced.insert(parent);
            }
        }
        if let Some((parent, children)) = controls_add_range(&statement.text) {
            if let Some(parent) = parent {
                referenced.insert(parent);
            }
            referenced.extend(children);
        }
    }

    // Pass 1: creation statements.
    for statement in &statements {
        if let Some((id, ty)) = creation(&statement.text) {
            if !referenced.contains(&id) && !is_plausible_component_type(&ty) {
                continue;
            }
            let component = Component {
                component_id: id.clone(),
                component_type: ty.clone(),
                role: role_for(&ty).map(str::to_string),
                provenance: Provenance::SourceCode,
                source_location: Some(SourceLocation {
                    file: file.to_string(),
                    line: statement.line,
                    column: statement.column,
                }),
                ..Component::default()
            };
            components.insert(id, component);
        }
    }

    // Pass 2: property assignments, events and control parenting.
    for statement in &statements {
        let text = &statement.text;
        if let Some((parent, child)) = controls_add(text) {
            parents.insert(child, parent.unwrap_or_else(|| screen_id.clone()));
            continue;
        }
        if let Some((parent, children)) = controls_add_range(text) {
            for child in children {
                parents.insert(child, parent.clone().unwrap_or_else(|| screen_id.clone()));
            }
            continue;
        }
        if text.starts_with("resources.ApplyResources(") {
            if let Some(id) = first_this_reference(text) {
                if let Some(component) = components.get_mut(&id) {
                    push_unresolved(
                        component,
                        "localized_resources",
                        "ApplyResources is not resolved; attributes may come from resource files",
                    );
                }
            }
            continue;
        }
        let Some((id, prop, value)) = assignment(text) else {
            continue;
        };
        if id.is_empty() {
            continue;
        }
        let Some(component) = components.get_mut(&id) else {
            continue;
        };
        let parsed = parse_value(&value);
        match prop.as_str() {
            "Text" => match &parsed {
                Value::Str(value) => component.visible_text = Some(value.clone()),
                _ => push_unresolved(component, "visible_text", "Text is not a literal string"),
            },
            "AccessibleName" => match &parsed {
                Value::Str(value) => component.accessible_name = Some(value.clone()),
                _ => push_unresolved(
                    component,
                    "accessible_name",
                    "AccessibleName is not a literal string",
                ),
            },
            "AccessibleDescription" => match &parsed {
                Value::Str(value) => component.accessible_description = Some(value.clone()),
                _ => push_unresolved(
                    component,
                    "accessible_description",
                    "AccessibleDescription is not a literal string",
                ),
            },
            "TabIndex" => match &parsed {
                Value::Int(value) => component.tab_index = Some(*value),
                _ => push_unresolved(component, "tab_index", "TabIndex is not an integer literal"),
            },
            "Enabled" => match &parsed {
                Value::Bool(value) => component.enabled = Some(*value),
                _ => push_unresolved(component, "enabled", "Enabled is not a boolean literal"),
            },
            "Visible" => match &parsed {
                Value::Bool(value) => component.visible = Some(*value),
                _ => push_unresolved(component, "visible", "Visible is not a boolean literal"),
            },
            "ForeColor" => match &parsed {
                Value::Color(value) => component.foreground = Some(value.clone()),
                _ => push_unresolved(
                    component,
                    "foreground",
                    "ForeColor is not a statically known opaque colour",
                ),
            },
            "BackColor" => match &parsed {
                Value::Color(value) => component.background = Some(value.clone()),
                _ => push_unresolved(
                    component,
                    "background",
                    "BackColor is not a statically known opaque colour",
                ),
            },
            "Font" => match &parsed {
                Value::Font { family, size } => {
                    component.font_family = Some(family.clone());
                    component.font_size = Some(*size);
                }
                _ => {
                    push_unresolved(component, "font", "Font is not a literal font");
                }
            },
            "Padding" | "Margin" => match &parsed {
                Value::Padding(value) => component.spacing = Some(value.clone()),
                _ => push_unresolved(
                    component,
                    "spacing",
                    "Padding/Margin is not statically known",
                ),
            },
            "ShortcutKeys" => match &parsed {
                Value::Enum(value) => component.shortcut = Some(value.clone()),
                _ => push_unresolved(
                    component,
                    "shortcut",
                    "ShortcutKeys is not a simple key literal",
                ),
            },
            _ => {}
        }
    }

    // Infer actions from identifier words using the contract's action
    // vocabulary. A mismatch between the identifier and the declared label is
    // recorded as unresolved instead of being silently trusted.
    let mut ids: Vec<String> = components.keys().cloned().collect();
    ids.sort();
    for id in ids {
        let Some(component) = components.get(&id) else {
            continue;
        };
        let matches = matching_actions(component, contract);
        let action = match matches.as_slice() {
            [] => continue,
            [action] => action.clone(),
            many => {
                let component = components.get_mut(&id).unwrap();
                push_unresolved(
                    component,
                    "action",
                    &format!("ambiguous action from identifier: {many:?}"),
                );
                continue;
            }
        };
        let expected_label = contract
            .terminology
            .actions
            .iter()
            .find(|item| item.action == action)
            .map(|item| item.label.clone());
        let label_matches = match (&component.visible_text, &expected_label) {
            (Some(text), Some(label)) => text.trim() == label,
            _ => false,
        };
        let destructive = contract
            .destructive
            .actions
            .iter()
            .any(|item| item == &action);
        let component = components.get_mut(&id).unwrap();
        component.action = Some(action.clone());
        if !label_matches {
            push_unresolved(
                component,
                "action",
                "action inferred from the identifier; visible text does not match the contract label",
            );
        }
        if destructive {
            component.destructive_action = Some(true);
            push_unresolved(
                component,
                "confirmation",
                "destructive action inferred from the identifier; event-handler body is not analyzed",
            );
        }
    }

    for (child, parent) in parents {
        if let Some(component) = components.get_mut(&child) {
            component.parent_id = Some(parent);
        }
    }

    let form = Component {
        component_id: screen_id.clone(),
        component_type: "Form".into(),
        role: Some("form".into()),
        visible_text: form_text,
        provenance: Provenance::SourceCode,
        ..Component::default()
    };
    let mut ordered: Vec<Component> = components.into_values().collect();
    ordered.sort_by_key(|component| {
        (
            component.tab_index.unwrap_or(i64::MAX),
            component.component_id.clone(),
        )
    });
    ordered.insert(0, form);
    for component in &mut ordered {
        component.unresolved.sort_by(|a, b| {
            (a.attribute.clone(), a.reason.clone()).cmp(&(b.attribute.clone(), b.reason.clone()))
        });
        component
            .unresolved
            .dedup_by(|a, b| a.attribute == b.attribute && a.reason == b.reason);
    }

    Extraction {
        files: 0,
        screens: vec![Screen {
            screen_id,
            screen_type,
            source_file: Some(file.to_string()),
            components: ordered,
        }],
        issues,
    }
}

fn push_unresolved(component: &mut Component, attribute: &str, reason: &str) {
    component.unresolved.push(Unresolved {
        attribute: attribute.to_string(),
        reason: reason.to_string(),
    });
}

fn role_for(component_type: &str) -> Option<&'static str> {
    Some(match component_type {
        "Button" => "button",
        "Label" => "label",
        "TextBox" | "MaskedTextBox" | "RichTextBox" => "textbox",
        "CheckBox" => "checkbox",
        "RadioButton" => "radio",
        "ComboBox" => "combobox",
        "ListBox" => "listbox",
        "DataGridView" => "grid",
        "TreeView" => "tree",
        "TabControl" => "tablist",
        "MenuStrip" | "ToolStrip" => "menubar",
        "ToolStripMenuItem" | "MenuItem" => "menuitem",
        "Panel" | "GroupBox" | "TabPage" => "group",
        "PictureBox" => "image",
        "ProgressBar" => "progressbar",
        "Form" => "form",
        _ => return None,
    })
}

fn camel_words(id: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut previous_lower = false;
    for c in id.chars() {
        if !(c.is_alphanumeric() || c == '_') {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
            previous_lower = false;
            continue;
        }
        if c.is_uppercase() && previous_lower && !current.is_empty() {
            words.push(std::mem::take(&mut current));
        }
        previous_lower = c.is_lowercase() || c.is_ascii_digit();
        current.push(c.to_ascii_lowercase());
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

fn matching_actions(component: &Component, contract: &Contract) -> Vec<String> {
    let words = camel_words(&component.component_id);
    contract
        .terminology
        .actions
        .iter()
        .filter(|action| {
            let action = action.action.to_lowercase();
            words.contains(&action)
        })
        .map(|action| action.action.clone())
        .collect()
}

fn is_plausible_component_type(ty: &str) -> bool {
    [
        "Button",
        "Label",
        "TextBox",
        "MaskedTextBox",
        "RichTextBox",
        "CheckBox",
        "RadioButton",
        "ComboBox",
        "ListBox",
        "CheckedListBox",
        "DataGridView",
        "TreeView",
        "TabControl",
        "TabPage",
        "Panel",
        "GroupBox",
        "FlowLayoutPanel",
        "TableLayoutPanel",
        "SplitContainer",
        "PictureBox",
        "ProgressBar",
        "MenuStrip",
        "ToolStrip",
        "ToolStripMenuItem",
        "MenuItem",
        "StatusStrip",
        "ContextMenuStrip",
        "Timer",
        "ErrorProvider",
        "ToolTip",
        "ImageList",
        "BindingSource",
        "NumericUpDown",
        "DateTimePicker",
        "LinkLabel",
        "PropertyGrid",
        "WebBrowser",
    ]
    .contains(&ty)
}

fn controls_add(text: &str) -> Option<(Option<String>, String)> {
    // this.Controls.Add(this.<child>);
    // this.<parent>.Controls.Add(this.<child>);
    let rest = text.strip_prefix("this.")?;
    if let Some(tail) = rest.strip_prefix("Controls.Add(this.") {
        return tail
            .strip_suffix(')')
            .map(|child| (None, child.to_string()));
    }
    let (parent, tail) = rest.split_once(".Controls.Add(this.")?;
    let child = tail.strip_suffix(')')?;
    if parent.is_empty() || child.is_empty() {
        return None;
    }
    Some((Some(parent.to_string()), child.to_string()))
}

fn controls_add_range(text: &str) -> Option<(Option<String>, Vec<String>)> {
    let rest = text.strip_prefix("this.")?;
    let tail = if let Some(tail) = rest.strip_prefix("Controls.AddRange(") {
        tail
    } else {
        let (parent, tail) = rest.split_once(".Controls.AddRange(")?;
        if parent.is_empty() {
            return None;
        }
        return Some((Some(parent.to_string()), this_ids(tail)));
    };
    Some((None, this_ids(tail)))
}

fn this_ids(text: &str) -> Vec<String> {
    let mut ids = Vec::new();
    let mut rest = text;
    while let Some(position) = rest.find("this.") {
        let after = &rest[position + "this.".len()..];
        let end = after
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        if end > 0 {
            ids.push(after[..end].to_string());
        }
        rest = &after[end..];
    }
    ids
}

fn first_this_reference(text: &str) -> Option<String> {
    let start = text.find("this.")? + "this.".len();
    let rest = &text[start..];
    let end = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    Some(rest[..end].to_string())
}

/// Returns `(id, property, value)`. `id` is empty for form-level properties.
fn assignment(text: &str) -> Option<(String, String, String)> {
    let rest = text.strip_prefix("this.")?;
    let (head, tail) = match rest.split_once('=') {
        Some((head, tail)) => (head, tail),
        None => return None,
    };
    let head = head.trim().trim_end_matches('+').trim();
    let tail = tail.trim().trim_end_matches(';').trim();
    if let Some((id, prop)) = head.split_once('.') {
        Some((id.to_string(), prop.to_string(), tail.to_string()))
    } else {
        Some((String::new(), head.to_string(), tail.to_string()))
    }
}

fn creation(text: &str) -> Option<(String, String)> {
    let rest = text.strip_prefix("this.")?;
    let (head, tail) = rest.split_once('=')?;
    let id = head.trim();
    if id.contains('.') || !tail.trim_start().starts_with("new ") {
        return None;
    }
    let after_new = tail.trim_start().trim_start_matches("new ").trim();
    let type_part = after_new.split('(').next()?.trim();
    let ty = type_part.rsplit('.').next()?.trim();
    if id.is_empty() || ty.is_empty() {
        return None;
    }
    Some((id.to_string(), ty.to_string()))
}

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Color(String),
    Font { family: String, size: f64 },
    Padding(String),
    Enum(String),
    Raw,
}

fn as_string(value: &str) -> Option<String> {
    match parse_value(value) {
        Value::Str(value) => Some(value),
        _ => None,
    }
}

fn parse_value(raw: &str) -> Value {
    let raw = raw.trim().trim_end_matches(';').trim();
    if raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2 {
        return Value::Str(unescape_csharp(&raw[1..raw.len() - 1]));
    }
    if let Some(inner) = raw.strip_prefix("@\"") {
        if let Some(inner) = inner.strip_suffix('"') {
            return Value::Str(inner.replace("\"\"", "\""));
        }
    }
    if raw == "true" {
        return Value::Bool(true);
    }
    if raw == "false" {
        return Value::Bool(false);
    }
    if let Some(value) = parse_int(raw) {
        return Value::Int(value);
    }
    if let Some(value) = parse_float(raw) {
        return Value::Float(value);
    }
    if raw.starts_with("new System.Drawing.Font(") || raw.starts_with("new Font(") {
        if let Some(args) = call_args(raw) {
            let parts = split_args(args);
            if parts.len() >= 2 {
                if let (Value::Str(family), Some(size)) = (parse_value(parts[0]), numeric(parts[1]))
                {
                    return Value::Font { family, size };
                }
            }
        }
        return Value::Raw;
    }
    if raw.starts_with("new System.Windows.Forms.Padding(") || raw.starts_with("new Padding(") {
        if let Some(args) = call_args(raw) {
            let values: Vec<i64> = split_args(args)
                .iter()
                .filter_map(|arg| parse_int(arg))
                .collect();
            if values.len() == 1 {
                return Value::Padding(values[0].to_string());
            }
            if values.len() == 4 {
                if values.iter().all(|value| *value == values[0]) {
                    return Value::Padding(values[0].to_string());
                }
                return Value::Padding(
                    values
                        .iter()
                        .map(i64::to_string)
                        .collect::<Vec<_>>()
                        .join(","),
                );
            }
        }
        return Value::Raw;
    }
    if let Some(rest) = raw.strip_prefix("System.Drawing.Color.FromArgb(") {
        if let Some(args) = rest.strip_suffix(')') {
            let parts = split_args(args);
            let ints: Vec<Option<i64>> = parts.iter().map(|part| extract_int(part)).collect();
            if ints.iter().any(Option::is_none) {
                return Value::Raw;
            }
            let ints: Vec<i64> = ints.into_iter().flatten().collect();
            let (r, g, b) = match ints.as_slice() {
                [argb] => (
                    ((argb >> 16) & 0xff) as u8,
                    ((argb >> 8) & 0xff) as u8,
                    (argb & 0xff) as u8,
                ),
                [r, g, b] => (*r as u8, *g as u8, *b as u8),
                [a, r, g, b] if *a == 255 => (*r as u8, *g as u8, *b as u8),
                _ => return Value::Raw,
            };
            return Value::Color(format!("#{r:02X}{g:02X}{b:02X}"));
        }
    }
    if let Some(name) = raw.strip_prefix("System.Windows.Forms.Keys.") {
        if !name.contains(|c: char| !(c.is_alphanumeric() || c == '_')) {
            return Value::Enum(name.to_string());
        }
    }
    if let Some(name) = raw.strip_prefix("System.Drawing.Color.") {
        if !name.contains('.') {
            return Value::Raw;
        }
    }
    Value::Raw
}

fn numeric(raw: &str) -> Option<f64> {
    raw.trim().trim_end_matches(['F', 'f']).parse().ok()
}

fn parse_int(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.chars().all(|c| c.is_ascii_digit() || c == '-') && !trimmed.is_empty() {
        trimmed.parse().ok()
    } else {
        None
    }
}

fn parse_float(raw: &str) -> Option<f64> {
    let trimmed = raw.trim().trim_end_matches(['F', 'f']);
    if trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || c == '.' || c == '-')
        && trimmed.contains('.')
    {
        trimmed.parse().ok()
    } else {
        None
    }
}

fn extract_int(raw: &str) -> Option<i64> {
    let mut found = Vec::new();
    let mut current = String::new();
    for c in raw.chars() {
        if c.is_ascii_digit() {
            current.push(c);
        } else if !current.is_empty() {
            found.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        found.push(current);
    }
    if found.len() == 1 {
        found[0].parse().ok()
    } else {
        None
    }
}

fn call_args(raw: &str) -> Option<&str> {
    let start = raw.find('(')? + 1;
    let end = raw.rfind(')')?;
    if end < start {
        return None;
    }
    Some(&raw[start..end])
}

fn split_args(args: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    let mut in_string = false;
    let mut escape = false;
    for (index, c) in args.char_indices() {
        if in_string {
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(args[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    let last = args[start..].trim();
    if !last.is_empty() {
        parts.push(last);
    }
    parts
}

fn unescape_csharp(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('0') => out.push('\0'),
            Some('\\') => out.push('\\'),
            Some('"') => out.push('"'),
            Some('\'') => out.push('\''),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                if let Ok(code) = u32::from_str_radix(&hex, 16) {
                    if let Some(ch) = char::from_u32(code) {
                        out.push(ch);
                    }
                }
            }
            Some(other) => out.push(other),
            None => break,
        }
    }
    out
}

/// Replaces comments with spaces, preserving newlines and string literals.
fn strip_comments(text: &str) -> String {
    #[derive(Clone, Copy, PartialEq)]
    enum State {
        Normal,
        Line,
        Block,
        Str,
        Verbatim,
        Char,
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut state = State::Normal;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match state {
            State::Normal => {
                if c == '/' && next == Some('/') {
                    out.push(' ');
                    out.push(' ');
                    i += 2;
                    state = State::Line;
                } else if c == '/' && next == Some('*') {
                    out.push(' ');
                    out.push(' ');
                    i += 2;
                    state = State::Block;
                } else if c == '@' && next == Some('"') {
                    out.push('@');
                    out.push('"');
                    i += 2;
                    state = State::Verbatim;
                } else if c == '"' {
                    out.push(c);
                    i += 1;
                    state = State::Str;
                } else if c == '\'' {
                    out.push(c);
                    i += 1;
                    state = State::Char;
                } else {
                    out.push(c);
                    i += 1;
                }
            }
            State::Line => {
                if c == '\n' {
                    out.push('\n');
                    state = State::Normal;
                } else {
                    out.push(' ');
                }
                i += 1;
            }
            State::Block => {
                if c == '*' && next == Some('/') {
                    out.push(' ');
                    out.push(' ');
                    i += 2;
                    state = State::Normal;
                } else {
                    out.push(if c == '\n' { '\n' } else { ' ' });
                    i += 1;
                }
            }
            State::Str => {
                out.push(c);
                if c == '\\' {
                    if let Some(following) = next {
                        out.push(following);
                        i += 2;
                        continue;
                    }
                } else if c == '"' {
                    state = State::Normal;
                }
                i += 1;
            }
            State::Verbatim => {
                out.push(c);
                if c == '"' {
                    if next == Some('"') {
                        out.push('"');
                        i += 2;
                        continue;
                    }
                    state = State::Normal;
                }
                i += 1;
            }
            State::Char => {
                out.push(c);
                if c == '\\' {
                    if let Some(following) = next {
                        out.push(following);
                        i += 2;
                        continue;
                    }
                } else if c == '\'' {
                    state = State::Normal;
                }
                i += 1;
            }
        }
    }
    out
}

fn initialize_component_body(text: &str) -> Option<(&str, usize)> {
    let start = text.find("InitializeComponent")?;
    let open = text[start..].find('{')? + start;
    let chars: Vec<(usize, char)> = text[open..].char_indices().collect();
    let mut depth = 0usize;
    let mut state = 0u8; // 0 normal, 1 string, 2 verbatim, 3 char
    let mut escape = false;
    let mut i = 0usize;
    while i < chars.len() {
        let (offset, c) = chars[i];
        match state {
            0 => match c {
                '"' => state = 1,
                '@' if chars.get(i + 1).map(|(_, c)| *c) == Some('"') => {
                    state = 2;
                    i += 2;
                    continue;
                }
                '\'' => state = 3,
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((&text[open + 1..open + offset], open + 1));
                    }
                }
                _ => {}
            },
            1 => {
                if escape {
                    escape = false;
                } else if c == '\\' {
                    escape = true;
                } else if c == '"' {
                    state = 0;
                }
            }
            2 => {
                if c == '"' {
                    if chars.get(i + 1).map(|(_, c)| *c) == Some('"') {
                        i += 2;
                        continue;
                    }
                    state = 0;
                }
            }
            3 => {
                if escape {
                    escape = false;
                } else if c == '\\' {
                    escape = true;
                } else if c == '\'' {
                    state = 0;
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn line_col_at(text: &str, offset: usize) -> (u32, u32) {
    let mut line = 1u32;
    let mut column = 1u32;
    for (index, c) in text.char_indices() {
        if index >= offset {
            break;
        }
        if c == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    (line, column)
}

fn split_statements(body: &str, start_line: u32, start_column: u32) -> Vec<Statement> {
    let mut statements = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut line = start_line;
    let mut column = start_column;
    let mut start: Option<(u32, u32)> = None;
    let mut state = 0u8; // 0 normal, 1 string, 2 verbatim, 3 char
    let mut escape = false;
    for c in body.chars() {
        if state == 0 {
            match c {
                '"' => state = 1,
                '\'' => state = 3,
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
        } else if state == 1 {
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                state = 0;
            }
        } else if state == 3 {
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '\'' {
                state = 0;
            }
        }
        if start.is_none() && !c.is_whitespace() {
            start = Some((line, column));
        }
        if c == ';' && depth == 0 && state == 0 {
            if let Some((start_line, start_column)) = start.take() {
                statements.push(Statement {
                    text: current.trim().to_string(),
                    line: start_line,
                    column: start_column,
                });
            }
            current.clear();
        } else if start.is_some() {
            current.push(c);
        }
        if c == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    statements
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contract() -> Contract {
        Contract::parse_str(
            r#"{
              "schema_version": 1,
              "include": ["**/*.Designer.cs"],
              "frameworks": ["winforms"],
              "terminology": {"actions": [{"action":"delete","label":"削除"},{"action":"search","label":"検索"},{"action":"add","label":"新規"},{"action":"edit","label":"編集"},{"action":"refresh","label":"更新"}]},
              "screen_types": {"list": {}},
              "screen_type_map": [{"glob":"**/*List.Designer.cs","screen_type":"list"}],
              "destructive": {"actions": ["delete"], "require_confirmation": true}
            }"#,
        )
        .unwrap()
    }

    const DESIGNER: &str = r#"
namespace Demo {
  partial class CustomerListForm {
    private void InitializeComponent() {
      this.btnDelete = new System.Windows.Forms.Button();
      this.txtName = new System.Windows.Forms.TextBox();
      // this.btnGhost = new System.Windows.Forms.Button();
      /* this.btnGhost2 = new System.Windows.Forms.Button(); */
      this.SuspendLayout();
      //
      // btnDelete
      //
      this.btnDelete.Location = new System.Drawing.Point(12, 40);
      this.btnDelete.Name = "btnDelete";
      this.btnDelete.TabIndex = 2;
      this.btnDelete.Text = "削除 // not a comment";
      this.btnDelete.ForeColor = System.Drawing.Color.FromArgb(((int)(((byte)(255)))), ((int)(((byte)(0)))), ((int)(((byte)(0)))));
      this.btnDelete.BackColor = System.Drawing.Color.White;
      this.btnDelete.Click += new System.EventHandler(this.btnDelete_Click);
      //
      // txtName
      //
      this.txtName.Name = "txtName";
      this.txtName.TabIndex = 1;
      this.txtName.Text = resources.GetString("txtName.Text");
      //
      // CustomerListForm
      //
      this.Controls.Add(this.btnDelete);
      this.Controls.Add(this.txtName);
      this.Name = "CustomerListForm";
      this.Text = "顧客一覧";
      this.ResumeLayout(false);
    }
  }
}
"#;

    #[test]
    fn extracts_components_and_ignores_comments() {
        let extraction = parse_designer(DESIGNER, "src/CustomerList.Designer.cs", &contract());
        assert!(extraction.issues.is_empty(), "{:?}", extraction.issues);
        let screen = &extraction.screens[0];
        assert_eq!(screen.screen_id, "CustomerListForm");
        assert_eq!(screen.screen_type, "list");
        let delete = screen.component("btnDelete").unwrap();
        assert_eq!(delete.component_type, "Button");
        assert_eq!(
            delete.visible_text.as_deref(),
            Some("削除 // not a comment")
        );
        assert_eq!(delete.tab_index, Some(2));
        assert_eq!(delete.foreground.as_deref(), Some("#FF0000"));
        assert_eq!(delete.background, None);
        assert_eq!(delete.parent_id.as_deref(), Some("CustomerListForm"));
        assert_eq!(delete.action.as_deref(), Some("delete"));
        assert_eq!(delete.destructive_action, Some(true));
        assert!(delete
            .unresolved
            .iter()
            .any(|item| item.attribute == "confirmation"));
        assert!(screen.component("btnGhost").is_none());
        assert!(screen.component("btnGhost2").is_none());
        let name = screen.component("txtName").unwrap();
        assert!(name.visible_text.is_none());
        assert!(name
            .unresolved
            .iter()
            .any(|item| item.attribute == "visible_text"));
    }

    #[test]
    fn unmapped_screen_type_is_reported() {
        let extraction = parse_designer(DESIGNER, "src/CustomerListForm.Designer.cs", &contract());
        assert_eq!(extraction.screens[0].screen_type, "unknown");
        assert!(extraction
            .issues
            .iter()
            .any(|issue| issue.message.contains("screen_type")));
    }

    #[test]
    fn missing_initialize_component_is_an_issue() {
        let extraction = parse_designer("class X {}", "src/X.Designer.cs", &contract());
        assert!(extraction.screens.is_empty());
        assert_eq!(extraction.issues.len(), 1);
    }

    #[test]
    fn string_comment_markers_are_preserved() {
        let stripped = strip_comments("var s = \"a // b\"; // c\n/* d */");
        assert!(stripped.contains("\"a // b\""));
        assert!(!stripped.contains("// c"));
        assert!(!stripped.contains("/* d */"));
    }

    #[test]
    fn verbatim_strings_are_preserved() {
        let stripped = strip_comments("var s = @\"a \"\" // b\"; // c");
        assert!(stripped.contains("@\"a \"\" // b\""));
    }

    const EXTRA: &str = r#"
namespace X {
  partial class F {
    private void InitializeComponent() {
      this.components = new System.ComponentModel.Container();
      this.AutoScaleDimensions = new System.Drawing.SizeF(6F, 13F);
      this.btnAddress = new System.Windows.Forms.Button();
      this.btnSearch = new System.Windows.Forms.Button();
      this.btnAdd = new System.Windows.Forms.Button();
      this.btnSearch.Text = "}{";
      this.btnAddress.Text = "Address";
      this.btnSearch.AccessibleName = "検索";
      this.btnSearch.TabIndex = 1;
      this.btnAdd.AccessibleName = "新規";
      this.btnAdd.TabIndex = 2;
      this.Controls.AddRange(new System.Windows.Forms.Control[] { this.btnSearch, this.btnAdd });
      this.Name = "F";
    }
  }
}
"#;

    #[test]
    fn source_locations_are_absolute_in_the_file() {
        let extraction = parse_designer(EXTRA, "src/F.Designer.cs", &contract());
        let screen = &extraction.screens[0];
        let expected = EXTRA
            .lines()
            .position(|line| line.contains("this.btnSearch = new"))
            .unwrap() as u32
            + 1;
        let location = screen
            .component("btnSearch")
            .unwrap()
            .source_location
            .as_ref()
            .unwrap();
        assert_eq!(location.line, expected);
    }

    #[test]
    fn form_level_new_assignments_are_not_components() {
        let extraction = parse_designer(EXTRA, "src/F.Designer.cs", &contract());
        let screen = &extraction.screens[0];
        assert!(screen.component("AutoScaleDimensions").is_none());
        assert!(screen.component("components").is_none());
    }

    #[test]
    fn action_inference_uses_identifier_words() {
        let extraction = parse_designer(EXTRA, "src/F.Designer.cs", &contract());
        let screen = &extraction.screens[0];
        assert_eq!(screen.component("btnAddress").unwrap().action, None);
        assert_eq!(
            screen.component("btnSearch").unwrap().action.as_deref(),
            Some("search")
        );
    }

    #[test]
    fn add_range_sets_parents_and_string_braces_do_not_truncate() {
        let extraction = parse_designer(EXTRA, "src/F.Designer.cs", &contract());
        let screen = &extraction.screens[0];
        assert_eq!(
            screen.component("btnSearch").unwrap().parent_id.as_deref(),
            Some("F")
        );
        assert_eq!(
            screen.component("btnAdd").unwrap().parent_id.as_deref(),
            Some("F")
        );
        assert!(screen.component("btnAdd").is_some());
    }

    #[test]
    fn values_are_parsed_deterministically() {
        assert_eq!(parse_value("\"x\""), Value::Str("x".into()));
        assert_eq!(parse_value("42"), Value::Int(42));
        assert_eq!(parse_value("true"), Value::Bool(true));
        assert_eq!(
            parse_value("System.Drawing.Color.FromArgb(255, 0, 0)"),
            Value::Color("#FF0000".into())
        );
        assert_eq!(parse_value("resources.GetString(\"x\")"), Value::Raw);
        assert_eq!(parse_value("System.Drawing.Color.White"), Value::Raw);
    }
}
