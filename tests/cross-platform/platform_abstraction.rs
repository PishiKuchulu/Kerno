//! Cross-platform abstraction tests verifying OS isolation and uniform behavior
//! across Windows, Linux, and macOS target contracts.

use command_core::ports::PlatformCapabilities;
use command_core::{ExecutionError, SystemInfoAspect, TargetPlatform};
use command_platform::{DryRunPlatform, current_platform, native_platform};

#[test]
fn native_adapter_matches_host_target_and_defers_mutating_ops_in_stage1()
-> Result<(), Box<dyn std::error::Error>> {
    let platform = native_platform();
    assert_eq!(platform.target_platform(), current_platform());

    let os_info = platform.query_system_info(SystemInfoAspect::OsVersion)?;
    assert!(os_info.contains(std::env::consts::ARCH));

    // Mutating operations are cleanly gated until Stage 3 across all platforms.
    let err = platform.delete_path_permanently("./nonexistent_stage1_check", false);
    assert!(matches!(
        err,
        Err(ExecutionError::PlatformUnsupported { .. })
    ));
    Ok(())
}

#[test]
fn dry_run_adapter_simulates_all_three_first_class_platforms()
-> Result<(), Box<dyn std::error::Error>> {
    for target in [
        TargetPlatform::Windows,
        TargetPlatform::Linux,
        TargetPlatform::MacOs,
    ] {
        let adapter = DryRunPlatform::new(target);
        assert_eq!(adapter.target_platform(), target);
        let listing = adapter.list_directory("./docs", false)?;
        assert_eq!(listing.len(), 1);
        adapter.open_url("https://example.invalid")?;
        assert_eq!(adapter.recorded_operations().len(), 2);
    }
    Ok(())
}
