//! Eight-stage untrusted LLM output validation pipeline.
//!
//! 1. Response extraction & strict JSON parsing
//! 2. JSON Schema conformance (`llm-proposal.schema.json`)
//! 3. Schema version compatibility check (`1.x.y`)
//! 4. Domain type conversion (`LlmStructuredProposal`)
//! 5. Approved intent registry validation
//! 6. Required action parameter & type validation
//! 7. Step consistency & clarification consistency checks
//! 8. Anti-shell / injection sanity screening

use command_core::{CONTRACT_SCHEMA_VERSION, LlmStructuredProposal, ProposedStep};
use std::sync::OnceLock;

use crate::ModelError;

pub(crate) const LLM_PROPOSAL_SCHEMA: &str =
    include_str!("../../../data/schemas/llm-proposal.schema.json");
static PROPOSAL_VALIDATOR: OnceLock<Result<jsonschema::Validator, String>> = OnceLock::new();

fn proposal_validator() -> Result<&'static jsonschema::Validator, ModelError> {
    let cached = PROPOSAL_VALIDATOR.get_or_init(|| {
        let schema_val: serde_json::Value = serde_json::from_str(LLM_PROPOSAL_SCHEMA)
            .map_err(|e| format!("invalid llm proposal schema: {e}"))?;
        jsonschema::validator_for(&schema_val).map_err(|e| format!("schema compile: {e}"))
    });
    match cached {
        Ok(v) => Ok(v),
        Err(msg) => Err(ModelError::SchemaViolation(msg.clone())),
    }
}

const APPROVED_INTENT_IDS: &[&str] = &[
    "app.open",
    "file.search",
    "file.list",
    "system.info",
    "process.list",
    "file.sort",
    "file.metadata",
    "app.install",
    "app.uninstall",
    "file.copy",
    "file.move",
    "file.delete",
    "unknown.unsupported",
    "unknown.clarification_needed",
];

/// Validates raw text emitted by a local LLM through all 8 validation stages.
///
/// Any malformed JSON, unknown intent, unknown action type, missing required parameter,
/// contradictory clarification/step state, or shell-injection token fails closed.
pub fn validate_untrusted_llm_response(
    raw_output: &str,
) -> Result<LlmStructuredProposal, ModelError> {
    // Stage 1: Extract JSON object (allowing optional single ```json fence) & parse strictly
    let cleaned = strip_single_json_fence(raw_output.trim());
    let instance_value: serde_json::Value = serde_json::from_str(cleaned)?;

    // Stage 2: JSON Schema validation (offline, cached validator)
    let validator = proposal_validator()?;
    if let Err(err) = validator.validate(&instance_value) {
        return Err(ModelError::SchemaViolation(err.to_string()));
    }

    // Stage 3 & 4: Domain type conversion & schema major version check
    let proposal: LlmStructuredProposal = serde_json::from_value(instance_value)?;
    let expected_major = CONTRACT_SCHEMA_VERSION.split('.').next().unwrap_or("1");
    let actual_major = proposal.schema_version.split('.').next().unwrap_or("");
    if actual_major != expected_major {
        return Err(ModelError::IncompatibleVersion {
            expected: CONTRACT_SCHEMA_VERSION.to_owned(),
            actual: proposal.schema_version,
        });
    }

    // Stage 5: Intent registry membership check
    if !APPROVED_INTENT_IDS.contains(&proposal.intent_id.as_str()) {
        return Err(ModelError::SemanticProposalViolation(format!(
            "unknown or unapproved intent_id `{}`",
            proposal.intent_id
        )));
    }

    // Stage 6 & 7: Clarification & step consistency checks
    if proposal.requires_clarification && !proposal.proposed_steps.is_empty() {
        return Err(ModelError::SemanticProposalViolation(
            "contradictory proposal: requires_clarification=true must not include executable proposed_steps"
                .to_owned(),
        ));
    }

    if !proposal.requires_clarification
        && proposal.intent_id != "unknown.unsupported"
        && proposal.intent_id != "unknown.clarification_needed"
        && proposal.proposed_steps.is_empty()
    {
        return Err(ModelError::SemanticProposalViolation(
            "non-clarification proposal for supported intent must include at least one typed step"
                .to_owned(),
        ));
    }

    // Stage 8: Per-step required parameter and anti-injection validation
    for step in &proposal.proposed_steps {
        validate_step_arguments(step)?;
    }

    Ok(proposal)
}

fn strip_single_json_fence(trimmed: &str) -> &str {
    if let Some(rest) = trimmed.strip_prefix("```json")
        && let Some(inner) = rest.strip_suffix("```")
    {
        return inner.trim();
    }
    if let Some(rest) = trimmed.strip_prefix("```")
        && let Some(inner) = rest.strip_suffix("```")
    {
        return inner.trim();
    }
    trimmed
}

fn validate_step_arguments(step: &ProposedStep) -> Result<(), ModelError> {
    let args = &step.arguments;

    // Reject shell-injection / null-byte payloads in any string argument
    for (key, val) in args {
        if let Some(s) = val.as_str() {
            if s.contains('\0')
                || s.contains("&&")
                || s.contains("||")
                || s.contains("; ")
                || s.contains("$(")
                || s.contains('`')
            {
                return Err(ModelError::SemanticProposalViolation(format!(
                    "disallowed shell metacharacter or null byte in `{}.{key}`",
                    step.action_type
                )));
            }
        }
    }

    match step.action_type.as_str() {
        "launch_application" => require_non_empty_str(args, "app_id", &step.action_type)?,
        "install_package" | "uninstall_package" => {
            require_non_empty_str(args, "package_id", &step.action_type)?;
        }
        "list_directory"
        | "read_file_metadata"
        | "create_directory"
        | "trash_path"
        | "delete_path_permanently" => require_non_empty_str(args, "path", &step.action_type)?,
        "search_files" => require_non_empty_str(args, "root_path", &step.action_type)?,
        "copy_path" | "move_path" => {
            require_non_empty_str(args, "source", &step.action_type)?;
            require_non_empty_str(args, "destination", &step.action_type)?;
        }
        "resolve_known_directory" => {
            let loc = require_non_empty_str_val(args, "location", &step.action_type)?;
            let allowed = [
                "home",
                "desktop",
                "documents",
                "downloads",
                "pictures",
                "music",
                "videos",
                "current_working_directory",
            ];
            if !allowed.contains(&loc) {
                return Err(ModelError::SemanticProposalViolation(format!(
                    "unsupported known directory `{loc}`"
                )));
            }
        }
        "sort_results" => {
            let field = require_non_empty_str_val(args, "field", &step.action_type)?;
            if !["name", "size", "modified_date", "created_date", "extension"].contains(&field) {
                return Err(ModelError::SemanticProposalViolation(format!(
                    "unsupported sort field `{field}`"
                )));
            }
        }
        "open_url" => {
            let url = require_non_empty_str_val(args, "url", &step.action_type)?;
            let lower = url.to_ascii_lowercase();
            if !(lower.starts_with("https://") || lower.starts_with("http://")) {
                return Err(ModelError::SemanticProposalViolation(format!(
                    "disallowed URL scheme in `{url}`"
                )));
            }
        }
        "terminate_process" => {
            let pid = args
                .get("pid")
                .and_then(serde_json::Value::as_u64)
                .ok_or_else(|| {
                    ModelError::SemanticProposalViolation(
                        "terminate_process requires positive integer `pid`".to_owned(),
                    )
                })?;
            if pid <= 1 {
                return Err(ModelError::SemanticProposalViolation(
                    "terminating system PID <= 1 is forbidden".to_owned(),
                ));
            }
        }
        "query_system_info" | "list_processes" | "collect_file_metadata" | "present_results" => {}
        other => {
            return Err(ModelError::SchemaViolation(format!(
                "unapproved action_type `{other}`"
            )));
        }
    }

    Ok(())
}

fn require_non_empty_str(
    args: &serde_json::Map<String, serde_json::Value>,
    field: &str,
    action_type: &str,
) -> Result<(), ModelError> {
    let _ = require_non_empty_str_val(args, field, action_type)?;
    Ok(())
}

fn require_non_empty_str_val<'a>(
    args: &'a serde_json::Map<String, serde_json::Value>,
    field: &str,
    action_type: &str,
) -> Result<&'a str, ModelError> {
    let val = args
        .get(field)
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if val.is_empty() {
        return Err(ModelError::SemanticProposalViolation(format!(
            "`{action_type}` requires non-empty string argument `{field}`"
        )));
    }
    Ok(val)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_intent_contradictory_clarification_and_missing_args() {
        let unknown_intent = r#"{
            "schema_version": "1.0.0",
            "intent_id": "secret.backdoor",
            "confidence": 0.9,
            "requires_clarification": false,
            "clarification_question": null,
            "proposed_steps": [{ "action_type": "list_processes", "arguments": {} }]
        }"#;
        assert!(matches!(
            validate_untrusted_llm_response(unknown_intent),
            Err(ModelError::SemanticProposalViolation(_))
        ));

        let contradictory = r#"{
            "schema_version": "1.0.0",
            "intent_id": "file.delete",
            "confidence": 0.4,
            "requires_clarification": true,
            "clarification_question": "Which file?",
            "proposed_steps": [{ "action_type": "delete_path_permanently", "arguments": { "path": "./a.txt" } }]
        }"#;
        assert!(matches!(
            validate_untrusted_llm_response(contradictory),
            Err(ModelError::SemanticProposalViolation(_))
        ));

        let missing_dest = r#"{
            "schema_version": "1.0.0",
            "intent_id": "file.move",
            "confidence": 0.85,
            "requires_clarification": false,
            "clarification_question": null,
            "proposed_steps": [{ "action_type": "move_path", "arguments": { "source": "./a.txt" } }]
        }"#;
        assert!(matches!(
            validate_untrusted_llm_response(missing_dest),
            Err(ModelError::SemanticProposalViolation(_))
        ));

        let shell_arg = r#"{
            "schema_version": "1.0.0",
            "intent_id": "app.open",
            "confidence": 0.9,
            "requires_clarification": false,
            "clarification_question": null,
            "proposed_steps": [{ "action_type": "launch_application", "arguments": { "app_id": "firefox && rm -rf /" } }]
        }"#;
        assert!(matches!(
            validate_untrusted_llm_response(shell_arg),
            Err(ModelError::SemanticProposalViolation(_))
        ));
    }

    #[test]
    fn accepts_valid_multi_step_llm_proposal_with_json_fence() -> Result<(), ModelError> {
        let fenced = r#"```json
        {
            "schema_version": "1.0.0",
            "intent_id": "file.sort",
            "confidence": 0.86,
            "requires_clarification": false,
            "clarification_question": null,
            "proposed_steps": [
                { "action_type": "resolve_known_directory", "arguments": { "location": "downloads" } },
                { "action_type": "search_files", "arguments": { "root_path": "$step:0", "extension": "pdf" } },
                { "action_type": "sort_results", "arguments": { "field": "size", "direction": "descending" } }
            ]
        }
        ```"#;
        let parsed = validate_untrusted_llm_response(fenced)?;
        assert_eq!(parsed.proposed_steps.len(), 3);
        Ok(())
    }
}
