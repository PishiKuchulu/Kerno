//! Safe cross-platform filesystem operations: known-directory resolution, bounded file search,
//! metadata inspection, conflict-safe copy & move, and reversible Trash deletion.
//!
//! Security invariants:
//! - `search_files` NEVER follows symbolic links by default and enforces max depth,
//!   max results, wall-clock timeout, and cooperative cancellation.
//! - `copy_path_safe` and `move_path_safe` reject symlinks and special files, never silently
//!   overwrite an existing destination when `overwrite == false`, and verify byte count on
//!   cross-device moves before deleting the original.
//! - `trash_path_safe` moves targets strictly to OS Trash / Recycle Bin via `trash::delete`
//!   and NEVER falls back to permanent deletion (`std::fs::remove_file` / `remove_dir_all`).

use command_core::ports::FileSearchQuery;
use command_core::{ExecutionError, FileMetadataReport, FileSearchEntry, KnownDirectory};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant, UNIX_EPOCH};

/// Resolves a well-known user directory via platform-native APIs (`dirs` crate).
pub fn resolve_known_directory(
    location: KnownDirectory,
    fallback_path: Option<&str>,
) -> Result<String, ExecutionError> {
    let resolved: Option<PathBuf> = match location {
        KnownDirectory::Home => dirs::home_dir(),
        KnownDirectory::Desktop => dirs::desktop_dir(),
        KnownDirectory::Documents => dirs::document_dir(),
        KnownDirectory::Downloads => dirs::download_dir(),
        KnownDirectory::Pictures => dirs::picture_dir(),
        KnownDirectory::Music => dirs::audio_dir(),
        KnownDirectory::Videos => dirs::video_dir(),
        KnownDirectory::CurrentWorkingDirectory => std::env::current_dir().ok(),
    };

    if let Some(p) = resolved {
        return Ok(p.display().to_string());
    }
    if let Some(fb) = fallback_path {
        return Ok(fb.to_owned());
    }
    Err(ExecutionError::PlatformOperationFailed {
        operation: format!("resolve_known_directory({location:?})"),
        detail: "operating system did not report a path for this known directory".to_owned(),
    })
}

/// Detects symbolic links on all platforms AND Windows NTFS junctions/reparse points
/// (`FILE_ATTRIBUTE_REPARSE_POINT = 0x0400`) using safe Rust std APIs only.
#[must_use]
pub fn is_symlink_or_reparse_point(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Inspects every existing ancestor component of `target` (and `target` itself) to ensure
/// no intermediate symlink or Windows NTFS junction/reparse point is traversed.
pub fn reject_ancestor_reparse_points(target: &Path) -> Result<(), ExecutionError> {
    let mut prefix = PathBuf::new();
    for comp in target.components() {
        prefix.push(comp.as_os_str());
        if matches!(
            comp,
            std::path::Component::Prefix(_) | std::path::Component::RootDir
        ) {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&prefix) else {
            break;
        };
        if is_symlink_or_reparse_point(&meta) {
            return Err(ExecutionError::SymlinkEscapeBlocked {
                path: target.display().to_string(),
                resolved: fs::canonicalize(&prefix)
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|_| "<unresolvable>".to_owned()),
            });
        }
    }
    Ok(())
}

/// Bounded, non-recursive-stack, symlink-safe file search with timeout & cancellation.
pub fn search_files_bounded(
    query: &FileSearchQuery,
) -> Result<Vec<FileSearchEntry>, ExecutionError> {
    let root = Path::new(&query.root_path);
    reject_ancestor_reparse_points(root)?;
    let root_meta =
        fs::symlink_metadata(root).map_err(|e| ExecutionError::PlatformOperationFailed {
            operation: "search_files(root)".to_owned(),
            detail: format!("cannot access `{}`: {e}", query.root_path),
        })?;
    if is_symlink_or_reparse_point(&root_meta) {
        return Err(ExecutionError::SymlinkEscapeBlocked {
            path: query.root_path.clone(),
            resolved: fs::canonicalize(root)
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| "<unresolvable>".to_owned()),
        });
    }
    if !root_meta.is_dir() {
        return Err(ExecutionError::InvalidActionArguments(format!(
            "search root `{}` is not a directory",
            query.root_path
        )));
    }

    let start = Instant::now();
    let timeout = Duration::from_millis(query.timeout_ms.max(100));
    let max_results = query.max_results.max(1);
    let max_depth = if query.recursive { query.max_depth } else { 1 };
    let ext_filter = query
        .extension
        .as_deref()
        .map(|e| e.trim_start_matches('.').to_ascii_lowercase());
    let pat_filter = query.pattern.as_deref().map(str::to_lowercase);

    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    let mut results = Vec::new();

    while let Some((dir, depth)) = stack.pop() {
        if query.cancel_token.load(Ordering::SeqCst) {
            return Err(ExecutionError::Cancelled);
        }
        if start.elapsed() >= timeout {
            return Err(ExecutionError::Timeout {
                operation: "search_files".to_owned(),
                timeout_ms: query.timeout_ms,
            });
        }
        if results.len() >= max_results {
            break;
        }

        let entries = match fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(_) => continue, // Skip permission-denied subdirectories gracefully
        };

        for entry_res in entries {
            if query.cancel_token.load(Ordering::SeqCst) {
                return Err(ExecutionError::Cancelled);
            }
            if results.len() >= max_results {
                break;
            }
            let Ok(entry) = entry_res else {
                continue;
            };
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            // Security invariant: NEVER follow symbolic links or NTFS junctions during scans
            if is_symlink_or_reparse_point(&meta) {
                continue;
            }

            if meta.is_dir() {
                if depth + 1 < max_depth {
                    stack.push((path, depth + 1));
                }
                continue;
            }

            if !meta.is_file() {
                continue;
            }

            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(ref wanted_ext) = ext_filter {
                let actual_ext = path
                    .extension()
                    .and_then(|s| s.to_str())
                    .map(str::to_ascii_lowercase);
                let matches_ext = if wanted_ext == "image" {
                    matches!(
                        actual_ext.as_deref(),
                        Some(
                            "jpg"
                                | "jpeg"
                                | "png"
                                | "gif"
                                | "webp"
                                | "bmp"
                                | "svg"
                                | "tif"
                                | "tiff"
                                | "heic"
                        )
                    )
                } else {
                    actual_ext.as_deref() == Some(wanted_ext.as_str())
                };
                if !matches_ext {
                    continue;
                }
            }
            if let Some(ref pat) = pat_filter {
                if !name.to_lowercase().contains(pat) {
                    continue;
                }
            }

            let size_bytes = meta.len();
            if let Some(min_b) = query.min_size_bytes
                && size_bytes < min_b
            {
                continue;
            }
            if let Some(max_b) = query.max_size_bytes
                && size_bytes > max_b
            {
                continue;
            }

            let modified_epoch_secs = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs());

            results.push(FileSearchEntry {
                path: path.display().to_string(),
                name,
                size_bytes,
                is_dir: false,
                modified_epoch_secs,
            });
        }
    }

    Ok(results)
}

/// Reads safe metadata using handle-based validation on Windows (`FILE_FLAG_OPEN_REPARSE_POINT`)
/// without following symlinks, NTFS junctions, or reading file contents.
pub fn read_metadata_report(path: &str) -> Result<FileMetadataReport, ExecutionError> {
    let target = Path::new(path);
    reject_ancestor_reparse_points(target)?;

    #[cfg(target_os = "windows")]
    let meta = {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        let handle = fs::OpenOptions::new()
            .access_mode(0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(target)
            .map_err(|e| ExecutionError::PlatformOperationFailed {
                operation: "read_file_metadata".to_owned(),
                detail: e.to_string(),
            })?;
        handle
            .metadata()
            .map_err(|e| ExecutionError::PlatformOperationFailed {
                operation: "read_file_metadata".to_owned(),
                detail: e.to_string(),
            })?
    };

    #[cfg(not(target_os = "windows"))]
    let meta =
        fs::symlink_metadata(target).map_err(|e| ExecutionError::PlatformOperationFailed {
            operation: "read_file_metadata".to_owned(),
            detail: e.to_string(),
        })?;

    if is_symlink_or_reparse_point(&meta) {
        return Err(ExecutionError::SymlinkEscapeBlocked {
            path: path.to_owned(),
            resolved: fs::canonicalize(target)
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| "<unresolvable>".to_owned()),
        });
    }

    let modified_epoch_secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs());

    Ok(FileMetadataReport {
        path: path.to_owned(),
        is_file: meta.is_file(),
        is_dir: meta.is_dir(),
        is_symlink: false,
        size_bytes: meta.len(),
        readonly: meta.permissions().readonly(),
        modified_epoch_secs,
    })
}

/// Safely creates a directory (rejects if target or any ancestor is a symlink/junction or file).
pub fn create_directory_safe(path: &str) -> Result<(), ExecutionError> {
    let target = Path::new(path);
    reject_ancestor_reparse_points(target)?;
    if let Ok(meta) = fs::symlink_metadata(target) {
        if is_symlink_or_reparse_point(&meta) {
            return Err(ExecutionError::SymlinkEscapeBlocked {
                path: path.to_owned(),
                resolved: fs::canonicalize(target)
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|_| "<unresolvable>".to_owned()),
            });
        }
        if meta.is_dir() {
            return Ok(());
        }
        return Err(ExecutionError::DestinationConflict {
            path: path.to_owned(),
        });
    }
    fs::create_dir_all(target).map_err(|e| ExecutionError::PlatformOperationFailed {
        operation: "create_directory".to_owned(),
        detail: e.to_string(),
    })
}

/// Copies a regular file safely without following symlinks or silently overwriting.
pub fn copy_file_safe(
    source: &str,
    destination: &str,
    overwrite: bool,
) -> Result<(), ExecutionError> {
    let src_path = Path::new(source);
    reject_ancestor_reparse_points(src_path)?;
    let src_meta =
        fs::symlink_metadata(src_path).map_err(|e| ExecutionError::PlatformOperationFailed {
            operation: "copy_path(source)".to_owned(),
            detail: e.to_string(),
        })?;

    if is_symlink_or_reparse_point(&src_meta) {
        return Err(ExecutionError::SymlinkEscapeBlocked {
            path: source.to_owned(),
            resolved: fs::canonicalize(src_path)
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| "<unresolvable>".to_owned()),
        });
    }
    if !src_meta.is_file() {
        return Err(ExecutionError::SpecialFileRejected {
            path: source.to_owned(),
            kind: if src_meta.is_dir() {
                "directory (copy_path supports regular files only)".to_owned()
            } else {
                "special filesystem object".to_owned()
            },
        });
    }

    let raw_dst = Path::new(destination);
    reject_ancestor_reparse_points(raw_dst)?;
    let dst_path = if raw_dst.is_dir() {
        let fname = src_path.file_name().ok_or_else(|| {
            ExecutionError::InvalidActionArguments("source has no filename".to_owned())
        })?;
        raw_dst.join(fname)
    } else {
        raw_dst.to_path_buf()
    };

    if let Ok(dst_meta) = fs::symlink_metadata(&dst_path) {
        if is_symlink_or_reparse_point(&dst_meta) {
            return Err(ExecutionError::SymlinkEscapeBlocked {
                path: dst_path.display().to_string(),
                resolved: fs::canonicalize(&dst_path)
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|_| "<unresolvable>".to_owned()),
            });
        }
        if !overwrite {
            return Err(ExecutionError::DestinationConflict {
                path: dst_path.display().to_string(),
            });
        }
    }

    // Open source handle with FILE_FLAG_OPEN_REPARSE_POINT on Windows and re-verify
    // the live opened handle's metadata (eliminates check-then-open TOCTOU race).
    let mut reader = {
        let mut opts = fs::OpenOptions::new();
        opts.read(true);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::fs::OpenOptionsExt;
            const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
            opts.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
        }
        opts.open(src_path)
            .map_err(|e| ExecutionError::PlatformOperationFailed {
                operation: "copy_path(open_source)".to_owned(),
                detail: e.to_string(),
            })?
    };
    let handle_src_meta =
        reader
            .metadata()
            .map_err(|e| ExecutionError::PlatformOperationFailed {
                operation: "copy_path(stat_source_handle)".to_owned(),
                detail: e.to_string(),
            })?;
    if is_symlink_or_reparse_point(&handle_src_meta) {
        return Err(ExecutionError::SymlinkEscapeBlocked {
            path: source.to_owned(),
            resolved: fs::canonicalize(src_path)
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| "<unresolvable>".to_owned()),
        });
    }
    if !handle_src_meta.is_file() {
        return Err(ExecutionError::SpecialFileRejected {
            path: source.to_owned(),
            kind: "non-regular file handle".to_owned(),
        });
    }
    let expected_len = handle_src_meta.len();

    let mut open_opts = fs::OpenOptions::new();
    open_opts.write(true);
    if overwrite {
        open_opts.create(true).truncate(true);
    } else {
        open_opts.create_new(true);
    }

    let mut writer = open_opts.open(&dst_path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            ExecutionError::DestinationConflict {
                path: dst_path.display().to_string(),
            }
        } else {
            ExecutionError::PlatformOperationFailed {
                operation: "copy_path(open_destination)".to_owned(),
                detail: e.to_string(),
            }
        }
    })?;

    let mut buf = [0_u8; 16_384];
    let mut copied: u64 = 0;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| ExecutionError::PlatformOperationFailed {
                operation: "copy_path(read)".to_owned(),
                detail: e.to_string(),
            })?;
        if n == 0 {
            break;
        }
        writer
            .write_all(&buf[..n])
            .map_err(|e| ExecutionError::PlatformOperationFailed {
                operation: "copy_path(write)".to_owned(),
                detail: e.to_string(),
            })?;
        copied = copied.saturating_add(u64::try_from(n).unwrap_or(0));
    }
    writer
        .sync_all()
        .map_err(|e| ExecutionError::PlatformOperationFailed {
            operation: "copy_path(sync)".to_owned(),
            detail: e.to_string(),
        })?;

    if copied != expected_len {
        return Err(ExecutionError::PlatformOperationFailed {
            operation: "copy_path(verify)".to_owned(),
            detail: format!(
                "copied byte count {copied} does not match source length {expected_len}"
            ),
        });
    }

    Ok(())
}

/// Moves a file safely: rejects symlinks/special files and destination conflicts, prefers
/// atomic same-filesystem rename, and on cross-device moves verifies copy before removing source.
pub fn move_file_safe(
    source: &str,
    destination: &str,
    overwrite: bool,
) -> Result<(), ExecutionError> {
    let src_path = Path::new(source);
    reject_ancestor_reparse_points(src_path)?;
    reject_ancestor_reparse_points(Path::new(destination))?;
    let src_meta =
        fs::symlink_metadata(src_path).map_err(|e| ExecutionError::PlatformOperationFailed {
            operation: "move_path(source)".to_owned(),
            detail: e.to_string(),
        })?;
    if is_symlink_or_reparse_point(&src_meta) {
        return Err(ExecutionError::SymlinkEscapeBlocked {
            path: source.to_owned(),
            resolved: fs::canonicalize(src_path)
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| "<unresolvable>".to_owned()),
        });
    }
    if !src_meta.is_file() {
        return Err(ExecutionError::SpecialFileRejected {
            path: source.to_owned(),
            kind: "non-regular file object".to_owned(),
        });
    }

    let raw_dst = Path::new(destination);
    let dst_path = if raw_dst.is_dir() {
        let fname = src_path.file_name().ok_or_else(|| {
            ExecutionError::InvalidActionArguments("source has no filename".to_owned())
        })?;
        raw_dst.join(fname)
    } else {
        raw_dst.to_path_buf()
    };

    if let Ok(dst_meta) = fs::symlink_metadata(&dst_path) {
        if is_symlink_or_reparse_point(&dst_meta) {
            return Err(ExecutionError::SymlinkEscapeBlocked {
                path: dst_path.display().to_string(),
                resolved: fs::canonicalize(&dst_path)
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|_| "<unresolvable>".to_owned()),
            });
        }
        if !overwrite {
            return Err(ExecutionError::DestinationConflict {
                path: dst_path.display().to_string(),
            });
        }
    }

    // Attempt atomic same-filesystem rename first
    match fs::rename(src_path, &dst_path) {
        Ok(()) => Ok(()),
        Err(err) => {
            // Cross-device link (EXDEV = 18 on Unix, ERROR_NOT_SAME_DEVICE = 17 on Windows)
            let is_cross_device = matches!(err.raw_os_error(), Some(17 | 18));
            if !is_cross_device {
                return Err(ExecutionError::PlatformOperationFailed {
                    operation: "move_path(rename)".to_owned(),
                    detail: err.to_string(),
                });
            }
            // Verified copy first; ONLY delete source if destination copy + sync + byte check succeeded
            copy_file_safe(source, &dst_path.display().to_string(), overwrite)?;
            let dst_len = fs::symlink_metadata(&dst_path)
                .map_err(|e| ExecutionError::PlatformOperationFailed {
                    operation: "move_path(verify_dest)".to_owned(),
                    detail: e.to_string(),
                })?
                .len();
            if dst_len != src_meta.len() {
                return Err(ExecutionError::PlatformOperationFailed {
                    operation: "move_path(verify_dest)".to_owned(),
                    detail: "destination size mismatch after cross-device copy; source preserved"
                        .to_owned(),
                });
            }
            fs::remove_file(src_path).map_err(|e| ExecutionError::PlatformOperationFailed {
                operation: "move_path(cleanup_source)".to_owned(),
                detail: e.to_string(),
            })
        }
    }
}

/// Moves a validated regular file or directory to the OS Trash / Recycle Bin.
///
/// Security invariant: NEVER falls back to permanent deletion if Trash fails or is unavailable.
pub fn trash_path_safe(path: &str) -> Result<(), ExecutionError> {
    let target = Path::new(path);
    reject_ancestor_reparse_points(target)?;
    let meta =
        fs::symlink_metadata(target).map_err(|e| ExecutionError::PlatformOperationFailed {
            operation: "trash_path(stat)".to_owned(),
            detail: e.to_string(),
        })?;
    if is_symlink_or_reparse_point(&meta) {
        return Err(ExecutionError::SymlinkEscapeBlocked {
            path: path.to_owned(),
            resolved: fs::canonicalize(target)
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| "<unresolvable>".to_owned()),
        });
    }
    if !meta.is_file() && !meta.is_dir() {
        return Err(ExecutionError::SpecialFileRejected {
            path: path.to_owned(),
            kind: "special filesystem object cannot be trashed".to_owned(),
        });
    }

    trash::delete(target).map_err(|e| ExecutionError::PlatformOperationFailed {
        operation: "trash_path(os_trash)".to_owned(),
        detail: format!("OS Trash failed (no permanent-delete fallback permitted): {e}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use tempfile::TempDir;

    #[test]
    fn detects_and_blocks_real_symlinks_or_ntfs_reparse_points()
    -> Result<(), Box<dyn std::error::Error>> {
        let sandbox = TempDir::new()?;
        let outside = TempDir::new()?;
        let canary = outside.path().join("outside_canary.txt");
        fs::write(&canary, b"CANARY")?;

        #[cfg(unix)]
        {
            let link_dir = sandbox.path().join("escape_dir_link");
            std::os::unix::fs::symlink(outside.path(), &link_dir)?;
            let found = search_files_bounded(&FileSearchQuery {
                root_path: sandbox.path().display().to_string(),
                extension: None,
                pattern: None,
                min_size_bytes: None,
                max_size_bytes: None,
                recursive: true,
                max_results: 50,
                max_depth: 5,
                timeout_ms: 5_000,
                cancel_token: Arc::new(AtomicBool::new(false)),
            })?;
            assert!(
                !found.iter().any(|e| e.name == "outside_canary.txt"),
                "recursive search must not follow symlinks"
            );

            let link_file = sandbox.path().join("escape_file_link.txt");
            std::os::unix::fs::symlink(&canary, &link_file)?;
            assert!(matches!(
                trash_path_safe(&link_file.display().to_string()),
                Err(ExecutionError::SymlinkEscapeBlocked { .. })
            ));
            assert!(matches!(
                copy_file_safe(
                    &link_file.display().to_string(),
                    &sandbox.path().join("copied.txt").display().to_string(),
                    false
                ),
                Err(ExecutionError::SymlinkEscapeBlocked { .. })
            ));
        }

        #[cfg(target_os = "windows")]
        {
            // 1. Verify real Windows NTFS junction/reparse-point detection read-only
            let mut verified_reparse = false;
            if let Some(home) = dirs::home_dir() {
                for junction_name in ["Application Data", "My Documents", "Local Settings"] {
                    let candidate = home.join(junction_name);
                    if let Ok(meta) = fs::symlink_metadata(&candidate)
                        && is_symlink_or_reparse_point(&meta)
                    {
                        let blocked = search_files_bounded(&FileSearchQuery {
                            root_path: candidate.display().to_string(),
                            extension: None,
                            pattern: None,
                            min_size_bytes: None,
                            max_size_bytes: None,
                            recursive: false,
                            max_results: 5,
                            max_depth: 1,
                            timeout_ms: 2_000,
                            cancel_token: Arc::new(AtomicBool::new(false)),
                        });
                        assert!(matches!(
                            blocked,
                            Err(ExecutionError::SymlinkEscapeBlocked { .. })
                        ));
                        verified_reparse = true;
                        break;
                    }
                }
            }
            assert!(
                verified_reparse,
                "expected at least one Windows profile NTFS junction to verify reparse-point blocking"
            );

            // 2. If host has Developer Mode / SeCreateSymbolicLinkPrivilege, also verify file symlinks
            let link_file = sandbox.path().join("escape_file_link.txt");
            if std::os::windows::fs::symlink_file(&canary, &link_file).is_ok() {
                assert!(matches!(
                    trash_path_safe(&link_file.display().to_string()),
                    Err(ExecutionError::SymlinkEscapeBlocked { .. })
                ));
            }
        }

        assert_eq!(fs::read(&canary)?, b"CANARY");
        Ok(())
    }
}
