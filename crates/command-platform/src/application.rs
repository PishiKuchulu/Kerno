//! Safe application discovery and native launching without shell invocation.
//!
//! Security invariants:
//! - Resolves canonical application identifiers strictly from vetted OS directories.
//! - Never invokes a shell (`cmd /c`, `sh -c`, `powershell -Command`).
//! - Never silently downloads or installs missing applications.
//! - Uses `env_clear()` + minimal safe environment and separated `args`.

use command_core::{ExecutionError, TargetPlatform};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::process_runner::{apply_minimal_safe_env, is_valid_executable_file};

/// Candidate executable locations for a known application on the specified OS.
#[must_use]
pub fn candidate_application_paths(app_id: &str, platform: TargetPlatform) -> Vec<PathBuf> {
    let id = app_id.to_ascii_lowercase();
    let mut paths = Vec::new();

    match platform {
        TargetPlatform::Windows => {
            let pf =
                std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".to_owned());
            let pf86 = std::env::var("ProgramFiles(x86)")
                .unwrap_or_else(|_| r"C:\Program Files (x86)".to_owned());
            let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
            let sysroot = std::env::var("SYSTEMROOT").unwrap_or_else(|_| r"C:\Windows".to_owned());

            match id.as_str() {
                "firefox" => {
                    paths.push(PathBuf::from(&pf).join(r"Mozilla Firefox\firefox.exe"));
                    paths.push(PathBuf::from(&pf86).join(r"Mozilla Firefox\firefox.exe"));
                }
                "chrome" => {
                    paths.push(PathBuf::from(&pf).join(r"Google\Chrome\Application\chrome.exe"));
                    paths.push(PathBuf::from(&pf86).join(r"Google\Chrome\Application\chrome.exe"));
                }
                "edge" => {
                    paths.push(PathBuf::from(&pf86).join(r"Microsoft\Edge\Application\msedge.exe"));
                    paths.push(PathBuf::from(&pf).join(r"Microsoft\Edge\Application\msedge.exe"));
                }
                "vscode" => {
                    if !local.is_empty() {
                        paths.push(
                            PathBuf::from(&local).join(r"Programs\Microsoft VS Code\Code.exe"),
                        );
                    }
                    paths.push(PathBuf::from(&pf).join(r"Microsoft VS Code\Code.exe"));
                }
                "vlc" => {
                    paths.push(PathBuf::from(&pf).join(r"VideoLAN\VLC\vlc.exe"));
                    paths.push(PathBuf::from(&pf86).join(r"VideoLAN\VLC\vlc.exe"));
                }
                "notepad" => {
                    paths.push(PathBuf::from(&sysroot).join(r"System32\notepad.exe"));
                }
                "calculator" => {
                    paths.push(PathBuf::from(&sysroot).join(r"System32\calc.exe"));
                }
                _ => {}
            }
        }
        TargetPlatform::Linux => {
            let bin_name = match id.as_str() {
                "firefox" => Some("firefox"),
                "chrome" => Some("google-chrome"),
                "vscode" => Some("code"),
                "vlc" => Some("vlc"),
                "calculator" => Some("gnome-calculator"),
                "terminal" => Some("x-terminal-emulator"),
                _ => None,
            };
            if let Some(name) = bin_name {
                paths.push(PathBuf::from("/usr/bin").join(name));
                paths.push(PathBuf::from("/usr/local/bin").join(name));
                paths.push(PathBuf::from("/snap/bin").join(name));
            }
        }
        TargetPlatform::MacOs => {
            let mac_bin = match id.as_str() {
                "firefox" => Some("/Applications/Firefox.app/Contents/MacOS/firefox"),
                "chrome" => Some("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"),
                "vscode" => {
                    Some("/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code")
                }
                "vlc" => Some("/Applications/VLC.app/Contents/MacOS/VLC"),
                "calculator" => {
                    Some("/System/Applications/Calculator.app/Contents/MacOS/Calculator")
                }
                _ => None,
            };
            if let Some(p) = mac_bin {
                paths.push(PathBuf::from(p));
            }
        }
        TargetPlatform::Other => {}
    }

    paths
}

/// Discovers an installed application's vetted executable path on `platform`.
#[must_use]
pub fn discover_application_executable(app_id: &str, platform: TargetPlatform) -> Option<PathBuf> {
    candidate_application_paths(app_id, platform)
        .into_iter()
        .find(|p| is_valid_executable_file(p))
}

/// Launches an allowlisted, locally discovered application with strictly separated `args`.
pub fn launch_discovered_application(
    app_id: &str,
    args: &[String],
    platform: TargetPlatform,
) -> Result<u32, ExecutionError> {
    let exe = discover_application_executable(app_id, platform).ok_or_else(|| {
        ExecutionError::PlatformOperationFailed {
            operation: format!("launch_application({app_id})"),
            detail: format!(
                "application `{app_id}` was not found in vetted {platform:?} installation directories"
            ),
        }
    })?;

    let mut cmd = Command::new(&exe);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .env_clear();
    apply_minimal_safe_env(&mut cmd);

    let child = cmd
        .spawn()
        .map_err(|e| ExecutionError::PlatformOperationFailed {
            operation: format!("launch_application({app_id})"),
            detail: e.to_string(),
        })?;

    Ok(child.id())
}
