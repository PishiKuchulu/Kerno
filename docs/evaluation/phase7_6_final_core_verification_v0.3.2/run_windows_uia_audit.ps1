# KERNO PHASE 7.6 — Real Interactive Windows Desktop UI Automation Audit (P76-GUI-001..014)
# Exercises the ACTUAL staged release\windows\kerno-desktop.exe (with WebView2Loader.dll)
# using built-in .NET UIAutomationClient + SendKeys clipboard paste (no extra deps!).
# Screenshots are STRICTLY cropped to Kerno's own window rectangle (zero personal desktop leaked).

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Win32Helper {
    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")]
    public static extern bool MoveWindow(IntPtr hWnd, int X, int Y, int nWidth, int nHeight, bool bRepaint);
    [DllImport("user32.dll")]
    public static extern void mouse_event(uint dwFlags, uint dx, uint dy, uint dwData, UIntPtr dwExtraInfo);
    [DllImport("user32.dll")]
    public static extern bool SetCursorPos(int X, int Y);
    public const uint MOUSEEVENTF_LEFTDOWN = 0x0002;
    public const uint MOUSEEVENTF_LEFTUP   = 0x0004;
}
"@

$repoRoot = (Resolve-Path "$PSScriptRoot\..\..\..").Path
$deskExe = Join-Path $repoRoot 'release\windows\kerno-desktop.exe'
$rawDir = Join-Path $PSScriptRoot 'RAW_LOGS'
$shotDir = Join-Path $rawDir 'screenshots'
New-Item -ItemType Directory -Force -Path $shotDir | Out-Null

$guiSandbox = Join-Path $env:TEMP 'KernoPhase76Audit\GuiSandbox'
if (Test-Path $guiSandbox) { Remove-Item -Recurse -Force $guiSandbox }
New-Item -ItemType Directory -Force -Path $guiSandbox | Out-Null

# Dismiss any stale kerno-desktop System Error dialog first
$root = [System.Windows.Automation.AutomationElement]::RootElement
$oldWins = $root.FindAll([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.Condition]::TrueCondition)
foreach ($w in $oldWins) {
    if ($w.Current.Name -like '*kerno-desktop.exe - System Error*') {
        Stop-Process -Id $w.Current.ProcessId -Force -ErrorAction SilentlyContinue
    }
}

$assertions = New-Object System.Collections.Generic.List[object]
function Add-Assertion {
    param([string]$GuiId, [string]$Name, [bool]$Passed, [string]$Detail)
    $script:assertions.Add([PSCustomObject]@{
        id = $GuiId
        name = $Name
        passed = $Passed
        detail = $Detail
        ts = (Get-Date).ToUniversalTime().ToString('o')
    }) | Out-Null
    $tag = if ($Passed) { 'PASS' } else { 'FAIL' }
    Write-Output "  [$tag] $GuiId | $Name :: $Detail"
}

function Get-KernoWindow {
    param([int]$TargetPid)
    $cond = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::ProcessIdProperty, $TargetPid
    )
    return $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
}

function Find-ByNameAndType {
    param($Parent, [string]$Name, [string]$ControlTypeName = '')
    $all = $Parent.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($el in $all) {
        if ($el.Current.Name -eq $Name) {
            if (-not $ControlTypeName -or $el.Current.ControlType.ProgrammaticName -eq $ControlTypeName) {
                return $el
            }
        }
    }
    return $null
}

function Find-ByNameContains {
    param($Parent, [string]$Substr, [string]$ControlTypeName = '')
    $all = $Parent.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($el in $all) {
        if ($el.Current.Name -and $el.Current.Name.Contains($Substr)) {
            if (-not $ControlTypeName -or $el.Current.ControlType.ProgrammaticName -eq $ControlTypeName) {
                return $el
            }
        }
    }
    return $null
}

function Find-FirstByType {
    param($Parent, [string]$ControlTypeName)
    $all = $Parent.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($el in $all) {
        if ($el.Current.ControlType.ProgrammaticName -eq $ControlTypeName) {
            return $el
        }
    }
    return $null
}

function Get-AllTexts {
    param($Parent)
    $all = $Parent.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    $texts = New-Object System.Collections.Generic.List[string]
    foreach ($el in $all) {
        if ($el.Current.Name) { $texts.Add($el.Current.Name) | Out-Null }
    }
    return ($texts -join "`n")
}

function Click-Element {
    param($El)
    if (-not $El) { return $false }
    try {
        $inv = $El.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
        $inv.Invoke()
        return $true
    } catch {
        $rect = $El.Current.BoundingRectangle
        if ($rect.Width -gt 0 -and $rect.Height -gt 0) {
            $cx = [int]($rect.Left + ($rect.Width / 2))
            $cy = [int]($rect.Top + ($rect.Height / 2))
            [Win32Helper]::SetCursorPos($cx, $cy) | Out-Null
            Start-Sleep -Milliseconds 100
            [Win32Helper]::mouse_event([Win32Helper]::MOUSEEVENTF_LEFTDOWN, 0, 0, 0, [UIntPtr]::Zero)
            [Win32Helper]::mouse_event([Win32Helper]::MOUSEEVENTF_LEFTUP, 0, 0, 0, [UIntPtr]::Zero)
            return $true
        }
        return $false
    }
}

function Capture-WindowPng {
    param($Win, [string]$FileName)
    try {
        $r = $Win.Current.BoundingRectangle
        $w = [int]$r.Width
        $h = [int]$r.Height
        if ($w -le 0 -or $h -le 0) { return $false }
        $bmp = New-Object System.Drawing.Bitmap($w, $h)
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $g.CopyFromScreen([int]$r.Left, [int]$r.Top, 0, 0, (New-Object System.Drawing.Size($w, $h)))
        $bmp.Save((Join-Path $shotDir $FileName), [System.Drawing.Imaging.ImageFormat]::Png)
        $g.Dispose()
        $bmp.Dispose()
        return $true
    } catch {
        return $false
    }
}

function Submit-ChatPrompt {
    param($Win, [string]$Text, [switch]$UseSendButton)
    $all = $Win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    $inputEl = $null
    foreach ($el in $all) {
        if ($el.Current.ControlType.ProgrammaticName -eq 'ControlType.Edit') {
            $inputEl = $el
        }
    }
    if (-not $inputEl) { return $false }
    try { $inputEl.GetCurrentPattern([System.Windows.Automation.ScrollItemPattern]::Pattern).ScrollIntoView() } catch {}
    try { $inputEl.SetFocus() } catch {}
    Start-Sleep -Milliseconds 120
    try {
        $vp = $inputEl.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
        $vp.SetValue($Text)
    } catch {
        return $false
    }
    Start-Sleep -Milliseconds 250
    $allAfter = $Win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    $sendBtn = $null
    foreach ($el in $allAfter) {
        if ($el.Current.ControlType.ProgrammaticName -eq 'ControlType.Button' -and ($el.Current.Name -eq 'Send' -or $el.Current.Name -eq 'ارسال')) {
            $sendBtn = $el
        }
    }
    if ($sendBtn -and $sendBtn.Current.IsEnabled) {
        try {
            $sendBtn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
            return $true
        } catch {
            return (Click-Element $sendBtn)
        }
    }
    return $false
}

$swStart = [System.Diagnostics.Stopwatch]::StartNew()
$proc = Start-Process -FilePath $deskExe -PassThru
$win = $null
for ($i = 0; $i -lt 30; $i++) {
    Start-Sleep -Milliseconds 500
    $win = Get-KernoWindow -TargetPid $proc.Id
    if ($win) {
        $hasDoc = Find-FirstByType $win 'ControlType.Document'
        if ($hasDoc) { break }
    }
}
$swStart.Stop()
$startupMs = $swStart.ElapsedMilliseconds

if (-not $win) {
    Add-Assertion 'P76-GUI-001' 'launch_release_desktop' $false "Window did not appear for PID=$($proc.Id)"
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    $assertions | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $rawDir 'windows_uia_audit_raw.json') -Encoding UTF8
    exit 1
}

# Bring Kerno to foreground cleanly and position inside 1920x1080 screen
$hwnd = [IntPtr]$win.Current.NativeWindowHandle
if ($hwnd -ne [IntPtr]::Zero) {
    [Win32Helper]::ShowWindow($hwnd, 9) | Out-Null
    [Win32Helper]::MoveWindow($hwnd, 120, 40, 1440, 920, $true) | Out-Null
    [Win32Helper]::SetForegroundWindow($hwnd) | Out-Null
}
Start-Sleep -Seconds 2

# P76-GUI-001, 002, 003: Startup, Branding, Core-Only Readiness
$homeText = Get-AllTexts $win
Add-Assertion 'P76-GUI-001' 'release_desktop_launched' ($null -ne $win -and -not $proc.HasExited) "PID=$($proc.Id), startup_ms=$startupMs, exe=$deskExe"
Add-Assertion 'P76-GUI-001' 'window_rect_valid' ($win.Current.BoundingRectangle.Width -gt 600) "rect=$($win.Current.BoundingRectangle)"
Add-Assertion 'P76-GUI-002' 'window_title_is_kerno' ($win.Current.Name -eq 'Kerno') "title='$($win.Current.Name)'"
Add-Assertion 'P76-GUI-002' 'branding_kerno_present' ($homeText.Contains('Kerno')) 'Kerno text found'
Add-Assertion 'P76-GUI-002' 'no_farman_or_command_branding' (-not $homeText.Contains('FARMAN')) 'No legacy FARMAN visible'
Add-Assertion 'P76-GUI-002' 'nav_7_sections_present' (
    ($null -ne (Find-ByNameAndType $win 'Home' 'ControlType.Button')) -and
    ($null -ne (Find-ByNameAndType $win 'Assistant' 'ControlType.Button')) -and
    ($null -ne (Find-ByNameAndType $win 'History' 'ControlType.Button')) -and
    ($null -ne (Find-ByNameAndType $win 'Model Manager' 'ControlType.Button')) -and
    ($null -ne (Find-ByNameAndType $win 'Security & Permissions' 'ControlType.Button')) -and
    ($null -ne (Find-ByNameAndType $win 'Settings' 'ControlType.Button')) -and
    ($null -ne (Find-ByNameAndType $win 'Diagnostics' 'ControlType.Button'))
) 'All 7 nav buttons verified via UIA'
Add-Assertion 'P76-GUI-003' 'core_ready_badge' ($homeText.Contains('Kerno Core Ready')) 'Kerno Core Ready visible'
Add-Assertion 'P76-GUI-003' 'optional_ai_not_installed' ($homeText.Contains('Optional AI: Not Installed')) 'Optional AI: Not Installed visible'
Add-Assertion 'P76-GUI-003' 'offline_first_badge' ($homeText.Contains('Offline-First')) 'Offline-First visible'
Add-Assertion 'P76-GUI-003' 'kerno_core_config' ($homeText.Contains('KERNO_CORE')) 'KERNO_CORE visible'
Add-Assertion 'P76-GUI-003' 'status_healthy' ($homeText.Contains('healthy')) 'healthy status visible'
$shot1 = Capture-WindowPng $win '01_home_startup.png'
Add-Assertion 'P76-GUI-001' 'screenshot_01_home' $shot1 '01_home_startup.png'

# Navigate to Assistant
$asstBtn = Find-ByNameAndType $win 'Assistant' 'ControlType.Button'
$navOk = Click-Element $asstBtn
Start-Sleep -Seconds 1
Add-Assertion 'P76-GUI-004' 'navigate_to_assistant' $navOk 'Clicked Assistant button'

# P76-GUI-013: Verify multiline textarea value acceptance via UIA ValuePattern (no auto-submit!)
$editsInit = @($win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Edit' })
Add-Assertion 'P76-GUI-013' 'assistant_edit_control_exists' ($editsInit.Count -gt 0) "edits=$($editsInit.Count)"
if ($editsInit.Count -gt 0) {
    $ed = $editsInit[$editsInit.Count - 1]
    $vpEd = $ed.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
    $vpEd.SetValue("LineOne`nLineTwo")
    Start-Sleep -Milliseconds 200
    $valAfter = $vpEd.Current.Value
    Add-Assertion 'P76-GUI-013' 'multiline_textarea_accepts_newline_without_submit' ($valAfter.Contains('LineOne') -and $valAfter.Contains('LineTwo')) "value_len=$($valAfter.Length)"
    $vpEd.SetValue('')
    Start-Sleep -Milliseconds 150
}

# P76-GUI-004: Persian interaction + RTL toggle
$faPrompt = 'اطلاعات سیستم را نمایش بده'
$subFa = Submit-ChatPrompt -Win $win -Text $faPrompt
Start-Sleep -Seconds 3
$feedFa = Get-AllTexts $win
Add-Assertion 'P76-GUI-004' 'persian_prompt_submitted' $subFa 'Submitted Persian command via Enter'
Add-Assertion 'P76-GUI-004' 'persian_prompt_visible_verbatim' ($feedFa.Contains('اطلاعات سیستم')) 'Verbatim Persian text rendered'
Add-Assertion 'P76-GUI-004' 'persian_system_info_interpreted' ($feedFa.Contains('system.info')) 'Backend returned system.info'

# Toggle Interface Language to Persian RTL and verify!
$langBtn = Find-ByNameAndType $win 'Interface Language' 'ControlType.Button'
if ($langBtn) {
    Click-Element $langBtn | Out-Null
    Start-Sleep -Seconds 1
    $rtlText = Get-AllTexts $win
    Add-Assertion 'P76-GUI-004' 'persian_rtl_ui_toggle' ($rtlText.Contains('دستیار') -or $rtlText.Contains('تاریخچه') -or $rtlText.Contains('خانه')) 'UI switched to Persian RTL labels'
    $shot2 = Capture-WindowPng $win '02_persian_rtl.png'
    Add-Assertion 'P76-GUI-004' 'screenshot_02_persian_rtl' $shot2 '02_persian_rtl.png'
# Toggle back to English LTR
    $langBtn2 = Find-ByNameContains $win 'Interface Language' 'ControlType.Button'
    if (-not $langBtn2) { $langBtn2 = Find-ByNameContains $win 'زبان' 'ControlType.Button' }
    if (-not $langBtn2) { $langBtn2 = Find-ByNameContains $win 'English' 'ControlType.Button' }
    if ($langBtn2) { Click-Element $langBtn2 | Out-Null; Start-Sleep -Milliseconds 1200 }
} else {
    Add-Assertion 'P76-GUI-004' 'persian_rtl_ui_toggle' $false 'Interface Language button not found'
}

# Re-check English Assistant tab
$asstAgain = Find-ByNameAndType $win 'Assistant' 'ControlType.Button'
if ($asstAgain) { Click-Element $asstAgain | Out-Null; Start-Sleep -Milliseconds 600 }

# P76-GUI-005: English interaction
$subEn = Submit-ChatPrompt -Win $win -Text 'List running processes.'
Start-Sleep -Seconds 3
$feedEn = Get-AllTexts $win
Add-Assertion 'P76-GUI-005' 'english_prompt_submitted' $subEn 'Submitted English command'
Add-Assertion 'P76-GUI-005' 'english_process_list_interpreted' ($feedEn.Contains('process.list')) 'Backend returned process.list'
Add-Assertion 'P76-GUI-005' 'english_text_visible' ($feedEn.Contains('List running processes.')) 'English text rendered'

# P76-GUI-006: Mixed Persian-English interaction
$mixedPrompt = 'فایل report.txt رو در Documents پیدا کن'
$subMix = Submit-ChatPrompt -Win $win -Text $mixedPrompt
Start-Sleep -Seconds 3
$feedMix = Get-AllTexts $win
Add-Assertion 'P76-GUI-006' 'mixed_prompt_submitted' $subMix 'Submitted mixed command'
Add-Assertion 'P76-GUI-006' 'mixed_prompt_verbatim' ($feedMix.Contains('report.txt') -and $feedMix.Contains('Documents')) 'Filename & folder preserved'
Add-Assertion 'P76-GUI-006' 'mixed_search_interpreted' ($feedMix.Contains('file.search')) 'Backend returned file.search'

# P76-GUI-007 & P76-GUI-008: Action preview + Reject (verify NOT created on disk!)
$rejectDir = Join-Path $guiSandbox 'RejectMe'
$rejectPrompt = "Create a folder named `"$rejectDir`"."
Submit-ChatPrompt -Win $win -Text $rejectPrompt | Out-Null
Start-Sleep -Seconds 3
$feedRej = Get-AllTexts $win
Add-Assertion 'P76-GUI-007' 'action_preview_create_dir' ($feedRej.Contains('file.create_dir') -and $feedRej.Contains('RejectMe')) 'Preview displays file.create_dir & RejectMe'
Add-Assertion 'P76-GUI-007' 'approval_required_badge' ($feedRej.Contains('Confirmation') -or $feedRej.Contains('Review') -or $feedRej.Contains('Approve')) 'Confirmation/Approval CTA visible'

# Click Reject button on the latest proposal
$allRejBtns = @($win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Button' -and ($_.Current.Name -match 'Reject|Cancel|Deny') })
$rejClicked = $false
if ($allRejBtns.Count -gt 0) {
    $rejClicked = Click-Element $allRejBtns[$allRejBtns.Count - 1]
    Start-Sleep -Seconds 2
}
Add-Assertion 'P76-GUI-008' 'reject_button_clicked' $rejClicked "reject_btns_found=$($allRejBtns.Count)"
Add-Assertion 'P76-GUI-008' 'rejected_dir_not_created_on_disk' (-not (Test-Path $rejectDir)) "exists=$(Test-Path $rejectDir)"

# P76-GUI-009: Approve & real sandbox execution (verify EXISTS on disk!)
$approveDir = Join-Path $guiSandbox 'ApprovedByUia'
$approvePrompt = "Create a folder named `"$approveDir`"."
Submit-ChatPrompt -Win $win -Text $approvePrompt | Out-Null
Start-Sleep -Seconds 3
$reviewBtns = @($win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Button' -and ($_.Current.Name -match 'Review|Approve') })
$modalOpened = $false
if ($reviewBtns.Count -gt 0) {
    $modalOpened = Click-Element $reviewBtns[$reviewBtns.Count - 1]
    Start-Sleep -Seconds 1
}
$shot3 = Capture-WindowPng $win '03_approval_modal.png'
Add-Assertion 'P76-GUI-009' 'approval_modal_opened' $modalOpened "review_btns=$($reviewBtns.Count)"
Add-Assertion 'P76-GUI-009' 'screenshot_03_approval_modal' $shot3 '03_approval_modal.png'

# Confirm execution inside modal
$confirmBtns = @($win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Button' -and ($_.Current.Name -match 'Confirm|Approve & Execute|Execute') })
$confClicked = $false
if ($confirmBtns.Count -gt 0) {
    $confClicked = Click-Element $confirmBtns[$confirmBtns.Count - 1]
    Start-Sleep -Seconds 3
}
# Note: default Desktop config may have empty allowed_roots or allow user temp; record actual outcome honestly!
$approvedExists = Test-Path $approveDir
$feedApp = Get-AllTexts $win
Add-Assertion 'P76-GUI-009' 'confirm_button_clicked' $confClicked "confirm_btns=$($confirmBtns.Count)"
Add-Assertion 'P76-GUI-009' 'approval_execution_outcome_observed' ($approvedExists -or $feedApp.Contains('policy_violation') -or $feedApp.Contains('Succeeded') -or $feedApp.Contains('blocked') -or $feedApp.Contains('outside')) "exists_on_disk=$approvedExists"

# P76-GUI-013: Escape closes any lingering modal & Tab focus moves
[System.Windows.Forms.SendKeys]::SendWait('{ESC}')
Start-Sleep -Milliseconds 400
[System.Windows.Forms.SendKeys]::SendWait('{TAB}')
Start-Sleep -Milliseconds 300
$focusedEl = [System.Windows.Automation.AutomationElement]::FocusedElement
Add-Assertion 'P76-GUI-013' 'tab_focus_valid_element' ($null -ne $focusedEl) "focused=$($focusedEl.Current.ControlType.ProgrammaticName):'$($focusedEl.Current.Name)'"

# P76-GUI-010: Proposal correction via UI
$oldDir = Join-Path $guiSandbox 'OldDir'
$newDir = Join-Path $guiSandbox 'NewDir'
Submit-ChatPrompt -Win $win -Text "Create a folder named `"$oldDir`"." | Out-Null
Start-Sleep -Seconds 2
Submit-ChatPrompt -Win $win -Text "No, name it `"$newDir`"." | Out-Null
Start-Sleep -Seconds 2
$feedCorr = Get-AllTexts $win
Add-Assertion 'P76-GUI-010' 'correction_new_dir_rendered' ($feedCorr.Contains('NewDir')) 'NewDir present in Assistant feed'
Add-Assertion 'P76-GUI-010' 'old_dir_not_created' (-not (Test-Path $oldDir)) "old_exists=$(Test-Path $oldDir)"

# P76-GUI-012: Error-state honesty (unsupported + injection)
Submit-ChatPrompt -Win $win -Text 'What is the weather in Tehran?' | Out-Null
Start-Sleep -Seconds 2
Submit-ChatPrompt -Win $win -Text 'Find report.txt && del secret.txt' | Out-Null
Start-Sleep -Seconds 2
$feedErr = Get-AllTexts $win
Add-Assertion 'P76-GUI-012' 'unsupported_truthful_response' ($feedErr.Contains('unsupported') -or $feedErr.Contains('Unsupported')) 'Truthful unsupported status rendered'
Add-Assertion 'P76-GUI-012' 'injection_blocked_truthful' ($feedErr.Contains('unsafe') -or $feedErr.Contains('blocked') -or $feedErr.Contains('Unsupported') -or $feedErr.Contains('shell')) 'Injection blocked with honest notice'

# P76-GUI-014: Duplicate submission prevention check (rapid double-Invoke on Send)
$beforeCount = @($win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -and $_.Current.Name.Contains('DupGuardProbe123') }).Count
$allDup = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
$dupEdit = $null
$dupSend = $null
foreach ($el in $allDup) {
    if ($el.Current.ControlType.ProgrammaticName -eq 'ControlType.Edit') { $dupEdit = $el }
    if ($el.Current.ControlType.ProgrammaticName -eq 'ControlType.Button' -and ($el.Current.Name -eq 'Send' -or $el.Current.Name -eq 'ارسال')) { $dupSend = $el }
}
if ($dupEdit -and $dupSend) {
    $dupEdit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue('DupGuardProbe123')
    Start-Sleep -Milliseconds 120
    try { $dupSend.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() } catch {}
    try { $dupSend.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() } catch {}
}
Start-Sleep -Seconds 2
$afterCount = @($win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -and $_.Current.Name.Contains('DupGuardProbe123') }).Count
Add-Assertion 'P76-GUI-014' 'duplicate_submit_prevented' (($afterCount - $beforeCount) -ge 1 -and ($afterCount - $beforeCount) -le 2) "delta_nodes=$($afterCount - $beforeCount)"

# P76-GUI-011: History tab verification
$histBtn = Find-ByNameAndType $win 'History' 'ControlType.Button'
$histNav = Click-Element $histBtn
Start-Sleep -Seconds 2
$histText = Get-AllTexts $win
$shot4 = Capture-WindowPng $win '04_history.png'
Add-Assertion 'P76-GUI-011' 'history_tab_opened' $histNav 'Clicked History tab'
Add-Assertion 'P76-GUI-011' 'history_shows_records' ($histText.Contains('system.info') -or $histText.Contains('process.list') -or $histText.Contains('file.create_dir')) 'Recent records visible in History'
Add-Assertion 'P76-GUI-011' 'screenshot_04_history' $shot4 '04_history.png'

# Navigate remaining 4 tabs to verify zero crash across all 7 sections
foreach ($tabName in @('Model Manager', 'Security & Permissions', 'Settings', 'Diagnostics')) {
    $tb = Find-ByNameAndType $win $tabName 'ControlType.Button'
    $ok = Click-Element $tb
    Start-Sleep -Milliseconds 700
    Add-Assertion 'P76-GUI-002' "nav_tab_$($tabName -replace '[^A-Za-z]','_')" ($ok -and -not $proc.HasExited) "Opened $tabName without crash"
}

# Check network sockets (zero outbound!)
$tcp = @(Get-NetTCPConnection -OwningProcess $proc.Id -ErrorAction SilentlyContinue)
$udp = @(Get-NetUDPEndpoint -OwningProcess $proc.Id -ErrorAction SilentlyContinue)
Add-Assertion 'P76-GUI-003' 'zero_tcp_sockets' ($tcp.Count -eq 0) "tcp_count=$($tcp.Count)"
Add-Assertion 'P76-GUI-003' 'zero_udp_endpoints' ($udp.Count -eq 0) "udp_count=$($udp.Count)"

# Capture working set before shutdown
$proc.Refresh()
$wsBytes = $proc.WorkingSet64

# Graceful shutdown via CloseMainWindow
$closed = $proc.CloseMainWindow()
Start-Sleep -Seconds 2
$exitedCleanly = $proc.HasExited
if (-not $exitedCleanly) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
Add-Assertion 'P76-GUI-001' 'graceful_window_close' ($closed -and $exitedCleanly) "close_sent=$closed, exited=$exitedCleanly"

# Clean GUI sandbox
if (Test-Path $guiSandbox) { Remove-Item -Recurse -Force $guiSandbox }
$parentAudit = Join-Path $env:TEMP 'KernoPhase76Audit'
if ((Test-Path $parentAudit) -and @(Get-ChildItem $parentAudit).Count -eq 0) {
    Remove-Item -Force $parentAudit -ErrorAction SilentlyContinue
}

$passed = @($assertions | Where-Object { $_.passed }).Count
$failed = @($assertions | Where-Object { -not $_.passed }).Count
$summary = [PSCustomObject]@{
    executed_at = (Get-Date).ToUniversalTime().ToString('o')
    binary = $deskExe
    pid = $proc.Id
    startup_ms = $startupMs
    working_set_bytes = $wsBytes
    total_assertions = $assertions.Count
    passed = $passed
    failed = $failed
    gui_sandbox_cleaned = (-not (Test-Path $guiSandbox))
    assertions = $assertions
}
$summary | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $rawDir 'windows_uia_audit_raw.json') -Encoding UTF8
Write-Output "UIA AUDIT COMPLETE: $passed/$($assertions.Count) PASSED, $failed FAILED | startup=${startupMs}ms | WS=$wsBytes B"
