//! Rule engine over the common UI model.

use std::collections::{BTreeMap, BTreeSet};

use ui_ux_contract::{parse_hex_color, Contract, MatchMode};

use crate::adapter::ExtractIssue;
use crate::diagnostic::{sort_diagnostics, Diagnostic, Precision};
use crate::model::{Component, Provenance, Screen};

pub fn evaluate(
    contract: &Contract,
    screens: &[Screen],
    issues: &[ExtractIssue],
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let screens = sorted_screens(screens);
    for screen in &screens {
        for component in &screen.components {
            terminology(contract, screen, component, &mut diagnostics);
            tokens(contract, screen, component, &mut diagnostics);
            palette(contract, screen, component, &mut diagnostics);
            spacing_and_font(contract, screen, component, &mut diagnostics);
            accessible_name(contract, screen, component, &mut diagnostics);
            contrast(contract, screen, component, &mut diagnostics);
            component_rules(contract, screen, component, &mut diagnostics);
            destructive(contract, screen, component, &mut diagnostics);
            unresolved(contract, screen, component, &mut diagnostics);
        }
        action_rules(contract, screen, &mut diagnostics);
        keyboard(contract, screen, &mut diagnostics);
    }
    cross_screen(contract, &screens, &mut diagnostics);
    for issue in issues {
        diagnostics.push(
            Diagnostic::new(
                "UX-RS-012",
                contract.severity_for("UX-RS-012"),
                format!("unresolved analysis: {}", issue.message),
                Precision::Unresolved,
            )
            .location(Some(&issue.file), issue.line, issue.column)
            .contract_ref("strict")
            .actual(&issue.message),
        );
    }
    // Exceptions are explicit contract entries, but they must never hide
    // unresolved analysis (UX-RS-012); strict mode depends on seeing it.
    diagnostics.retain(|diagnostic| {
        if diagnostic.rule_id == "UX-RS-012" {
            return true;
        }
        let Some(file) = diagnostic.source_file.as_deref() else {
            return true;
        };
        contract.is_excepted(&diagnostic.rule_id, file).is_none()
    });
    let mut seen = BTreeSet::new();
    diagnostics.retain(|diagnostic| seen.insert(diagnostic.fingerprint()));
    sort_diagnostics(&mut diagnostics);
    diagnostics
}

fn is_interactive_type(component_type: &str) -> bool {
    let lower = component_type.to_ascii_lowercase();
    [
        "button",
        "textbox",
        "checkbox",
        "combobox",
        "radio",
        "menuitem",
        "linklabel",
        "listbox",
        "treeview",
        "datagridview",
        "tabcontrol",
        "maskedtextbox",
        "richtextbox",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn sorted_screens(screens: &[Screen]) -> Vec<Screen> {
    let mut screens = screens.to_vec();
    screens.sort_by(|a, b| a.screen_id.cmp(&b.screen_id));
    screens
}

fn location(diagnostic: Diagnostic, screen: &Screen, component: &Component) -> Diagnostic {
    let (file, line, column) = component
        .source_location
        .as_ref()
        .map(|location| {
            (
                Some(location.file.as_str()),
                Some(location.line),
                Some(location.column),
            )
        })
        .unwrap_or((screen.source_file.as_deref(), None, None));
    diagnostic
        .screen(&screen.screen_id)
        .component(&component.component_id)
        .location(file, line, column)
}

fn terminology(
    contract: &Contract,
    screen: &Screen,
    component: &Component,
    out: &mut Vec<Diagnostic>,
) {
    let Some(text) = component.visible_text.as_deref() else {
        return;
    };
    for term in &contract.terminology.deny_terms {
        let hit = match term.match_mode {
            MatchMode::Exact => text.trim() == term.term,
            MatchMode::Contains => text.contains(&term.term),
        };
        if hit {
            let expected = term
                .replacement
                .clone()
                .unwrap_or_else(|| format!("avoid {:?}", term.term));
            out.push(
                location(
                    Diagnostic::new(
                        "UX-RS-001",
                        contract.severity_for("UX-RS-001"),
                        format!("denied term {:?} used", term.term),
                        Precision::Exact,
                    ),
                    screen,
                    component,
                )
                .contract_ref(&format!("terminology.deny_terms.{}", term.id))
                .expect(&expected)
                .actual(text),
            );
        }
    }
    if let Some(action) = component.action.as_deref() {
        let expected = contract
            .terminology
            .actions
            .iter()
            .find(|item| {
                item.action == action
                    && (item.screen_types.is_empty()
                        || item.screen_types.iter().any(|ty| ty == &screen.screen_type))
            })
            .map(|item| item.label.clone());
        if let Some(expected) = expected {
            if text.trim() != expected {
                out.push(
                    location(
                        Diagnostic::new(
                            "UX-RS-001",
                            contract.severity_for("UX-RS-001"),
                            format!("action {action:?} uses an unexpected label"),
                            Precision::Exact,
                        ),
                        screen,
                        component,
                    )
                    .contract_ref("terminology.actions")
                    .expect(&expected)
                    .actual(text),
                );
            }
        }
    }
}

fn tokens(contract: &Contract, screen: &Screen, component: &Component, out: &mut Vec<Diagnostic>) {
    for reference in &component.design_tokens {
        if let Err(message) = contract.tokens.resolve(reference) {
            out.push(
                location(
                    Diagnostic::new(
                        "UX-RS-002",
                        contract.severity_for("UX-RS-002"),
                        format!("invalid design token reference: {message}"),
                        Precision::Exact,
                    ),
                    screen,
                    component,
                )
                .contract_ref("tokens")
                .expect("a defined token")
                .actual(reference),
            );
        }
    }
    if contract.tokens.forbid_raw_values {
        for (attribute, value) in [
            ("foreground", component.foreground.as_deref()),
            ("background", component.background.as_deref()),
            ("spacing", component.spacing.as_deref()),
            ("font_family", component.font_family.as_deref()),
        ] {
            if let Some(value) = value {
                if contract.tokens.resolve(value).is_ok() {
                    continue;
                }
                out.push(
                    location(
                        Diagnostic::new(
                            "UX-RS-002",
                            contract.severity_for("UX-RS-002"),
                            format!("raw {attribute} value is forbidden; use a design token"),
                            Precision::Exact,
                        ),
                        screen,
                        component,
                    )
                    .contract_ref("tokens.forbid_raw_values")
                    .expect("a design token")
                    .actual(value),
                );
            }
        }
        if let Some(size) = component.font_size {
            out.push(
                location(
                    Diagnostic::new(
                        "UX-RS-002",
                        contract.severity_for("UX-RS-002"),
                        "raw font_size value is forbidden; use a design token",
                        Precision::Exact,
                    ),
                    screen,
                    component,
                )
                .contract_ref("tokens.forbid_raw_values")
                .expect("a design token")
                .actual(&size.to_string()),
            );
        }
    }
}

fn palette(contract: &Contract, screen: &Screen, component: &Component, out: &mut Vec<Diagnostic>) {
    if contract.palette.allowed_colors.is_empty() {
        return;
    }
    let allowed: BTreeSet<String> = contract
        .palette
        .allowed_colors
        .iter()
        .filter_map(|color| {
            parse_hex_color(color).map(|(r, g, b)| format!("#{r:02X}{g:02X}{b:02X}"))
        })
        .collect();
    for (attribute, value) in [
        ("foreground", component.foreground.as_deref()),
        ("background", component.background.as_deref()),
    ] {
        let Some(value) = value else { continue };
        match parse_hex_color(value) {
            Some((r, g, b)) => {
                let normalized = format!("#{r:02X}{g:02X}{b:02X}");
                if !allowed.contains(&normalized) {
                    out.push(
                        location(
                            Diagnostic::new(
                                "UX-RS-003",
                                contract.severity_for("UX-RS-003"),
                                format!("{attribute} colour is outside the allowed palette"),
                                Precision::Exact,
                            ),
                            screen,
                            component,
                        )
                        .contract_ref("palette.allowed_colors")
                        .expect(&allowed.iter().cloned().collect::<Vec<_>>().join(", "))
                        .actual(&normalized),
                    );
                }
            }
            None => out.push(unresolved_diagnostic(
                contract,
                screen,
                component,
                &format!("{attribute} colour {value:?} is not an opaque #RRGGBB value"),
                "palette.allowed_colors",
            )),
        }
    }
}

fn spacing_and_font(
    contract: &Contract,
    screen: &Screen,
    component: &Component,
    out: &mut Vec<Diagnostic>,
) {
    if !contract.spacing.allowed.is_empty() {
        if let Some(spacing) = component.spacing.as_deref() {
            let effective = contract
                .tokens
                .resolve(spacing)
                .map(|(_, token)| token.value.clone())
                .unwrap_or_else(|_| spacing.to_string());
            if !contract
                .spacing
                .allowed
                .iter()
                .any(|item| item == &effective)
            {
                out.push(
                    location(
                        Diagnostic::new(
                            "UX-RS-004",
                            contract.severity_for("UX-RS-004"),
                            "spacing is not an allowed value",
                            Precision::Exact,
                        ),
                        screen,
                        component,
                    )
                    .contract_ref("spacing.allowed")
                    .expect(&contract.spacing.allowed.join(", "))
                    .actual(&effective),
                );
            }
        }
    }
    if let Some(size) = component.font_size {
        if !contract.typography.allowed_sizes.is_empty()
            && !contract
                .typography
                .allowed_sizes
                .iter()
                .any(|allowed| (allowed - size).abs() < f64::EPSILON)
        {
            out.push(
                location(
                    Diagnostic::new(
                        "UX-RS-004",
                        contract.severity_for("UX-RS-004"),
                        "font size is not allowed",
                        Precision::Exact,
                    ),
                    screen,
                    component,
                )
                .contract_ref("typography.allowed_sizes")
                .expect(
                    &contract
                        .typography
                        .allowed_sizes
                        .iter()
                        .map(f64::to_string)
                        .collect::<Vec<_>>()
                        .join(", "),
                )
                .actual(&size.to_string()),
            );
        }
    }
    if let Some(family) = component.font_family.as_deref() {
        if let Some(denied) = contract
            .typography
            .denied_families
            .iter()
            .find(|denied| denied.eq_ignore_ascii_case(family))
        {
            out.push(
                location(
                    Diagnostic::new(
                        "UX-RS-004",
                        contract.severity_for("UX-RS-004"),
                        "font family is denied",
                        Precision::Exact,
                    ),
                    screen,
                    component,
                )
                .contract_ref("typography.denied_families")
                .expect("an allowed font family")
                .actual(denied),
            );
        }
    }
}

fn accessible_name(
    contract: &Contract,
    screen: &Screen,
    component: &Component,
    out: &mut Vec<Diagnostic>,
) {
    let Some(role) = component.role.as_deref() else {
        if is_interactive_type(&component.component_type)
            && (!contract.accessibility.roles_requiring_name.is_empty()
                || !contract
                    .accessibility
                    .roles_requiring_description
                    .is_empty())
        {
            out.push(unresolved_diagnostic(
                contract,
                screen,
                component,
                "role is not declared for an interactive component; accessibility cannot be checked",
                "accessibility.roles_requiring_name",
            ));
        }
        return;
    };
    let missing_name = contract
        .accessibility
        .roles_requiring_name
        .iter()
        .any(|item| item == role)
        && component
            .accessible_name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .is_none();
    if missing_name {
        out.push(
            location(
                Diagnostic::new(
                    "UX-RS-005",
                    contract.severity_for("UX-RS-005"),
                    format!("role {role:?} requires an accessible name"),
                    Precision::Exact,
                ),
                screen,
                component,
            )
            .contract_ref("accessibility.roles_requiring_name")
            .expect("a non-empty accessible_name")
            .actual("missing"),
        );
    }
    let missing_description = contract
        .accessibility
        .roles_requiring_description
        .iter()
        .any(|item| item == role)
        && component
            .accessible_description
            .as_deref()
            .map(str::trim)
            .filter(|description| !description.is_empty())
            .is_none();
    if missing_description {
        out.push(
            location(
                Diagnostic::new(
                    "UX-RS-005",
                    contract.severity_for("UX-RS-005"),
                    format!("role {role:?} requires an accessible description"),
                    Precision::Exact,
                ),
                screen,
                component,
            )
            .contract_ref("accessibility.roles_requiring_description")
            .expect("a non-empty accessible_description")
            .actual("missing"),
        );
    }
}

fn contrast(
    contract: &Contract,
    screen: &Screen,
    component: &Component,
    out: &mut Vec<Diagnostic>,
) {
    let Some(minimum) = contract.accessibility.min_contrast_ratio else {
        return;
    };
    let foreground = component.foreground.as_deref();
    let background = component.background.as_deref();
    match (foreground, background) {
        (Some(fg), Some(bg)) => match (parse_hex_color(fg), parse_hex_color(bg)) {
            (Some(fg), Some(bg)) => {
                let ratio = contrast_ratio(fg, bg);
                if ratio + f64::EPSILON < minimum {
                    out.push(
                        location(
                            Diagnostic::new(
                                "UX-RS-006",
                                contract.severity_for("UX-RS-006"),
                                format!("contrast ratio {ratio:.2} is below the minimum {minimum}"),
                                Precision::Derived,
                            ),
                            screen,
                            component,
                        )
                        .contract_ref("accessibility.min_contrast_ratio")
                        .expect(&format!(">= {minimum}"))
                        .actual(&format!("{ratio:.2}")),
                    );
                }
            }
            _ => out.push(unresolved_diagnostic(
                contract,
                screen,
                component,
                "contrast cannot be computed: a colour is not opaque #RRGGBB",
                "accessibility.min_contrast_ratio",
            )),
        },
        (Some(_), None) | (None, Some(_)) => out.push(unresolved_diagnostic(
            contract,
            screen,
            component,
            "contrast cannot be computed: only one of foreground/background is known",
            "accessibility.min_contrast_ratio",
        )),
        (None, None) => {}
    }
}

fn relative_luminance((r, g, b): (u8, u8, u8)) -> f64 {
    fn channel(value: u8) -> f64 {
        let value = value as f64 / 255.0;
        if value <= 0.03928 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

pub fn contrast_ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (lighter, darker) = if la > lb { (la, lb) } else { (lb, la) };
    (lighter + 0.05) / (darker + 0.05)
}

fn component_rules(
    contract: &Contract,
    screen: &Screen,
    component: &Component,
    out: &mut Vec<Diagnostic>,
) {
    if contract
        .components
        .deny
        .iter()
        .any(|item| item == &component.component_type)
    {
        out.push(
            location(
                Diagnostic::new(
                    "UX-RS-007",
                    contract.severity_for("UX-RS-007"),
                    "component type is denied",
                    Precision::Exact,
                ),
                screen,
                component,
            )
            .contract_ref("components.deny")
            .expect("an allowed component")
            .actual(&component.component_type),
        );
    }
    if let Some(rules) = contract.screen_types.get(&screen.screen_type) {
        if rules
            .forbidden_components
            .iter()
            .any(|item| item == &component.component_type)
        {
            out.push(
                location(
                    Diagnostic::new(
                        "UX-RS-007",
                        contract.severity_for("UX-RS-007"),
                        "component type is forbidden for this screen type",
                        Precision::Exact,
                    ),
                    screen,
                    component,
                )
                .contract_ref(&format!(
                    "screen_types.{}.forbidden_components",
                    screen.screen_type
                ))
                .actual(&component.component_type),
            );
        }
    }
}

fn action_rules(contract: &Contract, screen: &Screen, out: &mut Vec<Diagnostic>) {
    let Some(rules) = contract.screen_types.get(&screen.screen_type) else {
        // Required components on a screen with no type rules are still checked.
        required_components(contract, screen, None, out);
        return;
    };
    let present = screen.actions();
    for action in &rules.required_actions {
        if !present.contains(action.as_str()) {
            out.push(
                Diagnostic::new(
                    "UX-RS-008",
                    contract.severity_for("UX-RS-008"),
                    format!("required action {action:?} is missing"),
                    Precision::Exact,
                )
                .screen(&screen.screen_id)
                .location(screen.source_file.as_deref(), None, None)
                .contract_ref(&format!(
                    "screen_types.{}.required_actions",
                    screen.screen_type
                ))
                .expect(action)
                .actual("missing"),
            );
        }
    }
    for component in &screen.components {
        if let Some(action) = component.action.as_deref() {
            if rules.forbidden_actions.iter().any(|item| item == action) {
                out.push(
                    location(
                        Diagnostic::new(
                            "UX-RS-008",
                            contract.severity_for("UX-RS-008"),
                            format!("action {action:?} is forbidden for this screen type"),
                            Precision::Exact,
                        ),
                        screen,
                        component,
                    )
                    .contract_ref(&format!(
                        "screen_types.{}.forbidden_actions",
                        screen.screen_type
                    ))
                    .actual(action),
                );
            }
        }
    }
    if !rules.action_order.is_empty() {
        let mut indexed = Vec::new();
        let mut missing = Vec::new();
        let mut ambiguous = Vec::new();
        for action in &rules.action_order {
            let matches: Vec<&Component> = screen
                .components
                .iter()
                .filter(|component| component.action.as_deref() == Some(action.as_str()))
                .collect();
            match matches.as_slice() {
                [component] => match component.tab_index {
                    Some(index) => {
                        indexed.push((index, action.clone(), component.component_id.clone()))
                    }
                    None => missing.push(action.clone()),
                },
                [] => missing.push(action.clone()),
                _ => ambiguous.push(action.clone()),
            }
        }
        if !ambiguous.is_empty() {
            out.push(
                Diagnostic::new(
                    "UX-RS-012",
                    contract.severity_for("UX-RS-012"),
                    format!(
                        "action order cannot be verified; multiple components for {ambiguous:?}"
                    ),
                    Precision::Unresolved,
                )
                .screen(&screen.screen_id)
                .location(screen.source_file.as_deref(), None, None)
                .contract_ref(&format!("screen_types.{}.action_order", screen.screen_type)),
            );
        } else if !missing.is_empty() {
            out.push(
                Diagnostic::new(
                    "UX-RS-012",
                    contract.severity_for("UX-RS-012"),
                    format!(
                        "action order cannot be verified; missing tab index or component for {missing:?}"
                    ),
                    Precision::Unresolved,
                )
                .screen(&screen.screen_id)
                .location(screen.source_file.as_deref(), None, None)
                .contract_ref(&format!("screen_types.{}.action_order", screen.screen_type)),
            );
        } else {
            indexed.sort();
            let actual: Vec<String> = indexed
                .iter()
                .map(|(_, action, _)| action.clone())
                .collect();
            if actual != rules.action_order {
                out.push(
                    Diagnostic::new(
                        "UX-RS-008",
                        contract.severity_for("UX-RS-008"),
                        "action order differs from the contract",
                        Precision::Derived,
                    )
                    .screen(&screen.screen_id)
                    .location(screen.source_file.as_deref(), None, None)
                    .contract_ref(&format!("screen_types.{}.action_order", screen.screen_type))
                    .expect(&rules.action_order.join(", "))
                    .actual(&actual.join(", ")),
                );
            }
        }
    }
    required_components(contract, screen, Some(rules), out);
}

fn required_components(
    contract: &Contract,
    screen: &Screen,
    rules: Option<&ui_ux_contract::ScreenTypeRules>,
    out: &mut Vec<Diagnostic>,
) {
    let present: BTreeSet<&str> = screen
        .components
        .iter()
        .map(|component| component.component_type.as_str())
        .collect();
    let mut required: BTreeSet<String> = BTreeSet::new();
    if let Some(rules) = rules {
        required.extend(rules.required_components.iter().cloned());
    }
    for item in &contract.components.require {
        if item.screen_types.is_empty()
            || item.screen_types.iter().any(|ty| ty == &screen.screen_type)
        {
            required.insert(item.component.clone());
        }
    }
    for component in required {
        if !present.contains(component.as_str()) {
            out.push(
                Diagnostic::new(
                    "UX-RS-007",
                    contract.severity_for("UX-RS-007"),
                    format!("required component {component:?} is missing"),
                    Precision::Exact,
                )
                .screen(&screen.screen_id)
                .location(screen.source_file.as_deref(), None, None)
                .contract_ref("components.require / screen_types.required_components")
                .expect(&component)
                .actual("missing"),
            );
        }
    }
}

fn destructive(
    contract: &Contract,
    screen: &Screen,
    component: &Component,
    out: &mut Vec<Diagnostic>,
) {
    if !contract.destructive.require_confirmation {
        return;
    }
    let action_is_destructive = component
        .action
        .as_deref()
        .map(|action| {
            contract
                .destructive
                .actions
                .iter()
                .any(|item| item == action)
        })
        .unwrap_or(false);
    if action_is_destructive {
        match component.destructive_action {
            None => {
                out.push(unresolved_diagnostic(
                    contract,
                    screen,
                    component,
                    "destructive_action is not declared for a destructive action",
                    "destructive.actions",
                ));
                return;
            }
            Some(false) => {
                out.push(
                    location(
                        Diagnostic::new(
                            "UX-RS-009",
                            contract.severity_for("UX-RS-009"),
                            "a contract-destructive action is declared as non-destructive",
                            Precision::Exact,
                        ),
                        screen,
                        component,
                    )
                    .contract_ref("destructive.actions")
                    .expect("destructive_action = true")
                    .actual("destructive_action = false"),
                );
                return;
            }
            Some(true) => {}
        }
    }
    if component.destructive_action != Some(true) {
        return;
    }
    match &component.confirmation {
        None => {
            if component.provenance == Provenance::SourceCode {
                out.push(unresolved_diagnostic(
                    contract,
                    screen,
                    component,
                    "confirmation for the destructive action cannot be verified from the designer file",
                    "destructive.require_confirmation",
                ));
            } else {
                out.push(
                    location(
                        Diagnostic::new(
                            "UX-RS-009",
                            contract.severity_for("UX-RS-009"),
                            "destructive action has no declared confirmation",
                            Precision::Exact,
                        ),
                        screen,
                        component,
                    )
                    .contract_ref("destructive.require_confirmation")
                    .expect("confirmation.declared = true")
                    .actual("missing"),
                );
            }
        }
        Some(confirmation) if !confirmation.declared => out.push(
            location(
                Diagnostic::new(
                    "UX-RS-009",
                    contract.severity_for("UX-RS-009"),
                    "destructive action confirmation is declared as absent",
                    Precision::Exact,
                ),
                screen,
                component,
            )
            .contract_ref("destructive.require_confirmation")
            .expect("confirmation.declared = true")
            .actual("declared = false"),
        ),
        Some(confirmation) if confirmation.evidence.is_none() => out.push(unresolved_diagnostic(
            contract,
            screen,
            component,
            "confirmation is declared without evidence",
            "destructive.require_confirmation",
        )),
        Some(_) => {}
    }
}

fn keyboard(contract: &Contract, screen: &Screen, out: &mut Vec<Diagnostic>) {
    if contract.keyboard.unique_tab_index {
        let mut seen: BTreeMap<i64, &Component> = BTreeMap::new();
        for component in &screen.components {
            let Some(index) = component.tab_index else {
                continue;
            };
            if let Some(previous) = seen.insert(index, component) {
                out.push(
                    location(
                        Diagnostic::new(
                            "UX-RS-010",
                            contract.severity_for("UX-RS-010"),
                            format!(
                                "duplicate tab index {index} (also used by {})",
                                previous.component_id
                            ),
                            Precision::Exact,
                        ),
                        screen,
                        component,
                    )
                    .contract_ref("keyboard.unique_tab_index")
                    .expect("a unique tab index")
                    .actual(&index.to_string()),
                );
            }
        }
    }
    if contract.keyboard.deny_duplicate_shortcuts {
        let mut seen: BTreeMap<&str, &str> = BTreeMap::new();
        for component in &screen.components {
            let Some(shortcut) = component.shortcut.as_deref() else {
                continue;
            };
            if let Some(previous) = seen.insert(shortcut, &component.component_id) {
                out.push(
                    location(
                        Diagnostic::new(
                            "UX-RS-010",
                            contract.severity_for("UX-RS-010"),
                            format!("duplicate shortcut {shortcut:?} (also used by {previous})"),
                            Precision::Exact,
                        ),
                        screen,
                        component,
                    )
                    .contract_ref("keyboard.deny_duplicate_shortcuts")
                    .expect("a unique shortcut")
                    .actual(shortcut),
                );
            }
        }
    }
    let available: BTreeSet<&str> = screen
        .components
        .iter()
        .filter_map(|component| component.shortcut.as_deref())
        .collect();
    for rule in &contract.keyboard.required_shortcuts {
        if rule.screen_type == screen.screen_type && !available.contains(rule.key.as_str()) {
            out.push(
                Diagnostic::new(
                    "UX-RS-010",
                    contract.severity_for("UX-RS-010"),
                    format!("required shortcut {:?} is missing", rule.key),
                    Precision::Exact,
                )
                .screen(&screen.screen_id)
                .location(screen.source_file.as_deref(), None, None)
                .contract_ref("keyboard.required_shortcuts")
                .expect(&rule.key)
                .actual("missing"),
            );
        }
    }
}

fn unresolved(
    contract: &Contract,
    screen: &Screen,
    component: &Component,
    out: &mut Vec<Diagnostic>,
) {
    for item in &component.unresolved {
        out.push(
            location(
                Diagnostic::new(
                    "UX-RS-012",
                    contract.severity_for("UX-RS-012"),
                    format!("unresolved {}: {}", item.attribute, item.reason),
                    Precision::Unresolved,
                ),
                screen,
                component,
            )
            .contract_ref("strict")
            .actual(&item.reason),
        );
    }
}

fn unresolved_diagnostic(
    contract: &Contract,
    screen: &Screen,
    component: &Component,
    message: &str,
    contract_ref: &str,
) -> Diagnostic {
    location(
        Diagnostic::new(
            "UX-RS-012",
            contract.severity_for("UX-RS-012"),
            message,
            Precision::Unresolved,
        ),
        screen,
        component,
    )
    .contract_ref(contract_ref)
}

fn cross_screen(contract: &Contract, screens: &[Screen], out: &mut Vec<Diagnostic>) {
    let mut groups: BTreeMap<&str, Vec<&Screen>> = BTreeMap::new();
    for screen in screens {
        groups
            .entry(screen.screen_type.as_str())
            .or_default()
            .push(screen);
    }
    for (screen_type, group) in groups {
        if group.len() < 2 {
            continue;
        }
        let union: BTreeSet<String> = group
            .iter()
            .flat_map(|screen| screen.actions().into_iter().map(str::to_string))
            .collect();
        for screen in &group {
            let present = screen.actions();
            for action in &union {
                if !present.contains(action.as_str()) {
                    out.push(
                        Diagnostic::new(
                            "UX-RS-011",
                            contract.severity_for("UX-RS-011"),
                            format!(
                                "action {action:?} is used by other {screen_type} screens but missing here"
                            ),
                            Precision::Derived,
                        )
                        .screen(&screen.screen_id)
                        .location(screen.source_file.as_deref(), None, None)
                        .contract_ref("screen_types")
                        .expect(action)
                        .actual("missing"),
                    );
                }
            }
        }
        if contract.terminology.require_consistent_labels {
            let mut labels: BTreeMap<&str, (&str, &str)> = BTreeMap::new();
            for screen in &group {
                for component in &screen.components {
                    let (Some(action), Some(label)) = (
                        component.action.as_deref(),
                        component.visible_text.as_deref(),
                    ) else {
                        continue;
                    };
                    match labels.get(action) {
                        Some((expected, screen_id)) if *expected != label => out.push(
                            location(
                                Diagnostic::new(
                                    "UX-RS-011",
                                    contract.severity_for("UX-RS-011"),
                                    format!(
                                    "action {action:?} has different labels in {screen_id} and {}",
                                    screen.screen_id
                                ),
                                    Precision::Exact,
                                ),
                                screen,
                                component,
                            )
                            .contract_ref("terminology.require_consistent_labels")
                            .expect(expected)
                            .actual(label),
                        ),
                        Some(_) => {}
                        None => {
                            labels.insert(action, (label, &screen.screen_id));
                        }
                    }
                }
            }
        }
        let mut action_types: BTreeMap<&str, (&str, &str)> = BTreeMap::new();
        for screen in &group {
            for component in &screen.components {
                let Some(action) = component.action.as_deref() else {
                    continue;
                };
                match action_types.get(action) {
                    Some((expected, screen_id))
                        if *expected != component.component_type.as_str() =>
                    {
                        out.push(
                            location(
                                Diagnostic::new(
                                    "UX-RS-011",
                                    contract.severity_for("UX-RS-011"),
                                    format!(
                                        "action {action:?} uses different component types in {screen_id} and {}",
                                        screen.screen_id
                                    ),
                                    Precision::Exact,
                                ),
                                screen,
                                component,
                            )
                            .contract_ref("screen_types")
                            .expect(expected)
                            .actual(&component.component_type),
                        );
                    }
                    Some(_) => {}
                    None => {
                        action_types.insert(action, (&component.component_type, &screen.screen_id));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_bounds() {
        assert!(((contrast_ratio((0, 0, 0), (255, 255, 255)) - 21.0).abs() < 1e-6));
        assert!(((contrast_ratio((255, 255, 255), (255, 255, 255)) - 1.0).abs() < 1e-6));
    }
}

#[cfg(test)]
mod regression_tests {
    use super::*;
    use crate::model::{Component, Provenance, Screen};
    use ui_ux_contract::Contract;

    fn contract(extra: &str) -> Contract {
        let text = format!(
            r#"{{"schema_version":1,"include":["**/*.ui.json"],"frameworks":["ui-model-json"]{extra}}}"#
        );
        Contract::parse_str(&text).unwrap()
    }

    fn screen(screen_id: &str, screen_type: &str, components: Vec<Component>) -> Screen {
        Screen {
            screen_id: screen_id.into(),
            screen_type: screen_type.into(),
            source_file: None,
            components,
        }
    }

    fn component(id: &str, ty: &str) -> Component {
        Component {
            component_id: id.into(),
            component_type: ty.into(),
            provenance: Provenance::DeclaredModel,
            ..Component::default()
        }
    }

    #[test]
    fn destructive_action_false_does_not_bypass_ux_rs_009() {
        let contract =
            contract(r#","destructive":{"actions":["delete"],"require_confirmation":true}"#);
        let mut delete = component("btnDelete", "Button");
        delete.action = Some("delete".into());
        delete.destructive_action = Some(false);
        let diagnostics = evaluate(&contract, &[screen("S", "list", vec![delete])], &[]);
        assert!(diagnostics.iter().any(|item| item.rule_id == "UX-RS-009"));
    }

    #[test]
    fn consistent_label_check_respects_the_contract_flag() {
        for (flag, expected) in [(false, false), (true, true)] {
            let contract = contract(&format!(
                r#","terminology":{{"require_consistent_labels":{flag}}}"#
            ));
            let mut first = component("a", "Button");
            first.action = Some("search".into());
            first.visible_text = Some("検索".into());
            let mut second = component("b", "Button");
            second.action = Some("search".into());
            second.visible_text = Some("探す".into());
            let diagnostics = evaluate(
                &contract,
                &[
                    screen("ScreenA", "list", vec![first]),
                    screen("ScreenB", "list", vec![second]),
                ],
                &[],
            );
            assert_eq!(
                diagnostics.iter().any(|item| item.rule_id == "UX-RS-011"),
                expected,
                "flag={flag}"
            );
        }
    }

    #[test]
    fn action_type_consistency_survives_label_flag_false() {
        let contract = contract(r#","terminology":{"require_consistent_labels":false}"#);
        let mut button = component("a", "Button");
        button.action = Some("search".into());
        button.visible_text = Some("検索".into());
        let mut textbox = component("b", "TextBox");
        textbox.action = Some("search".into());
        textbox.visible_text = Some("検索".into());
        let diagnostics = evaluate(
            &contract,
            &[
                screen("ScreenA", "list", vec![button]),
                screen("ScreenB", "list", vec![textbox]),
            ],
            &[],
        );
        assert!(diagnostics
            .iter()
            .any(|item| item.rule_id == "UX-RS-011" && item.message.contains("component types")));
    }

    #[test]
    fn raw_value_rule_accepts_resolved_token_references() {
        let contract = contract(
            r#","tokens":{"spacing":{"sm":{"value":"8"}},"forbid_raw_values":true},"spacing":{"allowed":["8"]}"#,
        );
        let mut spaced = component("panel", "Panel");
        spaced.spacing = Some("spacing:sm".into());
        let diagnostics = evaluate(&contract, &[screen("S", "list", vec![spaced])], &[]);
        assert!(!diagnostics.iter().any(|item| item.rule_id == "UX-RS-002"));

        let mut raw = component("panel2", "Panel");
        raw.font_size = Some(12.0);
        let diagnostics = evaluate(&contract, &[screen("S", "list", vec![raw])], &[]);
        assert!(diagnostics.iter().any(|item| item.rule_id == "UX-RS-002"));
    }

    #[test]
    fn missing_role_on_interactive_component_is_unresolved() {
        let contract = contract(r#","accessibility":{"roles_requiring_name":["button"]}"#);
        let diagnostics = evaluate(
            &contract,
            &[screen("S", "list", vec![component("btn", "Button")])],
            &[],
        );
        assert!(diagnostics
            .iter()
            .any(|item| item.rule_id == "UX-RS-012" && item.precision == Precision::Unresolved));
    }

    #[test]
    fn ambiguous_action_order_is_unresolved() {
        let contract = contract(
            r#","terminology":{"actions":[{"action":"search","label":"検索"}]},"screen_types":{"list":{"action_order":["search"]}}"#,
        );
        let mut first = component("a", "Button");
        first.action = Some("search".into());
        first.tab_index = Some(1);
        let mut second = component("b", "Button");
        second.action = Some("search".into());
        second.tab_index = Some(2);
        let diagnostics = evaluate(&contract, &[screen("S", "list", vec![first, second])], &[]);
        assert!(
            diagnostics
                .iter()
                .any(|item| item.rule_id == "UX-RS-012"
                    && item.message.contains("multiple components")),
            "{diagnostics:#?}"
        );
    }
}
