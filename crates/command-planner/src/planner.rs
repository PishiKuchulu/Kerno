//! Multi-step typed Action Planner covering all Kerno intent families and
//! untrusted LLM proposal conversion.
//!
//! Boundary invariant: this module NEVER executes any operating-system action.
//! It strictly constructs, validates, and explains typed action plans.

use chrono::Utc;
use command_core::ports::ActionPlanner;
use command_core::{
    ActionConstraint, ActionParameter, ActionPlan, ActionRisk, ActionStep, CONTRACT_SCHEMA_VERSION,
    ConstraintKind, EntityKind, EntityValue, ExecutionError, ExtractedEntity, IntelligenceError,
    IntelligenceLayer, Intent, IntentAssessment, IntentConfidence, IntentFamily, IntentId,
    KnownDirectory, LlmStructuredProposal, LocalizedText, MissingInformation, NormalizedRequest,
    ParameterValue, PlanId, PlanStatus, ProposedStep, SortDirectionKind, SortFieldKind, StepId,
    SystemInfoAspect, TypedAction,
};

use crate::validation::validate_action_plan_schema;

/// Synthesizes schema-validated single-step and multi-step `ActionPlan` instances.
#[derive(Debug, Default, Clone)]
pub struct DefaultActionPlanner;

impl DefaultActionPlanner {
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Converts a validated untrusted `LlmStructuredProposal` into a typed, ordered,
    /// schema-validated `ActionPlan`.
    pub fn build_plan_from_llm_proposal(
        &self,
        request: &NormalizedRequest,
        proposal: &LlmStructuredProposal,
    ) -> Result<ActionPlan, IntelligenceError> {
        let intent_id = IntentId::new(&proposal.intent_id)
            .map_err(|e| IntelligenceError::InvalidLlmOutput(e.to_string()))?;
        let family = IntentFamily::from_intent_id(&proposal.intent_id);
        let intent = Intent {
            id: intent_id,
            family,
            category: family.default_category(),
            source_layer: IntelligenceLayer::LocalLlm,
            summary_key: format!("intent.{}", proposal.intent_id),
            matched_pattern: Some("local_llm_proposal".to_owned()),
        };

        let confidence = IntentConfidence::from_components(
            proposal.confidence,
            proposal.confidence,
            request.detected_language.confidence,
            IntelligenceLayer::LocalLlm,
            None,
            "validated structured JSON proposal from local LLM",
        );

        if proposal.requires_clarification || family == IntentFamily::UnsupportedOrUnknown {
            let status = if family == IntentFamily::UnsupportedOrUnknown
                && !proposal.requires_clarification
            {
                PlanStatus::UnsupportedIntent
            } else {
                PlanStatus::RequiresClarification
            };
            let question = proposal.clarification_question.clone().unwrap_or_else(|| {
                "Clarification is required before planning this request.".to_owned()
            });
            let plan = ActionPlan {
                schema_version: CONTRACT_SCHEMA_VERSION.to_owned(),
                plan_id: PlanId::new(),
                request_id: request.request_id,
                detected_language: request.detected_language.primary,
                status,
                intent,
                confidence,
                target_entities: Vec::new(),
                parameters: Vec::new(),
                constraints: Vec::new(),
                steps: Vec::new(),
                overall_risk: ActionRisk::ReadOnly,
                missing_information: Vec::new(),
                requires_clarification: status == PlanStatus::RequiresClarification,
                clarification_prompt_key: Some("plan.clarification_required".to_owned()),
                human_summary: LocalizedText::new(question.clone(), question),
                created_at: Utc::now(),
            };
            validate_action_plan_schema(&plan)
                .map_err(|e| IntelligenceError::SchemaValidationFailure(e.to_string()))?;
            return Ok(plan);
        }

        let mut steps = Vec::with_capacity(proposal.proposed_steps.len());
        let mut step_ids: Vec<StepId> = Vec::new();
        for (idx, pstep) in proposal.proposed_steps.iter().enumerate() {
            let prev_id = step_ids.last().copied();
            let action = convert_proposed_step(pstep, prev_id)?;
            let step_id = StepId::new();
            let risk = action.baseline_risk();
            let depends_on = prev_id.into_iter().collect();
            let preview = describe_typed_action(&action);
            steps.push(ActionStep {
                step_id,
                order: u32::try_from(idx).unwrap_or(0),
                depends_on,
                risk,
                reversible: !action.is_destructive(),
                action,
                preview_description: preview,
            });
            step_ids.push(step_id);
        }

        let overall_risk = ActionPlan::compute_overall_risk(&steps);
        let plan = ActionPlan {
            schema_version: CONTRACT_SCHEMA_VERSION.to_owned(),
            plan_id: PlanId::new(),
            request_id: request.request_id,
            detected_language: request.detected_language.primary,
            status: PlanStatus::Interpreted,
            intent,
            confidence,
            target_entities: Vec::new(),
            parameters: Vec::new(),
            constraints: Vec::new(),
            steps,
            overall_risk,
            missing_information: Vec::new(),
            requires_clarification: false,
            clarification_prompt_key: None,
            human_summary: LocalizedText::new(
                "Structured action plan derived from validated local LLM proposal.",
                "برنامه عملیاتی ساخت‌یافته بر اساس پیشنهاد تأییدشده مدل محلی.",
            ),
            created_at: Utc::now(),
        };

        validate_action_plan_schema(&plan)
            .map_err(|e| IntelligenceError::SchemaValidationFailure(e.to_string()))?;
        Ok(plan)
    }

    /// Compiles a safe sequential multi-clause compound request (e.g. `CreateDirectory + CopyFile`,
    /// `SearchFiles + CopyFile`) strictly from existing registered actions with explicit step
    /// dependencies and parameter propagation.
    ///
    /// Returns `Ok(None)` when the clause sequence does not form a safely composable compound workflow.
    pub fn build_compound_plan(
        &self,
        request: &NormalizedRequest,
        clauses: &[(String, IntentAssessment)],
    ) -> Result<Option<ActionPlan>, ExecutionError> {
        if clauses.len() < 2 {
            return Ok(None);
        }

        let first = &clauses[0].1;
        let second = &clauses[1].1;

        // Pattern 1: CreateDirectory + CopyFile / MoveFile
        if first.intent.family == IntentFamily::CreateDirectory
            && matches!(
                second.intent.family,
                IntentFamily::CopyFile | IntentFamily::MoveFile
            )
        {
            let mut steps = Vec::new();
            let mut parameters = Vec::new();
            let mut merged_entities = first.entities.clone();
            merged_entities.extend(second.entities.iter().cloned());

            let known_parent = first.entities.iter().find(|e| {
                e.kind == EntityKind::DirectoryPath && e.normalized_value.starts_with("known:")
            });
            let drive_parent = first_entity(&first.entities, EntityKind::DriveLetter);
            let explicit_dir = first.entities.iter().find(|e| {
                e.kind == EntityKind::DirectoryPath && !e.normalized_value.starts_with("known:")
            });

            let Some(child) = explicit_dir else {
                return Ok(None);
            };

            let (created_path, create_step_id) = if let Some(parent) = known_parent {
                let known_name = parent
                    .normalized_value
                    .strip_prefix("known:")
                    .unwrap_or("desktop");
                let loc = parse_known_dir(known_name);
                let child_name = child
                    .raw_value
                    .trim_start_matches("./")
                    .trim_start_matches(".\\");
                let resolve_sid = push_step(
                    &mut steps,
                    Vec::new(),
                    TypedAction::ResolveKnownDirectory {
                        location: loc,
                        fallback_path: None,
                    },
                );
                let combined_ref = format!("$step:{resolve_sid}/{child_name}");
                let create_sid = push_step(
                    &mut steps,
                    vec![resolve_sid],
                    TypedAction::CreateDirectory {
                        path: combined_ref.clone(),
                    },
                );
                (combined_ref, create_sid)
            } else if let Some(drive) = drive_parent {
                let child_name = child
                    .raw_value
                    .trim_start_matches("./")
                    .trim_start_matches(".\\");
                let full_path = format!("{}{}", drive.normalized_value, child_name);
                let create_sid = push_step(
                    &mut steps,
                    Vec::new(),
                    TypedAction::CreateDirectory {
                        path: full_path.clone(),
                    },
                );
                (full_path, create_sid)
            } else {
                let create_sid = push_step(
                    &mut steps,
                    Vec::new(),
                    TypedAction::CreateDirectory {
                        path: child.normalized_value.clone(),
                    },
                );
                (child.normalized_value.clone(), create_sid)
            };

            let Some(source) = first_entity(&second.entities, EntityKind::FilePath)
                .or_else(|| first_entity(&second.entities, EntityKind::FileName))
            else {
                return Ok(None);
            };

            // Bind destination to the newly created folder when clause 2 uses anaphora (`into it`, `داخل آن`, `داخلش`)
            // or does not specify another distinct destination.
            let dest_path = second
                .entities
                .iter()
                .find(|e| e.kind == EntityKind::DirectoryPath)
                .map_or_else(|| created_path.clone(), |e| e.normalized_value.clone());

            let second_action = if second.intent.family == IntentFamily::CopyFile {
                TypedAction::CopyPath {
                    source: source.normalized_value.clone(),
                    destination: dest_path.clone(),
                    overwrite: false,
                }
            } else {
                TypedAction::MovePath {
                    source: source.normalized_value.clone(),
                    destination: dest_path.clone(),
                    overwrite: false,
                }
            };
            push_step(&mut steps, vec![create_step_id], second_action);

            parameters.push(ActionParameter {
                name: "path".to_owned(),
                value: ParameterValue::String(created_path.clone()),
            });
            parameters.push(ActionParameter {
                name: "source".to_owned(),
                value: ParameterValue::String(source.normalized_value.clone()),
            });
            parameters.push(ActionParameter {
                name: "destination".to_owned(),
                value: ParameterValue::String(dest_path.clone()),
            });

            let overall_risk = ActionPlan::compute_overall_risk(&steps);
            let min_conf = first
                .confidence
                .score
                .value()
                .min(second.confidence.score.value());
            let mut confidence = first.confidence.clone();
            confidence.score = command_core::ConfidenceScore::clamped(min_conf);

            let verb_en = if second.intent.family == IntentFamily::CopyFile {
                "copy"
            } else {
                "move"
            };
            let verb_fa = if second.intent.family == IntentFamily::CopyFile {
                "کپی"
            } else {
                "انتقال"
            };

            let plan = ActionPlan {
                schema_version: CONTRACT_SCHEMA_VERSION.to_owned(),
                plan_id: PlanId::new(),
                request_id: request.request_id,
                detected_language: request.detected_language.primary,
                status: PlanStatus::Interpreted,
                intent: first.intent.clone(),
                confidence,
                target_entities: merged_entities,
                parameters,
                constraints: Vec::new(),
                steps,
                overall_risk,
                missing_information: Vec::new(),
                requires_clarification: false,
                clarification_prompt_key: None,
                human_summary: LocalizedText::new(
                    format!(
                        "Create directory `{created_path}`, then {verb_en} `{}` into `{dest_path}`.",
                        source.normalized_value
                    ),
                    format!(
                        "ابتدا پوشه `{created_path}` ساخته شود و سپس `{}` به `{dest_path}` {verb_fa} شود.",
                        source.raw_value
                    ),
                ),
                created_at: Utc::now(),
            };
            validate_action_plan_schema(&plan)?;
            return Ok(Some(plan));
        }

        // Pattern 2: SearchFiles + CopyFile / MoveFile
        if first.intent.family == IntentFamily::SearchFiles
            && matches!(
                second.intent.family,
                IntentFamily::CopyFile | IntentFamily::MoveFile
            )
        {
            let concrete_file = first_entity(&second.entities, EntityKind::FilePath)
                .or_else(|| first_entity(&second.entities, EntityKind::FileName))
                .or_else(|| first_entity(&first.entities, EntityKind::FilePath))
                .or_else(|| first_entity(&first.entities, EntityKind::FileName));
            let dest_dir = first_entity(&second.entities, EntityKind::DirectoryPath);

            // Safety guard: never blindly bulk-copy wildcard/extension matches without a concrete file target!
            let (Some(src), Some(dst)) = (concrete_file, dest_dir) else {
                return Ok(None);
            };

            let mut steps = Vec::new();
            let mut parameters = Vec::new();
            let mut constraints = Vec::new();
            let mut merged_entities = first.entities.clone();
            merged_entities.extend(second.entities.iter().cloned());

            // Step 1: Search for the requested file
            let _ = build_search_or_sort_plan(
                &first.entities,
                false,
                &mut steps,
                &mut parameters,
                &mut constraints,
            );
            let search_dep: Vec<StepId> = steps.last().map(|s| s.step_id).into_iter().collect();

            // Step 2: Copy or Move the concrete target file to destination
            let transfer_action = if second.intent.family == IntentFamily::CopyFile {
                TypedAction::CopyPath {
                    source: src.normalized_value.clone(),
                    destination: dst.normalized_value.clone(),
                    overwrite: false,
                }
            } else {
                TypedAction::MovePath {
                    source: src.normalized_value.clone(),
                    destination: dst.normalized_value.clone(),
                    overwrite: false,
                }
            };
            push_step(&mut steps, search_dep, transfer_action);

            parameters.push(ActionParameter {
                name: "source".to_owned(),
                value: ParameterValue::String(src.normalized_value.clone()),
            });
            parameters.push(ActionParameter {
                name: "destination".to_owned(),
                value: ParameterValue::String(dst.normalized_value.clone()),
            });

            let overall_risk = ActionPlan::compute_overall_risk(&steps);
            let min_conf = first
                .confidence
                .score
                .value()
                .min(second.confidence.score.value());
            let mut confidence = second.confidence.clone();
            confidence.score = command_core::ConfidenceScore::clamped(min_conf);

            let plan = ActionPlan {
                schema_version: CONTRACT_SCHEMA_VERSION.to_owned(),
                plan_id: PlanId::new(),
                request_id: request.request_id,
                detected_language: request.detected_language.primary,
                status: PlanStatus::Interpreted,
                intent: second.intent.clone(),
                confidence,
                target_entities: merged_entities,
                parameters,
                constraints,
                steps,
                overall_risk,
                missing_information: Vec::new(),
                requires_clarification: false,
                clarification_prompt_key: None,
                human_summary: LocalizedText::new(
                    format!(
                        "Search for `{}`, then transfer it to `{}`.",
                        src.normalized_value, dst.normalized_value
                    ),
                    format!(
                        "جستجوی `{}` و سپس انتقال/کپی آن به `{}`.",
                        src.raw_value, dst.raw_value
                    ),
                ),
                created_at: Utc::now(),
            };
            validate_action_plan_schema(&plan)?;
            return Ok(Some(plan));
        }

        Ok(None)
    }
}

impl ActionPlanner for DefaultActionPlanner {
    fn build_plan(
        &self,
        request: &NormalizedRequest,
        assessment: IntentAssessment,
    ) -> Result<ActionPlan, ExecutionError> {
        let family = if assessment.intent.family == IntentFamily::UnsupportedOrUnknown {
            IntentFamily::from_intent_id(assessment.intent.id.as_str())
        } else {
            assessment.intent.family
        };

        let mut steps = Vec::new();
        let mut parameters = Vec::new();
        let mut constraints = Vec::new();
        let mut missing_info = Vec::new();
        let mut status = PlanStatus::Interpreted;
        let mut requires_clarification = assessment.ambiguous;
        let mut clarification_prompt_key = None;
        let human_summary;

        // Collect explicit missing entities into structured MissingInformation entries
        for kind in &assessment.missing_required_entities {
            missing_info.push(missing_entity_prompt(kind));
        }

        if family == IntentFamily::UnsupportedOrUnknown {
            status = if assessment.ambiguous {
                PlanStatus::RequiresClarification
            } else {
                PlanStatus::UnsupportedIntent
            };
            requires_clarification = status == PlanStatus::RequiresClarification;
            clarification_prompt_key = Some(if requires_clarification {
                "plan.clarification_required".to_owned()
            } else {
                "plan.unsupported".to_owned()
            });
            human_summary = if requires_clarification {
                LocalizedText::new(
                    "Clarification required: no validated action steps were generated.",
                    "نیاز به شفاف‌سازی: هیچ مرحله اجرایی تولید نشد.",
                )
            } else {
                LocalizedText::new(
                    "Unsupported intent: this request does not map to a supported Kerno action.",
                    "درخواست پشتیبانی‌نشده: این درخواست با عملیات‌های پشتیبانی‌شده کرنو تطابق ندارد.",
                )
            };
        } else if requires_clarification || !missing_info.is_empty() {
            status = PlanStatus::RequiresClarification;
            requires_clarification = true;
            clarification_prompt_key = Some("plan.clarification_required".to_owned());
            human_summary = LocalizedText::new(
                format!(
                    "Clarification required for `{}` before any action can be planned.",
                    assessment.intent.id
                ),
                format!(
                    "پیش از برنامه‌ریزی عملیات `{}` نیاز به شفاف‌سازی یا تکمیل اطلاعات است.",
                    assessment.intent.id
                ),
            );
        } else {
            match family {
                IntentFamily::OpenApplication => {
                    if let Some(app) =
                        first_entity(&assessment.entities, EntityKind::ApplicationName)
                    {
                        parameters.push(ActionParameter {
                            name: "app_id".to_owned(),
                            value: ParameterValue::String(app.normalized_value.clone()),
                        });
                        let action = TypedAction::LaunchApplication {
                            app_id: app.normalized_value.clone(),
                            args: Vec::new(),
                        };
                        push_step(&mut steps, Vec::new(), action);
                        human_summary = LocalizedText::new(
                            format!("Launch application `{}`.", app.normalized_value),
                            format!("باز کردن برنامه `{}`.", app.raw_value),
                        );
                    } else {
                        status = PlanStatus::RequiresClarification;
                        requires_clarification = true;
                        clarification_prompt_key = Some("plan.clarification_required".to_owned());
                        missing_info.push(missing_entity_prompt(&EntityKind::ApplicationName));
                        human_summary = LocalizedText::new(
                            "Which application would you like to open?",
                            "کدام برنامه را می‌خواهید باز کنید؟",
                        );
                    }
                }
                IntentFamily::GetSystemInformation => {
                    let aspect = infer_system_info_aspect(&request.normalized_text.to_lowercase());
                    let action = TypedAction::QuerySystemInfo { aspect };
                    push_step(&mut steps, Vec::new(), action);
                    human_summary = LocalizedText::new(
                        "Read local operating system information.",
                        "خواندن اطلاعات سیستم‌عامل محلی.",
                    );
                }
                IntentFamily::ListRunningProcesses => {
                    let filter = first_entity(&assessment.entities, EntityKind::ProcessName)
                        .or_else(|| first_entity(&assessment.entities, EntityKind::ApplicationName))
                        .map(|e| e.normalized_value.clone());
                    let action = TypedAction::ListProcesses { filter };
                    push_step(&mut steps, Vec::new(), action);
                    human_summary = LocalizedText::new(
                        "List currently running processes and applications.",
                        "نمایش فهرست برنامه‌ها و فرایندهای در حال اجرا.",
                    );
                }
                IntentFamily::SearchFiles => {
                    human_summary = build_search_or_sort_plan(
                        &assessment.entities,
                        false,
                        &mut steps,
                        &mut parameters,
                        &mut constraints,
                    );
                }
                IntentFamily::SortFiles => {
                    if parse_sort_field(first_entity(&assessment.entities, EntityKind::SortField))
                        .is_none()
                    {
                        status = PlanStatus::RequiresClarification;
                        requires_clarification = true;
                        clarification_prompt_key = Some("plan.clarification_required".to_owned());
                        missing_info.push(missing_entity_prompt(&EntityKind::SortField));
                        human_summary = LocalizedText::new(
                            "Which supported sort criterion should be used (size, modified_date, created_date, name, or extension)?",
                            "مرتب‌سازی بر اساس کدام معیار پشتیبانی‌شده انجام شود (حجم، تاریخ تغییر، تاریخ ایجاد، نام یا پسوند)؟",
                        );
                    } else {
                        human_summary = build_search_or_sort_plan(
                            &assessment.entities,
                            true,
                            &mut steps,
                            &mut parameters,
                            &mut constraints,
                        );
                    }
                }
                IntentFamily::GetFileMetadata => {
                    if let Some(target) = first_entity(&assessment.entities, EntityKind::FilePath)
                        .or_else(|| first_entity(&assessment.entities, EntityKind::FileName))
                        .or_else(|| first_entity(&assessment.entities, EntityKind::DirectoryPath))
                    {
                        parameters.push(ActionParameter {
                            name: "path".to_owned(),
                            value: ParameterValue::String(target.normalized_value.clone()),
                        });
                        push_step(
                            &mut steps,
                            Vec::new(),
                            TypedAction::ReadFileMetadata {
                                path: target.normalized_value.clone(),
                            },
                        );
                        human_summary = LocalizedText::new(
                            format!("Read metadata for `{}`.", target.normalized_value),
                            format!("خواندن مشخصات فایل `{}`.", target.raw_value),
                        );
                    } else {
                        status = PlanStatus::RequiresClarification;
                        requires_clarification = true;
                        clarification_prompt_key = Some("plan.clarification_required".to_owned());
                        missing_info.push(missing_entity_prompt(&EntityKind::FilePath));
                        human_summary = LocalizedText::new(
                            "Which file's metadata should be inspected?",
                            "مشخصات کدام فایل را می‌خواهید مشاهده کنید؟",
                        );
                    }
                }
                IntentFamily::InstallApplication => {
                    if let Some(pkg) =
                        first_entity(&assessment.entities, EntityKind::PackageReference).or_else(
                            || first_entity(&assessment.entities, EntityKind::ApplicationName),
                        )
                    {
                        parameters.push(ActionParameter {
                            name: "package_id".to_owned(),
                            value: ParameterValue::String(pkg.normalized_value.clone()),
                        });
                        push_step(
                            &mut steps,
                            Vec::new(),
                            TypedAction::InstallPackage {
                                package_id: pkg.normalized_value.clone(),
                                source_hint: None,
                            },
                        );
                        human_summary = LocalizedText::new(
                            format!(
                                "Propose installing package `{}` (requires Stage 3 authorization).",
                                pkg.normalized_value
                            ),
                            format!(
                                "پیشنهاد نصب بسته `{}` (نیازمند تأیید امنیتی پیش از اجرا).",
                                pkg.raw_value
                            ),
                        );
                    } else {
                        status = PlanStatus::RequiresClarification;
                        requires_clarification = true;
                        clarification_prompt_key = Some("plan.clarification_required".to_owned());
                        missing_info.push(missing_entity_prompt(&EntityKind::PackageReference));
                        human_summary = LocalizedText::new(
                            "Which application or package do you want to install?",
                            "کدام برنامه یا بسته را می‌خواهید نصب کنید؟",
                        );
                    }
                }
                IntentFamily::UninstallApplication => {
                    if let Some(pkg) =
                        first_entity(&assessment.entities, EntityKind::PackageReference).or_else(
                            || first_entity(&assessment.entities, EntityKind::ApplicationName),
                        )
                    {
                        parameters.push(ActionParameter {
                            name: "package_id".to_owned(),
                            value: ParameterValue::String(pkg.normalized_value.clone()),
                        });
                        push_step(
                            &mut steps,
                            Vec::new(),
                            TypedAction::UninstallPackage {
                                package_id: pkg.normalized_value.clone(),
                            },
                        );
                        human_summary = LocalizedText::new(
                            format!(
                                "Propose uninstalling package `{}` (high risk; requires confirmation).",
                                pkg.normalized_value
                            ),
                            format!(
                                "پیشنهاد حذف نصب برنامه `{}` (ریسک بالا؛ نیازمند تأیید صریح).",
                                pkg.raw_value
                            ),
                        );
                    } else {
                        status = PlanStatus::RequiresClarification;
                        requires_clarification = true;
                        clarification_prompt_key = Some("plan.clarification_required".to_owned());
                        missing_info.push(missing_entity_prompt(&EntityKind::PackageReference));
                        human_summary = LocalizedText::new(
                            "Which application do you want to uninstall?",
                            "کدام برنامه را می‌خواهید حذف نصب کنید؟",
                        );
                    }
                }
                IntentFamily::CopyFile | IntentFamily::MoveFile => {
                    let source = first_entity(&assessment.entities, EntityKind::FilePath)
                        .or_else(|| first_entity(&assessment.entities, EntityKind::FileName));
                    let dest = first_entity(&assessment.entities, EntityKind::DirectoryPath);

                    if let (Some(src), Some(dst)) = (source, dest) {
                        let (resolved_dest, deps) =
                            if let Some(known_name) = dst.normalized_value.strip_prefix("known:") {
                                let loc = parse_known_dir(known_name);
                                parameters.push(ActionParameter {
                                    name: "known_directory".to_owned(),
                                    value: ParameterValue::KnownDirectory(loc),
                                });
                                let resolve_sid = push_step(
                                    &mut steps,
                                    Vec::new(),
                                    TypedAction::ResolveKnownDirectory {
                                        location: loc,
                                        fallback_path: None,
                                    },
                                );
                                (format!("$step:{resolve_sid}"), vec![resolve_sid])
                            } else {
                                (dst.normalized_value.clone(), Vec::new())
                            };
                        parameters.push(ActionParameter {
                            name: "source".to_owned(),
                            value: ParameterValue::String(src.normalized_value.clone()),
                        });
                        parameters.push(ActionParameter {
                            name: "destination".to_owned(),
                            value: ParameterValue::String(resolved_dest.clone()),
                        });
                        let action = if family == IntentFamily::CopyFile {
                            TypedAction::CopyPath {
                                source: src.normalized_value.clone(),
                                destination: resolved_dest,
                                overwrite: false,
                            }
                        } else {
                            TypedAction::MovePath {
                                source: src.normalized_value.clone(),
                                destination: resolved_dest,
                                overwrite: false,
                            }
                        };
                        push_step(&mut steps, deps, action);
                        human_summary = if family == IntentFamily::CopyFile {
                            LocalizedText::new(
                                format!(
                                    "Copy `{}` to `{}`.",
                                    src.normalized_value, dst.normalized_value
                                ),
                                format!("کپی فایل `{}` به `{}`.", src.raw_value, dst.raw_value),
                            )
                        } else {
                            LocalizedText::new(
                                format!(
                                    "Move `{}` to `{}`.",
                                    src.normalized_value, dst.normalized_value
                                ),
                                format!("انتقال فایل `{}` به `{}`.", src.raw_value, dst.raw_value),
                            )
                        };
                    } else {
                        status = PlanStatus::RequiresClarification;
                        requires_clarification = true;
                        clarification_prompt_key = Some("plan.clarification_required".to_owned());
                        if source.is_none() {
                            missing_info.push(missing_entity_prompt(&EntityKind::FilePath));
                        }
                        if dest.is_none() {
                            missing_info.push(missing_entity_prompt(&EntityKind::DirectoryPath));
                        }
                        human_summary = LocalizedText::new(
                            "Both source file and destination folder must be specified.",
                            "هم فایل مبدأ و هم پوشه مقصد باید به‌طور دقیق مشخص شوند.",
                        );
                    }
                }
                IntentFamily::CreateDirectory => {
                    let known_parent = assessment.entities.iter().find(|e| {
                        e.kind == EntityKind::DirectoryPath
                            && e.normalized_value.starts_with("known:")
                    });
                    let drive_parent = first_entity(&assessment.entities, EntityKind::DriveLetter);
                    let explicit_target = assessment.entities.iter().find(|e| {
                        e.kind == EntityKind::DirectoryPath
                            && !e.normalized_value.starts_with("known:")
                    });

                    if let (Some(parent), Some(child)) = (known_parent, explicit_target) {
                        let known_name = parent
                            .normalized_value
                            .strip_prefix("known:")
                            .unwrap_or("desktop");
                        let loc = parse_known_dir(known_name);
                        let child_name = child
                            .raw_value
                            .trim_start_matches("./")
                            .trim_start_matches(".\\");
                        let resolve_sid = push_step(
                            &mut steps,
                            Vec::new(),
                            TypedAction::ResolveKnownDirectory {
                                location: loc,
                                fallback_path: None,
                            },
                        );
                        let combined_ref = format!("$step:{resolve_sid}/{child_name}");
                        parameters.push(ActionParameter {
                            name: "known_directory".to_owned(),
                            value: ParameterValue::KnownDirectory(loc),
                        });
                        parameters.push(ActionParameter {
                            name: "path".to_owned(),
                            value: ParameterValue::String(combined_ref.clone()),
                        });
                        push_step(
                            &mut steps,
                            vec![resolve_sid],
                            TypedAction::CreateDirectory { path: combined_ref },
                        );
                        human_summary = LocalizedText::new(
                            format!("Create folder `{child_name}` inside `{known_name}`."),
                            format!("ساخت پوشه `{child_name}` داخل `{}`.", parent.raw_value),
                        );
                    } else if let (Some(drive), Some(child)) = (drive_parent, explicit_target) {
                        let child_name = child
                            .raw_value
                            .trim_start_matches("./")
                            .trim_start_matches(".\\");
                        let full_path = if child_name.contains(':')
                            || child_name.starts_with('/')
                            || child_name.starts_with('\\')
                        {
                            child_name.to_owned()
                        } else {
                            format!("{}{}", drive.normalized_value, child_name)
                        };
                        parameters.push(ActionParameter {
                            name: "path".to_owned(),
                            value: ParameterValue::String(full_path.clone()),
                        });
                        push_step(
                            &mut steps,
                            Vec::new(),
                            TypedAction::CreateDirectory {
                                path: full_path.clone(),
                            },
                        );
                        human_summary = LocalizedText::new(
                            format!("Create directory `{full_path}`."),
                            format!("ساخت پوشه `{full_path}`."),
                        );
                    } else if let Some(dir) = explicit_target {
                        parameters.push(ActionParameter {
                            name: "path".to_owned(),
                            value: ParameterValue::String(dir.normalized_value.clone()),
                        });
                        push_step(
                            &mut steps,
                            Vec::new(),
                            TypedAction::CreateDirectory {
                                path: dir.normalized_value.clone(),
                            },
                        );
                        human_summary = LocalizedText::new(
                            format!("Create directory `{}`.", dir.normalized_value),
                            format!("ساخت پوشه `{}`.", dir.raw_value),
                        );
                    } else {
                        status = PlanStatus::RequiresClarification;
                        requires_clarification = true;
                        clarification_prompt_key = Some("plan.clarification_required".to_owned());
                        missing_info.push(missing_entity_prompt(&EntityKind::DirectoryPath));
                        human_summary = LocalizedText::new(
                            "Which folder name or path would you like to create?",
                            "پوشه جدید با چه نام یا مسیری ساخته شود؟",
                        );
                    }
                }
                IntentFamily::DeleteFile => {
                    let explicit_dir = assessment.entities.iter().find(|e| {
                        e.kind == EntityKind::DirectoryPath
                            && !e.normalized_value.starts_with("known:")
                    });
                    if let Some(target) = first_entity(&assessment.entities, EntityKind::FilePath)
                        .or_else(|| first_entity(&assessment.entities, EntityKind::FileName))
                        .or(explicit_dir)
                    {
                        parameters.push(ActionParameter {
                            name: "path".to_owned(),
                            value: ParameterValue::String(target.normalized_value.clone()),
                        });
                        // Safe default per Stage 3 security policy: move to OS Trash/Recycle Bin,
                        // NEVER silent permanent deletion.
                        push_step(
                            &mut steps,
                            Vec::new(),
                            TypedAction::TrashPath {
                                path: target.normalized_value.clone(),
                            },
                        );
                        human_summary = LocalizedText::new(
                            format!(
                                "Move `{}` to OS Trash / Recycle Bin (HIGH risk; explicit confirmation mandatory).",
                                target.normalized_value
                            ),
                            format!(
                                "انتقال `{}` به سطل زباله سیستم (ریسک بالا؛ نیازمند تأیید صریح کاربر).",
                                target.raw_value
                            ),
                        );
                    } else {
                        status = PlanStatus::RequiresClarification;
                        requires_clarification = true;
                        clarification_prompt_key = Some("plan.clarification_required".to_owned());
                        missing_info.push(missing_entity_prompt(&EntityKind::FilePath));
                        human_summary = LocalizedText::new(
                            "Cannot plan a delete operation without an explicit target path.",
                            "بدون مشخص کردن مسیر دقیق فایل، امکان برنامه‌ریزی حذف وجود ندارد.",
                        );
                    }
                }
                IntentFamily::UnsupportedOrUnknown => {
                    status = PlanStatus::UnsupportedIntent;
                    human_summary =
                        LocalizedText::new("Unsupported intent.", "درخواست پشتیبانی‌نشده.");
                }
            }
        }

        let overall_risk = if steps.is_empty() {
            if family == IntentFamily::DeleteFile {
                ActionRisk::Critical
            } else {
                ActionRisk::ReadOnly
            }
        } else {
            ActionPlan::compute_overall_risk(&steps)
        };

        let plan = ActionPlan {
            schema_version: CONTRACT_SCHEMA_VERSION.to_owned(),
            plan_id: PlanId::new(),
            request_id: request.request_id,
            detected_language: request.detected_language.primary,
            status,
            intent: assessment.intent,
            confidence: assessment.confidence,
            target_entities: assessment.entities,
            parameters,
            constraints,
            steps,
            overall_risk,
            missing_information: missing_info,
            requires_clarification,
            clarification_prompt_key,
            human_summary,
            created_at: Utc::now(),
        };

        validate_action_plan_schema(&plan)?;
        Ok(plan)
    }
}

fn build_search_or_sort_plan(
    entities: &[ExtractedEntity],
    force_sort: bool,
    steps: &mut Vec<ActionStep>,
    parameters: &mut Vec<ActionParameter>,
    constraints: &mut Vec<ActionConstraint>,
) -> LocalizedText {
    let ext = first_entity(entities, EntityKind::FileExtension).map(|e| e.normalized_value.clone());
    let file_name =
        first_entity(entities, EntityKind::FileName).map(|e| e.normalized_value.clone());
    let mut pattern = first_entity(entities, EntityKind::SearchPattern)
        .map(|e| e.normalized_value.clone())
        .or(file_name);
    let drive = first_entity(entities, EntityKind::DriveLetter).map(|e| e.normalized_value.clone());
    let mut dir =
        first_entity(entities, EntityKind::DirectoryPath).map(|e| e.normalized_value.clone());
    // When an explicit `FilePath` containing a directory separator (e.g. `./درست/report.txt`
    // or `C:\Temp\report.txt`) is extracted without a separate `DirectoryPath` or `SearchPattern`,
    // split it cleanly into directory scope + filename pattern instead of losing the target!
    if dir.is_none()
        && pattern.is_none()
        && let Some(fp) = first_entity(entities, EntityKind::FilePath)
    {
        let raw_fp = fp.normalized_value.as_str();
        if let Some(sep_idx) = raw_fp.rfind(['/', '\\']) {
            let parent = &raw_fp[..sep_idx];
            let leaf = &raw_fp[sep_idx + 1..];
            if !parent.is_empty() && !leaf.is_empty() {
                dir = Some(parent.to_owned());
                pattern = Some(leaf.to_owned());
            }
        }
    }
    let size_bytes =
        first_entity(entities, EntityKind::FileSize).and_then(|e| match e.typed_value {
            Some(EntityValue::ByteSize(b)) => Some(b),
            _ => None,
        });
    let date_filter =
        first_entity(entities, EntityKind::DateTimeConstraint).map(|e| e.normalized_value.clone());
    let sort_field = parse_sort_field(first_entity(entities, EntityKind::SortField));
    let sort_dir = parse_sort_direction(first_entity(entities, EntityKind::SortDirection));
    let limit = first_entity(entities, EntityKind::ResultLimit).and_then(|e| match e.typed_value {
        Some(EntityValue::Integer(n)) => u32::try_from(n).ok(),
        _ => None,
    });

    let wants_sort = force_sort || sort_field.is_some();

    // Simple 1-step directory listing (preserves Stage 1 simple `list files in ./docs` path),
    // strictly ONLY when no specific FileName, SearchPattern, FileExtension, Size, Date, or Drive filter is present (`SBX-DEF-02` fix!).
    if !wants_sort
        && ext.is_none()
        && pattern.is_none()
        && size_bytes.is_none()
        && date_filter.is_none()
        && drive.is_none()
        && let Some(ref explicit_dir) = dir
        && !explicit_dir.starts_with("known:")
    {
        parameters.push(ActionParameter {
            name: "path".to_owned(),
            value: ParameterValue::String(explicit_dir.clone()),
        });
        push_step(
            steps,
            Vec::new(),
            TypedAction::ListDirectory {
                path: explicit_dir.clone(),
                include_hidden: false,
            },
        );
        return LocalizedText::new(
            format!("List files in `{explicit_dir}`."),
            format!("نمایش فایل‌های پوشه `{explicit_dir}`."),
        );
    }

    // Multi-step pipeline:
    // Step 0 (optional): ResolveKnownDirectory if a logical user folder (Downloads, Desktop, etc.) is requested
    let (root_path, resolve_step_id) = if let Some(ref d) = dir {
        if let Some(known_name) = d.strip_prefix("known:") {
            let loc = parse_known_dir(known_name);
            parameters.push(ActionParameter {
                name: "known_directory".to_owned(),
                value: ParameterValue::KnownDirectory(loc),
            });
            constraints.push(ActionConstraint {
                kind: ConstraintKind::DirectoryScope,
                value: known_name.to_owned(),
                description: LocalizedText::new(
                    format!("Resolve user's {known_name} directory via OS policy."),
                    format!("تعیین مسیر پوشه {known_name} کاربر از طریق سیاست سیستم‌عامل."),
                ),
            });
            let sid = push_step(
                steps,
                Vec::new(),
                TypedAction::ResolveKnownDirectory {
                    location: loc,
                    fallback_path: None,
                },
            );
            (format!("$step:{sid}"), Some(sid))
        } else {
            (d.clone(), None)
        }
    } else if let Some(ref drv) = drive {
        constraints.push(ActionConstraint {
            kind: ConstraintKind::DriveScope,
            value: drv.clone(),
            description: LocalizedText::new(
                format!("Scope search to drive `{drv}`."),
                format!("محدود کردن جستجو به درایو `{drv}`."),
            ),
        });
        (drv.clone(), None)
    } else {
        let sid = push_step(
            steps,
            Vec::new(),
            TypedAction::ResolveKnownDirectory {
                location: KnownDirectory::CurrentWorkingDirectory,
                fallback_path: Some(".".to_owned()),
            },
        );
        (format!("$step:{sid}"), Some(sid))
    };

    if let Some(ref e) = ext {
        constraints.push(ActionConstraint {
            kind: ConstraintKind::FileExtension,
            value: e.clone(),
            description: LocalizedText::new(
                format!("Filter files with `.{e}` extension."),
                format!("فیلتر فایل‌ها با پسوند `.{e}`."),
            ),
        });
    }
    if let Some(min_b) = size_bytes {
        constraints.push(ActionConstraint {
            kind: ConstraintKind::MinSizeBytes,
            value: min_b.to_string(),
            description: LocalizedText::new(
                format!("Filter files >= {min_b} bytes."),
                format!("فیلتر فایل‌های بزرگ‌تر از {min_b} بایت."),
            ),
        });
    }
    if let Some(ref df) = date_filter {
        constraints.push(ActionConstraint {
            kind: ConstraintKind::DateTimeRange,
            value: df.clone(),
            description: LocalizedText::new(
                format!("Filter by modified timeframe `{df}`."),
                format!("فیلتر بر اساس بازه زمانی `{df}`."),
            ),
        });
    }

    // Step 1: SearchFiles
    let search_deps = resolve_step_id.into_iter().collect();
    let search_id = push_step(
        steps,
        search_deps,
        TypedAction::SearchFiles {
            root_path: root_path.clone(),
            extension: ext.clone(),
            pattern,
            min_size_bytes: size_bytes,
            max_size_bytes: None,
            modified_after: date_filter,
            recursive: true,
        },
    );

    if wants_sort && let Some(field) = sort_field {
        let direction = sort_dir.unwrap_or(SortDirectionKind::Descending);

        parameters.push(ActionParameter {
            name: "sort_field".to_owned(),
            value: ParameterValue::SortField(field),
        });
        parameters.push(ActionParameter {
            name: "sort_direction".to_owned(),
            value: ParameterValue::SortDirection(direction),
        });
        constraints.push(ActionConstraint {
            kind: ConstraintKind::SortOrder,
            value: format!("{field:?}:{direction:?}"),
            description: LocalizedText::new(
                format!("Sort matching files by {field:?} ({direction:?})."),
                format!("مرتب‌سازی فایل‌ها بر اساس {field:?} ({direction:?})."),
            ),
        });
        if let Some(lim) = limit {
            constraints.push(ActionConstraint {
                kind: ConstraintKind::ResultLimit,
                value: lim.to_string(),
                description: LocalizedText::new(
                    format!("Return top {lim} results."),
                    format!("نمایش {lim} نتیجه اول."),
                ),
            });
        }

        // Step 2: CollectFileMetadata
        let meta_id = push_step(
            steps,
            vec![search_id],
            TypedAction::CollectFileMetadata {
                from_step_id: search_id,
            },
        );
        // Step 3: SortResults
        let sort_id = push_step(
            steps,
            vec![meta_id],
            TypedAction::SortResults {
                from_step_id: meta_id,
                field,
                direction,
                limit,
            },
        );
        // Step 4: PresentResults
        push_step(
            steps,
            vec![sort_id],
            TypedAction::PresentResults {
                from_step_id: sort_id,
            },
        );

        LocalizedText::new(
            format!(
                "Search files, collect metadata, sort by {field:?} ({direction:?}), and present results."
            ),
            "جستجوی فایل‌ها، گردآوری مشخصات حجم/تاریخ، مرتب‌سازی و نمایش نتایج.",
        )
    } else {
        // Step 2: PresentResults
        push_step(
            steps,
            vec![search_id],
            TypedAction::PresentResults {
                from_step_id: search_id,
            },
        );
        LocalizedText::new(
            format!(
                "Search for matching files{} in `{}` and display results.",
                ext.as_deref()
                    .map_or_else(String::new, |e| format!(" (.{e})")),
                drive.as_deref().or(dir.as_deref()).unwrap_or(".")
            ),
            "جستجوی فایل‌های منطبق در مسیر مشخص‌شده و نمایش نتایج.",
        )
    }
}

fn push_step(steps: &mut Vec<ActionStep>, depends_on: Vec<StepId>, action: TypedAction) -> StepId {
    let step_id = StepId::new();
    let order = u32::try_from(steps.len()).unwrap_or(0);
    let risk = action.baseline_risk();
    let reversible = !action.is_destructive();
    let preview_description = describe_typed_action(&action);
    steps.push(ActionStep {
        step_id,
        order,
        depends_on,
        action,
        risk,
        reversible,
        preview_description,
    });
    step_id
}

fn describe_typed_action(action: &TypedAction) -> LocalizedText {
    match action {
        TypedAction::ResolveKnownDirectory { location, .. } => LocalizedText::new(
            format!("Resolve the user's {location:?} directory via platform resolution policy."),
            format!("تعیین مسیر واقعی پوشه {location:?} کاربر."),
        ),
        TypedAction::ListDirectory { path, .. } => LocalizedText::new(
            format!("List entries in `{path}` (read-only)."),
            format!("نمایش فهرست فایل‌های پوشه `{path}` (فقط خواندنی)."),
        ),
        TypedAction::SearchFiles {
            root_path,
            extension,
            ..
        } => LocalizedText::new(
            format!(
                "Search files under `{root_path}`{}.",
                extension
                    .as_deref()
                    .map_or_else(String::new, |e| format!(" matching `.{e}`"))
            ),
            format!("جستجوی فایل‌ها در مسیر `{root_path}`."),
        ),
        TypedAction::ReadFileMetadata { path } => LocalizedText::new(
            format!("Inspect metadata for `{path}` (read-only)."),
            format!("بررسی مشخصات فایل `{path}` (فقط خواندنی)."),
        ),
        TypedAction::CollectFileMetadata { .. } => LocalizedText::new(
            "Collect file size and timestamp metadata for matched files.",
            "گردآوری اطلاعات حجم و تاریخ فایل‌های یافت‌شده.",
        ),
        TypedAction::SortResults {
            field,
            direction,
            limit,
            ..
        } => LocalizedText::new(
            format!(
                "Sort matched files by {field:?} ({direction:?}){}.",
                limit.map_or_else(String::new, |n| format!(", top {n}"))
            ),
            "مرتب‌سازی نتایج بر اساس معیار انتخاب‌شده.",
        ),
        TypedAction::PresentResults { .. } => LocalizedText::new(
            "Return formatted results to the user.",
            "نمایش نتایج نهایی به کاربر.",
        ),
        TypedAction::CreateDirectory { path } => LocalizedText::new(
            format!("Create directory `{path}`."),
            format!("ایجاد پوشه `{path}`."),
        ),
        TypedAction::CopyPath {
            source,
            destination,
            ..
        } => LocalizedText::new(
            format!("Copy `{source}` to `{destination}`."),
            format!("کپی `{source}` به `{destination}`."),
        ),
        TypedAction::MovePath {
            source,
            destination,
            ..
        } => LocalizedText::new(
            format!("Move `{source}` to `{destination}`."),
            format!("انتقال `{source}` به `{destination}`."),
        ),
        TypedAction::TrashPath { path } => LocalizedText::new(
            format!("Move `{path}` to system trash."),
            format!("انتقال `{path}` به سطل زباله سیستم."),
        ),
        TypedAction::DeletePathPermanently { path, .. } => LocalizedText::new(
            format!("Permanently delete `{path}` (CRITICAL — irreversible)."),
            format!("حذف دائمی `{path}` (ریسک بحرانی — غیرقابل بازگشت)."),
        ),
        TypedAction::LaunchApplication { app_id, .. } => LocalizedText::new(
            format!("Launch allowlisted application `{app_id}`."),
            format!("اجرای برنامه مجاز `{app_id}`."),
        ),
        TypedAction::InstallPackage { package_id, .. } => LocalizedText::new(
            format!("Install package `{package_id}` (HIGH RISK — requires authorization)."),
            format!("نصب بسته نرم‌افزاری `{package_id}` (ریسک بالا — نیازمند تأیید)."),
        ),
        TypedAction::UninstallPackage { package_id } => LocalizedText::new(
            format!("Uninstall package `{package_id}` (HIGH RISK — requires authorization)."),
            format!("حذف نصب برنامه `{package_id}` (ریسک بالا — نیازمند تأیید)."),
        ),
        TypedAction::ListProcesses { .. } => LocalizedText::new(
            "Inspect currently running processes (read-only).",
            "مشاهده فرایندهای در حال اجرا (فقط خواندنی).",
        ),
        TypedAction::TerminateProcess { pid, .. } => LocalizedText::new(
            format!("Terminate process PID {pid} (CRITICAL)."),
            format!("خاتمه دادن به فرایند با شناسه {pid} (ریسک بحرانی)."),
        ),
        TypedAction::QuerySystemInfo { aspect } => LocalizedText::new(
            format!("Inspect system information `{aspect:?}` (read-only)."),
            format!("بررسی اطلاعات سیستم `{aspect:?}` (فقط خواندنی)."),
        ),
        TypedAction::OpenUrl { url } => LocalizedText::new(
            format!("Open URL `{url}`."),
            format!("باز کردن نشانی `{url}`."),
        ),
    }
}

fn first_entity(entities: &[ExtractedEntity], kind: EntityKind) -> Option<&ExtractedEntity> {
    entities.iter().find(|e| e.kind == kind)
}

fn parse_known_dir(name: &str) -> KnownDirectory {
    match name {
        "downloads" => KnownDirectory::Downloads,
        "documents" => KnownDirectory::Documents,
        "desktop" => KnownDirectory::Desktop,
        "pictures" => KnownDirectory::Pictures,
        "music" => KnownDirectory::Music,
        "videos" => KnownDirectory::Videos,
        "home" => KnownDirectory::Home,
        _ => KnownDirectory::CurrentWorkingDirectory,
    }
}

fn parse_sort_field(entity: Option<&ExtractedEntity>) -> Option<SortFieldKind> {
    let val = entity?.normalized_value.as_str();
    match val {
        "size" => Some(SortFieldKind::Size),
        "modified_date" => Some(SortFieldKind::ModifiedDate),
        "created_date" => Some(SortFieldKind::CreatedDate),
        "name" => Some(SortFieldKind::Name),
        "extension" => Some(SortFieldKind::Extension),
        _ => None,
    }
}

fn parse_sort_direction(entity: Option<&ExtractedEntity>) -> Option<SortDirectionKind> {
    let val = entity?.normalized_value.as_str();
    match val {
        "ascending" => Some(SortDirectionKind::Ascending),
        "descending" => Some(SortDirectionKind::Descending),
        _ => None,
    }
}

fn infer_system_info_aspect(lower: &str) -> SystemInfoAspect {
    if lower.contains("disk") || lower.contains("دیسک") || lower.contains("فضای خالی") {
        SystemInfoAspect::DiskSpace
    } else if lower.contains("memory")
        || lower.contains("ram")
        || lower.contains("رم")
        || lower.contains("حافظه")
    {
        SystemInfoAspect::MemorySummary
    } else if lower.contains("current directory") || lower.contains("پوشه فعلی") {
        SystemInfoAspect::CurrentDirectory
    } else if lower.contains("hostname") {
        SystemInfoAspect::Hostname
    } else if lower.contains("hardware") || lower.contains("سخت") {
        SystemInfoAspect::HardwareSummary
    } else {
        SystemInfoAspect::OsVersion
    }
}

fn missing_entity_prompt(kind: &EntityKind) -> MissingInformation {
    let prompt = match kind {
        EntityKind::ApplicationName => LocalizedText::new(
            "Please specify which application you want to open.",
            "لطفاً نام برنامه‌ای را که می‌خواهید باز شود مشخص کنید.",
        ),
        EntityKind::PackageReference => LocalizedText::new(
            "Please specify the exact package or application name.",
            "لطفاً نام دقیق برنامه یا بسته نرم‌افزاری را مشخص کنید.",
        ),
        EntityKind::FilePath | EntityKind::FileName => LocalizedText::new(
            "Please specify the exact file path or filename.",
            "لطفاً مسیر یا نام دقیق فایل مورد نظر را مشخص کنید.",
        ),
        EntityKind::DirectoryPath => LocalizedText::new(
            "Please specify the target folder or destination directory.",
            "لطفاً پوشه یا مسیر مقصد را مشخص کنید.",
        ),
        EntityKind::SortField => LocalizedText::new(
            "Please specify how you want the files sorted (e.g., by size, date, or name).",
            "لطفاً معیار مرتب‌سازی (مثلاً حجم، تاریخ یا نام) را مشخص کنید.",
        ),
        _ => LocalizedText::new(
            format!("Please provide missing detail `{kind:?}`."),
            format!("لطفاً اطلاعات تکمیلی `{kind:?}` را وارد کنید."),
        ),
    };
    MissingInformation {
        entity_kind: kind.clone(),
        prompt,
    }
}

fn convert_proposed_step(
    step: &ProposedStep,
    prev_step_id: Option<StepId>,
) -> Result<TypedAction, IntelligenceError> {
    let args = &step.arguments;
    let get_str = |k: &str| -> Result<String, IntelligenceError> {
        args.get(k)
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| {
                IntelligenceError::InvalidLlmOutput(format!(
                    "missing required string `{k}` for `{}`",
                    step.action_type
                ))
            })
    };

    match step.action_type.as_str() {
        "resolve_known_directory" => Ok(TypedAction::ResolveKnownDirectory {
            location: parse_known_dir(&get_str("location")?),
            fallback_path: args
                .get("fallback_path")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
        }),
        "list_directory" => Ok(TypedAction::ListDirectory {
            path: get_str("path")?,
            include_hidden: args
                .get("include_hidden")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
        }),
        "search_files" => Ok(TypedAction::SearchFiles {
            root_path: get_str("root_path")?,
            extension: args
                .get("extension")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
            pattern: args
                .get("pattern")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
            min_size_bytes: args
                .get("min_size_bytes")
                .and_then(serde_json::Value::as_u64),
            max_size_bytes: args
                .get("max_size_bytes")
                .and_then(serde_json::Value::as_u64),
            modified_after: args
                .get("modified_after")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
            recursive: args
                .get("recursive")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(true),
        }),
        "read_file_metadata" => Ok(TypedAction::ReadFileMetadata {
            path: get_str("path")?,
        }),
        "collect_file_metadata" => Ok(TypedAction::CollectFileMetadata {
            from_step_id: prev_step_id.ok_or_else(|| {
                IntelligenceError::PlannerFailure(
                    "collect_file_metadata requires a preceding step".to_owned(),
                )
            })?,
        }),
        "sort_results" => {
            let field = match get_str("field")?.as_str() {
                "size" => SortFieldKind::Size,
                "modified_date" => SortFieldKind::ModifiedDate,
                "created_date" => SortFieldKind::CreatedDate,
                "extension" => SortFieldKind::Extension,
                _ => SortFieldKind::Name,
            };
            let direction = match args
                .get("direction")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("descending")
            {
                "ascending" => SortDirectionKind::Ascending,
                _ => SortDirectionKind::Descending,
            };
            Ok(TypedAction::SortResults {
                from_step_id: prev_step_id.ok_or_else(|| {
                    IntelligenceError::PlannerFailure(
                        "sort_results requires a preceding step".to_owned(),
                    )
                })?,
                field,
                direction,
                limit: args
                    .get("limit")
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok()),
            })
        }
        "present_results" => Ok(TypedAction::PresentResults {
            from_step_id: prev_step_id.ok_or_else(|| {
                IntelligenceError::PlannerFailure(
                    "present_results requires a preceding step".to_owned(),
                )
            })?,
        }),
        "create_directory" => Ok(TypedAction::CreateDirectory {
            path: get_str("path")?,
        }),
        "copy_path" => Ok(TypedAction::CopyPath {
            source: get_str("source")?,
            destination: get_str("destination")?,
            overwrite: args
                .get("overwrite")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
        }),
        "move_path" => Ok(TypedAction::MovePath {
            source: get_str("source")?,
            destination: get_str("destination")?,
            overwrite: args
                .get("overwrite")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
        }),
        "trash_path" => Ok(TypedAction::TrashPath {
            path: get_str("path")?,
        }),
        "delete_path_permanently" => Ok(TypedAction::DeletePathPermanently {
            path: get_str("path")?,
            recursive: args
                .get("recursive")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
        }),
        "launch_application" => Ok(TypedAction::LaunchApplication {
            app_id: get_str("app_id")?,
            args: args
                .get("args")
                .and_then(serde_json::Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default(),
        }),
        "install_package" => Ok(TypedAction::InstallPackage {
            package_id: get_str("package_id")?,
            source_hint: args
                .get("source_hint")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
        }),
        "uninstall_package" => Ok(TypedAction::UninstallPackage {
            package_id: get_str("package_id")?,
        }),
        "list_processes" => Ok(TypedAction::ListProcesses {
            filter: args
                .get("filter")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
        }),
        "query_system_info" => {
            let aspect = match args
                .get("aspect")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("os_version")
            {
                "disk_space" => SystemInfoAspect::DiskSpace,
                "memory_summary" => SystemInfoAspect::MemorySummary,
                "hostname" => SystemInfoAspect::Hostname,
                "current_directory" => SystemInfoAspect::CurrentDirectory,
                "hardware_summary" => SystemInfoAspect::HardwareSummary,
                _ => SystemInfoAspect::OsVersion,
            };
            Ok(TypedAction::QuerySystemInfo { aspect })
        }
        "open_url" => Ok(TypedAction::OpenUrl {
            url: get_str("url")?,
        }),
        other => Err(IntelligenceError::InvalidLlmOutput(format!(
            "unsupported LLM proposed action_type `{other}`"
        ))),
    }
}
