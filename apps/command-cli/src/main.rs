//! CLI presentation layer for Kerno ("Talk naturally. Let your system act.").
//!
//! Boundary rule: `command-cli` depends ONLY on `command-app`, `command-config`,
//! and `command-core`. It never directly imports `command-platform`, `command-executor`,
//! `command-storage`, or `command-llm`.
//!
//! Documented Exit Codes:
//! - `0`: Success (diagnostic, preview, or authorized read-only execution succeeded)
//! - `1`: General input, configuration, storage, model, or runtime error
//! - `2`: Security policy violation, privilege-escalation refusal, or digest/replay rejection
//! - `3`: Explicit interactive user approval required (denied safely in non-interactive mode)
//! - `4`: Clarification required (ambiguous or incomplete request)

use clap::{Parser, Subcommand, ValueEnum};
use command_app::{AppError, CommandApplication};
use command_config::CommandConfig;
use command_core::{
    AuthorizationDecision, ExecutionError, LanguageCode, PolicyViolationKind, RequestSource,
    UserRequest,
};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

const EXIT_OK: u8 = 0;
const EXIT_GENERAL_ERROR: u8 = 1;
const EXIT_POLICY_VIOLATION: u8 = 2;
const EXIT_APPROVAL_REQUIRED: u8 = 3;
const EXIT_CLARIFICATION_REQUIRED: u8 = 4;

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliLang {
    En,
    Fa,
}

impl From<CliLang> for LanguageCode {
    fn from(lang: CliLang) -> Self {
        match lang {
            CliLang::En => Self::English,
            CliLang::Fa => Self::Persian,
        }
    }
}

#[derive(Debug, Parser)]
#[command(
    name = "kerno",
    version,
    about = "Kerno — Universal Natural Language Command Intelligence (Talk naturally. Let your system act.)"
)]
struct Cli {
    /// Optional path to a TOML configuration file.
    #[arg(long, global = true)]
    config: Option<PathBuf>,

    /// Emit machine-readable JSON output.
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    subcommand: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Run the intelligence pipeline and inspect route, entities, confidence, and typed plan.
    Interpret {
        /// Natural-language request in Persian, English, or mixed text.
        request: String,

        /// Optional language hint (`en` or `fa`).
        #[arg(long)]
        lang: Option<CliLang>,
    },

    /// Parse, plan, and security-evaluate a natural-language request (preview only; no execution).
    Plan {
        /// Natural-language request in Persian, English, or mixed text.
        request: String,

        /// Optional language hint (`en` or `fa`).
        #[arg(long)]
        lang: Option<CliLang>,
    },

    /// Generate a zero-mutation dry-run execution preview with trusted registry metadata.
    Preview {
        /// Natural-language request in Persian, English, or mixed text.
        request: String,

        /// Optional language hint (`en` or `fa`).
        #[arg(long)]
        lang: Option<CliLang>,
    },

    /// Execute a request through the non-interactive security-gated coordinator.
    ///
    /// Validated read-only plans execute automatically; any confirmation-required or
    /// destructive plan is refused cleanly with exit code 3 (never silently approved).
    Execute {
        /// Natural-language request in Persian, English, or mixed text.
        request: String,

        /// Optional language hint (`en` or `fa`).
        #[arg(long)]
        lang: Option<CliLang>,

        /// Run in zero-mutation dry-run mode instead of invoking OS adapters.
        #[arg(long)]
        dry_run: bool,

        /// Use an isolated in-memory audit store instead of the configured SQLite database.
        #[arg(long)]
        ephemeral: bool,
    },

    /// Inspect local SQLite execution history and fine-grained audit events.
    History {
        /// Maximum number of records to return.
        #[arg(long, default_value_t = 20)]
        limit: usize,

        /// Display fine-grained lifecycle audit events instead of summary records.
        #[arg(long)]
        events: bool,
    },

    /// Inspect the cross-platform capability matrix and locally detected package managers.
    Capabilities,

    /// Inspect local GGUF model status and offline metadata.
    Model {
        #[command(subcommand)]
        action: ModelCommands,
    },

    /// Validate a Kerno TOML configuration file.
    Config {
        #[command(subcommand)]
        action: ConfigCommands,
    },

    /// Print offline intelligence, security registry, and platform diagnostics.
    Doctor,
}

#[derive(Debug, Subcommand)]
enum ModelCommands {
    /// Show configured local model manifest and verification status.
    Status,

    /// Inspect a local GGUF file header and metadata offline without executing inference.
    Inspect {
        /// Path to a local `.gguf` model artifact.
        #[arg(long)]
        file: PathBuf,
    },
}

#[derive(Debug, Subcommand)]
enum ConfigCommands {
    /// Validate configuration file syntax and security invariants.
    Check {
        /// Path to TOML file (validates defaults if omitted).
        #[arg(long)]
        path: Option<PathBuf>,
    },
}

#[derive(Debug)]
struct CliError {
    code: u8,
    message: String,
}

impl CliError {
    fn general(msg: impl Into<String>) -> Self {
        Self {
            code: EXIT_GENERAL_ERROR,
            message: msg.into(),
        }
    }

    fn from_app_error(err: AppError) -> Self {
        let code = match &err {
            AppError::Execution(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::AmbiguousDestructiveIntent,
                ..
            }) => EXIT_CLARIFICATION_REQUIRED,
            AppError::Execution(
                ExecutionError::UnauthorizedPlan { .. } | ExecutionError::Cancelled,
            ) => EXIT_APPROVAL_REQUIRED,
            AppError::Execution(
                ExecutionError::PolicyViolation { .. }
                | ExecutionError::DigestMismatch { .. }
                | ExecutionError::ApprovalReplayDetected { .. }
                | ExecutionError::ElevationRequired { .. }
                | ExecutionError::UnregisteredAction { .. }
                | ExecutionError::SymlinkEscapeBlocked { .. },
            ) => EXIT_POLICY_VIOLATION,
            _ => EXIT_GENERAL_ERROR,
        };
        Self {
            code,
            message: err.to_string(),
        }
    }
}

fn load_config(path: Option<&PathBuf>) -> Result<CommandConfig, CliError> {
    match path {
        Some(p) => CommandConfig::load_from_file(p).map_err(|e| CliError::general(e.to_string())),
        None => {
            let cfg = CommandConfig::default();
            cfg.validate()
                .map_err(|e| CliError::general(e.to_string()))?;
            Ok(cfg)
        }
    }
}

fn to_json_pretty<T: serde::Serialize>(value: &T) -> Result<String, CliError> {
    serde_json::to_string_pretty(value).map_err(|e| CliError::general(e.to_string()))
}

fn run(cli: Cli) -> Result<u8, CliError> {
    match cli.subcommand {
        Commands::Config {
            action: ConfigCommands::Check { path },
        } => {
            let target = path.as_ref().or(cli.config.as_ref());
            let cfg = load_config(target)?;
            if cli.json {
                println!("{}", to_json_pretty(&cfg)?);
            } else {
                println!(
                    "Kerno configuration valid (offline_only={}, dry_run_default={}, ctx={}, max_steps={}, timeout_ms={}).",
                    cfg.general.offline_only,
                    cfg.general.dry_run_default,
                    cfg.model.context_window,
                    cfg.execution.max_plan_steps,
                    cfg.execution.default_timeout_ms
                );
            }
            Ok(EXIT_OK)
        }
        Commands::Doctor => {
            let cfg = load_config(cli.config.as_ref())?;
            let app = CommandApplication::initialize_native_ephemeral(cfg)
                .map_err(CliError::from_app_error)?;
            let report = app.doctor().map_err(CliError::from_app_error)?;
            if cli.json {
                println!("{}", to_json_pretty(&report)?);
            } else {
                println!("{} v{}", report.product_name, report.app_version);
                println!(
                    "Operating Edition    : {:?}",
                    report.operating_configuration
                );
                println!("Contract Schema      : {}", report.contract_schema_version);
                println!("Platform             : {:?}", report.platform);
                println!("Offline Only         : {}", report.offline_only);
                println!(
                    "Core Intelligence    : READY (NLP + Semantic + Planner + Security + SQLite)"
                );
                println!("Intent Families      : {}", report.intent_registry_count);
                println!("Registered Actions   : {}", report.registered_actions_count);
                println!("Semantic Exemplars   : {}", report.semantic_exemplar_count);
                println!(
                    "Package Managers     : {}",
                    report.package_managers_detected
                );
                println!(
                    "Optional Local AI    : {:?} (not required for Core Edition)",
                    report.model_status.state
                );
            }
            Ok(EXIT_OK)
        }
        Commands::Capabilities => {
            let cfg = load_config(cli.config.as_ref())?;
            let app = CommandApplication::initialize_native_ephemeral(cfg)
                .map_err(CliError::from_app_error)?;
            let capabilities = app.discover_capabilities();
            let managers = app.discover_package_managers();
            if cli.json {
                println!(
                    "{}",
                    to_json_pretty(&serde_json::json!({
                        "capabilities": capabilities,
                        "package_managers": managers,
                    }))?
                );
            } else {
                println!("Kerno Platform Capability Matrix:");
                for cap in &capabilities {
                    println!(
                        "  {:<28} win={:<12} linux={:<12} macos={:<12}",
                        cap.action_id,
                        format!("{:?}", cap.windows),
                        format!("{:?}", cap.linux),
                        format!("{:?}", cap.macos)
                    );
                }
                println!("\nDetected Package Managers:");
                for mgr in &managers {
                    println!(
                        "  {:<10} available={:<5} version={}",
                        mgr.id,
                        mgr.available,
                        mgr.version.as_deref().unwrap_or("n/a")
                    );
                }
            }
            Ok(EXIT_OK)
        }
        Commands::Model { action } => {
            let cfg = load_config(cli.config.as_ref())?;
            let app = CommandApplication::initialize_native_ephemeral(cfg)
                .map_err(CliError::from_app_error)?;
            match action {
                ModelCommands::Status => {
                    let snapshot = app
                        .get_model_manager_snapshot()
                        .map_err(CliError::from_app_error)?;
                    if cli.json {
                        println!("{}", to_json_pretty(&snapshot.optional_ai)?);
                    } else {
                        println!(
                            "Core Edition         : READY (works offline without GGUF/llama.cpp)"
                        );
                        println!("Optional AI State    : {:?}", snapshot.optional_ai.state);
                        println!(
                            "llama.cpp Runtime    : {}",
                            if snapshot.optional_ai.runtime_installed {
                                snapshot
                                    .optional_ai
                                    .runtime_path
                                    .as_deref()
                                    .unwrap_or("detected")
                            } else {
                                "not installed (optional)"
                            }
                        );
                        if let Some(ref ver) = snapshot.optional_ai.runtime_version {
                            println!("Runtime Version      : {ver}");
                        }
                        println!(
                            "Configured Model     : {}",
                            snapshot
                                .optional_ai
                                .model_path
                                .as_deref()
                                .unwrap_or("none configured")
                        );
                        println!(
                            "Inference Ready      : {}",
                            snapshot.optional_ai.inference_ready
                        );
                        println!(
                            "Diagnostics          : {}",
                            snapshot.optional_ai.diagnostic_message
                        );
                    }
                }
                ModelCommands::Inspect { file } => {
                    let summary = app
                        .inspect_gguf_file(&file)
                        .map_err(CliError::from_app_error)?;
                    if cli.json {
                        println!("{}", to_json_pretty(&summary)?);
                    } else {
                        println!("GGUF Version  : v{}", summary.gguf_version);
                        println!(
                            "Architecture  : {}",
                            summary.architecture.as_deref().unwrap_or("unknown")
                        );
                        println!(
                            "Model Name    : {}",
                            summary.model_name.as_deref().unwrap_or("unknown")
                        );
                        println!("Tensors       : {}", summary.tensor_count);
                        println!("Metadata KVs  : {}", summary.metadata_kv_count);
                    }
                }
            }
            Ok(EXIT_OK)
        }
        Commands::Interpret { request, lang } => {
            let cfg = load_config(cli.config.as_ref())?;
            let app =
                CommandApplication::initialize_ephemeral(cfg).map_err(CliError::from_app_error)?;
            let req = UserRequest::new(
                request,
                RequestSource::Cli,
                lang.map(LanguageCode::from),
                std::env::current_dir()
                    .ok()
                    .map(|p| p.display().to_string()),
            )
            .map_err(|e| CliError::general(e.to_string()))?;
            let result = app
                .interpret_request(&req)
                .map_err(CliError::from_app_error)?;
            if cli.json {
                println!("{}", to_json_pretty(&result)?);
            } else {
                println!(
                    "Language   : {:?} (dominant={:?}, dir={:?})",
                    result.language_detection.detected.primary,
                    result.language_detection.dominant_language,
                    result.language_detection.detected.direction
                );
                println!("Route      : {:?}", result.route);
                println!("Status     : {:?}", result.status);
                if let Some(ref plan) = result.plan {
                    println!("Intent     : {} ({:?})", plan.intent.id, plan.intent.family);
                    println!(
                        "Confidence : {:.2} ({:?})",
                        plan.confidence.score.value(),
                        plan.confidence.band
                    );
                    println!("Risk       : {:?}", plan.overall_risk);
                    println!("Steps      : {}", plan.steps.len());
                    for step in &plan.steps {
                        println!("  [{}] {}", step.order, step.preview_description.en);
                    }
                }
                println!("Latency    : {} us", result.metrics.total_us);
            }
            Ok(EXIT_OK)
        }
        Commands::Plan { request, lang } => {
            let cfg = load_config(cli.config.as_ref())?;
            let app =
                CommandApplication::initialize_ephemeral(cfg).map_err(CliError::from_app_error)?;
            let req = UserRequest::new(
                request,
                RequestSource::Cli,
                lang.map(LanguageCode::from),
                std::env::current_dir()
                    .ok()
                    .map(|p| p.display().to_string()),
            )
            .map_err(|e| CliError::general(e.to_string()))?;
            let preview = app.plan_request(&req).map_err(CliError::from_app_error)?;
            if cli.json {
                println!("{}", to_json_pretty(&preview)?);
            } else {
                let plan = &preview.plan_envelope.payload;
                println!(
                    "Language      : {:?}",
                    preview.normalized_request.detected_language.primary
                );
                println!(
                    "Direction     : {:?}",
                    preview.normalized_request.detected_language.direction
                );
                println!("Route         : {:?}", preview.intelligence.route);
                println!(
                    "Intent        : {} ({:?})",
                    plan.intent.id, plan.intent.source_layer
                );
                println!("Steps         : {}", plan.steps.len());
                println!("Risk          : {:?}", plan.overall_risk);
                println!("Authorization : {:?}", preview.authorization.decision);
                println!("Plan Digest   : {}", preview.authorization.plan_digest);
                println!("Notice        : {}", preview.localized_notice);
            }
            Ok(EXIT_OK)
        }
        Commands::Preview { request, lang } => {
            let cfg = load_config(cli.config.as_ref())?;
            let app = CommandApplication::initialize_native_ephemeral(cfg)
                .map_err(CliError::from_app_error)?;
            let req = UserRequest::new(
                request,
                RequestSource::Cli,
                lang.map(LanguageCode::from),
                std::env::current_dir()
                    .ok()
                    .map(|p| p.display().to_string()),
            )
            .map_err(|e| CliError::general(e.to_string()))?;
            let (_plan_preview, report) = app
                .preview_request(&req)
                .map_err(CliError::from_app_error)?;
            if cli.json {
                println!("{}", to_json_pretty(&report)?);
            } else {
                println!("Dry-Run Preview (ZERO OS mutation)");
                println!("Plan Digest       : {}", report.plan_digest);
                println!("Overall Risk      : {:?}", report.overall_risk);
                println!("Policy Decision   : {:?}", report.policy_decision);
                println!("Confirmation Req  : {}", report.requires_confirmation);
                println!("Requires Network  : {}", report.requires_network);
                println!("Requires Privs    : {}", report.requires_privileges);
                for step in &report.steps {
                    println!(
                        "  [{}] {} | risk={:?} | host_supported={} | targets={:?}",
                        step.order,
                        step.action_id,
                        step.risk,
                        step.supported_on_host,
                        step.resolved_targets
                    );
                }
                if !report.unsupported_reasons.is_empty() {
                    println!("Unsupported       : {:?}", report.unsupported_reasons);
                }
            }
            Ok(EXIT_OK)
        }
        Commands::Execute {
            request,
            lang,
            dry_run,
            ephemeral,
        } => {
            let cfg = load_config(cli.config.as_ref())?;
            let app = if ephemeral {
                CommandApplication::initialize_native_ephemeral(cfg)
            } else {
                CommandApplication::initialize(cfg)
            }
            .map_err(CliError::from_app_error)?;

            let req = UserRequest::new(
                request,
                RequestSource::Cli,
                lang.map(LanguageCode::from),
                std::env::current_dir()
                    .ok()
                    .map(|p| p.display().to_string()),
            )
            .map_err(|e| CliError::general(e.to_string()))?;
            let preview = app.plan_request(&req).map_err(CliError::from_app_error)?;

            if preview.authorization.decision == AuthorizationDecision::ClarificationRequired {
                if cli.json {
                    println!(
                        "{}",
                        to_json_pretty(&serde_json::json!({
                            "status": "clarification_required",
                            "exit_code": EXIT_CLARIFICATION_REQUIRED,
                            "notice": preview.localized_notice,
                            "plan_digest": preview.authorization.plan_digest,
                        }))?
                    );
                } else {
                    println!("Clarification required: {}", preview.localized_notice);
                }
                return Ok(EXIT_CLARIFICATION_REQUIRED);
            }

            if dry_run {
                let report = app
                    .dry_run_preview(&preview.plan_envelope.payload)
                    .map_err(CliError::from_app_error)?;
                if cli.json {
                    println!("{}", to_json_pretty(&report)?);
                } else {
                    println!(
                        "Dry-Run Complete (ZERO OS mutation) | risk={:?} | decision={:?}",
                        report.overall_risk, report.policy_decision
                    );
                }
                return Ok(EXIT_OK);
            }

            if preview.authorization.decision == AuthorizationDecision::ConfirmationRequired {
                if cli.json {
                    println!(
                        "{}",
                        to_json_pretty(&serde_json::json!({
                            "status": "approval_required",
                            "executed": false,
                            "exit_code": EXIT_APPROVAL_REQUIRED,
                            "risk": preview.authorization.risk_at_evaluation,
                            "plan_digest": preview.authorization.plan_digest,
                            "reason": "explicit interactive user approval required; non-interactive CLI refused execution",
                        }))?
                    );
                } else {
                    println!(
                        "Approval required (risk={:?}, digest={}). Non-interactive execution refused; no OS changes were made.",
                        preview.authorization.risk_at_evaluation, preview.authorization.plan_digest
                    );
                }
                return Ok(EXIT_APPROVAL_REQUIRED);
            }

            let (result, sm) = app
                .execute_plan_non_interactive(&preview, Arc::new(AtomicBool::new(false)))
                .map_err(CliError::from_app_error)?;
            if cli.json {
                println!(
                    "{}",
                    to_json_pretty(&serde_json::json!({
                        "execution": result,
                        "final_state": sm.state(),
                    }))?
                );
            } else {
                println!(
                    "Execution {:?} (state={:?}, duration={}ms):",
                    result.status,
                    sm.state(),
                    result.duration_ms
                );
                for step in &result.step_results {
                    println!(
                        "  [{}] ok={} | {}",
                        step.order, step.succeeded, step.summary
                    );
                }
            }
            Ok(EXIT_OK)
        }
        Commands::History { limit, events } => {
            let cfg = load_config(cli.config.as_ref())?;
            let app = CommandApplication::initialize(cfg).map_err(CliError::from_app_error)?;
            if events {
                let items = app
                    .list_audit_events(limit)
                    .map_err(CliError::from_app_error)?;
                if cli.json {
                    println!("{}", to_json_pretty(&items)?);
                } else {
                    println!("Audit Events ({}):", items.len());
                    for ev in &items {
                        println!(
                            "  {} | {:?} | action={} | {}",
                            ev.timestamp,
                            ev.kind,
                            ev.action_id.as_deref().unwrap_or("-"),
                            ev.outcome_summary
                        );
                    }
                }
            } else {
                let items = app.list_history(limit).map_err(CliError::from_app_error)?;
                if cli.json {
                    println!("{}", to_json_pretty(&items)?);
                } else {
                    println!("Audit Records ({}):", items.len());
                    for rec in &items {
                        println!(
                            "  {} | lang={:?} | decision={:?} | {}",
                            rec.timestamp,
                            rec.detected_language,
                            rec.authorization_decision,
                            rec.request_redacted
                        );
                    }
                }
            }
            Ok(EXIT_OK)
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            eprintln!("error (exit {}): {}", err.code, err.message);
            ExitCode::from(err.code)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_stage5_cli_subcommands_and_flags() {
        assert!(Cli::try_parse_from(["kerno", "--json", "doctor"]).is_ok());
        assert!(Cli::try_parse_from(["kerno", "--json", "capabilities"]).is_ok());
        assert!(Cli::try_parse_from(["kerno", "history", "--limit", "5", "--events"]).is_ok());
        assert!(Cli::try_parse_from(["kerno", "model", "inspect", "--file", "test.gguf"]).is_ok());
        assert!(
            Cli::try_parse_from([
                "kerno",
                "--json",
                "execute",
                "Delete report.pdf",
                "--ephemeral",
            ])
            .is_ok()
        );
        assert!(
            Cli::try_parse_from([
                "kerno",
                "preview",
                "Find all PDF files in my Downloads folder and sort them by size",
            ])
            .is_ok()
        );
        assert!(
            Cli::try_parse_from([
                "kerno",
                "interpret",
                "تمام فایل‌های PDF موجود در درایو D را پیدا کن.",
                "--lang",
                "fa",
            ])
            .is_ok()
        );
        assert!(
            Cli::try_parse_from(["kerno", "plan", "اطلاعات سیستم را نشان بده", "--lang", "fa"])
                .is_ok()
        );
    }
}
