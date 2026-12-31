//! Versioned serialization contract envelope shared across crate boundaries.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::DomainError;

/// Current major.minor.patch version of the COMMAND inter-module JSON contract.
pub const CONTRACT_SCHEMA_VERSION: &str = "1.0.0";

/// Discriminator identifying the schema of a `ContractEnvelope` payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContractKind {
    UserRequest,
    NormalizedRequest,
    IntentAssessment,
    ActionPlan,
    ActionAuthorization,
    ExecutionResult,
    AuditRecord,
    ModelManifest,
    LlmStructuredProposal,
}

/// Versioned envelope wrapping messages exchanged between intelligence, planner,
/// security, executor, and UI IPC boundaries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractEnvelope<T> {
    pub schema_version: String,
    pub contract_kind: ContractKind,
    pub correlation_id: Uuid,
    pub producer: String,
    pub timestamp: DateTime<Utc>,
    pub payload: T,
}

impl<T> ContractEnvelope<T> {
    #[must_use]
    pub fn new(
        contract_kind: ContractKind,
        correlation_id: Uuid,
        producer: impl Into<String>,
        payload: T,
    ) -> Self {
        Self {
            schema_version: CONTRACT_SCHEMA_VERSION.to_owned(),
            contract_kind,
            correlation_id,
            producer: producer.into(),
            timestamp: Utc::now(),
            payload,
        }
    }

    /// Checks that the envelope's major schema version matches `CONTRACT_SCHEMA_VERSION`.
    pub fn validate_version(&self) -> Result<(), DomainError> {
        let expected_major = CONTRACT_SCHEMA_VERSION.split('.').next().unwrap_or("1");
        let actual_major = self.schema_version.split('.').next().unwrap_or("");
        if actual_major != expected_major {
            return Err(DomainError::IncompatibleSchemaVersion {
                expected: CONTRACT_SCHEMA_VERSION.to_owned(),
                actual: self.schema_version.clone(),
            });
        }
        Ok(())
    }
}
