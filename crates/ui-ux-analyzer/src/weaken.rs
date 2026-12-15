//! Contract weakening detection (UX-RS-013).
//!
//! Compares a trusted contract with a candidate contract. This is a typed
//! comparison of known fields, not a textual diff. It cannot protect against a
//! candidate checker being replaced at the same time as the contract; see
//! `docs/trust-boundary.md`.

use std::collections::BTreeSet;

use serde::Serialize;
use ui_ux_contract::{Contract, Framework, Severity};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Weakening {
    pub kind: String,
    pub path: String,
    pub trusted: String,
    pub candidate: String,
    pub message: String,
}

impl Weakening {
    fn new(
        kind: &str,
        path: impl Into<String>,
        trusted: impl Into<String>,
        candidate: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            kind: kind.to_string(),
            path: path.into(),
            trusted: trusted.into(),
            candidate: candidate.into(),
            message: message.into(),
        }
    }
}

pub fn diff(trusted: &Contract, candidate: &Contract) -> Vec<Weakening> {
    let mut out = Vec::new();
    if trusted.schema_version != candidate.schema_version {
        out.push(Weakening::new(
            "schema_version_changed",
            "schema_version",
            trusted.schema_version.to_string(),
            candidate.schema_version.to_string(),
            "schema version changed",
        ));
    }
    // Narrowing include (fewer checked files) or widening exclude is a weakening.
    for pattern in &trusted.include {
        if !candidate.include.contains(pattern) {
            out.push(Weakening::new(
                "include_removed",
                "include",
                pattern,
                candidate.include.join(", "),
                "an include pattern was removed; fewer files are checked",
            ));
        }
    }
    for pattern in &candidate.exclude {
        if !trusted.exclude.contains(pattern) {
            out.push(Weakening::new(
                "exclude_added",
                "exclude",
                trusted.exclude.join(", "),
                pattern,
                "an exclude pattern was added; files are skipped",
            ));
        }
    }
    for framework in &trusted.frameworks {
        if !candidate.frameworks.contains(framework) {
            out.push(Weakening::new(
                "framework_removed",
                "frameworks",
                format!("{framework:?}"),
                format!("{:?}", candidate.frameworks),
                "an adapter was disabled",
            ));
        }
    }
    for rule in ui_ux_contract::KNOWN_RULE_IDS {
        let before = trusted.severity_for(rule);
        let after = candidate.severity_for(rule);
        if after.rank() < before.rank() {
            out.push(Weakening::new(
                "severity_relaxed",
                format!("severity.{rule}"),
                format!("{before:?}"),
                format!("{after:?}"),
                "rule severity was relaxed",
            ));
        }
    }
    for (kind, before) in trusted.tokens.kinds() {
        let after = match kind {
            "color" => &candidate.tokens.color,
            "spacing" => &candidate.tokens.spacing,
            _ => &candidate.tokens.font,
        };
        for (id, token) in before {
            match after.get(id) {
                None => out.push(Weakening::new(
                    "token_removed",
                    format!("tokens.{kind}.{id}"),
                    &token.value,
                    "missing",
                    "a design token was removed",
                )),
                Some(candidate_token) if candidate_token.value != token.value => {
                    out.push(Weakening::new(
                        "token_value_changed",
                        format!("tokens.{kind}.{id}"),
                        &token.value,
                        &candidate_token.value,
                        "a design token value changed",
                    ))
                }
                Some(_) => {}
            }
        }
    }
    if trusted.tokens.forbid_raw_values && !candidate.tokens.forbid_raw_values {
        out.push(Weakening::new(
            "raw_values_allowed",
            "tokens.forbid_raw_values",
            "true",
            "false",
            "raw values are now accepted",
        ));
    }
    if !trusted.palette.allowed_colors.is_empty() && candidate.palette.allowed_colors.is_empty() {
        out.push(Weakening::new(
            "palette_disabled",
            "palette.allowed_colors",
            trusted.palette.allowed_colors.join(", "),
            "empty (not checked)",
            "the colour allow-list was emptied, which disables the check",
        ));
    }
    for color in &candidate.palette.allowed_colors {
        if !trusted.palette.allowed_colors.is_empty()
            && !trusted.palette.allowed_colors.contains(color)
        {
            out.push(Weakening::new(
                "palette_expanded",
                "palette.allowed_colors",
                trusted.palette.allowed_colors.join(", "),
                color,
                "an allowed colour was added",
            ));
        }
    }
    if !trusted.typography.allowed_sizes.is_empty() && candidate.typography.allowed_sizes.is_empty()
    {
        out.push(Weakening::new(
            "font_size_allowlist_disabled",
            "typography.allowed_sizes",
            format!("{:?}", trusted.typography.allowed_sizes),
            "empty (not checked)",
            "the font-size allow-list was emptied, which disables the check",
        ));
    }
    for size in &candidate.typography.allowed_sizes {
        if !trusted.typography.allowed_sizes.is_empty()
            && !trusted.typography.allowed_sizes.contains(size)
        {
            out.push(Weakening::new(
                "font_size_allowed",
                "typography.allowed_sizes",
                format!("{:?}", trusted.typography.allowed_sizes),
                size.to_string(),
                "an allowed font size was added",
            ));
        }
    }
    for family in &trusted.typography.denied_families {
        if !candidate.typography.denied_families.contains(family) {
            out.push(Weakening::new(
                "font_family_unbanned",
                "typography.denied_families",
                family,
                "allowed",
                "a denied font family was removed",
            ));
        }
    }
    if !trusted.spacing.allowed.is_empty() && candidate.spacing.allowed.is_empty() {
        out.push(Weakening::new(
            "spacing_allowlist_disabled",
            "spacing.allowed",
            trusted.spacing.allowed.join(", "),
            "empty (not checked)",
            "the spacing allow-list was emptied, which disables the check",
        ));
    }
    for spacing in &candidate.spacing.allowed {
        if !trusted.spacing.allowed.is_empty() && !trusted.spacing.allowed.contains(spacing) {
            out.push(Weakening::new(
                "spacing_allowed",
                "spacing.allowed",
                trusted.spacing.allowed.join(", "),
                spacing,
                "an allowed spacing value was added",
            ));
        }
    }
    for component in &trusted.components.deny {
        if !candidate.components.deny.contains(component) {
            out.push(Weakening::new(
                "component_unbanned",
                "components.deny",
                component,
                "allowed",
                "a denied component was removed",
            ));
        }
    }
    let candidate_required: BTreeSet<&str> = candidate
        .components
        .require
        .iter()
        .map(|item| item.component.as_str())
        .collect();
    for required in &trusted.components.require {
        if !candidate_required.contains(required.component.as_str()) {
            out.push(Weakening::new(
                "required_component_removed",
                "components.require",
                &required.component,
                "missing",
                "a required component was removed",
            ));
        } else if let Some(after) = candidate
            .components
            .require
            .iter()
            .find(|item| item.component == required.component)
        {
            let before_scope: BTreeSet<&str> =
                required.screen_types.iter().map(String::as_str).collect();
            let after_scope: BTreeSet<&str> =
                after.screen_types.iter().map(String::as_str).collect();
            let narrowed = after_scope != before_scope
                && if before_scope.is_empty() {
                    !after_scope.is_empty()
                } else {
                    !after_scope.is_superset(&before_scope)
                };
            if narrowed {
                out.push(Weakening::new(
                    "required_component_scope_narrowed",
                    "components.require[].screen_types",
                    if before_scope.is_empty() {
                        "all screens".to_string()
                    } else {
                        before_scope.iter().cloned().collect::<Vec<_>>().join(", ")
                    },
                    after_scope.iter().cloned().collect::<Vec<_>>().join(", "),
                    "a required component now applies to fewer screens",
                ));
            }
        }
    }
    for term in &trusted.terminology.deny_terms {
        match candidate
            .terminology
            .deny_terms
            .iter()
            .find(|item| item.id == term.id)
        {
            None => out.push(Weakening::new(
                "denied_term_removed",
                format!("terminology.deny_terms.{}", term.id),
                &term.term,
                "missing",
                "a denied term was removed",
            )),
            Some(after) => {
                if after.term != term.term {
                    out.push(Weakening::new(
                        "denied_term_changed",
                        format!("terminology.deny_terms.{}", term.id),
                        &term.term,
                        &after.term,
                        "a denied term was changed",
                    ));
                }
                // Exact -> contains forbids more (stronger). Contains -> exact
                // forbids less, which is a weakening.
                if term.match_mode == ui_ux_contract::MatchMode::Contains
                    && after.match_mode == ui_ux_contract::MatchMode::Exact
                {
                    out.push(Weakening::new(
                        "denied_term_match_narrowed",
                        format!("terminology.deny_terms.{}", term.id),
                        "contains",
                        "exact",
                        "matching became narrower while the term stayed",
                    ));
                }
            }
        }
    }
    for action in &trusted.terminology.actions {
        match candidate
            .terminology
            .actions
            .iter()
            .find(|item| item.action == action.action)
        {
            None => out.push(Weakening::new(
                "action_removed",
                format!("terminology.actions.{}", action.action),
                &action.label,
                "missing",
                "an action definition was removed",
            )),
            Some(after) => {
                if !action.icon_only_allowed && after.icon_only_allowed {
                    out.push(Weakening::new(
                        "action_icon_only_allowed",
                        format!("terminology.actions.{}.icon_only_allowed", action.action),
                        "false",
                        "true",
                        "an action label may now be omitted for an icon-only component",
                    ));
                }
                if after.label != action.label {
                    out.push(Weakening::new(
                        "action_label_changed",
                        format!("terminology.actions.{}", action.action),
                        &action.label,
                        &after.label,
                        "an action label was changed",
                    ));
                }
                let before_scope: BTreeSet<&str> =
                    action.screen_types.iter().map(String::as_str).collect();
                let after_scope: BTreeSet<&str> =
                    after.screen_types.iter().map(String::as_str).collect();
                let narrowed = after_scope != before_scope
                    && if before_scope.is_empty() {
                        !after_scope.is_empty()
                    } else {
                        !after_scope.is_superset(&before_scope)
                    };
                if narrowed {
                    out.push(Weakening::new(
                        "action_scope_narrowed",
                        format!("terminology.actions.{}.screen_types", action.action),
                        if before_scope.is_empty() {
                            "all screens".to_string()
                        } else {
                            before_scope.iter().cloned().collect::<Vec<_>>().join(", ")
                        },
                        after_scope.iter().cloned().collect::<Vec<_>>().join(", "),
                        "an action label is now required on fewer screens",
                    ));
                }
            }
        }
    }
    if trusted.terminology.require_consistent_labels
        && !candidate.terminology.require_consistent_labels
    {
        out.push(Weakening::new(
            "consistent_labels_disabled",
            "terminology.require_consistent_labels",
            "true",
            "false",
            "cross-screen label consistency is no longer required",
        ));
    }
    for (screen_type, before) in &trusted.screen_types {
        let Some(after) = candidate.screen_types.get(screen_type) else {
            out.push(Weakening::new(
                "screen_type_removed",
                format!("screen_types.{screen_type}"),
                "present",
                "missing",
                "a screen type was removed",
            ));
            continue;
        };
        for action in &before.required_actions {
            if !after.required_actions.contains(action) {
                out.push(Weakening::new(
                    "required_action_removed",
                    format!("screen_types.{screen_type}.required_actions"),
                    action,
                    "missing",
                    "a required action was removed",
                ));
            }
        }
        for action in &before.forbidden_actions {
            if !after.forbidden_actions.contains(action) {
                out.push(Weakening::new(
                    "forbidden_action_removed",
                    format!("screen_types.{screen_type}.forbidden_actions"),
                    before.forbidden_actions.join(", "),
                    action,
                    "a forbidden action was removed",
                ));
            }
        }
        for component in &before.required_components {
            if !after.required_components.contains(component) {
                out.push(Weakening::new(
                    "required_component_removed",
                    format!("screen_types.{screen_type}.required_components"),
                    component,
                    "missing",
                    "a required component was removed",
                ));
            }
        }
        for component in &before.forbidden_components {
            if !after.forbidden_components.contains(component) {
                out.push(Weakening::new(
                    "forbidden_component_removed",
                    format!("screen_types.{screen_type}.forbidden_components"),
                    before.forbidden_components.join(", "),
                    component,
                    "a forbidden component was removed",
                ));
            }
        }
        if before.read_only && !after.read_only {
            out.push(Weakening::new(
                "read_only_disabled",
                format!("screen_types.{screen_type}.read_only"),
                "true",
                "false",
                "a read-only screen became writable",
            ));
        }
        let common_before: Vec<&String> = before
            .action_order
            .iter()
            .filter(|action| after.action_order.contains(action))
            .collect();
        let common_after: Vec<&String> = after
            .action_order
            .iter()
            .filter(|action| before.action_order.contains(action))
            .collect();
        if common_before != common_after {
            out.push(Weakening::new(
                "action_order_reordered",
                format!("screen_types.{screen_type}.action_order"),
                before.action_order.join(", "),
                after.action_order.join(", "),
                "the enforced action order changed",
            ));
        }
        for action in &before.action_order {
            if !after.action_order.contains(action) {
                out.push(Weakening::new(
                    "action_order_removed",
                    format!("screen_types.{screen_type}.action_order"),
                    action,
                    "missing",
                    "an ordered action was removed",
                ));
            }
        }
    }
    for mapping in &trusted.screen_type_map {
        if !candidate
            .screen_type_map
            .iter()
            .any(|item| item.glob == mapping.glob && item.screen_type == mapping.screen_type)
        {
            out.push(Weakening::new(
                "screen_mapping_removed",
                "screen_type_map",
                format!("{} -> {}", mapping.glob, mapping.screen_type),
                "missing",
                "a screen mapping was removed",
            ));
        }
    }
    let before_order: Vec<String> = trusted
        .screen_type_map
        .iter()
        .map(|item| format!("{} -> {}", item.glob, item.screen_type))
        .collect();
    let after_order: Vec<String> = candidate
        .screen_type_map
        .iter()
        .map(|item| format!("{} -> {}", item.glob, item.screen_type))
        .collect();
    for item in &after_order {
        if !before_order.contains(item) {
            out.push(Weakening::new(
                "screen_mapping_added",
                "screen_type_map",
                "absent",
                item,
                "a screen mapping was added and can shadow an existing mapping",
            ));
        }
    }
    let before_set: BTreeSet<&String> = before_order.iter().collect();
    let after_set: BTreeSet<&String> = after_order.iter().collect();
    if before_set == after_set && before_order != after_order {
        out.push(Weakening::new(
            "screen_mapping_reordered",
            "screen_type_map",
            before_order.join(", "),
            after_order.join(", "),
            "screen mappings were reordered; the first match wins",
        ));
    }
    for role in &trusted.accessibility.roles_requiring_name {
        if !candidate.accessibility.roles_requiring_name.contains(role) {
            out.push(Weakening::new(
                "accessible_name_requirement_removed",
                "accessibility.roles_requiring_name",
                role,
                "missing",
                "an accessible-name requirement was removed",
            ));
        }
    }
    for role in &trusted.accessibility.roles_requiring_description {
        if !candidate
            .accessibility
            .roles_requiring_description
            .contains(role)
        {
            out.push(Weakening::new(
                "accessible_description_requirement_removed",
                "accessibility.roles_requiring_description",
                role,
                "missing",
                "an accessible-description requirement was removed",
            ));
        }
    }
    match (
        trusted.accessibility.min_contrast_ratio,
        candidate.accessibility.min_contrast_ratio,
    ) {
        (Some(before), None) => out.push(Weakening::new(
            "contrast_requirement_removed",
            "accessibility.min_contrast_ratio",
            before.to_string(),
            "missing",
            "the contrast requirement was removed",
        )),
        (Some(before), Some(after)) if after < before => out.push(Weakening::new(
            "contrast_requirement_lowered",
            "accessibility.min_contrast_ratio",
            before.to_string(),
            after.to_string(),
            "the contrast requirement was lowered",
        )),
        _ => {}
    }
    for action in &trusted.destructive.actions {
        if !candidate.destructive.actions.contains(action) {
            out.push(Weakening::new(
                "destructive_action_removed",
                "destructive.actions",
                action,
                "missing",
                "a destructive action is no longer treated as destructive",
            ));
        }
    }
    if trusted.destructive.require_confirmation && !candidate.destructive.require_confirmation {
        out.push(Weakening::new(
            "confirmation_not_required",
            "destructive.require_confirmation",
            "true",
            "false",
            "confirmation is no longer required",
        ));
    }
    if trusted.keyboard.unique_tab_index && !candidate.keyboard.unique_tab_index {
        out.push(Weakening::new(
            "unique_tab_index_disabled",
            "keyboard.unique_tab_index",
            "true",
            "false",
            "tab index uniqueness is no longer checked",
        ));
    }
    if trusted.keyboard.deny_duplicate_shortcuts && !candidate.keyboard.deny_duplicate_shortcuts {
        out.push(Weakening::new(
            "duplicate_shortcuts_allowed",
            "keyboard.deny_duplicate_shortcuts",
            "true",
            "false",
            "duplicate shortcuts are no longer checked",
        ));
    }
    for shortcut in &trusted.keyboard.required_shortcuts {
        if !candidate
            .keyboard
            .required_shortcuts
            .iter()
            .any(|item| item.screen_type == shortcut.screen_type && item.key == shortcut.key)
        {
            out.push(Weakening::new(
                "required_shortcut_removed",
                "keyboard.required_shortcuts",
                format!("{} {}", shortcut.screen_type, shortcut.key),
                "missing",
                "a required shortcut was removed",
            ));
        }
    }
    for exception in &candidate.exceptions {
        if !trusted
            .exceptions
            .iter()
            .any(|item| item.rule == exception.rule && item.glob == exception.glob)
        {
            out.push(Weakening::new(
                "exception_added",
                "exceptions",
                "absent",
                format!("{} {}", exception.rule, exception.glob),
                "an exception was added",
            ));
        }
    }
    for path in &trusted.protected_paths {
        if !candidate.protected_paths.contains(path) {
            out.push(Weakening::new(
                "protected_path_removed",
                "protected_paths",
                path,
                "missing",
                "a protected path was removed",
            ));
        }
    }
    if trusted.baseline.is_some()
        && candidate.baseline.is_some()
        && trusted.baseline != candidate.baseline
    {
        out.push(Weakening::new(
            "baseline_changed",
            "baseline",
            trusted.baseline.clone().unwrap_or_default(),
            candidate.baseline.clone().unwrap_or_default(),
            "the baseline file changed; it may hide more diagnostics",
        ));
    }
    if trusted.baseline.is_none() && candidate.baseline.is_some() {
        out.push(Weakening::new(
            "baseline_introduced",
            "baseline",
            "none",
            candidate.baseline.clone().unwrap_or_default(),
            "a baseline was introduced; it can hide diagnostics",
        ));
    }
    out.sort();
    out.dedup();
    out
}

/// Convenience for rendering a weakening as a UX-RS-013 diagnostic.
pub fn to_diagnostic(weakening: &Weakening, severity: Severity) -> crate::diagnostic::Diagnostic {
    crate::diagnostic::Diagnostic::new(
        "UX-RS-013",
        severity,
        weakening.message.clone(),
        crate::diagnostic::Precision::Exact,
    )
    .contract_ref(&weakening.path)
    .expect(&weakening.trusted)
    .actual(&weakening.candidate)
}

/// True when the candidate still enables the frameworks the trusted contract
/// enabled (used by tests).
pub fn framework_set(contract: &Contract) -> BTreeSet<Framework> {
    contract.frameworks.iter().copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contract(text: &str) -> Contract {
        Contract::parse_str(text).unwrap()
    }

    const TRUSTED: &str = r#"{
      "schema_version": 1,
      "include": ["**/*.ui.json"],
      "frameworks": ["ui-model-json"],
      "terminology": {"deny_terms": [{"id":"t1","term":"削除"}], "actions": [{"action":"save","label":"保存"},{"action":"search","label":"検索"}], "require_consistent_labels": true},
      "screen_types": {"list": {"required_actions": ["search"], "forbidden_actions": ["save"], "read_only": true}},
      "accessibility": {"roles_requiring_name": ["button"], "min_contrast_ratio": 4.5},
      "destructive": {"actions": ["delete"], "require_confirmation": true},
      "keyboard": {"unique_tab_index": true},
      "severity": {"UX-RS-001": "error"}
    }"#;

    #[test]
    fn removing_constraints_is_detected() {
        let trusted = contract(TRUSTED);
        let candidate = contract(
            r#"{
              "schema_version": 1,
              "include": ["**/*.ui.json"],
              "frameworks": ["ui-model-json"],
              "terminology": {"deny_terms": [], "actions": [], "require_consistent_labels": false},
              "screen_types": {"list": {"required_actions": [], "forbidden_actions": [], "read_only": false}},
              "accessibility": {"roles_requiring_name": [], "min_contrast_ratio": 3.0},
              "destructive": {"actions": [], "require_confirmation": false},
              "keyboard": {"unique_tab_index": false},
              "severity": {"UX-RS-001": "info"}
            }"#,
        );
        let findings = diff(&trusted, &candidate);
        let kinds: BTreeSet<&str> = findings.iter().map(|item| item.kind.as_str()).collect();
        for expected in [
            "denied_term_removed",
            "action_removed",
            "consistent_labels_disabled",
            "required_action_removed",
            "forbidden_action_removed",
            "read_only_disabled",
            "accessible_name_requirement_removed",
            "contrast_requirement_lowered",
            "destructive_action_removed",
            "confirmation_not_required",
            "unique_tab_index_disabled",
            "severity_relaxed",
        ] {
            assert!(kinds.contains(expected), "missing {expected}: {kinds:?}");
        }
    }

    #[test]
    fn match_mode_direction_is_correct() {
        let contains = contract(
            r#"{"schema_version":1,"include":["**/*.ui.json"],"frameworks":["ui-model-json"],"terminology":{"deny_terms":[{"id":"t","term":"x","match_mode":"contains"}]}}"#,
        );
        let exact = contract(
            r#"{"schema_version":1,"include":["**/*.ui.json"],"frameworks":["ui-model-json"],"terminology":{"deny_terms":[{"id":"t","term":"x","match_mode":"exact"}]}}"#,
        );
        assert!(diff(&contains, &exact)
            .iter()
            .any(|item| item.kind == "denied_term_match_narrowed"));
        // exact -> contains forbids more; it is not a weakening.
        assert!(!diff(&exact, &contains)
            .iter()
            .any(|item| item.kind.starts_with("denied_term_match")));
    }

    #[test]
    fn forbidden_component_direction_is_correct() {
        let with = contract(
            r#"{"schema_version":1,"include":["**/*.ui.json"],"frameworks":["ui-model-json"],"screen_types":{"list":{"forbidden_components":["Legacy"]}}}"#,
        );
        let without = contract(
            r#"{"schema_version":1,"include":["**/*.ui.json"],"frameworks":["ui-model-json"],"screen_types":{"list":{}}}"#,
        );
        assert!(diff(&with, &without)
            .iter()
            .any(|item| item.kind == "forbidden_component_removed"));
        assert!(!diff(&without, &with)
            .iter()
            .any(|item| item.kind == "forbidden_component_removed"));
    }

    #[test]
    fn emptying_an_allow_list_is_a_weakening() {
        let full = contract(
            r##"{"schema_version":1,"include":["**/*.ui.json"],"frameworks":["ui-model-json"],
                "palette":{"allowed_colors":["#000000"]},
                "typography":{"allowed_sizes":[12]},
                "spacing":{"allowed":["8"]}}"##,
        );
        let empty = contract(
            r#"{"schema_version":1,"include":["**/*.ui.json"],"frameworks":["ui-model-json"]}"#,
        );
        let kinds: BTreeSet<String> = diff(&full, &empty)
            .into_iter()
            .map(|item| item.kind)
            .collect();
        assert!(kinds.contains("palette_disabled"));
        assert!(kinds.contains("font_size_allowlist_disabled"));
        assert!(kinds.contains("spacing_allowlist_disabled"));
        // The reverse direction (enabling a check) is not a weakening.
        assert!(diff(&empty, &full).is_empty());
    }

    #[test]
    fn icon_only_allowed_weakening_table() {
        fn icon_contract(icon: Option<bool>) -> Contract {
            let field = match icon {
                Some(value) => format!(r#","icon_only_allowed":{value}"#),
                None => String::new(),
            };
            contract(&format!(
                r#"{{"schema_version":1,"include":["**/*.ui.json"],"frameworks":["ui-model-json"],"terminology":{{"actions":[{{"action":"save","label":"保存"{field}}}]}}}}"#
            ))
        }
        for (trusted, candidate, expected) in [
            (Some(false), Some(true), true),
            (Some(true), Some(false), false),
            (Some(false), Some(false), false),
            (Some(true), Some(true), false),
            (None, Some(true), true),
        ] {
            let findings = diff(&icon_contract(trusted), &icon_contract(candidate));
            let detected = findings
                .iter()
                .any(|item| item.kind == "action_icon_only_allowed");
            assert_eq!(
                detected, expected,
                "trusted={trusted:?} candidate={candidate:?}"
            );
        }
    }

    #[test]
    fn identical_contracts_have_no_findings() {
        let trusted = contract(TRUSTED);
        assert!(diff(&trusted, &trusted).is_empty());
    }

    #[test]
    fn reordered_action_order_is_detected() {
        let trusted = contract(
            r#"{"schema_version":1,"include":["**/*.ui.json"],"frameworks":["ui-model-json"],
                "terminology":{"actions":[{"action":"a","label":"A"},{"action":"b","label":"B"}]},
                "screen_types":{"list":{"action_order":["a","b"]}}}"#,
        );
        let candidate = contract(
            r#"{"schema_version":1,"include":["**/*.ui.json"],"frameworks":["ui-model-json"],
                "terminology":{"actions":[{"action":"a","label":"A"},{"action":"b","label":"B"}]},
                "screen_types":{"list":{"action_order":["b","a"]}}}"#,
        );
        assert!(diff(&trusted, &candidate)
            .iter()
            .any(|item| item.kind == "action_order_reordered"));
    }

    #[test]
    fn added_exception_is_detected() {
        let trusted = contract(TRUSTED);
        let candidate = contract(&TRUSTED.replace(
            "\"severity\"",
            "\"exceptions\":[{\"rule\":\"UX-RS-001\",\"glob\":\"legacy/**\",\"reason\":\"legacy\"}],\"severity\"",
        ));
        assert!(diff(&trusted, &candidate)
            .iter()
            .any(|item| item.kind == "exception_added"));
    }
}
