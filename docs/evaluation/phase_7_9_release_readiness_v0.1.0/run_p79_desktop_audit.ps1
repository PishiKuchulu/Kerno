# Phase 7.9 Workstreams D (Desktop First-Run & WebView2), E (Offline Telemetry), F (Clean Profile & Relaunch)
# Stages ONLY kerno-desktop.exe + WebView2Loader.dll in %TEMP%\KernoPhase79Portable\desktop\
# Runs under isolated Profile A (redirected USERPROFILE/APPDATA/LOCALAPPDATA/WEBVIEW2_USER_DATA_FOLDER)
# with blackhole proxy env vars and zero source-tree access.

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

$repoRoot = (Resolve-Path "$PSScriptRoot\..\..\..").Path
$rawDir = Join-Path $PSScriptRoot 'RAW_LOGS'
New-Item -ItemType Directory -Force -Path $rawDir | Out-Null

$portDir = Join-Path $env:TEMP 'KernoPhase79Portable\desktop'
$profA = Join-Path $env:TEMP 'KernoPhase79ProfileADesktop'
if (Test-Path $portDir) { Remove-Item -Recurse -Force $portDir }
if (Test-Path $profA) { Remove-Item -Recurse -Force $profA }
New-Item -ItemType Directory -Force -Path $portDir, "$profA\AppData\Roaming", "$profA\AppData\Local", "$profA\Temp", "$profA\WebView2Data" | Out-Null

Copy-Item -Force (Join-Path $repoRoot 'release\windows\kerno-desktop.exe') (Join-Path $portDir 'kerno-desktop.exe')
Copy-Item -Force (Join-Path $repoRoot 'release\windows\WebView2Loader.dll') (Join-Path $portDir 'WebView2Loader.dll')

$devDb = Join-Path $env:APPDATA 'local.kerno.desktop\kerno_desktop.sqlite'
$devBefore = if (Test-Path $devDb) { "$((Get-Item $devDb).Length):$((Get-Item $devDb).LastWriteTimeUtc.Ticks)" } else { 'ABSENT' }

# Snapshot DNS cache before launch
$dnsBefore = @(Get-DnsClientCache -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Entry | Sort-Object -Unique)

$psi = New-Object System.Diagnostics.ProcessStartInfo
$psi.FileName = Join-Path $portDir 'kerno-desktop.exe'
$psi.WorkingDirectory = $portDir
$psi.UseShellExecute = $false
$psi.EnvironmentVariables['USERPROFILE'] = $profA
$psi.EnvironmentVariables['HOME'] = $profA
$psi.EnvironmentVariables['APPDATA'] = "$profA\AppData\Roaming"
$psi.EnvironmentVariables['LOCALAPPDATA'] = "$profA\AppData\Local"
$psi.EnvironmentVariables['TEMP'] = "$profA\Temp"
$psi.EnvironmentVariables['TMP'] = "$profA\Temp"
$psi.EnvironmentVariables['WEBVIEW2_USER_DATA_FOLDER'] = "$profA\WebView2Data"
$psi.EnvironmentVariables['HTTP_PROXY'] = 'http://127.0.0.1:9'
$psi.EnvironmentVariables['HTTPS_PROXY'] = 'http://127.0.0.1:9'
$psi.EnvironmentVariables['ALL_PROXY'] = 'http://127.0.0.1:9'

$proc = [System.Diagnostics.Process]::Start($psi)
$root = [System.Windows.Automation.AutomationElement]::RootElement
$win = $null
for ($i = 0; $i -lt 40; $i++) {
    Start-Sleep -Milliseconds 500
    if ($proc.HasExited) { break }
    $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ProcessIdProperty, $proc.Id)
    $win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
    if ($win) { break }
}

$result = [ordered]@{
    launched = (-not $proc.HasExited)
    pid = $proc.Id
    window_found = ($null -ne $win)
    window_title = if ($win) { $win.Current.Name } else { $null }
    webview2_rendered = $false
    core_ready_visible = $false
    optional_ai_not_installed_visible = $false
    persian_switch_ok = $false
    english_restore_ok = $false
    clean_close_ok = $false
    relaunch_ok = $false
    relaunch_clean_close_ok = $false
    remote_tcp_connections = @()
    child_process_names = @()
    unexpected_shell_children = @()
    new_dns_entries = @()
    profile_db_exists = $false
    profile_db_integrity = $null
    dev_profile_untouched = $false
}

$remoteHits = New-Object System.Collections.Generic.HashSet[string]
$childNames = New-Object System.Collections.Generic.HashSet[string]

function Sample-Telemetry {
    param([int]$RootPid)
    $allProcs = Get-CimInstance Win32_Process -ErrorAction SilentlyContinue
    $tree = New-Object System.Collections.Generic.HashSet[int]
    $tree.Add($RootPid) | Out-Null
    $changed = $true
    while ($changed) {
        $changed = $false
        foreach ($p in $allProcs) {
            if ($tree.Contains([int]$p.ParentProcessId) -and $tree.Add([int]$p.ProcessId)) {
                $changed = $true
                $childNames.Add($p.Name) | Out-Null
            }
        }
    }
    $conns = Get-NetTCPConnection -ErrorAction SilentlyContinue | Where-Object { $tree.Contains([int]$_.OwningProcess) }
    foreach ($c in $conns) {
        if ($c.RemoteAddress -notin @('0.0.0.0', '127.0.0.1', '::', '::1', '')) {
            $remoteHits.Add("$($c.OwningProcess):$($c.RemoteAddress):$($c.RemotePort):$($c.State)") | Out-Null
        }
    }
}

if ($win) {
    # Wait for React UI inside WebView2 to populate
    for ($i = 0; $i -lt 30; $i++) {
        Start-Sleep -Milliseconds 500
        Sample-Telemetry -RootPid $proc.Id
        $all = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
        $names = @($all | ForEach-Object { $_.Current.Name } | Where-Object { $_ })
        $joined = $names -join "`n"
        if ($joined -match 'Kerno Core Ready') {
            $result.webview2_rendered = $true
            $result.core_ready_visible = $true
        }
        if ($joined -match 'Optional AI: Not Installed') {
            $result.optional_ai_not_installed_visible = $true
        }
        if ($result.core_ready_visible -and $result.optional_ai_not_installed_visible) { break }
    }

    # Switch to Persian RTL and back to English LTR (button uses aria-label="Interface Language" / "زبان رابط کاربری")
    $all = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    $faBtn = $all | Where-Object { ($_.Current.Name -in @('Interface Language', 'زبان رابط کاربری', 'فارسی', 'Language', 'زبان')) -and $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Button' } | Select-Object -First 1
    if ($faBtn) {
        try {
            $faBtn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
            Start-Sleep -Seconds 2
            Sample-Telemetry -RootPid $proc.Id
            $all2 = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
            $joined2 = (@($all2 | ForEach-Object { $_.Current.Name } | Where-Object { $_ })) -join "`n"
            if ($joined2 -match 'خانه' -or $joined2 -match 'دستیار' -or $joined2 -match 'کرنو' -or $joined2 -match 'آماده') {
                $result.persian_switch_ok = $true
            }
            $enBtn = $all2 | Where-Object { ($_.Current.Name -in @('Interface Language', 'زبان رابط کاربری', 'English', 'Language', 'زبان')) -and $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Button' } | Select-Object -First 1
            if ($enBtn) {
                $enBtn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
                Start-Sleep -Seconds 2
                Sample-Telemetry -RootPid $proc.Id
                $all3 = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
                $joined3 = (@($all3 | ForEach-Object { $_.Current.Name } | Where-Object { $_ })) -join "`n"
                if ($joined3 -match 'Kerno Core Ready') { $result.english_restore_ok = $true }
            }
        } catch {}
    }

    # Sustained idle offline window (~20s) to catch delayed background connections
    for ($s = 0; $s -lt 10; $s++) {
        Start-Sleep -Seconds 2
        Sample-Telemetry -RootPid $proc.Id
    }

    # Graceful close
    $proc.CloseMainWindow() | Out-Null
    $result.clean_close_ok = $proc.WaitForExit(10000)
    if (-not $proc.HasExited) { $proc.Kill() }
}

# Check Profile A SQLite DB
$profDb = Join-Path $profA 'AppData\Roaming\local.kerno.desktop\kerno_desktop.sqlite'
$result.profile_db_exists = (Test-Path $profDb)
if ($result.profile_db_exists) {
    $integ = python -c "import sqlite3, sys; c=sqlite3.connect(sys.argv[1]); print(c.execute('PRAGMA integrity_check;').fetchall()[0][0]); c.close()" $profDb
    $result.profile_db_integrity = $integ.Trim()
}

# Relaunch under Profile A to confirm persistence reload
$proc2 = [System.Diagnostics.Process]::Start($psi)
for ($i = 0; $i -lt 30; $i++) {
    Start-Sleep -Milliseconds 500
    if ($proc2.HasExited) { break }
    $cond2 = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ProcessIdProperty, $proc2.Id)
    $win2 = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond2)
    if ($win2) {
        $allR = $win2.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
        $joinedR = (@($allR | ForEach-Object { $_.Current.Name } | Where-Object { $_ })) -join "`n"
        if ($joinedR -match 'Kerno Core Ready') {
            $result.relaunch_ok = $true
            break
        }
    }
}
$proc2.CloseMainWindow() | Out-Null
$result.relaunch_clean_close_ok = $proc2.WaitForExit(10000)
if (-not $proc2.HasExited) { $proc2.Kill() }

$dnsAfter = @(Get-DnsClientCache -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Entry | Sort-Object -Unique)
$newDns = @($dnsAfter | Where-Object { $dnsBefore -notcontains $_ })

$result.remote_tcp_connections = @($remoteHits | Sort-Object)
$result.child_process_names = @($childNames | Sort-Object)
$result.unexpected_shell_children = @($childNames | Where-Object { $_ -match '^(cmd|powershell|pwsh|bash|sh|wscript|cscript)\.exe$' })
$result.new_dns_entries = $newDns

$devAfter = if (Test-Path $devDb) { "$((Get-Item $devDb).Length):$((Get-Item $devDb).LastWriteTimeUtc.Ticks)" } else { 'ABSENT' }
$result.dev_profile_untouched = ($devBefore -eq $devAfter)

$json = $result | ConvertTo-Json -Depth 6
Set-Content -Path (Join-Path $rawDir 'p79_desktop_audit.json') -Value $json -Encoding UTF8
Write-Output $json

# Clean up desktop temp profile
Remove-Item -Recurse -Force $portDir, $profA -ErrorAction SilentlyContinue
