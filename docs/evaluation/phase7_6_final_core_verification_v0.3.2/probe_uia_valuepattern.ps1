Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms
$exe = 'c:\Users\Farzad\Desktop\Kerno\release\windows\kerno-desktop.exe'
$p = Start-Process -FilePath $exe -PassThru
Start-Sleep -Seconds 5
$root = [System.Windows.Automation.AutomationElement]::RootElement
$win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ProcessIdProperty, $p.Id)))
$all = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
foreach ($el in $all) {
    if ($el.Current.Name -eq 'Assistant' -and $el.Current.ControlType.ProgrammaticName -eq 'ControlType.Button') {
        $el.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
        break
    }
}
Start-Sleep -Seconds 1
$all2 = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
$edit = $null
foreach ($el in $all2) {
    if ($el.Current.ControlType.ProgrammaticName -eq 'ControlType.Edit') { $edit = $el; break }
}
if ($edit) {
    $pats = $edit.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName }
    Write-Output "EDIT_PATTERNS: $($pats -join ', ')"
    Write-Output "EDIT_RECT: $($edit.Current.BoundingRectangle)"
    $edit.SetFocus()
    Start-Sleep -Milliseconds 300
    try {
        $vp = $edit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
        Write-Output "VP_IS_READONLY=$($vp.Current.IsReadOnly)"
        $vp.SetValue("List running processes.")
        Start-Sleep -Milliseconds 300
        Write-Output "VP_VALUE_AFTER='$($vp.Current.Value)'"
    } catch {
        Write-Output "VP_ERR: $_"
    }
    $sendBtn = $null
    $all3 = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($el in $all3) {
        if ($el.Current.ControlType.ProgrammaticName -eq 'ControlType.Button' -and $el.Current.Name -match 'Send|ارسال') {
            $sendBtn = $el
            Write-Output "SEND_BTN: '$($el.Current.Name)' IsEnabled=$($el.Current.IsEnabled)"
        }
    }
    if ($sendBtn -and $sendBtn.Current.IsEnabled) {
        $sendBtn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
        Start-Sleep -Seconds 2
        $all4 = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
        $hits = @($all4 | Where-Object { $_.Current.Name -match 'process\.list|List running' } | ForEach-Object { $_.Current.Name })
        Write-Output "AFTER_SEND_HITS=$($hits.Count): $($hits -join ' | ')"
    }
}
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
