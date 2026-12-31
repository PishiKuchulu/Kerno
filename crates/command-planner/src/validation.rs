//! Multi-stage ActionPlan validation: JSON Schema conformance, dependency DAG
//! integrity, semantic risk consistency, and clarification invariants.

use command_core::{
    ActionPlan, ActionPlanValidation, ExecutionError, PlanStatus, StepId, ValidationIssue,
    ValidationSeverity,
};
use std::collections::HashSet;
use std::sync::OnceLock;

const ACTION_PLAN_SCHEMA: &str = include_str!("../../../data/schemas/action-plan.schema.json");
static PLAN_VALIDATOR: OnceLock<Result<jsonschema::Validator, String>> = OnceLock::new();

fn plan_validator() -> Result<&'static jsonschema::Validator, ExecutionError> {
    let cached = PLAN_VALIDATOR.get_or_init(|| {
        let schema_val: serde_json::Value =
            serde_json::from_str(ACTION_PLAN_SCHEMA).map_err(|e| format!("invalid schema: {e}"))?;
        jsonschema::validator_for(&schema_val).map_err(|e| format!("schema compile: {e}"))
    });
    match cached {
        Ok(v) => Ok(v),
        Err(msg) => Err(ExecutionError::InvalidActionArguments(msg.clone())),
    }
}

/// Validates a serialized `ActionPlan` against `data/schemas/action-plan.schema.json`.
pub fn validate_action_plan_schema(plan: &ActionPlan) -> Result<(), ExecutionError> {
    let validator = plan_validator()?;
    let instance_val = serde_json::to_value(plan)
        .map_err(|e| ExecutionError::InvalidActionArguments(format!("plan serialization: {e}")))?;
    if let Err(err) = validator.validate(&instance_val) {
        return Err(ExecutionError::InvalidActionArguments(format!(
            "action plan failed JSON schema validation: {err}"
        )));
    }
    Ok(())
}

/// Runs full schema, dependency-graph, and semantic consistency validation on an `ActionPlan`.
#[must_use]
pub fn validate_action_plan(plan: &ActionPlan) -> ActionPlanValidation {
    let mut issues = Vec::new();

    // 1. JSON Schema check
    let schema_valid = match validate_action_plan_schema(plan) {
        Ok(()) => true,
        Err(err) => {
            issues.push(ValidationIssue {
                code: "SCHEMA_VIOLATION".to_owned(),
                severity: ValidationSeverity::Error,
                message: err.to_string(),
            });
            false
        }
    };

    // 2. Step order & acyclic dependency checks (every depends_on must refer to an earlier step)
    let mut dependencies_valid = true;
    let mut seen_steps: HashSet<StepId> = HashSet::new();
    for (idx, step) in plan.steps.iter().enumerate() {
        if usize::try_from(step.order).ok() != Some(idx) {
            dependencies_valid = false;
            issues.push(ValidationIssue {
                code: "STEP_ORDER_MISMATCH".to_owned(),
                severity: ValidationSeverity::Error,
                message: format!(
                    "step {} has non-sequential order {}",
                    step.step_id, step.order
                ),
            });
        }
        for dep in &step.depends_on {
            if !seen_steps.contains(dep) {
                dependencies_valid = false;
                issues.push(ValidationIssue {
                    code: "INVALID_STEP_DEPENDENCY".to_owned(),
                    severity: ValidationSeverity::Error,
                    message: format!(
                        "step {} depends on missing or non-preceding step {dep}",
                        step.step_id
                    ),
                });
            }
        }
        seen_steps.insert(step.step_id);
    }

    // 3. Semantic & safety consistency checks
    let mut semantic_valid = true;
    if plan.requires_clarification && !plan.steps.is_empty() {
        semantic_valid = false;
        issues.push(ValidationIssue {
            code: "CLARIFICATION_WITH_STEPS".to_owned(),
            severity: ValidationSeverity::Error,
            message: "plan requiring clarification must not contain executable steps".to_owned(),
        });
    }

    if plan.status == PlanStatus::Interpreted && plan.steps.is_empty() {
        semantic_valid = false;
        issues.push(ValidationIssue {
            code: "INTERPRETED_WITHOUT_STEPS".to_owned(),
            severity: ValidationSeverity::Error,
            message: "plan with status=Interpreted must contain at least one typed step".to_owned(),
        });
    }

    let computed_risk = ActionPlan::compute_overall_risk(&plan.steps);
    if !plan.steps.is_empty() && plan.overall_risk < computed_risk {
        semantic_valid = false;
        issues.push(ValidationIssue {
            code: "UNDERSTATED_OVERALL_RISK".to_owned(),
            severity: ValidationSeverity::Error,
            message: format!(
                "overall_risk {:?} is lower than computed step risk {:?}",
                plan.overall_risk, computed_risk
            ),
        });
    }

    let is_valid = schema_valid && dependencies_valid && semantic_valid;
    ActionPlanValidation {
        is_valid,
        schema_valid,
        semantic_valid,
        dependencies_valid,
        issues,
    }
}
