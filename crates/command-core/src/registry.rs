//! Trusted Action Registry domain types, capability metadata, and platform support status.

use serde::{Deserialize, Serialize};

use crate::action::{ActionRisk, TypedAction};
use crate::types::TargetPlatform;

/// Operating-system capability required to execute a registered action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityRequirement {
    FilesystemRead,
    FilesystemWrite,
    FilesystemTrash,
    ProcessInspect,
    SystemInspect,
    ApplicationLaunch,
    PackageManage,
    NetworkAccess,
    ElevatedPrivilege,
}

/// Authoritative authorization level required by policy for a registered action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthorizationLevel {
    AutoPermitted,
    ExplicitConfirmation,
    DeniedByDefault,
}

/// Honest per-platform capability implementation status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlatformSupportStatus {
    Implemented,
    Partial,
    Unsupported,
    NotTested,
    Blocked,
}

/// Complete trusted metadata record for a registered executable action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionDefinition {
    pub action_id: String,
    pub supported_intents: Vec<String>,
    pub required_parameters: Vec<String>,
    pub optional_parameters: Vec<String>,
    pub baseline_risk: ActionRisk,
    pub required_capabilities: Vec<CapabilityRequirement>,
    pub authorization_level: AuthorizationLevel,
    pub requires_network: bool,
    pub requires_privileges: bool,
    pub supported_platforms: Vec<TargetPlatform>,
    pub timeout_ms: u64,
    pub max_output_bytes: usize,
    pub idempotent: bool,
    pub reversible: bool,
    pub audit_required: bool,
    pub handler_owner: String,
    pub executable_in_stage3: bool,
}

/// Platform capability matrix row reporting actual per-OS support status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformCapabilityEntry {
    pub action_id: String,
    pub windows: PlatformSupportStatus,
    pub linux: PlatformSupportStatus,
    pub macos: PlatformSupportStatus,
    pub notes: String,
}

/// Maps any `TypedAction` variant to its canonical registered action identifier.
#[must_use]
pub const fn canonical_action_id(action: &TypedAction) -> &'static str {
    match action {
        TypedAction::ResolveKnownDirectory { .. } => "fs.resolve_known_directory",
        TypedAction::ListDirectory { .. } => "fs.list_directory",
        TypedAction::SearchFiles { .. } => "fs.search_files",
        TypedAction::ReadFileMetadata { .. } => "fs.read_metadata",
        TypedAction::CollectFileMetadata { .. } => "fs.collect_metadata",
        TypedAction::SortResults { .. } => "fs.sort_results",
        TypedAction::PresentResults { .. } => "fs.present_results",
        TypedAction::CreateDirectory { .. } => "fs.create_directory",
        TypedAction::CopyPath { .. } => "fs.copy_path",
        TypedAction::MovePath { .. } => "fs.move_path",
        TypedAction::TrashPath { .. } => "fs.trash_path",
        TypedAction::DeletePathPermanently { .. } => "fs.delete_permanently",
        TypedAction::LaunchApplication { .. } => "app.launch",
        TypedAction::InstallPackage { .. } => "pkg.install",
        TypedAction::UninstallPackage { .. } => "pkg.uninstall",
        TypedAction::ListProcesses { .. } => "proc.list",
        TypedAction::TerminateProcess { .. } => "proc.terminate",
        TypedAction::QuerySystemInfo { .. } => "sys.query_info",
        TypedAction::OpenUrl { .. } => "net.open_url",
    }
}
