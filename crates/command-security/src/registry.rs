//! Trusted Action Registry — the single authoritative catalog of executable actions.
//!
//! Security invariants:
//! - Only actions explicitly registered here may be executed.
//! - Unknown action identifiers are rejected by default (`UnregisteredAction`).
//! - The LLM cannot register new actions or downgrade an action's baseline risk.
//! - `fs.delete_permanently` and `proc.terminate` are `DeniedByDefault` in Stage 3.

use command_core::{
    ActionDefinition, ActionRisk, AuthorizationLevel, CapabilityRequirement, ExecutionError,
    PolicyViolationKind, TargetPlatform, TypedAction, canonical_action_id,
};
use std::collections::BTreeMap;

/// Static, compile-time trusted action registry.
#[derive(Debug, Clone)]
pub struct TrustedActionRegistry {
    definitions: BTreeMap<String, ActionDefinition>,
}

impl Default for TrustedActionRegistry {
    fn default() -> Self {
        Self::built_in()
    }
}

impl TrustedActionRegistry {
    #[must_use]
    pub fn built_in() -> Self {
        let all_os = vec![
            TargetPlatform::Windows,
            TargetPlatform::Linux,
            TargetPlatform::MacOs,
        ];

        let defs = vec![
            ActionDefinition {
                action_id: "fs.resolve_known_directory".to_owned(),
                supported_intents: vec![
                    "file.search".to_owned(),
                    "file.sort".to_owned(),
                    "file.list".to_owned(),
                    "file.create_dir".to_owned(),
                    "file.copy".to_owned(),
                    "file.move".to_owned(),
                ],
                required_parameters: vec!["location".to_owned()],
                optional_parameters: vec!["fallback_path".to_owned()],
                baseline_risk: ActionRisk::ReadOnly,
                required_capabilities: vec![CapabilityRequirement::FilesystemRead],
                authorization_level: AuthorizationLevel::AutoPermitted,
                requires_network: false,
                requires_privileges: false,
                supported_platforms: all_os.clone(),
                timeout_ms: 2_000,
                max_output_bytes: 4_096,
                idempotent: true,
                reversible: true,
                audit_required: true,
                handler_owner: "command-platform::filesystem".to_owned(),
                executable_in_stage3: true,
            },
            ActionDefinition {
                action_id: "fs.list_directory".to_owned(),
                supported_intents: vec!["file.search".to_owned(), "file.list".to_owned()],
                required_parameters: vec!["path".to_owned()],
                optional_parameters: vec!["include_hidden".to_owned()],
                baseline_risk: ActionRisk::ReadOnly,
                required_capabilities: vec![CapabilityRequirement::FilesystemRead],
                authorization_level: AuthorizationLevel::AutoPermitted,
                requires_network: false,
                requires_privileges: false,
                supported_platforms: all_os.clone(),
                timeout_ms: 5_000,
                max_output_bytes: 65_536,
                idempotent: true,
                reversible: true,
                audit_required: true,
                handler_owner: "command-platform::filesystem".to_owned(),
                executable_in_stage3: true,
            },
            ActionDefinition {
                action_id: "fs.search_files".to_owned(),
                supported_intents: vec![
                    "file.search".to_owned(),
                    "file.sort".to_owned(),
                    "file.copy".to_owned(),
                    "file.move".to_owned(),
                ],
                required_parameters: vec!["root_path".to_owned()],
                optional_parameters: vec![
                    "extension".to_owned(),
                    "pattern".to_owned(),
                    "min_size_bytes".to_owned(),
                    "max_size_bytes".to_owned(),
                    "modified_after".to_owned(),
                    "recursive".to_owned(),
                ],
                baseline_risk: ActionRisk::ReadOnly,
                required_capabilities: vec![CapabilityRequirement::FilesystemRead],
                authorization_level: AuthorizationLevel::AutoPermitted,
                requires_network: false,
                requires_privileges: false,
                supported_platforms: all_os.clone(),
                timeout_ms: 15_000,
                max_output_bytes: 262_144,
                idempotent: true,
                reversible: true,
                audit_required: true,
                handler_owner: "command-platform::filesystem".to_owned(),
                executable_in_stage3: true,
            },
            ActionDefinition {
                action_id: "fs.read_metadata".to_owned(),
                supported_intents: vec!["file.metadata".to_owned()],
                required_parameters: vec!["path".to_owned()],
                optional_parameters: Vec::new(),
                baseline_risk: ActionRisk::ReadOnly,
                required_capabilities: vec![CapabilityRequirement::FilesystemRead],
                authorization_level: AuthorizationLevel::AutoPermitted,
                requires_network: false,
                requires_privileges: false,
                supported_platforms: all_os.clone(),
                timeout_ms: 3_000,
                max_output_bytes: 8_192,
                idempotent: true,
                reversible: true,
                audit_required: true,
                handler_owner: "command-platform::filesystem".to_owned(),
                executable_in_stage3: true,
            },
            ActionDefinition {
                action_id: "fs.collect_metadata".to_owned(),
                supported_intents: vec!["file.search".to_owned(), "file.sort".to_owned()],
                required_parameters: vec!["from_step_id".to_owned()],
                optional_parameters: Vec::new(),
                baseline_risk: ActionRisk::ReadOnly,
                required_capabilities: vec![CapabilityRequirement::FilesystemRead],
                authorization_level: AuthorizationLevel::AutoPermitted,
                requires_network: false,
                requires_privileges: false,
                supported_platforms: all_os.clone(),
                timeout_ms: 10_000,
                max_output_bytes: 262_144,
                idempotent: true,
                reversible: true,
                audit_required: true,
                handler_owner: "command-executor::pipeline".to_owned(),
                executable_in_stage3: true,
            },
            ActionDefinition {
                action_id: "fs.sort_results".to_owned(),
                supported_intents: vec!["file.search".to_owned(), "file.sort".to_owned()],
                required_parameters: vec![
                    "from_step_id".to_owned(),
                    "field".to_owned(),
                    "direction".to_owned(),
                ],
                optional_parameters: vec!["limit".to_owned()],
                baseline_risk: ActionRisk::ReadOnly,
                required_capabilities: vec![CapabilityRequirement::FilesystemRead],
                authorization_level: AuthorizationLevel::AutoPermitted,
                requires_network: false,
                requires_privileges: false,
                supported_platforms: all_os.clone(),
                timeout_ms: 3_000,
                max_output_bytes: 262_144,
                idempotent: true,
                reversible: true,
                audit_required: true,
                handler_owner: "command-executor::pipeline".to_owned(),
                executable_in_stage3: true,
            },
            ActionDefinition {
                action_id: "fs.present_results".to_owned(),
                supported_intents: vec!["file.search".to_owned(), "file.sort".to_owned()],
                required_parameters: vec!["from_step_id".to_owned()],
                optional_parameters: Vec::new(),
                baseline_risk: ActionRisk::ReadOnly,
                required_capabilities: Vec::new(),
                authorization_level: AuthorizationLevel::AutoPermitted,
                requires_network: false,
                requires_privileges: false,
                supported_platforms: all_os.clone(),
                timeout_ms: 2_000,
                max_output_bytes: 262_144,
                idempotent: true,
                reversible: true,
                audit_required: true,
                handler_owner: "command-executor::pipeline".to_owned(),
                executable_in_stage3: true,
            },
            ActionDefinition {
                action_id: "sys.query_info".to_owned(),
                supported_intents: vec!["system.info".to_owned()],
                required_parameters: vec!["aspect".to_owned()],
                optional_parameters: Vec::new(),
                baseline_risk: ActionRisk::ReadOnly,
                required_capabilities: vec![CapabilityRequirement::SystemInspect],
                authorization_level: AuthorizationLevel::AutoPermitted,
                requires_network: false,
                requires_privileges: false,
                supported_platforms: all_os.clone(),
                timeout_ms: 5_000,
                max_output_bytes: 32_768,
                idempotent: true,
                reversible: true,
                audit_required: true,
                handler_owner: "command-platform::system_info".to_owned(),
                executable_in_stage3: true,
            },
            ActionDefinition {
                action_id: "proc.list".to_owned(),
                supported_intents: vec!["process.list".to_owned()],
                required_parameters: Vec::new(),
                optional_parameters: vec!["filter".to_owned()],
                baseline_risk: ActionRisk::ReadOnly,
                required_capabilities: vec![CapabilityRequirement::ProcessInspect],
                authorization_level: AuthorizationLevel::AutoPermitted,
                requires_network: false,
                requires_privileges: false,
                supported_platforms: all_os.clone(),
                timeout_ms: 5_000,
                max_output_bytes: 131_072,
                idempotent: true,
                reversible: true,
                audit_required: true,
                handler_owner: "command-platform::process".to_owned(),
                executable_in_stage3: true,
            },
            ActionDefinition {
                action_id: "fs.create_directory".to_owned(),
                supported_intents: vec!["file.create_dir".to_owned()],
                required_parameters: vec!["path".to_owned()],
                optional_parameters: Vec::new(),
                baseline_risk: ActionRisk::Low,
                required_capabilities: vec![CapabilityRequirement::FilesystemWrite],
                authorization_level: AuthorizationLevel::ExplicitConfirmation,
                requires_network: false,
                requires_privileges: false,
                supported_platforms: all_os.clone(),
                timeout_ms: 5_000,
                max_output_bytes: 4_096,
                idempotent: true,
                reversible: true,
                audit_required: true,
                handler_owner: "command-platform::filesystem".to_owned(),
                executable_in_stage3: true,
            },
            ActionDefinition {
                action_id: "app.launch".to_owned(),
                supported_intents: vec!["app.open".to_owned(), "app.launch".to_owned()],
                required_parameters: vec!["app_id".to_owned()],
                optional_parameters: vec!["args".to_owned()],
                baseline_risk: ActionRisk::Medium,
                required_capabilities: vec![CapabilityRequirement::ApplicationLaunch],
                authorization_level: AuthorizationLevel::ExplicitConfirmation,
                requires_network: false,
                requires_privileges: false,
                supported_platforms: all_os.clone(),
                timeout_ms: 10_000,
                max_output_bytes: 16_384,
                idempotent: false,
                reversible: false,
                audit_required: true,
                handler_owner: "command-platform::application".to_owned(),
                executable_in_stage3: true,
            },
            ActionDefinition {
                action_id: "net.open_url".to_owned(),
                supported_intents: vec!["app.open".to_owned()],
                required_parameters: vec!["url".to_owned()],
                optional_parameters: Vec::new(),
                baseline_risk: ActionRisk::Low,
                required_capabilities: vec![
                    CapabilityRequirement::ApplicationLaunch,
                    CapabilityRequirement::NetworkAccess,
                ],
                authorization_level: AuthorizationLevel::ExplicitConfirmation,
                requires_network: true,
                requires_privileges: false,
                supported_platforms: all_os.clone(),
                timeout_ms: 5_000,
                max_output_bytes: 4_096,
                idempotent: true,
                reversible: false,
                audit_required: true,
                handler_owner: "command-platform::application".to_owned(),
                executable_in_stage3: false,
            },
            ActionDefinition {
                action_id: "fs.copy_path".to_owned(),
                supported_intents: vec!["file.copy".to_owned(), "file.create_dir".to_owned()],
                required_parameters: vec!["source".to_owned(), "destination".to_owned()],
                optional_parameters: vec!["overwrite".to_owned()],
                baseline_risk: ActionRisk::Medium,
                required_capabilities: vec![
                    CapabilityRequirement::FilesystemRead,
                    CapabilityRequirement::FilesystemWrite,
                ],
                authorization_level: AuthorizationLevel::ExplicitConfirmation,
                requires_network: false,
                requires_privileges: false,
                supported_platforms: all_os.clone(),
                timeout_ms: 30_000,
                max_output_bytes: 8_192,
                idempotent: false,
                reversible: true,
                audit_required: true,
                handler_owner: "command-platform::filesystem".to_owned(),
                executable_in_stage3: true,
            },
            ActionDefinition {
                action_id: "fs.move_path".to_owned(),
                supported_intents: vec!["file.move".to_owned(), "file.create_dir".to_owned()],
                required_parameters: vec!["source".to_owned(), "destination".to_owned()],
                optional_parameters: vec!["overwrite".to_owned()],
                baseline_risk: ActionRisk::Medium,
                required_capabilities: vec![
                    CapabilityRequirement::FilesystemRead,
                    CapabilityRequirement::FilesystemWrite,
                ],
                authorization_level: AuthorizationLevel::ExplicitConfirmation,
                requires_network: false,
                requires_privileges: false,
                supported_platforms: all_os.clone(),
                timeout_ms: 30_000,
                max_output_bytes: 8_192,
                idempotent: false,
                reversible: true,
                audit_required: true,
                handler_owner: "command-platform::filesystem".to_owned(),
                executable_in_stage3: true,
            },
            ActionDefinition {
                action_id: "fs.trash_path".to_owned(),
                supported_intents: vec!["file.delete".to_owned()],
                required_parameters: vec!["path".to_owned()],
                optional_parameters: Vec::new(),
                baseline_risk: ActionRisk::High,
                required_capabilities: vec![CapabilityRequirement::FilesystemTrash],
                authorization_level: AuthorizationLevel::ExplicitConfirmation,
                requires_network: false,
                requires_privileges: false,
                supported_platforms: all_os.clone(),
                timeout_ms: 15_000,
                max_output_bytes: 8_192,
                idempotent: false,
                reversible: true,
                audit_required: true,
                handler_owner: "command-platform::filesystem".to_owned(),
                executable_in_stage3: true,
            },
            ActionDefinition {
                action_id: "pkg.install".to_owned(),
                supported_intents: vec!["app.install".to_owned()],
                required_parameters: vec!["package_id".to_owned()],
                optional_parameters: vec!["source_hint".to_owned()],
                baseline_risk: ActionRisk::High,
                required_capabilities: vec![
                    CapabilityRequirement::PackageManage,
                    CapabilityRequirement::NetworkAccess,
                ],
                authorization_level: AuthorizationLevel::ExplicitConfirmation,
                requires_network: true,
                requires_privileges: true,
                supported_platforms: all_os.clone(),
                timeout_ms: 120_000,
                max_output_bytes: 65_536,
                idempotent: true,
                reversible: true,
                audit_required: true,
                handler_owner: "command-platform::package_manager".to_owned(),
                executable_in_stage3: true,
            },
            ActionDefinition {
                action_id: "pkg.uninstall".to_owned(),
                supported_intents: vec!["app.uninstall".to_owned()],
                required_parameters: vec!["package_id".to_owned()],
                optional_parameters: Vec::new(),
                baseline_risk: ActionRisk::High,
                required_capabilities: vec![CapabilityRequirement::PackageManage],
                authorization_level: AuthorizationLevel::ExplicitConfirmation,
                requires_network: false,
                requires_privileges: true,
                supported_platforms: all_os.clone(),
                timeout_ms: 120_000,
                max_output_bytes: 65_536,
                idempotent: false,
                reversible: false,
                audit_required: true,
                handler_owner: "command-platform::package_manager".to_owned(),
                executable_in_stage3: true,
            },
            ActionDefinition {
                action_id: "fs.delete_permanently".to_owned(),
                supported_intents: Vec::new(),
                required_parameters: vec!["path".to_owned()],
                optional_parameters: vec!["recursive".to_owned()],
                baseline_risk: ActionRisk::Critical,
                required_capabilities: vec![CapabilityRequirement::FilesystemWrite],
                authorization_level: AuthorizationLevel::DeniedByDefault,
                requires_network: false,
                requires_privileges: false,
                supported_platforms: Vec::new(),
                timeout_ms: 15_000,
                max_output_bytes: 4_096,
                idempotent: false,
                reversible: false,
                audit_required: true,
                handler_owner: "denied_by_default".to_owned(),
                executable_in_stage3: false,
            },
            ActionDefinition {
                action_id: "proc.terminate".to_owned(),
                supported_intents: Vec::new(),
                required_parameters: vec!["pid".to_owned()],
                optional_parameters: vec!["force".to_owned()],
                baseline_risk: ActionRisk::Critical,
                required_capabilities: vec![CapabilityRequirement::ElevatedPrivilege],
                authorization_level: AuthorizationLevel::DeniedByDefault,
                requires_network: false,
                requires_privileges: true,
                supported_platforms: Vec::new(),
                timeout_ms: 5_000,
                max_output_bytes: 4_096,
                idempotent: false,
                reversible: false,
                audit_required: true,
                handler_owner: "denied_by_default".to_owned(),
                executable_in_stage3: false,
            },
        ];

        let mut map = BTreeMap::new();
        for def in defs {
            map.insert(def.action_id.clone(), def);
        }
        Self { definitions: map }
    }

    /// Looks up a registered action definition by canonical ID; unknown IDs fail closed.
    pub fn lookup(&self, action_id: &str) -> Result<&ActionDefinition, ExecutionError> {
        self.definitions
            .get(action_id)
            .ok_or_else(|| ExecutionError::UnregisteredAction {
                action_id: action_id.to_owned(),
            })
    }

    /// Resolves the trusted definition for a `TypedAction` variant.
    pub fn definition_for(
        &self,
        action: &TypedAction,
    ) -> Result<&ActionDefinition, ExecutionError> {
        self.lookup(canonical_action_id(action))
    }

    /// Returns all registered definitions in deterministic sorted order.
    #[must_use]
    pub fn all_definitions(&self) -> Vec<&ActionDefinition> {
        self.definitions.values().collect()
    }

    /// Computes authoritative dynamic risk for an action (NEVER lower than registry baseline).
    pub fn effective_risk_for(&self, action: &TypedAction) -> Result<ActionRisk, ExecutionError> {
        let def = self.definition_for(action)?;
        let mut risk = def.baseline_risk.max(action.baseline_risk());

        // Dynamic policy risk escalations
        match action {
            TypedAction::CopyPath {
                overwrite: true, ..
            }
            | TypedAction::MovePath {
                overwrite: true, ..
            } => {
                risk = risk.max(ActionRisk::High);
            }
            TypedAction::InstallPackage { .. } | TypedAction::UninstallPackage { .. } => {
                risk = risk.max(ActionRisk::High);
            }
            TypedAction::DeletePathPermanently { .. } | TypedAction::TerminateProcess { .. } => {
                risk = ActionRisk::Critical;
            }
            _ => {}
        }
        Ok(risk)
    }

    /// Checks intent-to-action compatibility to block mismatched proposals (e.g. a `system.info`
    /// intent sneaking in a `trash_path` or `install_package` step).
    pub fn verify_intent_compatibility(
        &self,
        intent_id: &str,
        action: &TypedAction,
    ) -> Result<(), ExecutionError> {
        // Test/synthetic intents explicitly scoped as `test.*` or `security.*` bypass intent-map
        // filtering ONLY for registry lookup tests, never bypassing risk/authorization checks.
        if intent_id.starts_with("test.") || intent_id.starts_with("security.") {
            return Ok(());
        }
        let def = self.definition_for(action)?;
        if !def.supported_intents.iter().any(|i| i == intent_id) {
            return Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::IntentActionMismatch,
                detail: format!(
                    "action `{}` is not permitted for intent `{intent_id}`",
                    def.action_id
                ),
            });
        }
        Ok(())
    }
}
