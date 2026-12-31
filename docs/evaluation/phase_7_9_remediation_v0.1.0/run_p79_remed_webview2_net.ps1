# Phase 7.9 Remediation — Workstream P79-010: WebView2 Network Attribution Investigation
# Investigation-only! Does NOT alter firewall, NIC, proxy, registry, or OS settings.
# Tests 2 fresh clean profiles (Profile1 Run1 + Run2 relaunch; Profile2 Run1) and attributes
# EVERY non-loopback TCP connection to its exact PID, process name, and command line.

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

$repoRoot = (Resolve-Path "$PSScriptRoot\..\..\..").Path
$rawDir = Join-Path $PSScriptRoot 'RAW_LOGS'
New-Item -ItemType Directory -Force -Path $rawDir | Out-Null

$stageRoot = Join-Path $env:TEMP 'KernoP79RemWebView2'
$portDir = Join-Path $stageRoot 'desktop'
if (Test-Path $stageRoot) { Remove-Item -Recurse -Force $stageRoot }
New-Item -ItemType Directory -Force -Path $portDir | Out-Null
Copy-Item -Force (Join-Path $repoRoot 'release\windows\kerno-desktop.exe') (Join-Path $portDir 'kerno-desktop.exe')
Copy-Item -Force (Join-Path $repoRoot 'release\windows\WebView2Loader.dll') (Join-Path $portDir 'WebView2Loader.dll')

function Run-Session {
    param([string]$Label, [string]$ProfileDir, [int]$DurationSec = 18)
    New-Item -ItemType Directory -Force -Path "$ProfileDir\AppData\Roaming", "$ProfileDir\AppData\Local", "$ProfileDir\Temp", "$ProfileDir\WebView2Data" | Out-Null

    $dnsBefore = @(Get-DnsClientCache -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Entry | Sort-Object -Unique)

    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = Join-Path $portDir 'kerno-desktop.exe'
    $psi.WorkingDirectory = $portDir
    $psi.UseShellExecute = $false
    $psi.EnvironmentVariables['USERPROFILE'] = $ProfileDir
    $psi.EnvironmentVariables['HOME'] = $ProfileDir
    $psi.EnvironmentVariables['APPDATA'] = "$ProfileDir\AppData\Roaming"
    $psi.EnvironmentVariables['LOCALAPPDATA'] = "$ProfileDir\AppData\Local"
    $psi.EnvironmentVariables['TEMP'] = "$ProfileDir\Temp"
    $psi.EnvironmentVariables['TMP'] = "$ProfileDir\Temp"
    $psi.EnvironmentVariables['WEBVIEW2_USER_DATA_FOLDER'] = "$ProfileDir\WebView2Data"

    $proc = [System.Diagnostics.Process]::Start($psi)
    $startTime = Get-Date
    $seen = New-Object 'System.Collections.Generic.Dictionary[string,object]'
    $childProcs = New-Object 'System.Collections.Generic.Dictionary[int,object]'
    $uiReadyMs = $null
    $root = [System.Windows.Automation.AutomationElement]::RootElement

    $endTime = $startTime.AddSeconds($DurationSec)
    while ((Get-Date) -lt $endTime) {
        if ($proc.HasExited) { break }
        $elapsedMs = [int]((Get-Date) - $startTime).TotalMilliseconds

        $allProcs = Get-CimInstance Win32_Process -ErrorAction SilentlyContinue
        $tree = New-Object System.Collections.Generic.HashSet[int]
        $tree.Add($proc.Id) | Out-Null
        $changed = $true
        while ($changed) {
            $changed = $false
            foreach ($p in $allProcs) {
                $pidInt = [int]$p.ProcessId
                if ($tree.Contains([int]$p.ParentProcessId) -and $tree.Add($pidInt)) {
                    $changed = $true
                    if (-not $childProcs.ContainsKey($pidInt)) {
                        $childProcs[$pidInt] = [PSCustomObject]@{
                            pid = $pidInt
                            parent_pid = [int]$p.ParentProcessId
                            name = $p.Name
                            first_seen_ms = $elapsedMs
                            cmdline_prefix = if ($p.CommandLine) { $p.CommandLine.Substring(0, [Math]::Min(240, $p.CommandLine.Length)) } else { '' }
                        }
                    }
                }
            }
        }

        if ($null -eq $uiReadyMs) {
            try {
                $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ProcessIdProperty, $proc.Id)
                $win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
                if ($win) {
                    $desc = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
                    foreach ($el in $desc) {
                        if ($el.Current.Name -and $el.Current.Name -match 'Kerno Core Ready') {
                            $uiReadyMs = $elapsedMs
                            break
                        }
                    }
                }
            } catch {}
        }

        $conns = Get-NetTCPConnection -ErrorAction SilentlyContinue | Where-Object { $tree.Contains([int]$_.OwningProcess) }
        foreach ($c in $conns) {
            if ($c.RemoteAddress -notin @('0.0.0.0', '127.0.0.1', '::', '::1', '')) {
                $opid = [int]$c.OwningProcess
                $key = "$opid|$($c.RemoteAddress)|$($c.RemotePort)"
                if (-not $seen.ContainsKey($key)) {
                    $pinfo = $allProcs | Where-Object { [int]$_.ProcessId -eq $opid } | Select-Object -First 1
                    $phase = if ($null -eq $uiReadyMs) { 'first_run_init' } else { 'post_ui_ready' }
                    $seen[$key] = [PSCustomObject]@{
                        pid = $opid
                        process_name = if ($pinfo) { $pinfo.Name } else { 'unknown' }
                        is_kerno_root_pid = ($opid -eq $proc.Id)
                        remote_address = $c.RemoteAddress
                        remote_port = [int]$c.RemotePort
                        state = [string]$c.State
                        observed_at_ms = $elapsedMs
                        phase = $phase
                        cmdline_prefix = if ($pinfo -and $pinfo.CommandLine) { $pinfo.CommandLine.Substring(0, [Math]::Min(260, $pinfo.CommandLine.Length)) } else { '' }
                    }
                }
            }
        }
        Start-Sleep -Milliseconds 400
    }

    $proc.CloseMainWindow() | Out-Null
    $closed = $proc.WaitForExit(10000)
    if (-not $proc.HasExited) { $proc.Kill() }

    $dnsAfter = @(Get-DnsClientCache -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Entry | Sort-Object -Unique)
    $newDns = @($dnsAfter | Where-Object { $dnsBefore -notcontains $_ })

    return [PSCustomObject]@{
        session = $Label
        root_pid = $proc.Id
        ui_ready_ms = $uiReadyMs
        clean_close = $closed
        duration_sec = $DurationSec
        remote_connections = @($seen.Values)
        kerno_root_remote_connections = @($seen.Values | Where-Object { $_.is_kerno_root_pid }).Count
        webview2_child_remote_connections = @($seen.Values | Where-Object { $_.process_name -eq 'msedgewebview2.exe' }).Count
        new_dns_entries = $newDns
        child_processes = @($childProcs.Values)
    }
}

$p1 = Join-Path $stageRoot 'Profile1'
$p2 = Join-Path $stageRoot 'Profile2'

$sessions = @(
    (Run-Session -Label 'Profile1_FirstRun' -ProfileDir $p1 -DurationSec 18),
    (Run-Session -Label 'Profile1_SecondRun_Relaunch' -ProfileDir $p1 -DurationSec 14),
    (Run-Session -Label 'Profile2_FirstRun' -ProfileDir $p2 -DurationSec 18)
)

$report = [PSCustomObject]@{
    timestamp = (Get-Date).ToUniversalTime().ToString('o')
    sessions = $sessions
}

$json = $report | ConvertTo-Json -Depth 8
Set-Content -Path (Join-Path $rawDir 'p79_remed_webview2_net.json') -Value $json -Encoding UTF8
Write-Output $json

Remove-Item -Recurse -Force $stageRoot -ErrorAction SilentlyContinue
Write-Output "STAGE_CLEANED=$(-not (Test-Path $stageRoot))"
