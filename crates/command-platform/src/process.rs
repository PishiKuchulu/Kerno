//! Safe read-only process listing using `sysinfo`.
//!
//! Security invariant: collects ONLY `pid`, `name`, `status`, and `memory_bytes`.
//! NEVER reads process environment variables or full command-line arguments that may contain secrets.

use command_core::{ExecutionError, ProcessEntry};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

const MAX_PROCESSES_RETURNED: usize = 512;

/// Lists currently running processes with an optional case-insensitive name filter.
pub fn list_running_processes(filter: Option<&str>) -> Result<Vec<ProcessEntry>, ExecutionError> {
    let mut sys = System::new();
    // Explicitly refresh ONLY minimal non-sensitive fields (memory + status, NO env/cmdline)
    let refresh = ProcessRefreshKind::nothing().with_memory();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, refresh);

    let filter_lower = filter.map(str::to_lowercase);
    let mut entries: Vec<ProcessEntry> = sys
        .processes()
        .iter()
        .filter_map(|(pid, proc_info)| {
            let name = proc_info.name().to_string_lossy().into_owned();
            if let Some(ref f) = filter_lower
                && !name.to_lowercase().contains(f)
            {
                return None;
            }
            Some(ProcessEntry {
                pid: pid.as_u32(),
                name,
                status: format!("{:?}", proc_info.status()),
                memory_bytes: proc_info.memory(),
            })
        })
        .collect();

    entries.sort_by_key(|e| e.pid);
    entries.truncate(MAX_PROCESSES_RETURNED);
    Ok(entries)
}
