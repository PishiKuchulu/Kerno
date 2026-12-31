//! Deadlock-free resource conflict locking, concurrency slots, and execution replay guards.
//!
//! Security & reliability invariants:
//! - Concurrent mutations targeting the same canonical resource key fail fast with
//!   `ExecutionError::ResourceConflict` rather than corrupting files or deadlocking.
//! - Multi-resource locks are acquired atomically in sorted order under a single mutex
//!   critical section, making lock-order deadlocks structurally impossible.
//! - Completed/started `execution_id` values are tracked to prevent accidental duplicate
//!   execution caused by UI retries or repeated calls.

use command_core::ExecutionError;
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

/// Coordinates concurrent execution limits, per-resource mutual exclusion, and
/// duplicate `execution_id` protection across an `ExecutionCoordinator`.
#[derive(Debug, Default)]
pub struct ResourceLockTable {
    active_executions: AtomicUsize,
    locked_resources: Mutex<HashSet<String>>,
    seen_execution_ids: Mutex<HashSet<Uuid>>,
}

impl ResourceLockTable {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Atomically claims a unique `execution_id`, rejecting duplicate retries.
    pub fn register_execution_id(&self, execution_id: Uuid) -> Result<(), ExecutionError> {
        let mut guard =
            self.seen_execution_ids
                .lock()
                .map_err(|_| ExecutionError::ResourceConflict {
                    resource: "execution_id_registry (lock poisoned)".to_owned(),
                })?;
        if !guard.insert(execution_id) {
            return Err(ExecutionError::ResourceConflict {
                resource: format!("duplicate execution_id {execution_id} rejected"),
            });
        }
        Ok(())
    }

    /// Acquires one concurrency slot up to `max_concurrent`, returning an RAII guard.
    pub fn acquire_execution_slot(
        self: &Arc<Self>,
        max_concurrent: usize,
    ) -> Result<ExecutionSlotGuard, ExecutionError> {
        let limit = max_concurrent.max(1);
        loop {
            let current = self.active_executions.load(Ordering::SeqCst);
            if current >= limit {
                return Err(ExecutionError::ResourceConflict {
                    resource: format!("maximum concurrent executions ({limit}) already active"),
                });
            }
            if self
                .active_executions
                .compare_exchange(current, current + 1, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            {
                return Ok(ExecutionSlotGuard {
                    table: Arc::clone(self),
                });
            }
        }
    }

    /// Atomically acquires exclusive mutation locks on all normalized resource keys.
    /// Fails fast with `ExecutionError::ResourceConflict` if any resource is already locked.
    pub fn acquire_resources(
        self: &Arc<Self>,
        raw_resources: &[String],
    ) -> Result<ResourceLockGuard, ExecutionError> {
        let mut normalized: Vec<String> = raw_resources
            .iter()
            .filter(|r| !r.trim().is_empty() && !r.starts_with("$step:"))
            .map(|r| normalize_resource_key(r))
            .collect();
        normalized.sort();
        normalized.dedup();

        if normalized.is_empty() {
            return Ok(ResourceLockGuard {
                table: Arc::clone(self),
                keys: Vec::new(),
            });
        }

        let mut guard =
            self.locked_resources
                .lock()
                .map_err(|_| ExecutionError::ResourceConflict {
                    resource: "resource_lock_table (lock poisoned)".to_owned(),
                })?;

        for key in &normalized {
            if guard.contains(key) {
                return Err(ExecutionError::ResourceConflict {
                    resource: key.clone(),
                });
            }
        }

        for key in &normalized {
            guard.insert(key.clone());
        }

        Ok(ResourceLockGuard {
            table: Arc::clone(self),
            keys: normalized,
        })
    }

    /// Returns the number of currently active executions (for diagnostics/tests).
    #[must_use]
    pub fn active_execution_count(&self) -> usize {
        self.active_executions.load(Ordering::SeqCst)
    }

    /// Returns the number of currently locked resource keys (for diagnostics/tests).
    #[must_use]
    pub fn locked_resource_count(&self) -> usize {
        self.locked_resources.lock().map(|g| g.len()).unwrap_or(0)
    }
}

/// RAII concurrency slot guard.
#[derive(Debug)]
pub struct ExecutionSlotGuard {
    table: Arc<ResourceLockTable>,
}

impl Drop for ExecutionSlotGuard {
    fn drop(&mut self) {
        self.table.active_executions.fetch_sub(1, Ordering::SeqCst);
    }
}

/// RAII exclusive resource lock guard releasing all acquired keys on drop.
#[derive(Debug)]
pub struct ResourceLockGuard {
    table: Arc<ResourceLockTable>,
    keys: Vec<String>,
}

impl Drop for ResourceLockGuard {
    fn drop(&mut self) {
        if self.keys.is_empty() {
            return;
        }
        if let Ok(mut guard) = self.table.locked_resources.lock() {
            for key in &self.keys {
                guard.remove(key);
            }
        }
    }
}

/// Normalizes a filesystem path or package/resource identifier into a consistent lock key.
#[must_use]
pub fn normalize_resource_key(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Ok(canon) = std::fs::canonicalize(trimmed) {
        return command_security::strip_windows_verbatim_prefix(&canon)
            .replace('\\', "/")
            .to_ascii_lowercase();
    }
    trimmed
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase()
}
