Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$root = [System.Windows.Automation.AutomationElement]::RootElement
$wins = $root.FindAll([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.Condition]::TrueCondition)
$dismissed = 0
foreach ($w in $wins) {
    if ($w.Current.Name -like '*kerno-desktop.exe - System Error*') {
        $btnCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'OK')
        $btn = $w.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $btnCond)
        if ($btn) {
            try {
                $inv = $btn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
                $inv.Invoke()
                $dismissed++
            } catch {
                Stop-Process -Id $w.Current.ProcessId -Force -ErrorAction SilentlyContinue
                $dismissed++
            }
        } else {
            Stop-Process -Id $w.Current.ProcessId -Force -ErrorAction SilentlyContinue
            $dismissed++
        }
    }
}
Write-Output "DISMISSED_SYSTEM_ERROR_DIALOGS=$dismissed"
