param(
    [Parameter(Mandatory)][int]$StudioPid,
    [Parameter(Mandatory)][string]$DialogTitle,
    [Parameter(Mandatory)][string]$TargetPath
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
$desktop = [Windows.Automation.AutomationElement]::RootElement
$element = [Windows.Automation.AutomationElement]
$role = [Windows.Automation.ControlType]
$search = [Windows.Automation.TreeScope]::Descendants
function Rule($property, $value) { [Windows.Automation.PropertyCondition]::new($property, $value) }
$dialogRule = [Windows.Automation.AndCondition]::new(
    (Rule $element::NameProperty $DialogTitle), (Rule $element::ProcessIdProperty $StudioPid),
    (Rule $element::ControlTypeProperty $role::Window))
$submitRule = [Windows.Automation.AndCondition]::new(
    (Rule $element::AutomationIdProperty '1'), (Rule $element::ControlTypeProperty $role::Button))
$deadline = [DateTime]::UtcNow.AddSeconds(12)
do {
    $dialog = $desktop.FindFirst($search, $dialogRule)
    if ($null -ne $dialog) {
        foreach ($id in @('1152','1001','1148')) {
            $edit = [Windows.Automation.AndCondition]::new(
                (Rule $element::AutomationIdProperty $id), (Rule $element::ControlTypeProperty $role::Edit))
            $field = $dialog.FindFirst($search, $edit)
            if ($null -ne $field) { break }
        }
        $submit = $dialog.FindFirst($search, $submitRule)
        if ($null -ne $field -and $null -ne $submit) {
            $field.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue($TargetPath)
            $submit.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
            return
        }
    }
    Start-Sleep -Milliseconds 180
} while ([DateTime]::UtcNow -lt $deadline)
throw "File dialog controls unavailable: $DialogTitle"
