//! Data-driven bilingual intent registry and synonym/alias lookup tables.

use command_core::{IntentDefinition, IntentFamily};
use serde::{Deserialize, Serialize};
use thiserror::Error;

const DEFAULT_INTENT_REGISTRY_JSON: &str =
    include_str!("../../../data/intents/intent_registry.json");
const DEFAULT_SYNONYMS_JSON: &str = include_str!("../../../data/synonyms/bilingual_synonyms.json");

#[derive(Debug, Error)]
pub enum RegistryError {
    #[error("failed to parse registry JSON: {0}")]
    Json(#[from] serde_json::Error),

    #[error("intent registry is empty")]
    EmptyRegistry,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct IntentRegistryFile {
    schema_version: String,
    intents: Vec<IntentDefinition>,
}

/// Extensible bilingual intent registry separating intent definitions from parser code.
#[derive(Debug, Clone)]
pub struct IntentRegistry {
    schema_version: String,
    definitions: Vec<IntentDefinition>,
}

impl IntentRegistry {
    /// Loads the built-in Kerno intent registry (13 intent families).
    pub fn built_in() -> Result<Self, RegistryError> {
        Self::from_json_str(DEFAULT_INTENT_REGISTRY_JSON)
    }

    /// Loads an intent registry from external JSON so new intents can be added without rewriting parser logic.
    pub fn from_json_str(raw: &str) -> Result<Self, RegistryError> {
        let parsed: IntentRegistryFile = serde_json::from_str(raw)?;
        if parsed.intents.is_empty() {
            return Err(RegistryError::EmptyRegistry);
        }
        Ok(Self {
            schema_version: parsed.schema_version,
            definitions: parsed.intents,
        })
    }

    #[must_use]
    pub fn schema_version(&self) -> &str {
        &self.schema_version
    }

    #[must_use]
    pub fn definitions(&self) -> &[IntentDefinition] {
        &self.definitions
    }

    #[must_use]
    pub fn find_by_id(&self, id: &str) -> Option<&IntentDefinition> {
        self.definitions.iter().find(|d| d.id == id)
    }

    #[must_use]
    pub fn find_by_family(&self, family: IntentFamily) -> Option<&IntentDefinition> {
        self.definitions.iter().find(|d| d.family == family)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerbSynonymGroup {
    pub canonical: String,
    pub en: Vec<String>,
    pub fa: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AliasGroup {
    pub canonical: String,
    pub aliases: Vec<String>,
}

/// Data-driven bilingual synonym and canonical alias registry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SynonymRegistry {
    pub schema_version: String,
    pub status: String,
    pub verb_groups: Vec<VerbSynonymGroup>,
    pub applications: Vec<AliasGroup>,
    pub known_directories: Vec<AliasGroup>,
    pub sort_fields: Vec<AliasGroup>,
    pub file_extensions: Vec<AliasGroup>,
}

impl SynonymRegistry {
    pub fn built_in() -> Result<Self, RegistryError> {
        Self::from_json_str(DEFAULT_SYNONYMS_JSON)
    }

    pub fn from_json_str(raw: &str) -> Result<Self, RegistryError> {
        Ok(serde_json::from_str(raw)?)
    }

    /// Resolves a normalized phrase or token to a canonical application name if listed.
    #[must_use]
    pub fn resolve_application<'a>(&'a self, text_lower: &str) -> Option<(&'a str, &'a str)> {
        find_best_alias(&self.applications, text_lower)
    }

    /// Resolves a normalized text against known directory aliases (`downloads`, `desktop`, etc.).
    #[must_use]
    pub fn resolve_known_directory<'a>(&'a self, text_lower: &str) -> Option<(&'a str, &'a str)> {
        find_best_alias(&self.known_directories, text_lower)
    }

    /// Resolves a sort field alias (`size`, `modified_date`, `name`, `extension`).
    #[must_use]
    pub fn resolve_sort_field<'a>(&'a self, text_lower: &str) -> Option<(&'a str, &'a str)> {
        find_best_alias(&self.sort_fields, text_lower)
    }

    /// Resolves a file extension alias (`pdf`, `docx`, `mp4`, etc.).
    #[must_use]
    pub fn resolve_file_extension<'a>(&'a self, text_lower: &str) -> Option<(&'a str, &'a str)> {
        find_best_alias(&self.file_extensions, text_lower)
    }
}

fn find_best_alias<'a>(groups: &'a [AliasGroup], text_lower: &str) -> Option<(&'a str, &'a str)> {
    let mut best: Option<(&'a str, &'a str, usize)> = None;
    for group in groups {
        for alias in &group.aliases {
            let alias_lower = alias.to_lowercase();
            if contains_phrase_boundary(text_lower, &alias_lower) {
                let score_len = alias_lower.chars().count();
                if best.is_none_or(|(_, _, prev)| score_len > prev) {
                    best = Some((group.canonical.as_str(), alias.as_str(), score_len));
                }
            }
        }
    }
    best.map(|(canon, matched, _)| (canon, matched))
}

/// Checks phrase presence respecting word boundaries to prevent substring false positives
/// (e.g., matching `"ls"` inside `"files"` or `"rm"` inside `"format"`).
#[must_use]
pub fn contains_phrase_boundary(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut search_from = 0;
    while let Some(rel) = haystack[search_from..].find(needle) {
        let start = search_from + rel;
        let end = start + needle.len();

        let left_ok = if start == 0 {
            true
        } else {
            haystack[..start]
                .chars()
                .next_back()
                .is_none_or(is_boundary_char)
        };
        let right_ok = if end >= haystack.len() {
            true
        } else {
            haystack[end..].chars().next().is_none_or(is_boundary_char)
        };

        if left_ok && right_ok {
            return true;
        }
        search_from = start + needle.chars().next().map_or(1, char::len_utf8);
    }
    false
}

fn is_boundary_char(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            '.' | ','
                | ';'
                | ':'
                | '!'
                | '?'
                | '"'
                | '\''
                | '«'
                | '»'
                | '('
                | ')'
                | '['
                | ']'
                | '/'
                | '\\'
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_all_intent_families_and_bilingual_synonyms() -> Result<(), RegistryError> {
        let intents = IntentRegistry::built_in()?;
        assert_eq!(intents.definitions().len(), 13);
        assert!(
            intents
                .find_by_family(IntentFamily::OpenApplication)
                .is_some()
        );
        assert!(intents.find_by_family(IntentFamily::DeleteFile).is_some());

        let synonyms = SynonymRegistry::built_in()?;
        assert_eq!(
            synonyms.resolve_application("نصب فایرفاکس").map(|(c, _)| c),
            Some("firefox")
        );
        assert_eq!(
            synonyms
                .resolve_known_directory("پوشه دانلود")
                .map(|(c, _)| c),
            Some("downloads")
        );
        // Must NOT false-positive on substring
        assert!(!contains_phrase_boundary("format disk", "rm"));
        Ok(())
    }
}
