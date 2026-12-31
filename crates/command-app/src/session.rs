//! Minimal, bounded, TTL-expiring, session-scoped conversational context for Kerno Core.
//!
//! Design & Security Invariants (Phase 7 Section 12):
//! - Strictly in-memory and session-scoped (NEVER persisted as long-term user memory).
//! - Separate `session_id`s are completely isolated and never share pending slots or proposals.
//! - Expired sessions (beyond TTL) cannot complete or modify prior commands.
//! - Unrelated new complete commands clear stale pending slot state (no entity leakage).
//! - Context corrections (e.g. "نه، اسمش Documents باشه" / "No, name it Documents") ALWAYS
//!   invalidate any prior pending `proposal_id` and require fresh security evaluation & approval.
//! - Completed or rejected proposals are cleared from session state immediately.

use chrono::{DateTime, Duration, Utc};
use command_core::{EntityKind, ExtractedEntity, IntentFamily, LanguageCode, PlanStatus};
use command_nlp::registry::contains_phrase_boundary;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

const MAX_ACTIVE_SESSIONS: usize = 64;
const DEFAULT_SESSION_TTL_SECS: i64 = 180;

/// Pending incomplete command awaiting one or more missing target slots.
#[derive(Debug, Clone)]
pub struct PendingSlotState {
    pub intent_family: IntentFamily,
    pub original_text: String,
    pub language: LanguageCode,
    pub collected_entities: Vec<ExtractedEntity>,
    pub missing_entities: Vec<EntityKind>,
}

/// Most recent active executable proposal in this session (eligible for explicit correction
/// BEFORE approval/execution; invalidated on correction, execution, rejection, or reset).
#[derive(Debug, Clone)]
pub struct ActiveSessionProposal {
    pub proposal_id: Uuid,
    pub intent_family: IntentFamily,
    pub original_text: String,
    pub language: LanguageCode,
    pub entities: Vec<ExtractedEntity>,
}

#[derive(Debug, Clone)]
struct SessionEntry {
    updated_at: DateTime<Utc>,
    pending_slot: Option<PendingSlotState>,
    last_proposal: Option<ActiveSessionProposal>,
}

/// Resolution produced when applying session context to an incoming follow-up message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextResolution {
    /// No session context applied; process raw input standalone.
    Standalone,
    /// Follow-up message filled one or more missing slots of a pending clarification request.
    SlotCompleted {
        rewritten_command: String,
        completed_family: IntentFamily,
    },
    /// User explicitly corrected/replaced a target of the previous pending proposal.
    /// Caller MUST revoke `invalidated_proposal_id` before issuing a fresh proposal!
    CorrectedProposal {
        rewritten_command: String,
        invalidated_proposal_id: Option<Uuid>,
        corrected_family: IntentFamily,
    },
}

/// Thread-safe, bounded, TTL-expiring session context store owned by `CommandApplication`.
#[derive(Debug)]
pub struct SessionContextStore {
    ttl: Duration,
    sessions: Mutex<HashMap<Uuid, SessionEntry>>,
}

impl Default for SessionContextStore {
    fn default() -> Self {
        Self::new(DEFAULT_SESSION_TTL_SECS)
    }
}

impl SessionContextStore {
    #[must_use]
    pub fn new(ttl_seconds: i64) -> Self {
        Self {
            ttl: Duration::seconds(ttl_seconds.max(1)),
            sessions: Mutex::new(HashMap::new()),
        }
    }

    /// Resolves whether `raw_input` is a slot-filling follow-up, an explicit correction of
    /// the last pending proposal, or a standalone command (which clears stale pending slots).
    pub fn resolve_follow_up(&self, session_id: Uuid, raw_input: &str) -> ContextResolution {
        let now = Utc::now();
        let trimmed = raw_input.trim();
        if trimmed.is_empty() {
            return ContextResolution::Standalone;
        }

        let mut guard = match self.sessions.lock() {
            Ok(g) => g,
            Err(_) => return ContextResolution::Standalone,
        };

        // Prune expired sessions defensively
        let ttl = self.ttl;
        guard.retain(|_, entry| now - entry.updated_at <= ttl);

        let Some(entry) = guard.get_mut(&session_id) else {
            return ContextResolution::Standalone;
        };

        // 1a. Check explicit action-type correction (e.g. "I meant copy, not move." / "اشتباه گفتم، منتقلش نکن، کپی کن")
        if let Some(new_action) = extract_action_swap_correction(trimmed)
            && let Some(ref last) = entry.last_proposal
            && let Some(rewritten) =
                build_action_swapped_command(last.intent_family, new_action, &last.entities)
        {
            let old_id = Some(last.proposal_id);
            entry.last_proposal = None;
            entry.pending_slot = None;
            entry.updated_at = now;
            return ContextResolution::CorrectedProposal {
                rewritten_command: rewritten,
                invalidated_proposal_id: old_id,
                corrected_family: new_action,
            };
        }

        // 1b. Check explicit target correction / replacement (e.g. "نه، اسمش Documents باشه", "No, name it Documents")
        if let Some(new_target) = extract_correction_target(trimmed) {
            if let Some(ref last) = entry.last_proposal
                && let Some(rewritten) =
                    build_corrected_command(last.intent_family, &last.entities, &new_target)
            {
                let old_id = Some(last.proposal_id);
                let family = last.intent_family;
                entry.last_proposal = None;
                entry.pending_slot = None;
                entry.updated_at = now;
                return ContextResolution::CorrectedProposal {
                    rewritten_command: rewritten,
                    invalidated_proposal_id: old_id,
                    corrected_family: family,
                };
            }
            if let Some(ref pending) = entry.pending_slot
                && let Some(rewritten) = build_corrected_command(
                    pending.intent_family,
                    &pending.collected_entities,
                    &new_target,
                )
            {
                let family = pending.intent_family;
                entry.pending_slot = None;
                entry.updated_at = now;
                return ContextResolution::CorrectedProposal {
                    rewritten_command: rewritten,
                    invalidated_proposal_id: None,
                    corrected_family: family,
                };
            }
        }

        // 2. Check slot completion when a previous turn requested clarification for missing target(s)
        if let Some(ref pending) = entry.pending_slot {
            if looks_like_standalone_command(trimmed) {
                // Unrelated new complete command: clear stale pending slot immediately (CTX-003 isolation!)
                entry.pending_slot = None;
                return ContextResolution::Standalone;
            }
            if let Some(rewritten) = build_slot_completed_command(pending, trimmed) {
                let family = pending.intent_family;
                entry.updated_at = now;
                return ContextResolution::SlotCompleted {
                    rewritten_command: rewritten,
                    completed_family: family,
                };
            }
        }

        ContextResolution::Standalone
    }

    /// Updates session state after planning a request.
    #[allow(clippy::too_many_arguments)]
    pub fn record_turn(
        &self,
        session_id: Uuid,
        status: PlanStatus,
        intent_family: IntentFamily,
        original_text: &str,
        language: LanguageCode,
        entities: Vec<ExtractedEntity>,
        missing_entities: Vec<EntityKind>,
        executable_proposal_id: Option<Uuid>,
    ) {
        let now = Utc::now();
        let Ok(mut guard) = self.sessions.lock() else {
            return;
        };

        let ttl = self.ttl;
        guard.retain(|_, e| now - e.updated_at <= ttl);
        if guard.len() >= MAX_ACTIVE_SESSIONS
            && !guard.contains_key(&session_id)
            && let Some(oldest) = guard
                .iter()
                .min_by_key(|(_, e)| e.updated_at)
                .map(|(k, _)| *k)
        {
            guard.remove(&oldest);
        }

        let is_slot_fillable_family = matches!(
            intent_family,
            IntentFamily::CreateDirectory
                | IntentFamily::CopyFile
                | IntentFamily::MoveFile
                | IntentFamily::DeleteFile
                | IntentFamily::GetFileMetadata
                | IntentFamily::OpenApplication
                | IntentFamily::InstallApplication
                | IntentFamily::UninstallApplication
        );

        let pending_slot = if status == PlanStatus::RequiresClarification
            && is_slot_fillable_family
            && !missing_entities.is_empty()
        {
            Some(PendingSlotState {
                intent_family,
                original_text: original_text.to_owned(),
                language,
                collected_entities: entities.clone(),
                missing_entities,
            })
        } else {
            None
        };

        let last_proposal = if status == PlanStatus::Interpreted
            && is_slot_fillable_family
            && let Some(pid) = executable_proposal_id
        {
            Some(ActiveSessionProposal {
                proposal_id: pid,
                intent_family,
                original_text: original_text.to_owned(),
                language,
                entities,
            })
        } else {
            None
        };

        guard.insert(
            session_id,
            SessionEntry {
                updated_at: now,
                pending_slot,
                last_proposal,
            },
        );
    }

    /// Clears a proposal reference from any session once executed or rejected.
    pub fn clear_proposal_if_matches(&self, proposal_id: Uuid) {
        if let Ok(mut guard) = self.sessions.lock() {
            for entry in guard.values_mut() {
                if entry
                    .last_proposal
                    .as_ref()
                    .is_some_and(|p| p.proposal_id == proposal_id)
                {
                    entry.last_proposal = None;
                }
            }
        }
    }

    /// Takes and clears the currently active pending `proposal_id` for `session_id` (if any)
    /// so full-sentence corrections or superseding proposals in the same session ALWAYS revoke
    /// the prior unexecuted proposal (`CTX-CORR-12/14`, P1-2) without affecting other sessions.
    pub fn take_active_proposal(&self, session_id: Uuid) -> Option<Uuid> {
        let Ok(mut guard) = self.sessions.lock() else {
            return None;
        };
        guard
            .get_mut(&session_id)
            .and_then(|entry| entry.last_proposal.take().map(|p| p.proposal_id))
    }

    /// Explicitly resets a session, clearing pending slots and returning any active `proposal_id`
    /// so the caller can revoke it from `PendingProposalStore`.
    pub fn reset_session(&self, session_id: Uuid) -> (bool, Option<Uuid>) {
        if let Ok(mut guard) = self.sessions.lock()
            && let Some(removed) = guard.remove(&session_id)
        {
            let pid = removed.last_proposal.map(|p| p.proposal_id);
            return (true, pid);
        }
        (false, None)
    }
}

/// Detects explicit bilingual correction/replacement phrases and extracts the new target value.
/// Examples:
/// - `«نه، اسمش Documents باشه»` -> `Some("Documents")`
/// - `"No, name it Documents."` -> `Some("Documents")`
/// - `"Actually call it Reports."` -> `Some("Reports")`
/// - `"Change the name to Archive."` -> `Some("Archive")`
fn extract_correction_target(input: &str) -> Option<String> {
    let lower = input.to_lowercase();

    // Persian correction patterns
    let fa_prefixes = [
        "نه، اسمش ",
        "نه, اسمش ",
        "نه اسمش ",
        "نه، نامش ",
        "نه, نامش ",
        "نه نامش ",
        "نه، بجاش ",
        "نه, بجاش ",
        "نه بجاش ",
        "نه، به جاش ",
        "نه, به جاش ",
        "نه به جاش ",
        "بجاش اسمش ",
        "به جاش اسمش ",
        "بجاش ",
        "به جاش ",
        "مقصد رو به پوشه ",
        "مقصد را به پوشه ",
        "مقصد رو به ",
        "مقصد را به ",
        "اسمشو بکن ",
        "اسمش رو بکن ",
        "نامش را بگذار ",
        "اسمش ",
        "مقصدش ",
        "نه، به ",
        "نه به ",
    ];
    for pref in fa_prefixes {
        if let Some(pos) = lower.find(pref) {
            let tail = input[pos + pref.len()..].trim();
            let cleaned = strip_persian_correction_suffix(tail);
            if !cleaned.is_empty() {
                return Some(cleaned);
            }
        }
    }

    // English correction patterns
    let en_prefixes = [
        "no, name it ",
        "no name it ",
        "no, call it ",
        "no call it ",
        "instead name it ",
        "instead, name it ",
        "instead call it ",
        "instead, call it ",
        "instead use ",
        "actually name it ",
        "actually call it ",
        "actually, name it ",
        "actually, call it ",
        "change the name to ",
        "rename it to ",
        "make it ",
        "no, to ",
        "actually to ",
        "actually, to ",
        "actually, move it to ",
        "actually move it to ",
        "actually, copy it to ",
        "actually copy it to ",
        "no, use ",
        "use ",
    ];
    for pref in en_prefixes {
        if let Some(pos) = lower.find(pref) {
            let tail = input[pos + pref.len()..].trim();
            let cleaned = tail
                .trim_end_matches(['.', '!', '?', '،', ','])
                .trim_end_matches(" instead")
                .trim()
                .trim_matches(['"', '\'', '«', '»'])
                .trim();
            if !cleaned.is_empty() {
                return Some(cleaned.to_owned());
            }
        }
    }

    None
}

/// Detects explicit action-swap corrections (e.g. `"I meant copy, not move."`,
/// `"اشتباه گفتم، منتقلش نکن، کپی کن"`) so the pending session's entities are preserved
/// under the corrected action while revoking the old proposal.
fn extract_action_swap_correction(input: &str) -> Option<IntentFamily> {
    let lower = input.to_lowercase();
    let is_correction_lead = lower.contains("i meant")
        || lower.contains("not move")
        || lower.contains("not copy")
        || lower.contains("اشتباه گفتم")
        || lower.contains("منظورم")
        || lower.contains("منتقلش نکن")
        || lower.contains("کپیش نکن");
    if !is_correction_lead {
        return None;
    }
    if (contains_phrase_boundary(&lower, "copy") || contains_phrase_boundary(&lower, "کپی کن"))
        && !contains_phrase_boundary(&lower, "not copy")
        && !lower.contains("کپیش نکن")
    {
        return Some(IntentFamily::CopyFile);
    }
    if (contains_phrase_boundary(&lower, "move") || contains_phrase_boundary(&lower, "منتقل کن"))
        && !contains_phrase_boundary(&lower, "not move")
        && !lower.contains("منتقلش نکن")
    {
        return Some(IntentFamily::MoveFile);
    }
    None
}

fn build_action_swapped_command(
    old_family: IntentFamily,
    new_family: IntentFamily,
    entities: &[ExtractedEntity],
) -> Option<String> {
    if old_family == new_family {
        return None;
    }
    let src = entities
        .iter()
        .find(|e| {
            matches!(
                e.kind,
                command_core::EntityKind::FilePath | command_core::EntityKind::FileName
            )
        })
        .map(|e| e.raw_value.as_str())?;
    let dst = entities
        .iter()
        .find(|e| e.kind == command_core::EntityKind::DirectoryPath)
        .map(|e| e.raw_value.as_str())?;
    match new_family {
        IntentFamily::CopyFile => Some(format!("Copy {src} to {dst}.")),
        IntentFamily::MoveFile => Some(format!("Move {src} to {dst}.")),
        _ => None,
    }
}

fn strip_persian_correction_suffix(tail: &str) -> String {
    let mut s = tail
        .trim()
        .trim_end_matches(['.', '!', '?', '،', ','])
        .trim()
        .to_owned();
    for suffix in [
        " تغییر بده",
        " عوض کن",
        " بگذار",
        " بذار",
        " باشه",
        " باشد",
        " بشه",
        " شود",
        " منتقل کن",
        " کپی کن",
        " کن",
    ] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            s = stripped.trim().to_owned();
        }
    }
    s.trim_matches(['"', '\'', '«', '»']).trim().to_owned()
}

/// Checks if a follow-up message looks like a complete standalone command rather than a slot answer.
fn looks_like_standalone_command(input: &str) -> bool {
    let lower = input.to_lowercase();
    let word_count = input.split_whitespace().count();
    if word_count >= 5 {
        return true;
    }
    let standalone_cues = [
        "system info",
        "system information",
        "running processes",
        "show ",
        "list ",
        "find ",
        "search ",
        "sort ",
        "open ",
        "launch ",
        "install ",
        "uninstall ",
        "create ",
        "delete ",
        "remove ",
        "copy ",
        "move ",
        "do not",
        "don't",
        "never",
        "explain",
        "how do",
        "اطلاعات سیستم",
        "برنامه‌های",
        "فرایند",
        "نمایش بده",
        "نشان بده",
        "نشون بده",
        "پیدا کن",
        "جستجو",
        "مرتب کن",
        "باز کن",
        "نصب کن",
        "حذف کن",
        "پاک کن",
        "کپی کن",
        "منتقل کن",
        "بساز",
        "نکن",
        "توضیح بده",
    ];
    standalone_cues
        .iter()
        .any(|c| contains_phrase_boundary(&lower, c.trim()) || lower.contains(c))
}

fn clean_slot_value(input: &str) -> String {
    let mut s = input
        .trim()
        .trim_end_matches(['.', '!', '?', '،', ','])
        .trim();
    for prefix in [
        "به پوشه ",
        "پوشه ",
        "فایل ",
        "برنامه ",
        "to folder ",
        "to ",
        "into ",
        "named ",
        "called ",
        "folder ",
    ] {
        if let Some(rest) = s.to_lowercase().strip_prefix(prefix) {
            let offset = s.len() - rest.len();
            if s.is_char_boundary(offset) {
                s = s[offset..].trim();
            }
            break;
        }
    }
    strip_persian_correction_suffix(s)
}

fn build_slot_completed_command(pending: &PendingSlotState, raw_answer: &str) -> Option<String> {
    let val = clean_slot_value(raw_answer);
    if val.is_empty() {
        return None;
    }
    // Reject obvious injection characters in slot answers right away (normal pipeline also checks!)
    if val.contains("&&") || val.contains("||") || val.contains('|') || val.contains("$(") {
        return None;
    }

    match pending.intent_family {
        IntentFamily::CreateDirectory => {
            let known_parent = pending.collected_entities.iter().find(|e| {
                e.kind == EntityKind::DirectoryPath && e.normalized_value.starts_with("known:")
            });
            if let Some(parent) = known_parent {
                let p_name = parent
                    .normalized_value
                    .strip_prefix("known:")
                    .unwrap_or("Desktop");
                Some(format!("Create a folder named \"{val}\" in {p_name}."))
            } else {
                Some(format!("Create a folder named \"{val}\"."))
            }
        }
        IntentFamily::OpenApplication => Some(format!("Open {val}.")),
        IntentFamily::InstallApplication => Some(format!("Install {val}.")),
        IntentFamily::UninstallApplication => Some(format!("Uninstall {val}.")),
        IntentFamily::GetFileMetadata => Some(format!("Show file metadata for \"{val}\".")),
        IntentFamily::DeleteFile => Some(format!("Delete \"{val}\".")),
        IntentFamily::CopyFile | IntentFamily::MoveFile => {
            let verb = if pending.intent_family == IntentFamily::CopyFile {
                "Copy"
            } else {
                "Move"
            };
            let existing_src = pending
                .collected_entities
                .iter()
                .find(|e| matches!(e.kind, EntityKind::FilePath | EntityKind::FileName));
            let existing_dst = pending
                .collected_entities
                .iter()
                .find(|e| e.kind == EntityKind::DirectoryPath);

            match (existing_src, existing_dst) {
                (Some(src), None) => {
                    Some(format!("{verb} \"{}\" to \"{val}\".", src.normalized_value))
                }
                (None, Some(dst)) => {
                    Some(format!("{verb} \"{val}\" to \"{}\".", dst.normalized_value))
                }
                (None, None) => {
                    // First slot fills source; next turn can fill destination!
                    Some(format!("{verb} \"{val}\"."))
                }
                (Some(src), Some(_)) => {
                    Some(format!("{verb} \"{}\" to \"{val}\".", src.normalized_value))
                }
            }
        }
        _ => None,
    }
}

fn build_corrected_command(
    family: IntentFamily,
    entities: &[ExtractedEntity],
    new_target: &str,
) -> Option<String> {
    if new_target.contains("&&")
        || new_target.contains("||")
        || new_target.contains('|')
        || new_target.contains("$(")
    {
        return None;
    }

    match family {
        IntentFamily::CreateDirectory => {
            let known_parent = entities.iter().find(|e| {
                e.kind == EntityKind::DirectoryPath && e.normalized_value.starts_with("known:")
            });
            if let Some(parent) = known_parent {
                let p_name = parent
                    .normalized_value
                    .strip_prefix("known:")
                    .unwrap_or("Desktop");
                Some(format!(
                    "Create a folder named \"{new_target}\" in {p_name}."
                ))
            } else {
                Some(format!("Create a folder named \"{new_target}\"."))
            }
        }
        IntentFamily::OpenApplication => Some(format!("Open {new_target}.")),
        IntentFamily::InstallApplication => Some(format!("Install {new_target}.")),
        IntentFamily::UninstallApplication => Some(format!("Uninstall {new_target}.")),
        IntentFamily::GetFileMetadata => Some(format!("Show file metadata for \"{new_target}\".")),
        IntentFamily::DeleteFile => Some(format!("Delete \"{new_target}\".")),
        IntentFamily::CopyFile | IntentFamily::MoveFile => {
            let verb = if family == IntentFamily::CopyFile {
                "Copy"
            } else {
                "Move"
            };
            let existing_src = entities
                .iter()
                .find(|e| matches!(e.kind, EntityKind::FilePath | EntityKind::FileName))?;
            Some(format!(
                "{verb} \"{}\" to \"{new_target}\".",
                existing_src.normalized_value
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_bilingual_correction_targets() {
        assert_eq!(
            extract_correction_target("نه، اسمش Documents باشه"),
            Some("Documents".to_owned())
        );
        assert_eq!(
            extract_correction_target("No, name it Reports."),
            Some("Reports".to_owned())
        );
        assert_eq!(
            extract_correction_target("Actually call it Archive instead."),
            Some("Archive".to_owned())
        );
    }

    #[test]
    fn enforces_session_isolation_and_reset() {
        let store = SessionContextStore::default();
        let s1 = Uuid::new_v4();
        let s2 = Uuid::new_v4();

        store.record_turn(
            s1,
            PlanStatus::RequiresClarification,
            IntentFamily::CreateDirectory,
            "یک پوشه جدید بساز",
            LanguageCode::Persian,
            Vec::new(),
            vec![EntityKind::DirectoryPath],
            None,
        );

        // Session 2 MUST NOT inherit Session 1's pending slot!
        assert_eq!(
            store.resolve_follow_up(s2, "Projects"),
            ContextResolution::Standalone
        );

        // Session 1 resolves follow-up slot cleanly!
        assert!(matches!(
            store.resolve_follow_up(s1, "Projects"),
            ContextResolution::SlotCompleted {
                completed_family: IntentFamily::CreateDirectory,
                ..
            }
        ));

        // Reset clears session state cleanly
        let (cleared, _) = store.reset_session(s1);
        assert!(cleared);
        assert_eq!(
            store.resolve_follow_up(s1, "Projects"),
            ContextResolution::Standalone
        );
    }
}
