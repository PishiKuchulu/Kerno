# Local verification script for Windows PowerShell 5.1+
$ErrorActionPreference = "Stop"

Write-Host "==> Checking Cargo workspace metadata..."
cargo metadata --no-deps --format-version 1 | Out-Null
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "==> Checking Rust formatting..."
cargo fmt --all -- --check
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "==> Running Clippy..."
cargo clippy --workspace --all-targets -- -D warnings
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "==> Building workspace..."
cargo build --workspace
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "==> Running workspace tests..."
cargo test --workspace
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

if (Test-Path "apps/command-desktop/node_modules") {
    Write-Host "==> Running Desktop Frontend TypeScript check..."
    Push-Location "apps/command-desktop"
    npm.cmd run typecheck
    $tsExit = $LASTEXITCODE
    Pop-Location
    if ($tsExit -ne 0) { exit $tsExit }
}

Write-Host "All verification gates passed."
