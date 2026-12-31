/**
 * Versioned TypeScript IPC contracts mirroring `command-core`, `command-app`, and `command-desktop`.
 * Product: Kerno — Universal Natural Language Command Intelligence
 * Schema version: 1.0.0
 */

export type LanguageCode = "en" | "fa" | "mixed" | "unknown";
export type UiLanguage = "en" | "fa";
export type UiTheme = "light" | "dark" | "system";
export type UiDensity = "comfortable" | "compact";
export type TextDirection = "ltr" | "rtl" | "auto";
export type IntelligenceLayer = "fast_nlp" | "semantic_engine" | "local_llm";
export type IntelligenceRoute =
  | "fast_nlp"
  | "semantic_engine"
  | "local_llm"
  | "clarification"
  | "unsupported";

export type PlanStatus =
  | "interpreted"
  | "requires_clarification"
  | "unsupported_intent"
  | "low_confidence"
  | "invalid_proposed_plan"
  | "model_unavailable"
  | "processing_failure";

export type ActionRisk = "read_only" | "low" | "medium" | "high" | "critical" | "forbidden";

export type AuthorizationDecision =
  | "auto_permitted"
  | "explicitly_confirmed"
  | "confirmation_required"
  | "clarification_required"
  | "denied"
  | "blocked_by_policy";

export type AuthorizationLevel =
  | "auto_permitted"
  | "explicit_confirmation"
  | "denied_by_default";

export type ExecutionStatus =
  | "succeeded"
  | "partially_succeeded"
  | "dry_run_preview"
  | "aborted"
  | "failed";

export type ExecutionState =
  | "created"
  | "validating"
  | "validated"
  | "requires_clarification"
  | "awaiting_approval"
  | "rejected"
  | "authorized"
  | "running"
  | "completed"
  | "partially_completed"
  | "failed"
  | "cancelled"
  | "expired"
  | "dry_run_completed";

export type PlatformSupportStatus =
  | "implemented"
  | "partial"
  | "unsupported"
  | "not_tested"
  | "blocked";

export type OperatingConfiguration = "kerno_core" | "kerno_ai_enabled";

export type ModelRuntimeState =
  | "not_installed"
  | "runtime_unavailable"
  | "model_not_configured"
  | "model_invalid"
  | "manifest_invalid"
  | "checksum_mismatch"
  | "incompatible_version"
  | "installed_not_loaded"
  | "model_unloaded"
  | "loading"
  | "ready"
  | "inference_in_progress"
  | "inference_failed"
  | "degraded"
  | "unavailable";

export interface LocalizedText {
  en: string;
  fa: string;
}

export interface IpcErrorDto {
  code: string;
  category: string;
  message: string;
}

export interface ContractEnvelope<T> {
  schema_version: string;
  contract_kind: string;
  correlation_id: string;
  producer: string;
  timestamp: string;
  payload: T;
}

export interface DetectedLanguageDto {
  primary: LanguageCode;
  script_profile: string;
  confidence: number;
  contains_persian: boolean;
  contains_latin: boolean;
  direction: TextDirection;
}

export interface NormalizedRequestDto {
  request_id: string;
  original_text: string;
  normalized_text: string;
  detected_language: DetectedLanguageDto;
  tokens: string[];
}

export interface ExtractedEntityDto {
  kind: string;
  raw_text: string;
  normalized_text: string;
  confidence: number;
}

export interface IntentDto {
  id: string;
  family: string;
  category: string;
  source_layer: IntelligenceLayer;
  summary_key: string;
  matched_pattern: string | null;
}

export interface IntentConfidenceDto {
  score: number;
  band: string;
  source_layer: IntelligenceLayer;
  rationale: string;
}

export interface ActionStepDto {
  step_id: string;
  order: number;
  depends_on: string[];
  action: { type: string; [key: string]: unknown };
  risk: ActionRisk;
  reversible: boolean;
  preview_description: LocalizedText;
}

export interface ActionPlanDto {
  schema_version: string;
  plan_id: string;
  request_id: string;
  detected_language: LanguageCode;
  status: PlanStatus;
  intent: IntentDto;
  confidence: IntentConfidenceDto;
  target_entities: ExtractedEntityDto[];
  overall_risk: ActionRisk;
  requires_clarification: boolean;
  clarification_prompt_key: string | null;
  human_summary: LocalizedText;
  steps: ActionStepDto[];
  created_at: string;
}

export interface ActionAuthorizationDto {
  authorization_id: string;
  plan_id: string;
  plan_digest: string;
  decision: AuthorizationDecision;
  risk_at_evaluation: ActionRisk;
  granted_by: "policy_engine" | "interactive_user";
  granted_at: string;
  expires_at: string | null;
  reason: string;
}

export interface ApprovalRequestDto {
  request_id: string;
  plan_id: string;
  action_ids: string[];
  step_ids: string[];
  trusted_description: LocalizedText;
  target_resources: string[];
  expected_side_effects: LocalizedText;
  risk: ActionRisk;
  requires_network: boolean;
  requires_privileges: boolean;
  policy_version: string;
  plan_digest: string;
  binding_digest: string;
  nonce: string;
  session_id: string;
  issued_at: string;
  expires_at: string;
}

export interface DryRunStepPreviewDto {
  step_id: string;
  order: number;
  action_id: string;
  trusted_description: LocalizedText;
  resolved_targets: string[];
  risk: ActionRisk;
  confirmation_required: boolean;
  requires_network: boolean;
  requires_privileges: boolean;
  supported_on_host: boolean;
  expected_side_effects: LocalizedText;
}

export interface DryRunPreviewReportDto {
  plan_id: string;
  plan_digest: string;
  overall_risk: ActionRisk;
  policy_decision: AuthorizationDecision;
  requires_confirmation: boolean;
  requires_network: boolean;
  requires_privileges: boolean;
  steps: DryRunStepPreviewDto[];
  unsupported_reasons: string[];
}

export interface InferenceMetricsDto {
  preprocess_us: number;
  language_detect_us: number;
  normalize_us: number;
  fast_nlp_us: number;
  entity_extract_us: number;
  semantic_us: number;
  router_us: number;
  llm_load_ms: number | null;
  llm_inference_ms: number | null;
  validation_us: number;
  planner_us: number;
  total_us: number;
  llm_invoked: boolean;
}

export interface IntelligenceResultDto {
  request_id: string;
  route: IntelligenceRoute;
  status: PlanStatus;
  plan: ActionPlanDto | null;
  explanation: LocalizedText;
  metrics: InferenceMetricsDto;
}

export interface PlanPreviewResponse {
  normalized_request: NormalizedRequestDto;
  plan_envelope: ContractEnvelope<ActionPlanDto>;
  authorization: ActionAuthorizationDto;
  localized_notice: string;
  intelligence: IntelligenceResultDto;
}

export interface ProposalSessionResponse {
  proposal_id: string;
  preview: PlanPreviewResponse;
  dry_run: DryRunPreviewReportDto | null;
  approval_request: ApprovalRequestDto | null;
  can_auto_execute: boolean;
  requires_approval: boolean;
  requires_clarification: boolean;
}

export interface StepExecutionResultDto {
  step_id: string;
  order: number;
  succeeded: boolean;
  summary: string;
  error_message: string | null;
}

export interface ExecutionResultDto {
  execution_id: string;
  plan_id: string;
  authorization_id: string;
  status: ExecutionStatus;
  step_results: StepExecutionResultDto[];
  started_at: string;
  finished_at: string;
  duration_ms: number;
}

export interface ProposalExecutionOutcome {
  proposal_id: string;
  execution: ExecutionResultDto;
  final_state: ExecutionState;
}

export interface ProposalRejectionOutcome {
  proposal_id: string;
  rejected: boolean;
  reason: string;
}

export interface AuditRecordDto {
  record_id: string;
  timestamp: string;
  request_id: string;
  detected_language: LanguageCode;
  request_redacted: string;
  intent_id: string | null;
  intelligence_layer: IntelligenceLayer | null;
  plan_id: string | null;
  plan_digest: string | null;
  overall_risk: ActionRisk | null;
  authorization_decision: AuthorizationDecision;
  execution_status: ExecutionStatus | null;
  error_code: string | null;
  platform: string;
}

export interface AuditEventDto {
  event_id: string;
  execution_id: string;
  plan_id: string;
  plan_digest: string | null;
  action_id: string | null;
  step_id: string | null;
  kind: string;
  timestamp: string;
  platform: string;
  policy_decision: AuthorizationDecision | null;
  risk: ActionRisk | null;
  outcome_summary: string;
  error_category: string | null;
}

export interface HistoryPageDto {
  total_returned: number;
  records: AuditRecordDto[];
  events: AuditEventDto[];
}

export interface ActionDefinitionDto {
  action_id: string;
  supported_intents: string[];
  required_parameters: string[];
  optional_parameters: string[];
  baseline_risk: ActionRisk;
  required_capabilities: string[];
  authorization_level: AuthorizationLevel;
  requires_network: boolean;
  requires_privileges: boolean;
  supported_platforms: string[];
  timeout_ms: number;
  max_output_bytes: number;
  idempotent: boolean;
  reversible: boolean;
  audit_required: boolean;
  handler_owner: string;
  executable_in_stage3: boolean;
}

export interface ExecutionLimitsConfigDto {
  max_plan_steps: number;
  max_concurrent_executions: number;
  default_timeout_ms: number;
  max_output_bytes: number;
  max_search_results: number;
  max_search_depth: number;
  approved_app_dirs: string[];
  allow_package_managers: boolean;
  audit_retention_days: number;
}

export interface SecurityOverviewDto {
  policy_version: string;
  default_policy: string;
  allow_privilege_escalation: boolean;
  require_sha256_verification: boolean;
  authorization_ttl_seconds: number;
  allowed_roots: string[];
  allowed_applications: string[];
  execution_limits: ExecutionLimitsConfigDto;
  registered_actions: ActionDefinitionDto[];
  recent_security_events: AuditEventDto[];
}

export interface ModelDescriptorDto {
  id: string;
  name: string;
  version: string;
  family: string;
  parameter_count: string;
  quantization: string;
  format: string;
  file_name: string;
  sha256: string | null;
  size_bytes: number;
  min_ram_bytes: number;
  context_length: number;
  supported_languages: LanguageCode[];
  schema_compatibility: string;
  license: string;
  recommended_tier: string;
  selection_status: string;
  benchmark_status: string;
}

export interface GgufMetadataSummaryDto {
  gguf_version: number;
  tensor_count: number;
  metadata_kv_count: number;
  architecture: string | null;
  model_name: string | null;
  context_length: number | null;
  quantization_version: number | null;
  file_type: number | null;
}

export interface ModelRuntimeStatusDto {
  state: ModelRuntimeState;
  active_model: ModelDescriptorDto | null;
  backend: string;
  model_path: string | null;
  gguf_metadata: GgufMetadataSummaryDto | null;
  last_verified_at: string | null;
  diagnostic_message: string | null;
}

export interface GgufValidationReportDto {
  path: string;
  file_size_bytes: number;
  sha256: string;
  metadata: GgufMetadataSummaryDto;
  matches_manifest_entry: string | null;
  checksum_matches_manifest: boolean;
}

export interface CoreReadinessDto {
  edition_mode: OperatingConfiguration;
  nlp_status: string;
  semantic_status: string;
  planner_status: string;
  security_status: string;
  storage_status: string;
  offline_ready: boolean;
}

export interface OptionalAiStatusDto {
  optional: boolean;
  state: ModelRuntimeState;
  runtime_installed: boolean;
  runtime_path: string | null;
  runtime_version: string | null;
  model_configured: boolean;
  model_path: string | null;
  model_loaded: boolean;
  compatibility_status: string;
  inference_ready: boolean;
  diagnostic_message: string;
}

export interface ModelManagerSnapshotDto {
  runtime_status: ModelRuntimeStatusDto;
  optional_ai: OptionalAiStatusDto;
  llama_cli_detected: boolean;
  llama_cli_path: string | null;
  configured_model_path: string | null;
  configured_manifest_path: string;
  configured_weights_dir: string;
  cpu_threads: number;
  context_window: number;
  max_output_tokens: number;
  inference_timeout_ms: number;
  catalog_models: ModelDescriptorDto[];
  non_llm_intelligence_ready: boolean;
}

export interface DesktopPreferencesDto {
  language: UiLanguage;
  theme: UiTheme;
  density: UiDensity;
  configured_model_path: string | null;
  configured_llama_cli_path: string | null;
  dismissed_optional_ai_banner: boolean;
}

export interface DesktopPreferencesUpdate {
  language?: UiLanguage;
  theme?: UiTheme;
  density?: UiDensity;
  configured_model_path?: string | null;
  configured_llama_cli_path?: string | null;
  dismissed_optional_ai_banner?: boolean;
}

export interface PlatformCapabilityEntryDto {
  action_id: string;
  windows: PlatformSupportStatus;
  linux: PlatformSupportStatus;
  macos: PlatformSupportStatus;
  notes: string;
}

export interface PackageManagerInfoDto {
  id: string;
  name: string;
  executable_path: string | null;
  version: string | null;
  platform: string;
  supported_operations: string[];
  available: boolean;
  requires_network: boolean;
  notes: string;
}

export interface SystemDiskInfoDto {
  name: string;
  mount_point: string;
  total_bytes: number;
  available_bytes: number;
}

export interface SystemInfoReportDto {
  os_name: string;
  os_version: string;
  arch: string;
  hostname: string;
  total_memory_bytes: number;
  available_memory_bytes: number;
  disks: SystemDiskInfoDto[];
  current_directory: string | null;
}

export interface DoctorReportDto {
  product_name: string;
  app_version: string;
  contract_schema_version: string;
  operating_configuration: OperatingConfiguration;
  core_ready: boolean;
  platform: string;
  offline_only: boolean;
  dry_run_default: boolean;
  intent_registry_count: number;
  registered_actions_count: number;
  semantic_exemplar_count: number;
  package_managers_detected: number;
  model_status: ModelRuntimeStatusDto;
  audit_records_count: number;
}

export interface MigrationReportDto {
  status:
    | "target_already_exists"
    | "no_legacy_data_found"
    | "migrated_successfully"
    | "legacy_source_invalid";
  source_path: string | null;
  target_path: string;
  note: string;
}

export interface DiagnosticsSnapshotDto {
  doctor: DoctorReportDto;
  core_readiness: CoreReadinessDto;
  optional_ai: OptionalAiStatusDto;
  system_info: SystemInfoReportDto | null;
  capabilities: PlatformCapabilityEntryDto[];
  package_managers: PackageManagerInfoDto[];
  audit_events_count: number;
  database_status: string;
  ipc_status: string;
  nlp_status: string;
  semantic_status: string;
  recent_errors: AuditEventDto[];
  migration_report?: MigrationReportDto | null;
}

export interface PlanIpcRequest {
  raw_text: string;
  locale_hint: LanguageCode | null;
  working_directory: string | null;
  session_id?: string | null;
}

export interface HistoryQueryIpcRequest {
  search_query?: string | null;
  decision_filter?: string | null;
  limit?: number;
}

export function resolveUiDirection(lang: LanguageCode | UiLanguage): TextDirection {
  if (lang === "fa") {
    return "rtl";
  }
  if (lang === "en") {
    return "ltr";
  }
  return "auto";
}
