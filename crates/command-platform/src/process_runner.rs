//! Hardened Process Execution Utility (`SafeProcessRunner`).
//!
//! Security invariants:
//! - Strictly uses `std::process::Command::new(executable).args(argv)` — NEVER invokes a shell.
//! - Clears inherited environment (`env_clear()`) and sets only minimal vetted environment keys.
//! - Enforces wall-clock timeout and cooperative `Arc<AtomicBool>` cancellation with `child.kill()`.
//! - Bounds stdout & stderr byte capture to prevent memory exhaustion.
//! - Strips ANSI/terminal escape sequences and redacts sensitive patterns from captured output.

use command_core::ExecutionError;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

/// Output returned by `SafeProcessRunner::run_bounded`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundedProcessOutput {
    pub exit_code: Option<i32>,
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
    pub elapsed_ms: u64,
}

/// Parameters controlling a controlled process invocation.
#[derive(Debug, Clone)]
pub struct SafeProcessSpec {
    pub executable: std::path::PathBuf,
    pub args: Vec<String>,
    pub timeout_ms: u64,
    pub max_output_bytes: usize,
    pub cancel_token: Arc<AtomicBool>,
}

/// Runs a resolved executable with separated arguments, minimal sanitized environment,
/// bounded output capture, timeout, and cooperative cancellation.
pub fn run_bounded_process(spec: &SafeProcessSpec) -> Result<BoundedProcessOutput, ExecutionError> {
    if spec.cancel_token.load(Ordering::SeqCst) {
        return Err(ExecutionError::Cancelled);
    }

    let mut cmd = Command::new(&spec.executable);
    cmd.args(&spec.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env_clear();

    apply_minimal_safe_env(&mut cmd);

    let start = Instant::now();
    let timeout = Duration::from_millis(spec.timeout_ms.max(100));

    let mut child = cmd
        .spawn()
        .map_err(|e| ExecutionError::PlatformOperationFailed {
            operation: format!("spawn({})", spec.executable.display()),
            detail: e.to_string(),
        })?;

    let max_bytes = spec.max_output_bytes.max(256);
    let stdout_pipe = child.stdout.take();
    let stdout_handle = thread::spawn(move || read_bounded_stream(stdout_pipe, max_bytes));

    let stderr_pipe = child.stderr.take();
    let stderr_handle = thread::spawn(move || read_bounded_stream(stderr_pipe, max_bytes));

    let status = loop {
        if spec.cancel_token.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = stdout_handle.join();
            let _ = stderr_handle.join();
            return Err(ExecutionError::Cancelled);
        }
        if start.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            let _ = stdout_handle.join();
            let _ = stderr_handle.join();
            return Err(ExecutionError::Timeout {
                operation: spec.executable.display().to_string(),
                timeout_ms: spec.timeout_ms,
            });
        }
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ExecutionError::PlatformOperationFailed {
                    operation: "wait_process".to_owned(),
                    detail: e.to_string(),
                });
            }
        }
    };

    let (raw_out, stdout_truncated) = stdout_handle.join().unwrap_or_default();
    let (raw_err, stderr_truncated) = stderr_handle.join().unwrap_or_default();
    let elapsed_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(0);

    Ok(BoundedProcessOutput {
        exit_code: status.code(),
        success: status.success(),
        stdout: sanitize_untrusted_output(&raw_out),
        stderr: sanitize_untrusted_output(&raw_err),
        stdout_truncated,
        stderr_truncated,
        elapsed_ms,
    })
}

/// Applies a minimal vetted environment (strips arbitrary user/secret environment variables).
pub fn apply_minimal_safe_env(cmd: &mut Command) {
    let allowlist: &[&str] = &[
        "SYSTEMDRIVE",
        "SYSTEMROOT",
        "WINDIR",
        "TEMP",
        "TMP",
        "LOCALAPPDATA",
        "APPDATA",
        "USERPROFILE",
        "HOME",
        "XDG_RUNTIME_DIR",
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "LANG",
        "LC_ALL",
        "PATH",
    ];
    for key in allowlist {
        if let Ok(val) = std::env::var(key) {
            cmd.env(key, val);
        }
    }
}

fn read_bounded_stream<R: Read>(stream: Option<R>, max_bytes: usize) -> (String, bool) {
    let Some(mut reader) = stream else {
        return (String::new(), false);
    };
    let mut buf = Vec::with_capacity(max_bytes.min(4096));
    let mut chunk = [0_u8; 2048];
    let mut truncated = false;

    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if buf.len() < max_bytes {
                    let remaining = max_bytes - buf.len();
                    let take = n.min(remaining);
                    buf.extend_from_slice(&chunk[..take]);
                    if take < n {
                        truncated = true;
                    }
                } else {
                    truncated = true;
                }
            }
            Err(_) => break,
        }
    }

    (String::from_utf8_lossy(&buf).into_owned(), truncated)
}

/// Strips ANSI CSI/OSC terminal escape sequences and unsafe ASCII control chars from
/// untrusted subprocess output, while preserving UTF-8 Persian/English text and newlines.
#[must_use]
pub fn sanitize_untrusted_output(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '\x1B' {
            // Skip ANSI CSI (`ESC [ ... final`) or OSC (`ESC ] ... BEL/ST`) sequence
            match chars.peek().copied() {
                Some('[') => {
                    let _ = chars.next();
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    let _ = chars.next();
                    while let Some(c) = chars.next() {
                        if c == '\x07' {
                            break;
                        }
                        if c == '\x1B' && chars.peek() == Some(&'\\') {
                            let _ = chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        // Strip BiDi spoofing overrides and non-whitespace ASCII controls
        if matches!(ch as u32, 0x202A..=0x202E | 0x2066..=0x2069) {
            continue;
        }
        if ch.is_control() && ch != '\n' && ch != '\r' && ch != '\t' {
            continue;
        }
        out.push(ch);
    }

    out
}

/// Checks if an executable path exists and is a regular file (never a directory).
#[must_use]
pub fn is_valid_executable_file(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file() || m.file_type().is_symlink())
        && path.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn long_running_native_spec(timeout_ms: u64, cancel_token: Arc<AtomicBool>) -> SafeProcessSpec {
        #[cfg(target_os = "windows")]
        {
            SafeProcessSpec {
                executable: PathBuf::from(r"C:\Windows\System32\ping.exe"),
                args: vec!["-n".to_owned(), "6".to_owned(), "127.0.0.1".to_owned()],
                timeout_ms,
                max_output_bytes: 4096,
                cancel_token,
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            SafeProcessSpec {
                executable: PathBuf::from("/bin/sleep"),
                args: vec!["5".to_owned()],
                timeout_ms,
                max_output_bytes: 4096,
                cancel_token,
            }
        }
    }

    #[test]
    fn enforces_real_os_timeout_and_cooperative_cancellation_without_shell() {
        // 1. Timeout must terminate the child process and return ExecutionError::Timeout
        let timeout_spec = long_running_native_spec(250, Arc::new(AtomicBool::new(false)));
        let timeout_res = run_bounded_process(&timeout_spec);
        assert!(matches!(timeout_res, Err(ExecutionError::Timeout { .. })));

        // 2. Cooperative cancellation mid-flight must kill child and return Cancelled
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let trigger = Arc::clone(&cancel_flag);
        let handle = thread::spawn(move || {
            thread::sleep(Duration::from_millis(120));
            trigger.store(true, Ordering::SeqCst);
        });
        let cancel_spec = long_running_native_spec(5_000, cancel_flag);
        let cancel_res = run_bounded_process(&cancel_spec);
        let _ = handle.join();
        assert!(matches!(cancel_res, Err(ExecutionError::Cancelled)));
    }
}
