//! Safe, bounded read-only system information using `sysinfo` (`system` + `disk` features).
//!
//! Security invariant: collects only non-sensitive OS, hardware, memory, disk, and
//! working-directory summaries — never credentials, tokens, browser data, or secrets.

use command_core::{ExecutionError, SystemDiskInfo, SystemInfoAspect, SystemInfoReport};
use sysinfo::{Disks, System};

/// Collects a bounded `SystemInfoReport` without invoking any shell commands.
#[must_use]
pub fn collect_system_info_report() -> SystemInfoReport {
    let mut sys = System::new();
    sys.refresh_memory();

    let disks = Disks::new_with_refreshed_list()
        .list()
        .iter()
        .take(32)
        .map(|d| SystemDiskInfo {
            name: d.name().to_string_lossy().into_owned(),
            mount_point: d.mount_point().display().to_string(),
            total_bytes: d.total_space(),
            available_bytes: d.available_space(),
        })
        .collect();

    SystemInfoReport {
        os_name: System::name().unwrap_or_else(|| std::env::consts::OS.to_owned()),
        os_version: System::long_os_version().unwrap_or_else(|| "unknown".to_owned()),
        arch: std::env::consts::ARCH.to_owned(),
        hostname: System::host_name().unwrap_or_else(|| "unknown".to_owned()),
        total_memory_bytes: sys.total_memory(),
        available_memory_bytes: sys.available_memory(),
        disks,
        current_directory: std::env::current_dir()
            .ok()
            .map(|p| p.display().to_string()),
    }
}

/// Formats a single requested `SystemInfoAspect` into a concise human summary.
pub fn query_system_info_aspect(aspect: SystemInfoAspect) -> Result<String, ExecutionError> {
    let report = collect_system_info_report();
    match aspect {
        SystemInfoAspect::OsVersion => Ok(format!(
            "os={} ({}), arch={}",
            report.os_name, report.os_version, report.arch
        )),
        SystemInfoAspect::Hostname => Ok(format!("hostname={}", report.hostname)),
        SystemInfoAspect::MemorySummary => Ok(format!(
            "memory_available={} MiB / total={} MiB",
            report.available_memory_bytes / (1024 * 1024),
            report.total_memory_bytes / (1024 * 1024)
        )),
        SystemInfoAspect::DiskSpace => {
            let summary: Vec<String> = report
                .disks
                .iter()
                .map(|d| {
                    format!(
                        "{}: {} GiB free / {} GiB total",
                        d.mount_point,
                        d.available_bytes / (1024 * 1024 * 1024),
                        d.total_bytes / (1024 * 1024 * 1024)
                    )
                })
                .collect();
            Ok(summary.join("; "))
        }
        SystemInfoAspect::CurrentDirectory => {
            report
                .current_directory
                .ok_or_else(|| ExecutionError::PlatformOperationFailed {
                    operation: "query_system_info(current_directory)".to_owned(),
                    detail: "unable to determine current working directory".to_owned(),
                })
        }
        SystemInfoAspect::HardwareSummary => Ok(format!(
            "os={}, arch={}, memory_total={} MiB, disks={}",
            report.os_name,
            report.arch,
            report.total_memory_bytes / (1024 * 1024),
            report.disks.len()
        )),
    }
}
