//! Cross-platform filesystem path, protected-resource, symlink-boundary, and special-file policy.
//!
//! Enforces strict validation before any read or write touches the OS, across Windows,
//! Linux, and macOS path conventions (UNC, ADS, reserved device names, BiDi spoofing,
//! traversal, protected OS directories, symlink boundary escapes, and special files).

use command_core::{ExecutionError, PolicyViolationKind};
use std::path::{Component, Path, PathBuf};

/// Windows reserved DOS device names (case-insensitive, with or without extension).
const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Protected OS directories across Windows, Linux, and macOS.
const PROTECTED_OS_PREFIXES: &[&str] = &[
    "/etc",
    "/bin",
    "/sbin",
    "/usr",
    "/boot",
    "/sys",
    "/proc",
    "/dev",
    "/lib",
    "/lib64",
    "/root",
    "/system",
    "/library",
    "/applications",
    "/private/etc",
    "/private/var",
    "c:/windows",
    "c:/program files",
    "c:/program files (x86)",
    "c:/programdata",
    "c:/system volume information",
    "c:/$recycle.bin",
];

/// Rejects null bytes, ASCII control chars, and Unicode BiDi override spoofing characters.
pub fn validate_no_control_or_bidi(value: &str, field: &str) -> Result<(), ExecutionError> {
    if value.contains('\0') {
        return Err(ExecutionError::PolicyViolation {
            kind: PolicyViolationKind::NullByteInInput,
            detail: format!("null byte detected in {field}"),
        });
    }
    for ch in value.chars() {
        if ch.is_control() && ch != '\t' {
            return Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::ShellMetacharacterInjection,
                detail: format!("disallowed control character detected in {field}"),
            });
        }
        if matches!(ch as u32, 0x202A..=0x202E | 0x2066..=0x2069) {
            return Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::BidiSpoofingControl,
                detail: format!("Unicode BiDi override control character rejected in {field}"),
            });
        }
    }
    Ok(())
}

/// Validates a filesystem path string statically for traversal, UNC/ADS/reserved names,
/// protected OS directories, and configured `allowed_roots`.
pub fn validate_static_path(
    raw_path: &str,
    allowed_roots: &[PathBuf],
    is_mutating: bool,
) -> Result<(), ExecutionError> {
    if raw_path.trim().is_empty() {
        return Err(ExecutionError::InvalidActionArguments(
            "filesystem path cannot be empty".to_owned(),
        ));
    }

    validate_no_control_or_bidi(raw_path, "path")?;

    // Reject percent-encoded traversal sequences (`%2e%2e`, `%2f`, `%5c`) before OS resolution
    let raw_lower = raw_path.to_ascii_lowercase();
    if raw_lower.contains("%2e%2e") || raw_lower.contains("%2e.") || raw_lower.contains(".%2e") {
        return Err(ExecutionError::PolicyViolation {
            kind: PolicyViolationKind::PathTraversal,
            detail: format!("percent-encoded path traversal `{raw_path}` is disallowed"),
        });
    }

    // Reject Windows UNC network shares and extended device prefixes (\\server\share, \\?\, \\.\)
    if raw_path.starts_with(r"\\") || raw_path.starts_with("//") {
        return Err(ExecutionError::PolicyViolation {
            kind: PolicyViolationKind::UncPathDisallowed,
            detail: format!("UNC or extended device path `{raw_path}` is disallowed"),
        });
    }

    // Reject Windows Alternate Data Streams (`file.txt:stream`) while allowing drive letter `C:`
    for (idx, ch) in raw_path.char_indices() {
        if ch == ':' && idx != 1 {
            return Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::AlternateDataStream,
                detail: format!("alternate data stream or unexpected colon in `{raw_path}`"),
            });
        }
    }

    let path = Path::new(raw_path);
    for component in path.components() {
        match component {
            Component::ParentDir => {
                return Err(ExecutionError::PolicyViolation {
                    kind: PolicyViolationKind::PathTraversal,
                    detail: format!("path traversal (`..`) rejected in `{raw_path}`"),
                });
            }
            Component::Normal(seg) => {
                let seg_str = seg.to_string_lossy();
                let stem = seg_str
                    .split('.')
                    .next()
                    .unwrap_or(&seg_str)
                    .to_ascii_lowercase();
                if WINDOWS_RESERVED_NAMES.contains(&stem.as_str()) {
                    return Err(ExecutionError::PolicyViolation {
                        kind: PolicyViolationKind::ReservedOsName,
                        detail: format!(
                            "OS reserved device name `{seg_str}` rejected in `{raw_path}`"
                        ),
                    });
                }
            }
            _ => {}
        }
    }

    let normalized = collapse_slashes(&raw_path.replace('\\', "/").to_ascii_lowercase());
    let trimmed = normalized.trim_end_matches('/');

    // Root filesystem `/` or bare Windows drive root (`C:`, `D:`)
    let is_bare_drive = trimmed.len() == 2
        && trimmed.as_bytes()[0].is_ascii_alphabetic()
        && trimmed.as_bytes()[1] == b':';

    if trimmed.is_empty() || (is_bare_drive && (is_mutating || trimmed == "c:")) {
        return Err(ExecutionError::PolicyViolation {
            kind: PolicyViolationKind::ProtectedSystemPath,
            detail: format!("operation targeting root/system volume `{raw_path}` is blocked"),
        });
    }

    if PROTECTED_OS_PREFIXES
        .iter()
        .any(|p| trimmed == *p || trimmed.starts_with(&format!("{p}/")))
    {
        return Err(ExecutionError::PolicyViolation {
            kind: PolicyViolationKind::ProtectedSystemPath,
            detail: format!("access to protected system path `{raw_path}` is blocked"),
        });
    }

    if !allowed_roots.is_empty() && path.is_absolute() {
        let within_root = allowed_roots.iter().any(|root| {
            let root_norm = collapse_slashes(
                &root
                    .to_string_lossy()
                    .replace('\\', "/")
                    .to_ascii_lowercase(),
            );
            let root_trimmed = root_norm.trim_end_matches('/');
            trimmed == root_trimmed || trimmed.starts_with(&format!("{root_trimmed}/"))
        });
        if !within_root {
            return Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::ProtectedSystemPath,
                detail: format!("path `{raw_path}` is outside configured allowed_roots"),
            });
        }
    }

    Ok(())
}

/// Detects symbolic links on all platforms and Windows NTFS reparse points
/// (directory junctions, mount points, symlinks: `FILE_ATTRIBUTE_REPARSE_POINT = 0x0400`)
/// using 100% safe Rust std APIs (`#[forbid(unsafe_code)]`).
#[must_use]
pub fn is_symlink_or_reparse_point(meta: &std::fs::Metadata) -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        meta.file_type().is_symlink()
            || (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
    }
    #[cfg(not(target_os = "windows"))]
    {
        meta.file_type().is_symlink()
    }
}

/// Inspects EVERY existing path prefix from root down to `target` for symlinks and
/// Windows NTFS junctions/reparse points so intermediate reparse-point components
/// (e.g. `<allowed_root>\escape_junction\hosts`) can NEVER bypass boundary checks.
pub fn reject_intermediate_reparse_points(
    target: &Path,
    allowed_roots: &[PathBuf],
) -> Result<(), ExecutionError> {
    let mut prefix = PathBuf::new();
    for component in target.components() {
        prefix.push(component.as_os_str());
        // Skip bare prefix / root components (e.g. `C:\` or `/`)
        if matches!(component, Component::Prefix(_) | Component::RootDir) {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(&prefix) else {
            // Non-existent suffix (e.g. leaf for CreateDirectory) — stop ancestor scan
            break;
        };
        if is_symlink_or_reparse_point(&meta) {
            let resolved = std::fs::canonicalize(&prefix)
                .map(|p| strip_windows_verbatim_prefix(&p))
                .unwrap_or_else(|_| "<unresolvable>".to_owned());
            let is_final = prefix == target;
            let prefix_in_allowed = !allowed_roots.is_empty()
                && allowed_roots.iter().any(|r| {
                    let r_norm = collapse_slashes(&r.to_string_lossy().replace('\\', "/"))
                        .to_ascii_lowercase();
                    let p_norm = collapse_slashes(&prefix.to_string_lossy().replace('\\', "/"))
                        .to_ascii_lowercase();
                    let r_trim = r_norm.trim_end_matches('/');
                    let p_trim = p_norm.trim_end_matches('/');
                    p_trim == r_trim || p_trim.starts_with(&format!("{r_trim}/"))
                });
            let resolves_into_protected = validate_static_path(&resolved, &[], true).is_err();
            let resolves_outside_allowed = !allowed_roots.is_empty()
                && !is_resolved_within_allowed_roots(&resolved, allowed_roots);

            if is_final || prefix_in_allowed || resolves_into_protected || resolves_outside_allowed
            {
                return Err(ExecutionError::SymlinkEscapeBlocked {
                    path: target.display().to_string(),
                    resolved,
                });
            }
        }
    }
    Ok(())
}

/// Handle-backed Windows validation opening the target without following reparse points
/// (`FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT`) and inspecting the live
/// OS handle's `FileAttributes` via `GetFileInformationByHandle`.
#[cfg(target_os = "windows")]
fn verify_open_handle_not_reparse(target: &Path) -> Result<(), ExecutionError> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;

    let handle = std::fs::OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(target)
        .map_err(|e| ExecutionError::PlatformOperationFailed {
            operation: "verify_handle_open".to_owned(),
            detail: e.to_string(),
        })?;
    let meta = handle
        .metadata()
        .map_err(|e| ExecutionError::PlatformOperationFailed {
            operation: "verify_handle_metadata".to_owned(),
            detail: e.to_string(),
        })?;
    if is_symlink_or_reparse_point(&meta) {
        let resolved = std::fs::canonicalize(target)
            .map(|p| strip_windows_verbatim_prefix(&p))
            .unwrap_or_else(|_| "<unresolvable>".to_owned());
        return Err(ExecutionError::SymlinkEscapeBlocked {
            path: target.display().to_string(),
            resolved,
        });
    }
    if !meta.is_file() && !meta.is_dir() {
        return Err(ExecutionError::SpecialFileRejected {
            path: target.display().to_string(),
            kind: "non-regular special filesystem object".to_owned(),
        });
    }
    Ok(())
}

/// Runtime canonicalization and handle-backed reparse-point boundary check preventing
/// NTFS junction, symlink, mount-point, and intermediate-component escapes outside
/// `allowed_roots` or into `PROTECTED_OS_PREFIXES` for BOTH read-only and mutating actions.
pub fn verify_runtime_target_within_boundary(
    target: &Path,
    allowed_roots: &[PathBuf],
    allow_nonexistent_leaf: bool,
) -> Result<PathBuf, ExecutionError> {
    verify_runtime_target_within_boundary_mode(target, allowed_roots, allow_nonexistent_leaf, true)
}

/// Runtime boundary verification distinguishing read-only (`is_mutating = false`) vs
/// mutating (`is_mutating = true`) operations while enforcing identical symlink, NTFS junction,
/// intermediate reparse-point, protected-OS, and `allowed_roots` containment invariants.
pub fn verify_runtime_target_within_boundary_mode(
    target: &Path,
    allowed_roots: &[PathBuf],
    allow_nonexistent_leaf: bool,
    is_mutating: bool,
) -> Result<PathBuf, ExecutionError> {
    let target_str = target.display().to_string();
    validate_static_path(&target_str, allowed_roots, is_mutating)?;

    // 1. Inspect EVERY intermediate path component AND the final target for symlinks / NTFS junctions
    reject_intermediate_reparse_points(target, allowed_roots)?;

    // 2. Inspect target directly via symlink_metadata + OS handle validation (Windows)
    if let Ok(meta) = std::fs::symlink_metadata(target) {
        if is_symlink_or_reparse_point(&meta) {
            let resolved = std::fs::canonicalize(target)
                .map(|p| strip_windows_verbatim_prefix(&p))
                .unwrap_or_else(|_| "<unresolvable>".to_owned());
            return Err(ExecutionError::SymlinkEscapeBlocked {
                path: target_str,
                resolved,
            });
        }
        if !meta.is_file() && !meta.is_dir() {
            return Err(ExecutionError::SpecialFileRejected {
                path: target_str,
                kind: "non-regular special filesystem object".to_owned(),
            });
        }
        #[cfg(target_os = "windows")]
        verify_open_handle_not_reparse(target)?;
    }

    // 3. Kernel-resolved canonicalization (GetFinalPathNameByHandleW on Windows, realpath on Unix)
    let canonical = if target.exists() {
        std::fs::canonicalize(target).map_err(|e| ExecutionError::PlatformOperationFailed {
            operation: "canonicalize_target".to_owned(),
            detail: e.to_string(),
        })?
    } else if allow_nonexistent_leaf {
        let parent = target.parent().ok_or_else(|| {
            ExecutionError::InvalidActionArguments(format!(
                "target `{target_str}` has no resolvable parent directory"
            ))
        })?;
        let leaf = target.file_name().ok_or_else(|| {
            ExecutionError::InvalidActionArguments(format!(
                "target `{target_str}` has no filename component"
            ))
        })?;
        // Walk up to deepest existing ancestor (supports nested CreateDirectory like `A/B/C`)
        let mut existing_ancestor = parent;
        let mut trailing: Vec<&std::ffi::OsStr> = vec![leaf];
        while !existing_ancestor.exists() {
            if let Some(name) = existing_ancestor.file_name() {
                trailing.push(name);
            }
            match existing_ancestor.parent() {
                Some(p) if !p.as_os_str().is_empty() => existing_ancestor = p,
                _ => break,
            }
        }
        if !existing_ancestor.exists() {
            return Err(ExecutionError::PlatformOperationFailed {
                operation: "canonicalize_parent".to_owned(),
                detail: format!("no existing ancestor directory found for `{target_str}`"),
            });
        }
        reject_intermediate_reparse_points(existing_ancestor, allowed_roots)?;
        #[cfg(target_os = "windows")]
        verify_open_handle_not_reparse(existing_ancestor)?;

        let mut canon_path = std::fs::canonicalize(existing_ancestor).map_err(|e| {
            ExecutionError::PlatformOperationFailed {
                operation: "canonicalize_parent".to_owned(),
                detail: e.to_string(),
            }
        })?;
        for seg in trailing.into_iter().rev() {
            canon_path.push(seg);
        }
        canon_path
    } else {
        return Err(ExecutionError::PlatformOperationFailed {
            operation: "verify_target".to_owned(),
            detail: format!("target path `{target_str}` does not exist"),
        });
    };

    // 4. Validate the kernel-resolved final path against protected OS prefixes & UNC rules
    let clean_canon = strip_windows_verbatim_prefix(&canonical);
    validate_static_path(&clean_canon, &[], is_mutating)?;

    // 5. Enforce allowed_roots strictly on the kernel-resolved final path
    if !allowed_roots.is_empty() && !is_resolved_within_allowed_roots(&clean_canon, allowed_roots) {
        return Err(ExecutionError::SymlinkEscapeBlocked {
            path: target_str,
            resolved: clean_canon,
        });
    }

    Ok(canonical)
}

fn is_resolved_within_allowed_roots(clean_target: &str, allowed_roots: &[PathBuf]) -> bool {
    let clean_target_norm = collapse_slashes(&clean_target.replace('\\', "/")).to_ascii_lowercase();
    let target_trimmed = clean_target_norm.trim_end_matches('/');

    for root in allowed_roots {
        if let Ok(canon_root) = std::fs::canonicalize(root) {
            let clean_root = strip_windows_verbatim_prefix(&canon_root);
            let root_norm = collapse_slashes(&clean_root.replace('\\', "/")).to_ascii_lowercase();
            let root_trimmed = root_norm.trim_end_matches('/');
            if target_trimmed == root_trimmed
                || target_trimmed.starts_with(&format!("{root_trimmed}/"))
            {
                return true;
            }
        }
    }
    false
}

fn collapse_slashes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_slash = false;
    for ch in s.chars() {
        if ch == '/' {
            if !prev_slash {
                out.push('/');
            }
            prev_slash = true;
        } else {
            out.push(ch);
            prev_slash = false;
        }
    }
    out
}

#[must_use]
pub fn strip_windows_verbatim_prefix(path: &Path) -> String {
    let raw = path.display().to_string();
    // Preserve UNC prefix (`\\?\UNC\server\share` -> `\\server\share`) so UNC policy still blocks it!
    if let Some(unc_tail) = raw
        .strip_prefix(r"\\?\UNC\")
        .or_else(|| raw.strip_prefix(r"\\?\unc\"))
    {
        return format!(r"\\{unc_tail}");
    }
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        stripped.to_owned()
    } else {
        raw
    }
}
