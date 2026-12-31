//! Backward-compatible user data migration from legacy historical names (FARMAN / COMMAND)
//! to Kerno.
//!
//! Safety guarantees:
//! - NEVER overwrites an existing Kerno SQLite database with older legacy data.
//! - Verifies source SQLite integrity (`PRAGMA integrity_check`) before copying.
//! - Copies atomically via a staging `.migrating.tmp` file + `fs::rename` so interrupted
//!   migrations cannot leave a half-written target database.
//! - NEVER deletes legacy source files automatically.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use crate::{SqliteAuditStore, StorageError};

/// Explicit outcome of attempting legacy-to-Kerno database migration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MigrationStatus {
    TargetAlreadyExists,
    NoLegacyDataFound,
    MigratedSuccessfully,
    LegacySourceInvalid,
}

/// Traceable report produced by `migrate_legacy_database`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationReport {
    pub status: MigrationStatus,
    pub source_path: Option<String>,
    pub target_path: String,
    pub note: String,
}

/// Safely migrates an existing legacy SQLite database (e.g. `farman_desktop.sqlite` or
/// `command_audit.sqlite`) to `target_db_path` without overwriting existing Kerno data
/// and without deleting the legacy source.
pub fn migrate_legacy_database(
    target_db_path: &Path,
    legacy_candidates: &[PathBuf],
) -> Result<MigrationReport, StorageError> {
    let target_str = target_db_path.display().to_string();

    if target_db_path.exists() {
        return Ok(MigrationReport {
            status: MigrationStatus::TargetAlreadyExists,
            source_path: None,
            target_path: target_str,
            note: "existing Kerno database preserved; legacy migration skipped".to_owned(),
        });
    }

    let Some(source) = legacy_candidates.iter().find(|p| p.is_file()) else {
        return Ok(MigrationReport {
            status: MigrationStatus::NoLegacyDataFound,
            source_path: None,
            target_path: target_str,
            note: "no legacy FARMAN/COMMAND database detected".to_owned(),
        });
    };

    let source_str = source.display().to_string();

    // 1. Verify source is a healthy SQLite database before touching target
    let integrity_ok = Connection::open(source)
        .and_then(|conn| {
            conn.query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
        })
        .is_ok_and(|res| res.eq_ignore_ascii_case("ok"));

    if !integrity_ok {
        return Ok(MigrationReport {
            status: MigrationStatus::LegacySourceInvalid,
            source_path: Some(source_str),
            target_path: target_str,
            note: "legacy database failed SQLite integrity_check; skipped safely without altering files"
                .to_owned(),
        });
    }

    // 2. Ensure target parent directory exists
    if let Some(parent) = target_db_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| {
            StorageError::Sqlite(rusqlite::Error::ToSqlConversionFailure(Box::new(e)))
        })?;
    }

    // 3. Stage via temporary file + rename so interrupted copies never corrupt the target
    let staging_path = target_db_path.with_extension("sqlite.migrating.tmp");
    let _ = fs::remove_file(&staging_path);
    fs::copy(source, &staging_path)
        .map_err(|e| StorageError::Sqlite(rusqlite::Error::ToSqlConversionFailure(Box::new(e))))?;
    fs::rename(&staging_path, target_db_path).map_err(|e| {
        let _ = fs::remove_file(&staging_path);
        StorageError::Sqlite(rusqlite::Error::ToSqlConversionFailure(Box::new(e)))
    })?;

    // 4. Open migrated DB through `SqliteAuditStore::open` to apply current schema migrations & verify
    let store = SqliteAuditStore::open(target_db_path)?;
    let _ = command_core::ports::AuditStore::set_preference(
        &store,
        "migration.legacy_source",
        &source_str,
    );

    Ok(MigrationReport {
        status: MigrationStatus::MigratedSuccessfully,
        source_path: Some(source_str),
        target_path: target_str,
        note: "migrated legacy SQLite history and preferences to Kerno; original legacy file preserved"
            .to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use command_core::ports::AuditStore;
    use tempfile::TempDir;
    use uuid::Uuid;

    #[test]
    fn migrates_legacy_farman_db_safely_without_deleting_source_or_overwriting_kerno()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = TempDir::new()?;
        let legacy_path = tmp
            .path()
            .join("local.farman.desktop")
            .join("farman_desktop.sqlite");
        let kerno_path = tmp
            .path()
            .join("local.kerno.desktop")
            .join("kerno_desktop.sqlite");
        fs::create_dir_all(legacy_path.parent().ok_or("missing parent")?)?;

        // Seed legacy DB with preferences and a consumed replay nonce
        let nonce = Uuid::new_v4();
        {
            let legacy_store = SqliteAuditStore::open(&legacy_path)?;
            legacy_store.set_preference("ui.language", "fa")?;
            legacy_store.set_preference("ui.theme", "dark")?;
            assert!(legacy_store.consume_approval_nonce(nonce)?);
        }

        // 1. Migrate legacy -> Kerno
        let report = migrate_legacy_database(&kerno_path, std::slice::from_ref(&legacy_path))?;
        assert_eq!(report.status, MigrationStatus::MigratedSuccessfully);
        assert!(legacy_path.exists(), "legacy source MUST NOT be deleted");
        assert!(kerno_path.exists(), "Kerno target DB must exist");

        // Verify preferences and replay nonce survived migration
        let kerno_store = SqliteAuditStore::open(&kerno_path)?;
        assert_eq!(
            kerno_store.get_preference("ui.language")?.as_deref(),
            Some("fa")
        );
        assert_eq!(
            kerno_store.get_preference("ui.theme")?.as_deref(),
            Some("dark")
        );
        assert!(
            !kerno_store.consume_approval_nonce(nonce)?,
            "consumed nonce from legacy DB must remain blocked after migration"
        );

        // 2. Subsequent runs MUST NOT overwrite existing Kerno DB
        kerno_store.set_preference("ui.language", "en")?;
        drop(kerno_store);
        let second = migrate_legacy_database(&kerno_path, std::slice::from_ref(&legacy_path))?;
        assert_eq!(second.status, MigrationStatus::TargetAlreadyExists);
        let reopened = SqliteAuditStore::open(&kerno_path)?;
        assert_eq!(
            reopened.get_preference("ui.language")?.as_deref(),
            Some("en")
        );

        // 3. Corrupt legacy file fails safely without creating corrupt Kerno DB
        let corrupt_legacy = tmp.path().join("corrupt.sqlite");
        let fresh_kerno = tmp.path().join("fresh_kerno.sqlite");
        fs::write(&corrupt_legacy, b"NOT SQLITE BYTES")?;
        let corrupt_rep = migrate_legacy_database(&fresh_kerno, &[corrupt_legacy])?;
        assert_eq!(corrupt_rep.status, MigrationStatus::LegacySourceInvalid);
        assert!(!fresh_kerno.exists());
        Ok(())
    }
}
