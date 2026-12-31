//! Cross-platform Package Manager Discovery & Controlled Adapter Layer.
//!
//! Security invariants:
//! - Discovers installed package managers read-only; NEVER auto-installs managers or adds repos.
//! - Strictly validates package identifiers to prevent CLI option injection (`-flag`) and shell tokens.
//! - Uses separated argument arrays via `SafeProcessRunner` with bounded sanitized output.
//! - NEVER invokes `sudo`, `pkexec`, `runas`, or UAC elevation; detects elevation errors and
//!   returns `ExecutionError::ElevationRequired`.
//! - CI tests use `FakePackageManagerAdapter` rather than installing real host software.

use command_core::{ExecutionError, PackageManagerInfo, PolicyViolationKind, TargetPlatform};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use crate::process_runner::{
    SafeProcessSpec, is_valid_executable_file, run_bounded_process, sanitize_untrusted_output,
};

const MAX_PKG_OUTPUT_BYTES: usize = 65_536;

/// Trait abstracting platform-specific package managers and test doubles.
pub trait PackageManagerAdapter: Send + Sync {
    fn info(&self) -> PackageManagerInfo;
    fn plan_install_argv(
        &self,
        package_id: &str,
        source_hint: Option<&str>,
    ) -> Result<Vec<String>, ExecutionError>;
    fn plan_uninstall_argv(&self, package_id: &str) -> Result<Vec<String>, ExecutionError>;
    fn install(
        &self,
        package_id: &str,
        source_hint: Option<&str>,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError>;
    fn uninstall(
        &self,
        package_id: &str,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError>;
}

/// Validates a package identifier strictly against option injection and illegal characters.
pub fn validate_package_id(package_id: &str) -> Result<&str, ExecutionError> {
    let trimmed = package_id.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err(ExecutionError::InvalidActionArguments(
            "package_id must be 1..=128 characters".to_owned(),
        ));
    }
    if trimmed.starts_with('-') {
        return Err(ExecutionError::PolicyViolation {
            kind: PolicyViolationKind::OptionInjection,
            detail: format!("package_id `{trimmed}` cannot start with `-`"),
        });
    }
    let lower = trimmed.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "sudo" | "su" | "doas" | "runas" | "pkexec" | "gsudo"
    ) {
        return Err(ExecutionError::PolicyViolation {
            kind: PolicyViolationKind::PrivilegeEscalationAttempt,
            detail: format!("privilege-escalation tool `{trimmed}` is disallowed as a package_id"),
        });
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+' | b'@'))
    {
        return Err(ExecutionError::PolicyViolation {
            kind: PolicyViolationKind::InvalidArgument,
            detail: format!("package_id `{trimmed}` contains invalid characters"),
        });
    }
    Ok(trimmed)
}

/// Checks if a package manager stderr/stdout error indicates elevated OS privileges are needed.
#[must_use]
pub fn looks_like_elevation_error(output: &str) -> bool {
    let lower = output.to_ascii_lowercase();
    let signals = [
        "access is denied",
        "permission denied",
        "are you root",
        "requires elevation",
        "administrator privileges",
        "run as administrator",
        "must be run as root",
        "operation not permitted",
        "cannot open lock file",
    ];
    signals.iter().any(|s| lower.contains(s))
}

/// Maps common canonical short app names to official Windows `winget` package identifiers.
/// Already-qualified IDs (e.g. `Mozilla.Firefox`) pass through unchanged after strict validation.
#[must_use]
pub fn resolve_winget_package_id(package_id: &str) -> &str {
    match package_id.to_ascii_lowercase().as_str() {
        "firefox" => "Mozilla.Firefox",
        "chrome" | "google-chrome" => "Google.Chrome",
        "edge" => "Microsoft.Edge",
        "brave" => "Brave.Brave",
        "vlc" => "VideoLAN.VLC",
        "vscode" | "code" => "Microsoft.VisualStudioCode",
        "7zip" | "7-zip" => "7zip.7zip",
        "git" => "Git.Git",
        "python" | "python3" => "Python.Python.3.12",
        "notepad++" | "notepadpp" => "Notepad++.Notepad++",
        "telegram" => "Telegram.TelegramDesktop",
        "discord" => "Discord.Discord",
        "spotify" => "Spotify.Spotify",
        "obs" => "OBSProject.OBSStudio",
        "zoom" => "Zoom.Zoom",
        _ => package_id,
    }
}

/// Windows Package Manager (`winget`) adapter.
#[derive(Debug, Clone)]
pub struct WingetAdapter {
    executable: Option<PathBuf>,
}

impl Default for WingetAdapter {
    fn default() -> Self {
        Self::discover_local()
    }
}

impl WingetAdapter {
    #[must_use]
    pub fn discover_local() -> Self {
        let mut candidates = Vec::new();
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            candidates.push(PathBuf::from(local_app).join(r"Microsoft\WindowsApps\winget.exe"));
        }
        if let Some(path_var) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path_var) {
                candidates.push(dir.join("winget.exe"));
            }
        }
        let executable = candidates.into_iter().find(|p| is_valid_executable_file(p));
        Self { executable }
    }

    fn probe_version(&self) -> Option<String> {
        let exe = self.executable.as_ref()?;
        let out = run_bounded_process(&SafeProcessSpec {
            executable: exe.clone(),
            args: vec!["--version".to_owned()],
            timeout_ms: 4_000,
            max_output_bytes: 1_024,
            cancel_token: Arc::new(AtomicBool::new(false)),
        })
        .ok()?;
        if out.success {
            let trimmed = out.stdout.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
        None
    }
}

impl PackageManagerAdapter for WingetAdapter {
    fn info(&self) -> PackageManagerInfo {
        let available = self.executable.is_some();
        PackageManagerInfo {
            id: "winget".to_owned(),
            name: "Windows Package Manager (winget)".to_owned(),
            executable_path: self.executable.as_ref().map(|p| p.display().to_string()),
            version: if available { self.probe_version() } else { None },
            platform: TargetPlatform::Windows,
            supported_operations: vec!["install".to_owned(), "uninstall".to_owned()],
            available,
            requires_network: true,
            notes: "Requires explicit confirmation; elevation errors return ElevationRequired without auto-UAC."
                .to_owned(),
        }
    }

    fn plan_install_argv(
        &self,
        package_id: &str,
        source_hint: Option<&str>,
    ) -> Result<Vec<String>, ExecutionError> {
        let pkg = validate_package_id(package_id)?;
        let resolved_pkg = resolve_winget_package_id(pkg);
        let mut args = vec![
            "install".to_owned(),
            "--exact".to_owned(),
            "--id".to_owned(),
            resolved_pkg.to_owned(),
            "--disable-interactivity".to_owned(),
            "--accept-package-agreements".to_owned(),
            "--accept-source-agreements".to_owned(),
        ];
        if let Some(src) = source_hint {
            let valid_src = validate_package_id(src)?;
            args.push("--source".to_owned());
            args.push(valid_src.to_owned());
        }
        Ok(args)
    }

    fn plan_uninstall_argv(&self, package_id: &str) -> Result<Vec<String>, ExecutionError> {
        let pkg = validate_package_id(package_id)?;
        let resolved_pkg = resolve_winget_package_id(pkg);
        Ok(vec![
            "uninstall".to_owned(),
            "--exact".to_owned(),
            "--id".to_owned(),
            resolved_pkg.to_owned(),
            "--disable-interactivity".to_owned(),
        ])
    }

    fn install(
        &self,
        package_id: &str,
        source_hint: Option<&str>,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        let exe = self
            .executable
            .as_ref()
            .ok_or_else(|| ExecutionError::PlatformUnsupported {
                operation: "install_package(winget)".to_owned(),
                platform: "Windows (winget not installed)".to_owned(),
            })?;
        let args = self.plan_install_argv(package_id, source_hint)?;
        run_pkg_process("winget install", exe, args, timeout_ms, cancel_token)
    }

    fn uninstall(
        &self,
        package_id: &str,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        let exe = self
            .executable
            .as_ref()
            .ok_or_else(|| ExecutionError::PlatformUnsupported {
                operation: "uninstall_package(winget)".to_owned(),
                platform: "Windows (winget not installed)".to_owned(),
            })?;
        let args = self.plan_uninstall_argv(package_id)?;
        run_pkg_process("winget uninstall", exe, args, timeout_ms, cancel_token)
    }
}

/// Linux APT / DNF / Pacman adapter (non-elevated; returns `ElevationRequired` if root needed).
#[derive(Debug, Clone)]
pub struct LinuxPackageManagerAdapter {
    manager_id: String,
    executable: Option<PathBuf>,
}

impl LinuxPackageManagerAdapter {
    #[must_use]
    pub fn discover_local() -> Vec<Self> {
        let specs = [
            ("apt", "/usr/bin/apt-get"),
            ("dnf", "/usr/bin/dnf"),
            ("pacman", "/usr/bin/pacman"),
        ];
        specs
            .into_iter()
            .map(|(id, path)| {
                let pb = PathBuf::from(path);
                let executable = if is_valid_executable_file(&pb) {
                    Some(pb)
                } else {
                    None
                };
                Self {
                    manager_id: id.to_owned(),
                    executable,
                }
            })
            .collect()
    }
}

impl PackageManagerAdapter for LinuxPackageManagerAdapter {
    fn info(&self) -> PackageManagerInfo {
        PackageManagerInfo {
            id: self.manager_id.clone(),
            name: format!("Linux {}", self.manager_id.to_uppercase()),
            executable_path: self.executable.as_ref().map(|p| p.display().to_string()),
            version: None,
            platform: TargetPlatform::Linux,
            supported_operations: vec!["install".to_owned(), "uninstall".to_owned()],
            available: self.executable.is_some(),
            requires_network: true,
            notes: "Never invokes sudo/pkexec; returns ElevationRequired if root privilege is required."
                .to_owned(),
        }
    }

    fn plan_install_argv(
        &self,
        package_id: &str,
        _source_hint: Option<&str>,
    ) -> Result<Vec<String>, ExecutionError> {
        let pkg = validate_package_id(package_id)?;
        match self.manager_id.as_str() {
            "apt" => Ok(vec![
                "install".to_owned(),
                "-y".to_owned(),
                "--".to_owned(),
                pkg.to_owned(),
            ]),
            "dnf" => Ok(vec![
                "install".to_owned(),
                "-y".to_owned(),
                "--".to_owned(),
                pkg.to_owned(),
            ]),
            "pacman" => Ok(vec![
                "-S".to_owned(),
                "--noconfirm".to_owned(),
                "--".to_owned(),
                pkg.to_owned(),
            ]),
            _ => Err(ExecutionError::PlatformUnsupported {
                operation: "install_package".to_owned(),
                platform: "Linux".to_owned(),
            }),
        }
    }

    fn plan_uninstall_argv(&self, package_id: &str) -> Result<Vec<String>, ExecutionError> {
        let pkg = validate_package_id(package_id)?;
        match self.manager_id.as_str() {
            "apt" => Ok(vec![
                "remove".to_owned(),
                "-y".to_owned(),
                "--".to_owned(),
                pkg.to_owned(),
            ]),
            "dnf" => Ok(vec![
                "remove".to_owned(),
                "-y".to_owned(),
                "--".to_owned(),
                pkg.to_owned(),
            ]),
            "pacman" => Ok(vec![
                "-R".to_owned(),
                "--noconfirm".to_owned(),
                "--".to_owned(),
                pkg.to_owned(),
            ]),
            _ => Err(ExecutionError::PlatformUnsupported {
                operation: "uninstall_package".to_owned(),
                platform: "Linux".to_owned(),
            }),
        }
    }

    fn install(
        &self,
        package_id: &str,
        source_hint: Option<&str>,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        let exe = self
            .executable
            .as_ref()
            .ok_or_else(|| ExecutionError::PlatformUnsupported {
                operation: format!("install_package({})", self.manager_id),
                platform: "Linux".to_owned(),
            })?;
        let args = self.plan_install_argv(package_id, source_hint)?;
        run_pkg_process(
            &format!("{} install", self.manager_id),
            exe,
            args,
            timeout_ms,
            cancel_token,
        )
    }

    fn uninstall(
        &self,
        package_id: &str,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        let exe = self
            .executable
            .as_ref()
            .ok_or_else(|| ExecutionError::PlatformUnsupported {
                operation: format!("uninstall_package({})", self.manager_id),
                platform: "Linux".to_owned(),
            })?;
        let args = self.plan_uninstall_argv(package_id)?;
        run_pkg_process(
            &format!("{} uninstall", self.manager_id),
            exe,
            args,
            timeout_ms,
            cancel_token,
        )
    }
}

/// macOS Homebrew (`brew`) adapter.
#[derive(Debug, Clone)]
pub struct HomebrewAdapter {
    executable: Option<PathBuf>,
}

impl HomebrewAdapter {
    #[must_use]
    pub fn discover_local() -> Self {
        let candidates = [
            PathBuf::from("/opt/homebrew/bin/brew"),
            PathBuf::from("/usr/local/bin/brew"),
        ];
        let executable = candidates.into_iter().find(|p| is_valid_executable_file(p));
        Self { executable }
    }
}

impl PackageManagerAdapter for HomebrewAdapter {
    fn info(&self) -> PackageManagerInfo {
        PackageManagerInfo {
            id: "homebrew".to_owned(),
            name: "Homebrew".to_owned(),
            executable_path: self.executable.as_ref().map(|p| p.display().to_string()),
            version: None,
            platform: TargetPlatform::MacOs,
            supported_operations: vec!["install".to_owned(), "uninstall".to_owned()],
            available: self.executable.is_some(),
            requires_network: true,
            notes: "Uses `--` separator and explicit user confirmation.".to_owned(),
        }
    }

    fn plan_install_argv(
        &self,
        package_id: &str,
        _source_hint: Option<&str>,
    ) -> Result<Vec<String>, ExecutionError> {
        let pkg = validate_package_id(package_id)?;
        Ok(vec!["install".to_owned(), "--".to_owned(), pkg.to_owned()])
    }

    fn plan_uninstall_argv(&self, package_id: &str) -> Result<Vec<String>, ExecutionError> {
        let pkg = validate_package_id(package_id)?;
        Ok(vec![
            "uninstall".to_owned(),
            "--".to_owned(),
            pkg.to_owned(),
        ])
    }

    fn install(
        &self,
        package_id: &str,
        source_hint: Option<&str>,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        let exe = self
            .executable
            .as_ref()
            .ok_or_else(|| ExecutionError::PlatformUnsupported {
                operation: "install_package(homebrew)".to_owned(),
                platform: "macOS".to_owned(),
            })?;
        let args = self.plan_install_argv(package_id, source_hint)?;
        run_pkg_process("brew install", exe, args, timeout_ms, cancel_token)
    }

    fn uninstall(
        &self,
        package_id: &str,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        let exe = self
            .executable
            .as_ref()
            .ok_or_else(|| ExecutionError::PlatformUnsupported {
                operation: "uninstall_package(homebrew)".to_owned(),
                platform: "macOS".to_owned(),
            })?;
        let args = self.plan_uninstall_argv(package_id)?;
        run_pkg_process("brew uninstall", exe, args, timeout_ms, cancel_token)
    }
}

fn run_pkg_process(
    op_label: &str,
    exe: &std::path::Path,
    args: Vec<String>,
    timeout_ms: u64,
    cancel_token: Arc<AtomicBool>,
) -> Result<String, ExecutionError> {
    let output = run_bounded_process(&SafeProcessSpec {
        executable: exe.to_path_buf(),
        args,
        timeout_ms,
        max_output_bytes: MAX_PKG_OUTPUT_BYTES,
        cancel_token,
    })?;

    let combined = format!("{}\n{}", output.stdout, output.stderr);
    if !output.success {
        if looks_like_elevation_error(&combined) {
            return Err(ExecutionError::ElevationRequired {
                operation: op_label.to_owned(),
                reason: sanitize_untrusted_output(combined.trim()),
            });
        }
        return Err(ExecutionError::PlatformOperationFailed {
            operation: op_label.to_owned(),
            detail: format!(
                "exit={:?}: {}",
                output.exit_code,
                sanitize_untrusted_output(combined.trim())
            ),
        });
    }

    Ok(sanitize_untrusted_output(output.stdout.trim()))
}

/// Controlled fake package manager adapter strictly for automated CI tests.
#[derive(Debug)]
pub struct FakePackageManagerAdapter {
    pub platform: TargetPlatform,
    pub simulate_elevation_required: bool,
    pub simulate_timeout: bool,
    recorded_calls: Mutex<Vec<Vec<String>>>,
}

impl FakePackageManagerAdapter {
    #[must_use]
    pub fn new(platform: TargetPlatform) -> Self {
        Self {
            platform,
            simulate_elevation_required: false,
            simulate_timeout: false,
            recorded_calls: Mutex::new(Vec::new()),
        }
    }

    #[must_use]
    pub fn recorded_calls(&self) -> Vec<Vec<String>> {
        self.recorded_calls
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }
}

impl PackageManagerAdapter for FakePackageManagerAdapter {
    fn info(&self) -> PackageManagerInfo {
        PackageManagerInfo {
            id: "fake-pkg".to_owned(),
            name: "Fake CI Package Manager".to_owned(),
            executable_path: Some("/mock/fake-pkg".to_owned()),
            version: Some("1.0.0-test".to_owned()),
            platform: self.platform,
            supported_operations: vec!["install".to_owned(), "uninstall".to_owned()],
            available: true,
            requires_network: true,
            notes: "Controlled test double (never touches real OS packages).".to_owned(),
        }
    }

    fn plan_install_argv(
        &self,
        package_id: &str,
        source_hint: Option<&str>,
    ) -> Result<Vec<String>, ExecutionError> {
        let pkg = validate_package_id(package_id)?;
        let mut argv = vec!["install".to_owned(), "--".to_owned(), pkg.to_owned()];
        if let Some(src) = source_hint {
            argv.push("--source".to_owned());
            argv.push(validate_package_id(src)?.to_owned());
        }
        Ok(argv)
    }

    fn plan_uninstall_argv(&self, package_id: &str) -> Result<Vec<String>, ExecutionError> {
        let pkg = validate_package_id(package_id)?;
        Ok(vec![
            "uninstall".to_owned(),
            "--".to_owned(),
            pkg.to_owned(),
        ])
    }

    fn install(
        &self,
        package_id: &str,
        source_hint: Option<&str>,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        if cancel_token.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(ExecutionError::Cancelled);
        }
        if self.simulate_timeout {
            return Err(ExecutionError::Timeout {
                operation: "fake-pkg install".to_owned(),
                timeout_ms,
            });
        }
        let argv = self.plan_install_argv(package_id, source_hint)?;
        if let Ok(mut g) = self.recorded_calls.lock() {
            g.push(argv);
        }
        if self.simulate_elevation_required {
            return Err(ExecutionError::ElevationRequired {
                operation: "fake-pkg install".to_owned(),
                reason: "simulated administrator/root privilege required".to_owned(),
            });
        }
        Ok(sanitize_untrusted_output(&format!(
            "\x1b[32mSuccessfully installed {package_id}\x1b[0m"
        )))
    }

    fn uninstall(
        &self,
        package_id: &str,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        if cancel_token.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(ExecutionError::Cancelled);
        }
        if self.simulate_timeout {
            return Err(ExecutionError::Timeout {
                operation: "fake-pkg uninstall".to_owned(),
                timeout_ms,
            });
        }
        let argv = self.plan_uninstall_argv(package_id)?;
        if let Ok(mut g) = self.recorded_calls.lock() {
            g.push(argv);
        }
        if self.simulate_elevation_required {
            return Err(ExecutionError::ElevationRequired {
                operation: "fake-pkg uninstall".to_owned(),
                reason: "simulated administrator/root privilege required".to_owned(),
            });
        }
        Ok(format!("Successfully uninstalled {package_id}"))
    }
}
