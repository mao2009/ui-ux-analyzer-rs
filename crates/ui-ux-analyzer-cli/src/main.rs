//! CLI for ui-ux-analyzer-rs.
//!
//! Exit codes:
//! - 0: the requested operation succeeded with no violations
//! - 1: violations were found (including unresolved diagnostics outside strict)
//! - 2: configuration error, unreadable input, or unresolved analysis in strict mode

use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use ui_ux_analyzer::baseline::{self, Baseline};
use ui_ux_analyzer::diagnostic::{self, Diagnostic};
use ui_ux_analyzer::{check_model, has_unresolved, weaken, CheckResult, VERSION};
use ui_ux_contract::Contract;
use ui_ux_model::model::UiModel;
use ui_ux_model::safefs;

mod adapters;
mod render;

const DEFAULT_CONTRACT: &str = include_str!("default_contract.json");

#[derive(Parser)]
#[command(name = "ui-ux-analyzer", version = VERSION, about = "Deterministic UI/UX contract analyzer")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Write a starter UI/UX contract.
    Init {
        #[arg(long, default_value = "ui-ux.contract.json")]
        contract: PathBuf,
        #[arg(long)]
        force: bool,
    },
    /// Load and validate a UI/UX contract.
    ValidateContract {
        #[arg(long, default_value = "ui-ux.contract.json")]
        contract: PathBuf,
    },
    /// Check UI sources and UI models against the contract.
    Check {
        #[arg(long, default_value = "ui-ux.contract.json")]
        contract: PathBuf,
        #[arg(long, default_value = ".")]
        root: PathBuf,
        #[arg(long, value_enum, default_value = "human")]
        format: Format,
        #[arg(long)]
        strict: bool,
    },
    /// Explain a rule.
    Explain { rule_id: String },
    /// List rules.
    Rules {
        #[arg(long, value_enum, default_value = "human")]
        format: Format,
    },
    /// Extract the common UI model from sources.
    Extract {
        #[arg(long, default_value = "ui-ux.contract.json")]
        contract: PathBuf,
        #[arg(long, default_value = ".")]
        root: PathBuf,
        #[arg(long, value_enum, default_value = "json")]
        format: Format,
    },
    /// Compare a trusted contract with a candidate contract.
    DiffContract {
        #[arg(long)]
        trusted: PathBuf,
        #[arg(long)]
        candidate: PathBuf,
        #[arg(long, value_enum, default_value = "human")]
        format: Format,
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Format {
    Human,
    Json,
    Sarif,
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => ExitCode::from(code),
        Err((code, message)) => {
            eprintln!("ui-ux-analyzer: {message}");
            ExitCode::from(code)
        }
    }
}

type CliResult = Result<u8, (u8, String)>;

fn run(cli: Cli) -> CliResult {
    match cli.command {
        Command::Init { contract, force } => cmd_init(&contract, force),
        Command::ValidateContract { contract } => cmd_validate(&contract),
        Command::Check {
            contract,
            root,
            format,
            strict,
        } => cmd_check(&contract, &root, format, strict),
        Command::Explain { rule_id } => cmd_explain(&rule_id),
        Command::Rules { format } => cmd_rules(format),
        Command::Extract {
            contract,
            root,
            format,
        } => cmd_extract(&contract, &root, format),
        Command::DiffContract {
            trusted,
            candidate,
            format,
            root,
        } => cmd_diff(&trusted, &candidate, &root, format),
    }
}

fn ensure_relative(path: &Path) -> Result<(), String> {
    if path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(format!(
            "path must be relative and must not contain '..': {}",
            path.display()
        ));
    }
    Ok(())
}

/// Reads a contract-like JSON file. Absolute paths are read relative to their
/// own parent directory through the same safe reader.
fn read_json(root: &Path, path: &Path) -> Result<String, String> {
    if path.is_absolute() {
        let parent = path
            .parent()
            .ok_or_else(|| format!("invalid path: {}", path.display()))?;
        let name = path
            .file_name()
            .ok_or_else(|| format!("invalid path: {}", path.display()))?;
        safefs::read_text(parent, Path::new(name), safefs::DEFAULT_MAX_BYTES)
            .map_err(|error| error.to_string())
    } else {
        safefs::read_text(root, path, safefs::DEFAULT_MAX_BYTES).map_err(|error| error.to_string())
    }
}

fn load_contract(root: &Path, path: &Path) -> Result<Contract, String> {
    let text = read_json(root, path)?;
    Contract::parse_str(&text).map_err(|error| error.to_string())
}

fn cmd_init(path: &Path, force: bool) -> CliResult {
    ensure_relative(path).map_err(|message| (2, message))?;
    let cwd = std::env::current_dir().map_err(|error| {
        (
            2,
            format!("cannot determine the current directory: {error}"),
        )
    })?;
    safefs::ensure_write_target(&cwd, path)
        .map_err(|error| (2, format!("unsafe write target: {error}")))?;
    match std::fs::symlink_metadata(path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                return Err((
                    2,
                    format!("{} is a symlink or not a regular file", path.display()),
                ));
            }
            if !force {
                return Err((2, format!("{} already exists; use --force", path.display())));
            }
            std::fs::remove_file(path)
                .map_err(|error| (2, format!("cannot replace {}: {error}", path.display())))?;
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err((2, format!("cannot inspect {}: {error}", path.display())));
        }
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|error| (2, format!("cannot create {}: {error}", parent.display())))?;
        }
    }
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| (2, format!("cannot create {}: {error}", path.display())))?;
    use std::io::Write;
    file.write_all(DEFAULT_CONTRACT.as_bytes())
        .map_err(|error| (2, format!("cannot write {}: {error}", path.display())))?;
    eprintln!("ui-ux-analyzer: wrote {}", path.display());
    Ok(0)
}

fn cmd_validate(path: &Path) -> CliResult {
    let root = Path::new(".");
    match load_contract(root, path) {
        Ok(contract) => {
            eprintln!(
                "ui-ux-analyzer: contract is valid (schema_version {}, {} include glob(s), {} screen type(s))",
                contract.schema_version,
                contract.include.len(),
                contract.screen_types.len()
            );
            Ok(0)
        }
        Err(message) => Err((2, format!("invalid contract: {message}"))),
    }
}

fn cmd_check(contract_path: &Path, root: &Path, format: Format, strict: bool) -> CliResult {
    let contract = load_contract(root, contract_path).map_err(|message| (2, message))?;
    let analysis =
        adapters::extract_all(root, &contract).map_err(|error| (2, error.to_string()))?;
    let extraction = analysis.extraction;
    let scope = analysis.scope;
    let diagnostics = check_model(&contract, &extraction.screens, &extraction.issues);
    let mut result = CheckResult {
        diagnostics,
        files: extraction.files,
        screens: extraction.screens.len(),
        components: extraction
            .screens
            .iter()
            .map(|screen| screen.components.len())
            .sum(),
    };
    let mut baseline_outcome = baseline::BaselineOutcome::default();
    if let Some(path) = &contract.baseline {
        let text = read_json(root, Path::new(path))
            .map_err(|message| (2, format!("baseline {path} could not be read: {message}")))?;
        let baseline: Baseline = serde_json::from_str(&text)
            .map_err(|error| (2, format!("baseline {path} is invalid: {error}")))?;
        if baseline.schema_version != baseline::BASELINE_SCHEMA_VERSION {
            return Err((
                2,
                format!(
                    "unsupported baseline schema_version {}",
                    baseline.schema_version
                ),
            ));
        }
        baseline_outcome = baseline::apply(&baseline, &mut result.diagnostics);
        if baseline_outcome.stale_entries > 0 {
            eprintln!(
                "ui-ux-analyzer: {} stale baseline entr(ies)",
                baseline_outcome.stale_entries
            );
        }
    }

    let outcome = render::Outcome::classify(
        scope.targets,
        result.files,
        scope.unhandled,
        &result.diagnostics,
        baseline_outcome.suppressed_unresolved,
    );
    match format {
        Format::Human => render::human(&result.diagnostics),
        Format::Json => render::json(&result, outcome, &scope, &contract),
        Format::Sarif => render::sarif(&result.diagnostics),
    }
    eprintln!(
        "ui-ux-analyzer: {} file(s), {} screen(s), {} component(s), {} diagnostic(s)",
        result.files,
        result.screens,
        result.components,
        result.diagnostics.len()
    );
    if baseline_outcome.suppressed > 0 {
        eprintln!(
            "ui-ux-analyzer: {} diagnostic(s) suppressed by baseline",
            baseline_outcome.suppressed
        );
    }
    if strict && (baseline_outcome.suppressed_unresolved > 0 || has_unresolved(&result.diagnostics))
    {
        return Ok(2);
    }
    if result.diagnostics.is_empty() && baseline_outcome.suppressed_unresolved == 0 {
        Ok(0)
    } else {
        Ok(1)
    }
}

fn cmd_explain(rule_id: &str) -> CliResult {
    let Some(rule) = diagnostic::rule(rule_id) else {
        return Err((2, format!("unknown rule id: {rule_id}")));
    };
    println!("{}: {}", rule.id, rule.title);
    println!();
    println!("{}", rule.summary);
    println!();
    println!("Guarantee: {}", rule.guarantee);
    println!("Remediation: {}", rule.remediation);
    println!("Default severity: {:?}", rule.default_severity);
    Ok(0)
}

fn cmd_rules(format: Format) -> CliResult {
    match format {
        Format::Json => {
            let rules: Vec<_> = diagnostic::RULES
                .iter()
                .map(|rule| {
                    serde_json::json!({
                        "id": rule.id,
                        "title": rule.title,
                        "summary": rule.summary,
                        "remediation": rule.remediation,
                        "default_severity": rule.default_severity,
                        "guarantee": rule.guarantee,
                    })
                })
                .collect();
            println!("{}", serde_json::to_string_pretty(&rules).unwrap());
        }
        Format::Sarif => {
            return Err((2, "rules does not support SARIF".into()));
        }
        Format::Human => {
            for rule in diagnostic::RULES {
                println!("{}  {}", rule.id, rule.title);
            }
        }
    }
    Ok(0)
}

fn cmd_extract(contract_path: &Path, root: &Path, format: Format) -> CliResult {
    let contract = load_contract(root, contract_path).map_err(|message| (2, message))?;
    let analysis =
        adapters::extract_all(root, &contract).map_err(|error| (2, error.to_string()))?;
    let issues = analysis.extraction.issues.clone();
    let model = UiModel::from_screens(analysis.extraction.screens);
    match format {
        Format::Json => {
            println!("{}", serde_json::to_string_pretty(&model).unwrap());
        }
        Format::Human | Format::Sarif => {
            return Err((2, "extract only supports --format json".into()));
        }
    }
    for issue in &issues {
        eprintln!(
            "ui-ux-analyzer: unresolved {}:{}: {}",
            issue.file,
            issue.line.unwrap_or(0),
            issue.message
        );
    }
    if issues.is_empty() {
        Ok(0)
    } else {
        Ok(1)
    }
}

fn cmd_diff(trusted_path: &Path, candidate_path: &Path, root: &Path, format: Format) -> CliResult {
    let trusted = load_contract(root, trusted_path).map_err(|message| (2, message))?;
    let candidate = load_contract(root, candidate_path).map_err(|message| (2, message))?;
    let findings = weaken::diff(&trusted, &candidate);
    match format {
        Format::Json => {
            let diagnostics: Vec<Diagnostic> = findings
                .iter()
                .map(|finding| weaken::to_diagnostic(finding, trusted.severity_for("UX-RS-013")))
                .collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "tool": "ui-ux-analyzer",
                    "version": VERSION,
                    "findings": findings,
                    "diagnostics": diagnostics,
                }))
                .unwrap()
            );
        }
        Format::Sarif => {
            let diagnostics: Vec<Diagnostic> = findings
                .iter()
                .map(|finding| weaken::to_diagnostic(finding, trusted.severity_for("UX-RS-013")))
                .collect();
            render::sarif(&diagnostics);
        }
        Format::Human => {
            for finding in &findings {
                println!(
                    "{}: {} (trusted: {}, candidate: {})",
                    finding.path, finding.message, finding.trusted, finding.candidate
                );
            }
            eprintln!("ui-ux-analyzer: {} weakening(s) detected", findings.len());
        }
    }
    if findings.is_empty() {
        Ok(0)
    } else {
        Ok(1)
    }
}
