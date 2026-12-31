//! Linux platform capability adapter.

use crate::application::launch_discovered_application;
use crate::filesystem::{
    copy_file_safe, create_directory_safe, move_file_safe, read_metadata_report,
    resolve_known_directory, search_files_bounded, trash_path_safe,
};
use crate::list_directory_readonly;
use crate::package_manager::{LinuxPackageManagerAdapter, PackageManagerAdapter};
use crate::process::list_running_processes;
use crate::system_info::{collect_system_info_report, query_system_info_aspect};
use command_core::ports::{FileSearchQuery, PlatformCapabilities};
use command_core::{
    ExecutionError, FileMetadataReport, FileSearchEntry, KnownDirectory, PackageManagerInfo,
    ProcessEntry, SystemInfoAspect, SystemInfoReport, TargetPlatform,
};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

#[derive(Debug, Default)]
pub struct LinuxPlatform;

impl LinuxPlatform {
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl PlatformCapabilities for LinuxPlatform {
    fn target_platform(&self) -> TargetPlatform {
        TargetPlatform::Linux
    }

    fn resolve_known_directory(
        &self,
        location: KnownDirectory,
        fallback_path: Option<&str>,
    ) -> Result<String, ExecutionError> {
        resolve_known_directory(location, fallback_path)
    }

    fn list_directory(
        &self,
        path: &str,
        include_hidden: bool,
    ) -> Result<Vec<String>, ExecutionError> {
        list_directory_readonly(path, include_hidden)
    }

    fn search_files(
        &self,
        query: &FileSearchQuery,
    ) -> Result<Vec<FileSearchEntry>, ExecutionError> {
        search_files_bounded(query)
    }

    fn read_file_metadata(&self, path: &str) -> Result<String, ExecutionError> {
        let rep = read_metadata_report(path)?;
        Ok(format!(
            "is_file={}, is_dir={}, is_symlink={}, len_bytes={}, readonly={}",
            rep.is_file, rep.is_dir, rep.is_symlink, rep.size_bytes, rep.readonly
        ))
    }

    fn read_file_metadata_report(&self, path: &str) -> Result<FileMetadataReport, ExecutionError> {
        read_metadata_report(path)
    }

    fn create_directory(&self, path: &str) -> Result<(), ExecutionError> {
        create_directory_safe(path)
    }

    fn copy_path(
        &self,
        source: &str,
        destination: &str,
        overwrite: bool,
    ) -> Result<(), ExecutionError> {
        copy_file_safe(source, destination, overwrite)
    }

    fn move_path(
        &self,
        source: &str,
        destination: &str,
        overwrite: bool,
    ) -> Result<(), ExecutionError> {
        move_file_safe(source, destination, overwrite)
    }

    fn trash_path(&self, path: &str) -> Result<(), ExecutionError> {
        trash_path_safe(path)
    }

    fn delete_path_permanently(&self, _path: &str, _recursive: bool) -> Result<(), ExecutionError> {
        Err(ExecutionError::PlatformUnsupported {
            operation: "delete_path_permanently (disabled by policy; use safe Trash)".to_owned(),
            platform: "Linux".to_owned(),
        })
    }

    fn launch_application(&self, app_id: &str, args: &[String]) -> Result<u32, ExecutionError> {
        launch_discovered_application(app_id, args, TargetPlatform::Linux)
    }

    fn list_processes(&self, filter: Option<&str>) -> Result<Vec<String>, ExecutionError> {
        let entries = list_running_processes(filter)?;
        Ok(entries
            .into_iter()
            .map(|p| {
                format!(
                    "{} (pid={}, mem={} KiB)",
                    p.name,
                    p.pid,
                    p.memory_bytes / 1024
                )
            })
            .collect())
    }

    fn list_process_entries(
        &self,
        filter: Option<&str>,
    ) -> Result<Vec<ProcessEntry>, ExecutionError> {
        list_running_processes(filter)
    }

    fn terminate_process(&self, _pid: u32, _force: bool) -> Result<(), ExecutionError> {
        Err(ExecutionError::PlatformUnsupported {
            operation: "terminate_process (denied by default in Stage 3)".to_owned(),
            platform: "Linux".to_owned(),
        })
    }

    fn query_system_info(&self, aspect: SystemInfoAspect) -> Result<String, ExecutionError> {
        query_system_info_aspect(aspect)
    }

    fn query_system_info_report(&self) -> Result<SystemInfoReport, ExecutionError> {
        Ok(collect_system_info_report())
    }

    fn discover_package_managers(&self) -> Vec<PackageManagerInfo> {
        LinuxPackageManagerAdapter::discover_local()
            .into_iter()
            .map(|a| a.info())
            .collect()
    }

    fn install_package(
        &self,
        package_id: &str,
        source_hint: Option<&str>,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        let mgr = LinuxPackageManagerAdapter::discover_local()
            .into_iter()
            .find(|m| m.info().available)
            .ok_or_else(|| ExecutionError::PlatformUnsupported {
                operation: "install_package".to_owned(),
                platform: "Linux (no supported package manager discovered)".to_owned(),
            })?;
        mgr.install(package_id, source_hint, timeout_ms, cancel_token)
    }

    fn uninstall_package(
        &self,
        package_id: &str,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        let mgr = LinuxPackageManagerAdapter::discover_local()
            .into_iter()
            .find(|m| m.info().available)
            .ok_or_else(|| ExecutionError::PlatformUnsupported {
                operation: "uninstall_package".to_owned(),
                platform: "Linux (no supported package manager discovered)".to_owned(),
            })?;
        mgr.uninstall(package_id, timeout_ms, cancel_token)
    }

    fn open_url(&self, _url: &str) -> Result<(), ExecutionError> {
        Err(ExecutionError::PlatformUnsupported {
            operation: "open_url (deferred to Stage 4 GUI/browser integration)".to_owned(),
            platform: "Linux".to_owned(),
        })
    }
}
