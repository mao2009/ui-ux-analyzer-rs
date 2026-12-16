//! End-to-end CLI contract tests: exit codes, formats and determinism.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn workspace() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn tempdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "uiux-cli-{name}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_in(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ui-ux-analyzer"))
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap()
}

fn run(args: &[&str]) -> Output {
    run_in(&workspace(), args)
}

fn code(output: &Output) -> i32 {
    output.status.code().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn init_then_validate() {
    let dir = tempdir("init");
    let init = run_in(&dir, &["init"]);
    assert_eq!(code(&init), 0, "{}", String::from_utf8_lossy(&init.stderr));
    assert!(dir.join("ui-ux.contract.json").exists());
    let validate = run_in(&dir, &["validate-contract"]);
    assert_eq!(code(&validate), 0);
    let again = run_in(&dir, &["init"]);
    assert_eq!(code(&again), 2, "init must not overwrite without --force");
    let forced = run_in(&dir, &["init", "--force"]);
    assert_eq!(code(&forced), 0);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn clean_project_passes_strict() {
    let output = run(&["check", "--strict"]);
    assert_eq!(
        code(&output),
        0,
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn violations_exit_1_and_formats_agree() {
    let common = [
        "check",
        "--contract",
        "examples/sample-business-ui/ui-ux.contract.json",
    ];
    let human = run(&[&common[..], &["--format", "human"]].concat());
    assert_eq!(code(&human), 1);
    let json = run(&[&common[..], &["--format", "json"]].concat());
    assert_eq!(code(&json), 1);
    let sarif = run(&[&common[..], &["--format", "sarif"]].concat());
    assert_eq!(code(&sarif), 1);

    let json_value: serde_json::Value = serde_json::from_str(&stdout(&json)).unwrap();
    let sarif_value: serde_json::Value = serde_json::from_str(&stdout(&sarif)).unwrap();
    let json_ids: std::collections::BTreeSet<String> = json_value["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["rule_id"].as_str().unwrap().to_string())
        .collect();
    let sarif_ids: std::collections::BTreeSet<String> = sarif_value["runs"][0]["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["ruleId"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(json_ids, sarif_ids);
    assert!(!json_ids.is_empty());
}

#[test]
fn strict_fails_closed_on_unresolved() {
    let dir = tempdir("unresolved");
    std::fs::write(
        dir.join("ui-ux.contract.json"),
        r#"{"schema_version":1,"include":["*.ui.json"],"frameworks":["ui-model-json"]}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("s.ui.json"),
        r#"{"schema_version":1,"screens":[{"screen_id":"S","screen_type":"list","components":[
            {"component_id":"x","component_type":"Button","unresolved":[{"attribute":"text","reason":"dynamic"}]}]}]}"#,
    )
    .unwrap();
    assert_eq!(code(&run_in(&dir, &["check"])), 1);
    assert_eq!(code(&run_in(&dir, &["check", "--strict"])), 2);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn invalid_contract_exits_2() {
    let dir = tempdir("bad-contract");
    let path = dir.join("bad.json");
    std::fs::write(
        &path,
        r#"{"schema_version":1,"include":["**/*.ui.json"],"frameworks":["ui-model-json"],"surprise":true}"#,
    )
    .unwrap();
    let output = run(&["check", "--contract", path.to_str().unwrap(), "--root", "."]);
    assert_eq!(code(&output), 2);
    let validate = run(&["validate-contract", "--contract", path.to_str().unwrap()]);
    assert_eq!(code(&validate), 2);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn output_is_deterministic() {
    let args = [
        "check",
        "--contract",
        "examples/sample-business-ui/ui-ux.contract.json",
        "--format",
        "json",
    ];
    let first = run(&args);
    let second = run(&args);
    assert_eq!(stdout(&first), stdout(&second));
    assert_eq!(code(&first), code(&second));
}

#[test]
fn diff_contract_detects_weakening() {
    let trusted = workspace().join("ui-ux.contract.json");
    let value: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&trusted).unwrap()).unwrap();
    let dir = tempdir("diff");
    let candidate = dir.join("candidate.json");
    let mut weakened = value;
    weakened["accessibility"]["min_contrast_ratio"] = serde_json::Value::from(3.0);
    weakened["destructive"]["require_confirmation"] = serde_json::Value::Bool(false);
    weakened["exceptions"] = serde_json::json!([
        {"rule": "UX-RS-001", "glob": "legacy/**", "reason": "legacy"}
    ]);
    std::fs::write(&candidate, serde_json::to_string_pretty(&weakened).unwrap()).unwrap();
    let output = run(&[
        "diff-contract",
        "--trusted",
        trusted.to_str().unwrap(),
        "--candidate",
        candidate.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(code(&output), 1);
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let kinds: std::collections::BTreeSet<&str> = value["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains("contrast_requirement_lowered"));
    assert!(kinds.contains("confirmation_not_required"));
    assert!(kinds.contains("exception_added"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rules_and_explain() {
    let rules = run(&["rules"]);
    assert_eq!(code(&rules), 0);
    assert!(stdout(&rules).contains("UX-RS-001"));
    let explain = run(&["explain", "UX-RS-006"]);
    assert_eq!(code(&explain), 0);
    assert!(stdout(&explain).contains("Contrast"));
    let unknown = run(&["explain", "UX-RS-999"]);
    assert_eq!(code(&unknown), 2);
}

#[test]
fn sarif_has_all_rule_descriptors() {
    let output = run(&[
        "check",
        "--contract",
        "examples/sample-business-ui/ui-ux.contract.json",
        "--format",
        "sarif",
    ]);
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(value["version"], "2.1.0");
    let rules = value["runs"][0]["tool"]["driver"]["rules"]
        .as_array()
        .unwrap();
    let ids: std::collections::BTreeSet<&str> = rules
        .iter()
        .map(|rule| rule["id"].as_str().unwrap())
        .collect();
    let expected: std::collections::BTreeSet<&str> = ui_ux_analyzer::diagnostic::RULES
        .iter()
        .map(|rule| rule.id)
        .collect();
    assert_eq!(ids, expected);
    assert_eq!(rules.len(), ui_ux_analyzer::diagnostic::RULES.len());
}

#[test]
fn extract_outputs_a_ui_model() {
    let output = run(&["extract"]);
    assert_eq!(
        code(&output),
        0,
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(value["schema_version"], 1);
    assert!(!value["screens"].as_array().unwrap().is_empty());
}

#[test]
fn zero_matched_files_is_not_a_clean_result() {
    let dir = tempdir("zero-files");
    let path = dir.join("contract.json");
    std::fs::write(
        &path,
        r#"{"schema_version":1,"include":["empty/**/*.ui.json"],"frameworks":["ui-model-json"]}"#,
    )
    .unwrap();
    let output = run(&[
        "check",
        "--contract",
        path.to_str().unwrap(),
        "--root",
        ".",
        "--format",
        "json",
    ]);
    assert_eq!(code(&output), 1);
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(value["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["rule_id"] == "UX-RS-012"
            && item["message"]
                .as_str()
                .unwrap()
                .contains("no files matched")));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn unsupported_output_formats_are_explicit_errors() {
    assert_eq!(code(&run(&["rules", "--format", "sarif"])), 2);
    assert_eq!(code(&run(&["extract", "--format", "human"])), 2);
}

#[test]
fn baseline_cannot_turn_unresolved_into_clean() {
    let dir = tempdir("baseline");
    std::fs::write(
        dir.join("ui-ux.contract.json"),
        r#"{"schema_version":1,"include":["*.ui.json"],"frameworks":["ui-model-json"],"baseline":"baseline.json"}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("s.ui.json"),
        r#"{"schema_version":1,"screens":[{"screen_id":"S","screen_type":"list","components":[
            {"component_id":"x","component_type":"Button","unresolved":[{"attribute":"text","reason":"dynamic"}]}]}]}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("baseline.json"),
        r#"{"schema_version":1,"entries":[{"rule_id":"UX-RS-012","screen_id":"S"}]}"#,
    )
    .unwrap();
    let json = run_in(&dir, &["check", "--format", "json"]);
    assert_eq!(code(&json), 1, "suppressed unresolved must not be clean");
    let value: serde_json::Value = serde_json::from_str(&stdout(&json)).unwrap();
    assert_eq!(value["summary"]["diagnostics"], 0);
    let strict = run_in(&dir, &["check", "--strict"]);
    assert_eq!(code(&strict), 2);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn declared_source_file_cannot_select_an_exception() {
    let dir = tempdir("exception-source");
    std::fs::write(
        dir.join("ui-ux.contract.json"),
        r#"{"schema_version":1,"include":["*.ui.json"],"frameworks":["ui-model-json"],
            "accessibility":{"roles_requiring_name":["button"]},
            "exceptions":[{"rule":"UX-RS-005","glob":"legacy/**","reason":"legacy"}]}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("model.ui.json"),
        r#"{"schema_version":1,"screens":[{"screen_id":"S","screen_type":"list","source_file":"legacy/old.ui.json","components":[
            {"component_id":"btn","component_type":"Button","role":"button"}]}]}"#,
    )
    .unwrap();
    let output = run_in(&dir, &["check", "--format", "json"]);
    assert_eq!(code(&output), 1);
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let diagnostics = value["diagnostics"].as_array().unwrap();
    assert!(diagnostics
        .iter()
        .any(|item| item["rule_id"] == "UX-RS-005"));
    assert!(diagnostics
        .iter()
        .all(|item| item["source_file"] == "model.ui.json"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[cfg(unix)]
fn init_refuses_a_symlink() {
    let dir = tempdir("init-symlink");
    let outside = dir.join("outside.json");
    std::os::unix::fs::symlink(&outside, dir.join("ui-ux.contract.json")).unwrap();
    let output = run_in(&dir, &["init"]);
    assert_eq!(code(&output), 2);
    assert!(!outside.exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[cfg(unix)]
fn init_refuses_a_symlinked_parent_directory() {
    let dir = tempdir("init-parent-symlink");
    let outside = dir.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, dir.join("link")).unwrap();
    let output = run_in(&dir, &["init", "--contract", "link/ui-ux.contract.json"]);
    assert_eq!(code(&output), 2);
    assert!(!outside.join("ui-ux.contract.json").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn empty_ui_model_does_not_pass_strict() {
    let dir = tempdir("empty-model");
    std::fs::write(
        dir.join("ui-ux.contract.json"),
        r#"{"schema_version":1,"include":["*.ui.json"],"frameworks":["ui-model-json"]}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("empty.ui.json"),
        r#"{"schema_version":1,"screens":[]}"#,
    )
    .unwrap();
    assert_eq!(code(&run_in(&dir, &["check"])), 1);
    assert_eq!(code(&run_in(&dir, &["check", "--strict"])), 2);

    // A baseline may suppress the issue, but it cannot turn it into a pass.
    std::fs::write(
        dir.join("ui-ux.contract.json"),
        r#"{"schema_version":1,"include":["*.ui.json"],"frameworks":["ui-model-json"],"baseline":"baseline.json"}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("baseline.json"),
        r#"{"schema_version":1,"entries":[{"rule_id":"UX-RS-012"}]}"#,
    )
    .unwrap();
    assert_eq!(code(&run_in(&dir, &["check"])), 1);
    assert_eq!(code(&run_in(&dir, &["check", "--strict"])), 2);
    std::fs::remove_dir_all(dir).unwrap();
}

fn json_stdout(output: &Output) -> serde_json::Value {
    serde_json::from_str(&stdout(output)).unwrap()
}

#[test]
fn json_outcome_reports_pass_and_scope() {
    let output = run(&["check", "--format", "json"]);
    assert_eq!(
        code(&output),
        0,
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value = json_stdout(&output);
    assert_eq!(value["outcome"], "pass");
    assert_eq!(value["summary"]["files"], 1);
    assert_eq!(value["summary"]["targets"], 1);
    assert_eq!(value["summary"]["handled"], 1);
    assert_eq!(value["summary"]["unhandled"], 0);
    assert_eq!(value["scope"]["model_scope"], "declared");
    assert_eq!(
        value["scope"]["declared"]["frameworks"],
        serde_json::json!(["ui-model-json"])
    );
    assert_eq!(
        value["scope"]["available_adapters"],
        serde_json::json!(["ui-model-json"])
    );
    assert_eq!(
        value["scope"]["observed"]["adapters"],
        serde_json::json!(["ui-model-json"])
    );
    assert_eq!(value["scope"]["observed"]["declared_model_files"], 1);
    assert_eq!(value["scope"]["observed"]["source_files"], 0);
}

#[test]
fn json_outcome_reports_violations() {
    let dir = tempdir("outcome-violations");
    std::fs::write(
        dir.join("ui-ux.contract.json"),
        r#"{"schema_version":1,"include":["*.ui.json"],"frameworks":["ui-model-json"],"components":{"deny":["LegacyGrid"]}}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("bad.ui.json"),
        r#"{"schema_version":1,"screens":[{"screen_id":"S","screen_type":"list","components":[{"component_id":"g","component_type":"LegacyGrid"}]}]}"#,
    )
    .unwrap();
    let output = run_in(&dir, &["check", "--format", "json"]);
    assert_eq!(code(&output), 1);
    let value = json_stdout(&output);
    assert_eq!(value["outcome"], "violations");
    assert_eq!(value["summary"]["targets"], 1);
    assert_eq!(value["summary"]["handled"], 1);
    assert_eq!(value["summary"]["unhandled"], 0);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn json_outcome_reports_no_target() {
    let dir = tempdir("outcome-no-target");
    std::fs::write(
        dir.join("ui-ux.contract.json"),
        r#"{"schema_version":1,"include":["empty/**/*.ui.json"],"frameworks":["ui-model-json"]}"#,
    )
    .unwrap();
    let output = run_in(&dir, &["check", "--format", "json"]);
    assert_eq!(code(&output), 1);
    let value = json_stdout(&output);
    assert_eq!(value["outcome"], "no-target");
    assert_eq!(value["summary"]["targets"], 0);
    assert_eq!(value["summary"]["handled"], 0);
    assert_eq!(value["summary"]["unhandled"], 0);
    assert!(value["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["rule_id"] == "UX-RS-012"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn invalid_input_is_unresolved_not_no_target() {
    let dir = tempdir("outcome-invalid-input");
    std::fs::write(
        dir.join("ui-ux.contract.json"),
        r#"{"schema_version":1,"include":["*.ui.json"],"frameworks":["ui-model-json"]}"#,
    )
    .unwrap();
    std::fs::write(dir.join("bad.ui.json"), "{not json").unwrap();
    let output = run_in(&dir, &["check", "--format", "json"]);
    assert_eq!(code(&output), 1);
    let value = json_stdout(&output);
    assert_eq!(value["outcome"], "unresolved");
    assert_ne!(value["outcome"], "no-target");
    assert_eq!(value["summary"]["targets"], 1);
    assert_eq!(value["summary"]["handled"], 1);
    assert_eq!(code(&run_in(&dir, &["check", "--strict"])), 2);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn empty_model_is_unresolved_not_no_target() {
    let dir = tempdir("outcome-empty-model");
    std::fs::write(
        dir.join("ui-ux.contract.json"),
        r#"{"schema_version":1,"include":["*.ui.json"],"frameworks":["ui-model-json"]}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("empty.ui.json"),
        r#"{"schema_version":1,"screens":[]}"#,
    )
    .unwrap();
    let output = run_in(&dir, &["check", "--format", "json"]);
    assert_eq!(code(&output), 1);
    let value = json_stdout(&output);
    assert_eq!(value["outcome"], "unresolved");
    assert_ne!(value["outcome"], "no-target");
    assert_eq!(value["summary"]["targets"], 1);
    assert_eq!(value["summary"]["handled"], 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn unhandled_input_is_unsupported_adapter_not_no_target() {
    let dir = tempdir("outcome-unsupported");
    std::fs::write(
        dir.join("ui-ux.contract.json"),
        r#"{"schema_version":1,"include":["*.txt"],"frameworks":["ui-model-json"]}"#,
    )
    .unwrap();
    std::fs::write(dir.join("notes.txt"), "hello\n").unwrap();
    let output = run_in(&dir, &["check", "--format", "json"]);
    assert_eq!(code(&output), 1);
    let value = json_stdout(&output);
    assert_eq!(value["outcome"], "unsupported-adapter");
    assert_ne!(value["outcome"], "no-target");
    assert_eq!(value["summary"]["targets"], 1);
    assert_eq!(value["summary"]["handled"], 0);
    assert_eq!(value["summary"]["unhandled"], 1);
    assert_eq!(value["scope"]["model_scope"], "none");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn mixed_handled_and_unhandled_input_is_not_pass() {
    let dir = tempdir("outcome-mixed");
    std::fs::write(
        dir.join("ui-ux.contract.json"),
        r#"{"schema_version":1,"include":["inputs/*"],"frameworks":["ui-model-json"]}"#,
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("inputs")).unwrap();
    std::fs::write(
        dir.join("inputs/good.ui.json"),
        r#"{"schema_version":1,"screens":[{"screen_id":"S","screen_type":"list","components":[]}]}"#,
    )
    .unwrap();
    std::fs::write(dir.join("inputs/notes.txt"), "hello\n").unwrap();

    let output = run_in(&dir, &["check", "--format", "json"]);
    assert_eq!(code(&output), 1);
    let value = json_stdout(&output);
    assert_eq!(value["outcome"], "unresolved");
    assert_ne!(value["outcome"], "pass");
    assert_eq!(value["summary"]["targets"], 2);
    assert_eq!(value["summary"]["handled"], 1);
    assert_eq!(value["summary"]["unhandled"], 1);
    assert!(value["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["rule_id"] == "UX-RS-012"
            && item["precision"] == "unresolved"
            && item["source_file"] == "inputs/notes.txt"));
    assert_eq!(code(&run_in(&dir, &["check", "--strict"])), 2);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn invalid_contract_never_emits_a_json_outcome() {
    let dir = tempdir("outcome-bad-contract");
    let path = dir.join("bad.json");
    std::fs::write(
        &path,
        r#"{"schema_version":1,"include":["**/*.ui.json"],"frameworks":["ui-model-json"],"surprise":true}"#,
    )
    .unwrap();
    let output = run(&[
        "check",
        "--contract",
        path.to_str().unwrap(),
        "--root",
        ".",
        "--format",
        "json",
    ]);
    assert_eq!(code(&output), 2);
    assert!(output.stdout.is_empty(), "no JSON outcome on config errors");
    assert!(!output.stderr.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn strict_no_target_prints_json_then_exits_2() {
    let dir = tempdir("strict-no-target");
    std::fs::write(
        dir.join("ui-ux.contract.json"),
        r#"{"schema_version":1,"include":["empty/**/*.ui.json"],"frameworks":["ui-model-json"]}"#,
    )
    .unwrap();
    let output = run_in(&dir, &["check", "--strict", "--format", "json"]);
    assert_eq!(code(&output), 2);
    let value = json_stdout(&output);
    assert_eq!(value["outcome"], "no-target");
    assert_eq!(value["summary"]["targets"], 0);
    assert!(value["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["rule_id"] == "UX-RS-012"));
    std::fs::remove_dir_all(dir).unwrap();
}
