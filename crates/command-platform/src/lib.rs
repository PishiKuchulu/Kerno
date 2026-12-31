//! Cross-platform operating-system capability adapters for FARMAN.
//!
//! Architectural invariant: ALL `#[cfg(target_os = "...")]` OS-specific branches
//! in the workspace live exclusively inside `command-platform`. No raw shell
//! command execution (`cmd /C`, `sh -c`, `powershell -Command`) exists here.

pub mod application;
pub mod filesystem;
pub mod package_manager;
pub mod process;
pub mod process_runner;
pub mod system_info;

use command_core::ports::{FileSearchQuery, PlatformCapabilities};
use command_core::{
    ExecutionError, FileMetadataReport, FileSearchEntry, KnownDirectory, PlatformCapabilityEntry,
    PlatformSupportStatus, ProcessEntry, SystemInfoAspect, SystemInfoReport, TargetPlatform,
};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

/// Detects the current host operating system as a canonical `TargetPlatform`.
#[must_use]
pub const fn current_platform() -> TargetPlatform {
    #[cfg(target_os = "windows")]
    {
        TargetPlatform::Windows
    }
    #[cfg(target_os = "linux")]
    {
        TargetPlatform::Linux
    }
    #[cfg(target_os = "macos")]
    {
        TargetPlatform::MacOs
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        TargetPlatform::Other
    }
}

/// Returns the native platform adapter for the current host OS.
#[must_use]
pub fn native_platform() -> Box<dyn PlatformCapabilities> {
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WindowsPlatform::new())
    }
    #[cfg(target_os = "linux")]
    {
        Box::new(linux::LinuxPlatform::new())
    }
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::MacOsPlatform::new())
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        Box::new(DryRunPlatform::new(TargetPlatform::Other))
    }
}

/// Honest per-OS capability support matrix for every registered Stage 3 action.
///
/// Linux and macOS native implementations are authored and configured in `.github/workflows/ci.yml`,
/// and honestly marked `NotTested` until executed natively on Linux/macOS CI runners.
#[must_use]
pub fn platform_capability_matrix() -> Vec<PlatformCapabilityEntry> {
    use PlatformSupportStatus::{Implemented, NotTested, Partial, Unsupported};
    vec![
        PlatformCapabilityEntry {
            action_id: "fs.resolve_known_directory".to_owned(),
            windows: Implemented,
            linux: NotTested,
            macos: NotTested,
            notes: "Uses native Known Folders (Win), XDG (Linux), Standard Dirs (macOS) via `dirs`.".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "fs.list_directory".to_owned(),
            windows: Implemented,
            linux: NotTested,
            macos: NotTested,
            notes: "Read-only sorted directory listing.".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "fs.search_files".to_owned(),
            windows: Implemented,
            linux: NotTested,
            macos: NotTested,
            notes: "Bounded iterative scan; never follows symlinks; enforces depth, count, timeout, cancel.".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "fs.read_metadata".to_owned(),
            windows: Implemented,
            linux: NotTested,
            macos: NotTested,
            notes: "Uses `symlink_metadata` only; never reads file contents.".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "fs.collect_metadata".to_owned(),
            windows: Implemented,
            linux: NotTested,
            macos: NotTested,
            notes: "Pipeline step enriching prior `fs.search_files` entries.".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "fs.sort_results".to_owned(),
            windows: Implemented,
            linux: NotTested,
            macos: NotTested,
            notes: "Read-only in-memory sorting of search/metadata results; never mutates files.".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "fs.present_results".to_owned(),
            windows: Implemented,
            linux: NotTested,
            macos: NotTested,
            notes: "Bounded presentation formatting step.".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "fs.create_directory".to_owned(),
            windows: Implemented,
            linux: NotTested,
            macos: NotTested,
            notes: "Symlink-checked directory creation.".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "fs.copy_path".to_owned(),
            windows: Implemented,
            linux: NotTested,
            macos: NotTested,
            notes: "Conflict-safe regular file copy with byte-count verification; rejects symlinks.".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "fs.move_path".to_owned(),
            windows: Implemented,
            linux: NotTested,
            macos: NotTested,
            notes: "Atomic rename with verified cross-device copy-before-delete; rejects silent overwrite.".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "fs.trash_path".to_owned(),
            windows: Implemented,
            linux: NotTested,
            macos: NotTested,
            notes: "OS Recycle Bin / Trash via `trash` crate; ZERO permanent-delete fallback.".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "fs.delete_permanently".to_owned(),
            windows: Unsupported,
            linux: Unsupported,
            macos: Unsupported,
            notes: "Denied by default policy; outside default supported Stage 3 behavior.".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "app.launch".to_owned(),
            windows: Partial,
            linux: NotTested,
            macos: NotTested,
            notes: "Vetted installation directory discovery + shell-free launch; explicit allowlist required.".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "sys.query_info".to_owned(),
            windows: Implemented,
            linux: NotTested,
            macos: NotTested,
            notes: "Native `sysinfo` OS/arch/RAM/disk/hostname inspection (no secrets/env).".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "proc.list".to_owned(),
            windows: Implemented,
            linux: NotTested,
            macos: NotTested,
            notes: "Native `sysinfo` PID/name/status/memory list (excludes env vars & secret cmdline).".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "proc.terminate".to_owned(),
            windows: Unsupported,
            linux: Unsupported,
            macos: Unsupported,
            notes: "Denied by default; not in approved Stage 2 intent contract.".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "pkg.install".to_owned(),
            windows: Partial,
            linux: NotTested,
            macos: NotTested,
            notes: "winget discovery verified locally; install/uninstall execution tested via FakePackageManagerAdapter (no live host pkg mutation in CI).".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "pkg.uninstall".to_owned(),
            windows: Partial,
            linux: NotTested,
            macos: NotTested,
            notes: "Explicit confirmation + package ID validation; never auto-elevates.".to_owned(),
        },
        PlatformCapabilityEntry {
            action_id: "net.open_url".to_owned(),
            windows: Unsupported,
            linux: Unsupported,
            macos: Unsupported,
            notes: "Deferred to Stage 4 desktop/browser UX integration.".to_owned(),
        },
    ]
}

pub(crate) fn list_directory_readonly(
    path: &str,
    include_hidden: bool,
) -> Result<Vec<String>, ExecutionError> {
    let dir_path = std::path::Path::new(path);
    crate::filesystem::reject_ancestor_reparse_points(dir_path)?;
    let meta = std::fs::symlink_metadata(dir_path).map_err(|e| {
        ExecutionError::PlatformOperationFailed {
            operation: "list_directory".to_owned(),
            detail: e.to_string(),
        }
    })?;
    if crate::filesystem::is_symlink_or_reparse_point(&meta) {
        return Err(ExecutionError::SymlinkEscapeBlocked {
            path: path.to_owned(),
            resolved: std::fs::canonicalize(dir_path)
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| "<unresolvable>".to_owned()),
        });
    }
    let entries = std::fs::read_dir(path).map_err(|e| ExecutionError::PlatformOperationFailed {
        operation: "list_directory".to_owned(),
        detail: e.to_string(),
    })?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| ExecutionError::PlatformOperationFailed {
            operation: "list_directory".to_owned(),
            detail: e.to_string(),
        })?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !include_hidden && name.starts_with('.') {
            continue;
        }
        names.push(name);
    }
    names.sort();
    Ok(names)
}

/// Deterministic, side-effect-free platform adapter for previews and automated tests.
#[derive(Debug)]
pub struct DryRunPlatform {
    platform: TargetPlatform,
    recorded_operations: Mutex<Vec<String>>,
}

impl DryRunPlatform {
    #[must_use]
    pub fn new(platform: TargetPlatform) -> Self {
        Self {
            platform,
            recorded_operations: Mutex::new(Vec::new()),
        }
    }

    #[must_use]
    pub fn recorded_operations(&self) -> Vec<String> {
        self.recorded_operations
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    fn record(&self, op: String) {
        if let Ok(mut guard) = self.recorded_operations.lock() {
            guard.push(op);
        }
    }
}

impl PlatformCapabilities for DryRunPlatform {
    fn target_platform(&self) -> TargetPlatform {
        self.platform
    }

    fn resolve_known_directory(
        &self,
        location: KnownDirectory,
        fallback_path: Option<&str>,
    ) -> Result<String, ExecutionError> {
        self.record(format!(
            "resolve_known_directory(location={location:?}, fallback={fallback_path:?})"
        ));
        Ok(format!("/dry-run/{location:?}"))
    }

    fn list_directory(
        &self,
        path: &str,
        include_hidden: bool,
    ) -> Result<Vec<String>, ExecutionError> {
        self.record(format!(
            "list_directory(path={path}, include_hidden={include_hidden})"
        ));
        Ok(vec![format!("[dry-run] listing of {path}")])
    }

    fn search_files(
        &self,
        query: &FileSearchQuery,
    ) -> Result<Vec<FileSearchEntry>, ExecutionError> {
        self.record(format!(
            "search_files(root={}, ext={:?})",
            query.root_path, query.extension
        ));
        Ok(vec![FileSearchEntry {
            path: format!("{}/sample.pdf", query.root_path),
            name: "sample.pdf".to_owned(),
            size_bytes: 1024,
            is_dir: false,
            modified_epoch_secs: Some(1_700_000_000),
        }])
    }

    fn read_file_metadata(&self, path: &str) -> Result<String, ExecutionError> {
        self.record(format!("read_file_metadata(path={path})"));
        Ok(format!("[dry-run] metadata for {path}"))
    }

    fn read_file_metadata_report(&self, path: &str) -> Result<FileMetadataReport, ExecutionError> {
        self.record(format!("read_file_metadata_report(path={path})"));
        Ok(FileMetadataReport {
            path: path.to_owned(),
            is_file: true,
            is_dir: false,
            is_symlink: false,
            size_bytes: 128,
            readonly: false,
            modified_epoch_secs: Some(1_700_000_000),
        })
    }

    fn create_directory(&self, path: &str) -> Result<(), ExecutionError> {
        self.record(format!("create_directory(path={path})"));
        Ok(())
    }

    fn copy_path(
        &self,
        source: &str,
        destination: &str,
        overwrite: bool,
    ) -> Result<(), ExecutionError> {
        self.record(format!(
            "copy_path(source={source}, destination={destination}, overwrite={overwrite})"
        ));
        Ok(())
    }

    fn move_path(
        &self,
        source: &str,
        destination: &str,
        overwrite: bool,
    ) -> Result<(), ExecutionError> {
        self.record(format!(
            "move_path(source={source}, destination={destination}, overwrite={overwrite})"
        ));
        Ok(())
    }

    fn trash_path(&self, path: &str) -> Result<(), ExecutionError> {
        self.record(format!("trash_path(path={path})"));
        Ok(())
    }

    fn delete_path_permanently(&self, path: &str, recursive: bool) -> Result<(), ExecutionError> {
        self.record(format!(
            "delete_path_permanently(path={path}, recursive={recursive})"
        ));
        Err(ExecutionError::PlatformUnsupported {
            operation: "delete_path_permanently (disabled by policy)".to_owned(),
            platform: format!("{:?}", self.platform),
        })
    }

    fn launch_application(&self, app_id: &str, args: &[String]) -> Result<u32, ExecutionError> {
        self.record(format!(
            "launch_application(app_id={app_id}, args={args:?})"
        ));
        Ok(0)
    }

    fn list_processes(&self, filter: Option<&str>) -> Result<Vec<String>, ExecutionError> {
        self.record(format!("list_processes(filter={filter:?})"));
        Ok(vec!["[dry-run] process list".to_owned()])
    }

    fn list_process_entries(
        &self,
        filter: Option<&str>,
    ) -> Result<Vec<ProcessEntry>, ExecutionError> {
        self.record(format!("list_process_entries(filter={filter:?})"));
        Ok(vec![ProcessEntry {
            pid: 100,
            name: "dry-run-proc".to_owned(),
            status: "Run".to_owned(),
            memory_bytes: 1024,
        }])
    }

    fn terminate_process(&self, pid: u32, force: bool) -> Result<(), ExecutionError> {
        self.record(format!("terminate_process(pid={pid}, force={force})"));
        Err(ExecutionError::PlatformUnsupported {
            operation: "terminate_process (denied by default)".to_owned(),
            platform: format!("{:?}", self.platform),
        })
    }

    fn query_system_info(&self, aspect: SystemInfoAspect) -> Result<String, ExecutionError> {
        self.record(format!("query_system_info(aspect={aspect:?})"));
        Ok(format!("[dry-run] system_info({aspect:?})"))
    }

    fn query_system_info_report(&self) -> Result<SystemInfoReport, ExecutionError> {
        self.record("query_system_info_report".to_owned());
        Ok(SystemInfoReport {
            os_name: format!("{:?}", self.platform),
            os_version: "dry-run".to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
            hostname: "dry-run-host".to_owned(),
            total_memory_bytes: 8 * 1024 * 1024 * 1024,
            available_memory_bytes: 4 * 1024 * 1024 * 1024,
            disks: Vec::new(),
            current_directory: Some(".".to_owned()),
        })
    }

    fn install_package(
        &self,
        package_id: &str,
        source_hint: Option<&str>,
        _timeout_ms: u64,
        _cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        self.record(format!(
            "install_package(package_id={package_id}, source={source_hint:?})"
        ));
        Ok(format!("[dry-run] install {package_id}"))
    }

    fn uninstall_package(
        &self,
        package_id: &str,
        _timeout_ms: u64,
        _cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        self.record(format!("uninstall_package(package_id={package_id})"));
        Ok(format!("[dry-run] uninstall {package_id}"))
    }

    fn open_url(&self, url: &str) -> Result<(), ExecutionError> {
        self.record(format!("open_url(url={url})"));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package_manager::{FakePackageManagerAdapter, PackageManagerAdapter};
    use crate::process_runner::sanitize_untrusted_output;

    #[test]
    fn native_platform_queries_system_info_processes_and_known_dirs() -> Result<(), ExecutionError>
    {
        let platform = native_platform();
        assert_eq!(platform.target_platform(), current_platform());

        let report = platform.query_system_info_report()?;
        assert!(!report.os_name.is_empty());
        assert!(report.total_memory_bytes > 0);

        let procs = platform.list_process_entries(None)?;
        assert!(!procs.is_empty());

        let home = platform.resolve_known_directory(KnownDirectory::Home, None)?;
        assert!(!home.is_empty());

        // Permanent deletion must remain unsupported (zero fallback)
        assert!(
            platform
                .delete_path_permanently("./nonexistent", false)
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn sanitizes_ansi_escape_sequences_and_bidi_controls() {
        let hostile = "\x1b[31mERROR\x1b[0m \x1b]0;evil-title\x07 safe \u{202E}txt";
        assert_eq!(sanitize_untrusted_output(hostile), "ERROR  safe txt");
    }

    #[test]
    fn fake_package_manager_validates_ids_and_reports_elevation() -> Result<(), ExecutionError> {
        let mut fake = FakePackageManagerAdapter::new(TargetPlatform::Windows);
        assert!(fake.plan_install_argv("--evil-flag", None).is_err());
        assert!(fake.plan_install_argv("pkg;rm -rf /", None).is_err());

        let out = fake.install(
            "Mozilla.Firefox",
            None,
            5_000,
            Arc::new(AtomicBool::new(false)),
        )?;
        assert_eq!(out, "Successfully installed Mozilla.Firefox");
        assert_eq!(fake.recorded_calls().len(), 1);

        fake.simulate_elevation_required = true;
        let err = fake.install(
            "Mozilla.Firefox",
            None,
            5_000,
            Arc::new(AtomicBool::new(false)),
        );
        assert!(matches!(err, Err(ExecutionError::ElevationRequired { .. })));
        Ok(())
    }
}
