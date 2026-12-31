//! Multi-step pipeline dependency validation, step-output resolution, and read-only
//! result processing (`CollectFileMetadata`, `SortResults`, `PresentResults`).
//!
//! Security invariant: `SortResults` sorts search/metadata entries purely in memory and
//! NEVER moves, renames, or modifies physical files on disk.

use command_core::ports::PlatformCapabilities;
use command_core::{
    ActionPlan, ExecutionError, FileSearchEntry, PolicyViolationKind, SortDirectionKind,
    SortFieldKind, StepId, TypedAction,
};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Typed output emitted by an executed step for downstream steps in the same plan.
#[derive(Debug, Clone)]
pub enum StepOutput {
    DirectoryPath(String),
    FileEntries(Vec<FileSearchEntry>),
    Text(String),
}

/// Execution-scoped context storing outputs of completed steps keyed by `StepId`.
#[derive(Debug, Default)]
pub struct PipelineContext {
    outputs: HashMap<StepId, StepOutput>,
    succeeded_steps: HashSet<StepId>,
}

impl PipelineContext {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_output(&mut self, step_id: StepId, output: StepOutput) {
        self.outputs.insert(step_id, output);
        self.succeeded_steps.insert(step_id);
    }

    pub fn mark_succeeded(&mut self, step_id: StepId) {
        self.succeeded_steps.insert(step_id);
    }

    #[must_use]
    pub fn has_succeeded(&self, step_id: StepId) -> bool {
        self.succeeded_steps.contains(&step_id)
    }

    #[must_use]
    pub fn get_directory(&self, step_id: StepId) -> Option<&str> {
        match self.outputs.get(&step_id) {
            Some(StepOutput::DirectoryPath(path)) => Some(path.as_str()),
            _ => None,
        }
    }

    #[must_use]
    pub fn get_entries(&self, step_id: StepId) -> Option<&[FileSearchEntry]> {
        match self.outputs.get(&step_id) {
            Some(StepOutput::FileEntries(entries)) => Some(entries.as_slice()),
            _ => None,
        }
    }
}

/// Validates that a plan's step graph is acyclic, strictly ordered, has unique `step_id`s,
/// and that every `depends_on` / `from_step_id` / `$step:<uuid>` reference targets an earlier step.
pub fn validate_plan_dependencies(plan: &ActionPlan) -> Result<(), ExecutionError> {
    let mut seen: HashSet<StepId> = HashSet::with_capacity(plan.steps.len());

    for step in &plan.steps {
        if seen.contains(&step.step_id) {
            return Err(ExecutionError::InvalidActionArguments(format!(
                "duplicate step_id `{}` in action plan",
                step.step_id.0
            )));
        }
        for dep in &step.depends_on {
            if !seen.contains(dep) {
                return Err(ExecutionError::InvalidActionArguments(format!(
                    "step `{}` depends on unresolved or out-of-order step `{}`",
                    step.step_id.0, dep.0
                )));
            }
        }

        // Validate implicit dataflow step references
        match &step.action {
            TypedAction::SearchFiles { root_path, .. } => {
                if let Some((ref_step, _)) = parse_step_ref_with_subpath(root_path)?
                    && !seen.contains(&ref_step)
                {
                    return Err(ExecutionError::InvalidActionArguments(format!(
                        "search root references unresolved step `{}`",
                        ref_step.0
                    )));
                }
            }
            TypedAction::CreateDirectory { path } => {
                if let Some((ref_step, _)) = parse_step_ref_with_subpath(path)?
                    && !seen.contains(&ref_step)
                {
                    return Err(ExecutionError::InvalidActionArguments(format!(
                        "create_directory references unresolved step `{}`",
                        ref_step.0
                    )));
                }
            }
            TypedAction::CopyPath {
                source,
                destination,
                ..
            }
            | TypedAction::MovePath {
                source,
                destination,
                ..
            } => {
                for field in [source, destination] {
                    if let Some((ref_step, _)) = parse_step_ref_with_subpath(field)?
                        && !seen.contains(&ref_step)
                    {
                        return Err(ExecutionError::InvalidActionArguments(format!(
                            "copy/move step references unresolved step `{}`",
                            ref_step.0
                        )));
                    }
                }
            }
            TypedAction::CollectFileMetadata { from_step_id }
            | TypedAction::SortResults { from_step_id, .. }
            | TypedAction::PresentResults { from_step_id }
                if !seen.contains(from_step_id) =>
            {
                return Err(ExecutionError::InvalidActionArguments(format!(
                    "pipeline step `{}` references unresolved source step `{}`",
                    step.step_id.0, from_step_id.0
                )));
            }
            _ => {}
        }

        seen.insert(step.step_id);
    }

    Ok(())
}

/// Parses a symbolic step-output reference (`$step:<uuid>` or `$step:<uuid>/<child>`),
/// returning `Ok(None)` for literal paths.
pub fn parse_step_ref_with_subpath(
    value: &str,
) -> Result<Option<(StepId, Option<&str>)>, ExecutionError> {
    let Some(rest) = value.strip_prefix("$step:") else {
        return Ok(None);
    };
    let (raw_uuid, subpath) = match rest.split_once('/') {
        Some((u, child)) => {
            if child.is_empty()
                || child.contains("..")
                || child.contains('\\')
                || child.starts_with('/')
            {
                return Err(ExecutionError::PolicyViolation {
                    kind: PolicyViolationKind::PathTraversal,
                    detail: format!("unsafe child subpath `{child}` in step reference"),
                });
            }
            (u, Some(child))
        }
        None => (rest, None),
    };
    let id = Uuid::parse_str(raw_uuid).map_err(|_| {
        ExecutionError::InvalidActionArguments(format!("malformed step output reference `{value}`"))
    })?;
    Ok(Some((StepId(id), subpath)))
}

/// Parses a symbolic step-output reference (`$step:<uuid>`), returning `Ok(None)` for literal paths.
pub fn parse_step_ref(value: &str) -> Result<Option<StepId>, ExecutionError> {
    Ok(parse_step_ref_with_subpath(value)?.map(|(id, _)| id))
}

/// Resolves any symbolic `$step:<uuid>` placeholders in `action` using `ctx` so the
/// resulting concrete `TypedAction` can be re-validated by `DefaultSecurityPolicy`.
pub fn resolve_step_action(
    action: &TypedAction,
    ctx: &PipelineContext,
) -> Result<TypedAction, ExecutionError> {
    match action {
        TypedAction::SearchFiles {
            root_path,
            extension,
            pattern,
            min_size_bytes,
            max_size_bytes,
            modified_after,
            recursive,
        } => {
            if let Some((ref_step, subpath)) = parse_step_ref_with_subpath(root_path)? {
                let resolved = ctx.get_directory(ref_step).ok_or_else(|| {
                    ExecutionError::InvalidActionArguments(format!(
                        "referenced directory step `{}` produced no directory path",
                        ref_step.0
                    ))
                })?;
                let concrete_root = match subpath {
                    Some(child) => Path::new(resolved).join(child).display().to_string(),
                    None => resolved.to_owned(),
                };
                return Ok(TypedAction::SearchFiles {
                    root_path: concrete_root,
                    extension: extension.clone(),
                    pattern: pattern.clone(),
                    min_size_bytes: *min_size_bytes,
                    max_size_bytes: *max_size_bytes,
                    modified_after: modified_after.clone(),
                    recursive: *recursive,
                });
            }
            Ok(action.clone())
        }
        TypedAction::CreateDirectory { path } => {
            if let Some((ref_step, subpath)) = parse_step_ref_with_subpath(path)? {
                let resolved = ctx.get_directory(ref_step).ok_or_else(|| {
                    ExecutionError::InvalidActionArguments(format!(
                        "referenced directory step `{}` produced no directory path",
                        ref_step.0
                    ))
                })?;
                let concrete_path = match subpath {
                    Some(child) => Path::new(resolved).join(child).display().to_string(),
                    None => resolved.to_owned(),
                };
                return Ok(TypedAction::CreateDirectory {
                    path: concrete_path,
                });
            }
            Ok(action.clone())
        }
        TypedAction::CopyPath {
            source,
            destination,
            overwrite,
        } => {
            let concrete_src = resolve_path_field(source, ctx)?;
            let concrete_dst = resolve_path_field(destination, ctx)?;
            Ok(TypedAction::CopyPath {
                source: concrete_src,
                destination: concrete_dst,
                overwrite: *overwrite,
            })
        }
        TypedAction::MovePath {
            source,
            destination,
            overwrite,
        } => {
            let concrete_src = resolve_path_field(source, ctx)?;
            let concrete_dst = resolve_path_field(destination, ctx)?;
            Ok(TypedAction::MovePath {
                source: concrete_src,
                destination: concrete_dst,
                overwrite: *overwrite,
            })
        }
        _ => Ok(action.clone()),
    }
}

fn resolve_path_field(value: &str, ctx: &PipelineContext) -> Result<String, ExecutionError> {
    if let Some((ref_step, subpath)) = parse_step_ref_with_subpath(value)? {
        let resolved = ctx.get_directory(ref_step).ok_or_else(|| {
            ExecutionError::InvalidActionArguments(format!(
                "referenced directory step `{}` produced no directory path",
                ref_step.0
            ))
        })?;
        return Ok(match subpath {
            Some(child) => Path::new(resolved).join(child).display().to_string(),
            None => resolved.to_owned(),
        });
    }
    Ok(value.to_owned())
}

/// Enriches prior `SearchFiles` entries with fresh read-only OS metadata.
pub fn execute_collect_metadata(
    platform: &dyn PlatformCapabilities,
    source_entries: &[FileSearchEntry],
    timeout_ms: u64,
    cancel_token: &Arc<AtomicBool>,
) -> Result<Vec<FileSearchEntry>, ExecutionError> {
    let started = Instant::now();
    let deadline = Duration::from_millis(timeout_ms.max(100));
    let mut enriched = Vec::with_capacity(source_entries.len());

    for entry in source_entries {
        if cancel_token.load(Ordering::SeqCst) {
            return Err(ExecutionError::Cancelled);
        }
        if started.elapsed() >= deadline {
            return Err(ExecutionError::Timeout {
                operation: "fs.collect_metadata".to_owned(),
                timeout_ms,
            });
        }
        match platform.read_file_metadata_report(&entry.path) {
            Ok(report) => enriched.push(FileSearchEntry {
                path: entry.path.clone(),
                name: entry.name.clone(),
                size_bytes: report.size_bytes,
                is_dir: report.is_dir,
                modified_epoch_secs: report.modified_epoch_secs.or(entry.modified_epoch_secs),
            }),
            Err(_) => {
                // Keep prior search entry metadata if individual item vanished/permission denied
                enriched.push(entry.clone());
            }
        }
    }

    Ok(enriched)
}

/// Sorts search/metadata entries strictly IN MEMORY (never mutates physical files on disk).
#[must_use]
pub fn execute_sort_results(
    source_entries: &[FileSearchEntry],
    field: SortFieldKind,
    direction: SortDirectionKind,
    limit: Option<u32>,
) -> Vec<FileSearchEntry> {
    let mut items = source_entries.to_vec();
    items.sort_by(|a, b| {
        let ord = match field {
            SortFieldKind::Name => a
                .name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.name.cmp(&b.name)),
            SortFieldKind::Size => a
                .size_bytes
                .cmp(&b.size_bytes)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            SortFieldKind::ModifiedDate | SortFieldKind::CreatedDate => a
                .modified_epoch_secs
                .unwrap_or(0)
                .cmp(&b.modified_epoch_secs.unwrap_or(0))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            SortFieldKind::Extension => {
                let ext_a = Path::new(&a.name)
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let ext_b = Path::new(&b.name)
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                ext_a
                    .cmp(&ext_b)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            }
        };
        match direction {
            SortDirectionKind::Ascending => ord,
            SortDirectionKind::Descending => ord.reverse(),
        }
    });

    if let Some(lim) = limit {
        items.truncate(lim as usize);
    }
    items
}

/// Formats bounded read-only presentation output from pipeline results.
#[must_use]
pub fn execute_present_results(entries: &[FileSearchEntry], max_output_bytes: usize) -> String {
    if entries.is_empty() {
        return "0 matching entries".to_owned();
    }
    let mut lines = Vec::with_capacity(entries.len() + 1);
    lines.push(format!("{} matching entries:", entries.len()));
    for entry in entries {
        lines.push(format!("- {} ({} bytes)", entry.name, entry.size_bytes));
    }
    truncate_utf8_bytes(&lines.join("\n"), max_output_bytes)
}

/// Safely truncates UTF-8 output to at most `max_bytes` without splitting multibyte chars.
#[must_use]
pub fn truncate_utf8_bytes(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let suffix = "\n...[truncated]";
    let budget = max_bytes.saturating_sub(suffix.len());
    let mut end = budget.min(text.len());
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    let mut out = text[..end].to_owned();
    out.push_str(suffix);
    out
}

/// Collects mutating target paths in a plan that require exclusive resource locks.
#[must_use]
pub fn collect_mutating_lock_targets(plan: &ActionPlan) -> Vec<String> {
    let mut targets = Vec::new();
    for step in &plan.steps {
        match &step.action {
            TypedAction::CreateDirectory { path } | TypedAction::TrashPath { path } => {
                targets.push(path.clone());
            }
            TypedAction::CopyPath {
                source,
                destination,
                ..
            }
            | TypedAction::MovePath {
                source,
                destination,
                ..
            } => {
                targets.push(source.clone());
                targets.push(destination.clone());
            }
            TypedAction::InstallPackage { package_id, .. }
            | TypedAction::UninstallPackage { package_id } => {
                targets.push(format!("pkg:{}", package_id.to_ascii_lowercase()));
            }
            _ => {}
        }
    }
    targets
}

/// Ensures no step depends on a failed prerequisite.
pub fn ensure_dependencies_satisfied(
    depends_on: &[StepId],
    ctx: &PipelineContext,
) -> Result<(), ExecutionError> {
    for dep in depends_on {
        if !ctx.has_succeeded(*dep) {
            return Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::InvalidArgument,
                detail: format!(
                    "prerequisite step `{}` did not succeed; aborting dependent step",
                    dep.0
                ),
            });
        }
    }
    Ok(())
}
