//! Offline-first SQLite audit log, execution lifecycle event history, and single-use
//! approval nonce persistence for Kerno.
//!
//! Security notes:
//! - All SQL queries use strictly parameterized bindings.
//! - Sensitive credential-shaped patterns are redacted prior to persistence.
//! - Application-level append-only audit design provides durable operational traceability
//!   but does NOT claim cryptographic immutability against a privileged local administrator.

pub mod migration;

use command_core::ports::AuditStore;
use command_core::{AuditEvent, AuditRecord, ExecutionError};
pub use migration::{MigrationReport, MigrationStatus, migrate_legacy_database};
use rusqlite::{Connection, params};
use std::path::Path;
use std::sync::Mutex;
use thiserror::Error;
use uuid::Uuid;

const SCHEMA_V1_V2: &str = r#"
CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE IF NOT EXISTS audit_records (
    record_id TEXT PRIMARY KEY,
    timestamp TEXT NOT NULL,
    request_id TEXT NOT NULL,
    detected_language TEXT NOT NULL,
    authorization_decision TEXT NOT NULL,
    payload_json TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_audit_records_timestamp
    ON audit_records (timestamp DESC);

CREATE TABLE IF NOT EXISTS audit_events (
    event_id TEXT PRIMARY KEY,
    execution_id TEXT NOT NULL,
    plan_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    timestamp TEXT NOT NULL,
    payload_json TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_audit_events_timestamp
    ON audit_events (timestamp DESC);

CREATE TABLE IF NOT EXISTS consumed_nonces (
    nonce TEXT PRIMARY KEY,
    consumed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE IF NOT EXISTS ui_preferences (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
"#;

/// Storage-layer initialization and persistence errors.
#[derive(Debug, Error)]
pub enum StorageError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("audit database lock poisoned")]
    LockPoisoned,
}

/// Offline SQLite-backed implementation of `AuditStore`.
#[derive(Debug)]
pub struct SqliteAuditStore {
    conn: Mutex<Connection>,
}

impl SqliteAuditStore {
    /// Opens or creates a local SQLite database at `path` and applies migrations.
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        Self::initialize(conn)
    }

    /// Creates an isolated in-memory SQLite store for unit and integration tests.
    pub fn in_memory() -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory()?;
        Self::initialize(conn)
    }

    fn initialize(conn: Connection) -> Result<Self, StorageError> {
        conn.execute_batch(SCHEMA_V1_V2)?;
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version) VALUES (?1)",
            params![1_i64],
        )?;
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version) VALUES (?1)",
            params![2_i64],
        )?;
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version) VALUES (?1)",
            params![3_i64],
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }
}

impl AuditStore for SqliteAuditStore {
    fn record(&self, entry: &AuditRecord) -> Result<(), ExecutionError> {
        let payload_json = serde_json::to_string(entry)
            .map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;
        let guard = self
            .conn
            .lock()
            .map_err(|_| ExecutionError::AuditPersistenceFailed("lock poisoned".to_owned()))?;
        guard
            .execute(
                "INSERT INTO audit_records (record_id, timestamp, request_id, detected_language, authorization_decision, payload_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    entry.record_id.to_string(),
                    entry.timestamp.to_rfc3339(),
                    entry.request_id.to_string(),
                    entry.detected_language.bcp47(),
                    format!("{:?}", entry.authorization_decision),
                    payload_json,
                ],
            )
            .map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;
        Ok(())
    }

    fn list_recent(&self, limit: usize) -> Result<Vec<AuditRecord>, ExecutionError> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| ExecutionError::AuditPersistenceFailed("lock poisoned".to_owned()))?;
        let mut stmt = guard
            .prepare("SELECT payload_json FROM audit_records ORDER BY timestamp DESC LIMIT ?1")
            .map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;
        let limit_i64 = i64::try_from(limit).unwrap_or(100);
        let rows = stmt
            .query_map(params![limit_i64], |row| row.get::<_, String>(0))
            .map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;

        let mut records = Vec::new();
        for row in rows {
            let json = row.map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;
            let record: AuditRecord = serde_json::from_str(&json)
                .map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;
            records.push(record);
        }
        Ok(records)
    }

    fn record_event(&self, event: &AuditEvent) -> Result<(), ExecutionError> {
        let mut sanitized = event.clone();
        sanitized.outcome_summary = redact_sensitive_text(&sanitized.outcome_summary);
        if let Some(ref err) = sanitized.error_category {
            sanitized.error_category = Some(redact_sensitive_text(err));
        }

        let payload_json = serde_json::to_string(&sanitized)
            .map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;
        let guard = self
            .conn
            .lock()
            .map_err(|_| ExecutionError::AuditPersistenceFailed("lock poisoned".to_owned()))?;
        guard
            .execute(
                "INSERT INTO audit_events (event_id, execution_id, plan_id, kind, timestamp, payload_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    sanitized.event_id.to_string(),
                    sanitized.execution_id.to_string(),
                    sanitized.plan_id.to_string(),
                    format!("{:?}", sanitized.kind),
                    sanitized.timestamp.to_rfc3339(),
                    payload_json,
                ],
            )
            .map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;
        Ok(())
    }

    fn list_events(&self, limit: usize) -> Result<Vec<AuditEvent>, ExecutionError> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| ExecutionError::AuditPersistenceFailed("lock poisoned".to_owned()))?;
        let mut stmt = guard
            .prepare("SELECT payload_json FROM audit_events ORDER BY timestamp DESC LIMIT ?1")
            .map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;
        let limit_i64 = i64::try_from(limit).unwrap_or(100);
        let rows = stmt
            .query_map(params![limit_i64], |row| row.get::<_, String>(0))
            .map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;

        let mut events = Vec::new();
        for row in rows {
            let json = row.map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;
            let ev: AuditEvent = serde_json::from_str(&json)
                .map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;
            events.push(ev);
        }
        Ok(events)
    }

    fn consume_approval_nonce(&self, nonce: Uuid) -> Result<bool, ExecutionError> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| ExecutionError::AuditPersistenceFailed("lock poisoned".to_owned()))?;
        let inserted = guard
            .execute(
                "INSERT OR IGNORE INTO consumed_nonces (nonce) VALUES (?1)",
                params![nonce.to_string()],
            )
            .map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;
        Ok(inserted == 1)
    }

    fn get_preference(&self, key: &str) -> Result<Option<String>, ExecutionError> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| ExecutionError::AuditPersistenceFailed("lock poisoned".to_owned()))?;
        let mut stmt = guard
            .prepare("SELECT value FROM ui_preferences WHERE key = ?1")
            .map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;
        let mut rows = stmt
            .query_map(params![key], |row| row.get::<_, String>(0))
            .map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;
        match rows.next() {
            Some(Ok(val)) => Ok(Some(val)),
            Some(Err(e)) => Err(ExecutionError::AuditPersistenceFailed(e.to_string())),
            None => Ok(None),
        }
    }

    fn set_preference(&self, key: &str, value: &str) -> Result<(), ExecutionError> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| ExecutionError::AuditPersistenceFailed("lock poisoned".to_owned()))?;
        guard
            .execute(
                "INSERT INTO ui_preferences (key, value, updated_at)
                 VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
                 ON CONFLICT(key) DO UPDATE SET
                    value = excluded.value,
                    updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
                params![key, value],
            )
            .map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;
        Ok(())
    }

    fn list_preferences(
        &self,
    ) -> Result<std::collections::BTreeMap<String, String>, ExecutionError> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| ExecutionError::AuditPersistenceFailed("lock poisoned".to_owned()))?;
        let mut stmt = guard
            .prepare("SELECT key, value FROM ui_preferences ORDER BY key ASC")
            .map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;
        let mut map = std::collections::BTreeMap::new();
        for row in rows {
            let (k, v) = row.map_err(|e| ExecutionError::AuditPersistenceFailed(e.to_string()))?;
            map.insert(k, v);
        }
        Ok(map)
    }
}

/// Redacts common credential, token, API-key, Bearer, and secret-shaped segments
/// before writing audit logs or surfacing diagnostics.
#[must_use]
pub fn redact_sensitive_text(input: &str) -> String {
    let sensitive_prefixes = [
        "password=",
        "passwd=",
        "pwd=",
        "token=",
        "access_token=",
        "refresh_token=",
        "api_key=",
        "apikey=",
        "secret=",
        "client_secret=",
        "authorization:",
    ];

    let tokens: Vec<&str> = input.split_whitespace().collect();
    let mut out = Vec::with_capacity(tokens.len());
    let mut redact_next = false;

    for token in tokens {
        if redact_next {
            out.push("[REDACTED]".to_owned());
            redact_next = false;
            continue;
        }
        let lower = token.to_ascii_lowercase();
        if lower == "bearer" || lower == "basic" {
            out.push(token.to_owned());
            redact_next = true;
            continue;
        }
        if lower.starts_with("ghp_")
            || lower.starts_with("sk-")
            || lower.starts_with("aiza")
            || lower.starts_with("akia")
        {
            out.push("[REDACTED_KEY]".to_owned());
            continue;
        }
        let mut matched_prefix = None;
        for prefix in sensitive_prefixes {
            if lower.starts_with(prefix) {
                matched_prefix = Some(prefix);
                break;
            }
        }
        if let Some(prefix) = matched_prefix {
            out.push(format!("{prefix}[REDACTED]"));
        } else {
            out.push(token.to_owned());
        }
    }

    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use command_core::{
        ActionRisk, AuditEventKind, AuthorizationDecision, ExecutionStatus, LanguageCode, PlanId,
        RequestId, TargetPlatform,
    };

    #[test]
    fn persists_audit_records_events_nonces_and_redacts_secrets()
    -> Result<(), Box<dyn std::error::Error>> {
        let store = SqliteAuditStore::in_memory()?;
        let record = AuditRecord {
            record_id: Uuid::new_v4(),
            timestamp: Utc::now(),
            request_id: RequestId::new(),
            detected_language: LanguageCode::Persian,
            request_redacted: redact_sensitive_text(
                "open report token=secret123 Bearer eyJhbGci sk-123456",
            ),
            intent_id: None,
            intelligence_layer: None,
            plan_id: None,
            plan_digest: None,
            overall_risk: Some(ActionRisk::ReadOnly),
            authorization_decision: AuthorizationDecision::AutoPermitted,
            execution_status: Some(ExecutionStatus::DryRunPreview),
            error_code: None,
            platform: TargetPlatform::Linux,
        };

        store.record(&record)?;
        let recent = store.list_recent(10)?;
        assert_eq!(recent.len(), 1);
        assert_eq!(
            recent[0].request_redacted,
            "open report token=[REDACTED] Bearer [REDACTED] [REDACTED_KEY]"
        );

        let ev = AuditEvent {
            event_id: Uuid::new_v4(),
            execution_id: Uuid::new_v4(),
            plan_id: PlanId::new(),
            plan_digest: None,
            action_id: Some("sys.query_info".to_owned()),
            step_id: None,
            kind: AuditEventKind::ExecutionCompleted,
            timestamp: Utc::now(),
            platform: TargetPlatform::Windows,
            policy_decision: Some(AuthorizationDecision::AutoPermitted),
            risk: Some(ActionRisk::ReadOnly),
            outcome_summary: "completed with api_key=topsecret".to_owned(),
            error_category: None,
        };
        store.record_event(&ev)?;
        let events = store.list_events(10)?;
        assert_eq!(events.len(), 1);
        assert!(events[0].outcome_summary.contains("api_key=[REDACTED]"));

        // Single-use nonce persistence
        let nonce = Uuid::new_v4();
        assert!(store.consume_approval_nonce(nonce)?);
        assert!(!store.consume_approval_nonce(nonce)?);

        // User preference persistence
        store.set_preference("ui.language", "fa")?;
        store.set_preference("ui.theme", "dark")?;
        assert_eq!(store.get_preference("ui.language")?.as_deref(), Some("fa"));
        let prefs = store.list_preferences()?;
        assert_eq!(prefs.get("ui.theme").map(String::as_str), Some("dark"));
        Ok(())
    }
}
