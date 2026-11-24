param(
    [Parameter(Mandatory)][int]$StudioPid,
    [string]$Output = 'artifacts/desktop-smoke'
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
$search = [Windows.Automation.TreeScope]::Descendants
$application = Get-Process -Id $StudioPid
$window = [Windows.Automation.AutomationElement]::FromHandle($application.MainWindowHandle)
$repository = Split-Path -Parent $PSScriptRoot
$outputPath = [IO.Path]::GetFullPath($Output)
$projects = Join-Path $outputPath 'projects'
$exports = Join-Path $outputPath 'exports'
New-Item -ItemType Directory -Force -Path $projects,$exports | Out-Null
$results = [System.Collections.Generic.List[string]]::new()

function FindControl([string]$Name, [string]$Role = '', [switch]$Partial, [switch]$Enabled) {
    $limit = [DateTime]::UtcNow.AddSeconds(15)
    $condition = if (!$Partial) {
        [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, $Name)
    } else {
        [Windows.Automation.Condition]::TrueCondition
    }
    do {
        try {
            foreach ($item in $window.FindAll($search, $condition)) {
                $properties = $item.Current
                if ($Role -and $properties.ControlType.ProgrammaticName -ne "ControlType.$Role") { continue }
                if ($Partial -and !([string]$properties.Name).Contains($Name, [StringComparison]::Ordinal)) { continue }
                if ($Enabled -and !$properties.IsEnabled) { continue }
                return $item
            }
        } catch [Windows.Automation.ElementNotAvailableException] {}
        Start-Sleep -Milliseconds 150
    } while ([DateTime]::UtcNow -lt $limit)
    throw "Missing Studio control: $Role '$Name'"
}

function Press([string]$Name, [switch]$Partial) {
    $button = FindControl -Name $Name -Role Button -Partial:$Partial -Enabled
    $button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
}

function Fill([string]$Name, [string]$Text) {
    $cell = FindControl -Name $Name -Role Edit
    $cell.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue($Text)
}

function Choose([string]$Title, [string]$Value) {
    & ([Environment]::ProcessPath) -NoProfile -File (Join-Path $PSScriptRoot 'select-dialog.ps1') -StudioPid $StudioPid -DialogTitle $Title -TargetPath $Value
}

try {
    FindControl '新建工程' | Out-Null
    $results.Add('PASS Windows desktop startup and home')
    Press '称号 批量编辑称号' -Partial
    Press '选择保存位置'
    Choose '选择工程的父目录' $projects
    FindControl '称号表' | Out-Null
    Press '校验与导出'
    FindControl '第 1 行 · ID' -Partial | Out-Null
    Press '返回编辑'
    Fill '第 1 行 id' 'desktop_title'
    Fill '第 1 行 text' 'DESKTOP WITNESS'
    Press '保存'
    FindControl '工程已保存' -Partial | Out-Null
    $saved = Get-Content -LiteralPath (Join-Path $projects 'custom-titles/project.json') -Raw | ConvertFrom-Json
    if($saved.titles[0].text -ne 'DESKTOP WITNESS'){ throw 'Title edit was not persisted' }
    $results.Add('PASS Create, validate, edit and save a title sheet')
    Press '首页'
    FindControl '新建工程' | Out-Null

    $fixtures = @(
        @('studio-hits','打击音','.hitse','hitsounds/studio-hits.hitse'),
        @('studio-system','系统音效','.sysse','systemsounds/studio-system.sysse'),
        @('studio-character','角色','characters/','characters/Studio/studio-character'),
        @('studio-titles','称号','titles/','titles/studio-titles.txt'),
        @('studio-nameplate','名牌','nameplates/','nameplates/studio-nameplate'),
        @('studio-voice','语音','voices/','voices/studio-voice')
    )
    foreach ($fixture in $fixtures) {
        $id,$label,$format,$relative = $fixture
        Press '导入现有资源'
        Press "$label $format"
        $source = Join-Path $repository "artifacts/game-exports/$id-export/data/$relative"
        $dialogTitle = if (Test-Path -LiteralPath $source -PathType Container) {
            '选择含 meta.txt 或 meta.json 的资源目录'
        } else { '选择' + $label + '文件' }
        Choose $dialogTitle $source
        Choose '选择导入工程的父目录' $projects
        FindControl '资源已导入' -Partial | Out-Null
        if ($id -eq 'studio-hits') {
            Press 'EX TAP 叠加层 extap'
            Press '试听 TAP + EX'
            Press 'AIR-CRUSH 击破 aircrush'
            Press '试听'
            Press 'SLIDE 循环 slideloop'
            Press '循环试听'
            Press '停止试听'
            $results.Add('PASS EX TAP, AIR-CRUSH and continuous loop playback through the desktop controls')
        } elseif ($id -eq 'studio-character') {
            FindControl '头像预览' -Role Image | Out-Null
            FindControl '卡片预览' -Role Image | Out-Null
            FindControl '立绘预览' -Role Image | Out-Null
        } elseif ($id -eq 'studio-nameplate') {
            FindControl '名牌背景' -Role Image | Out-Null
        } elseif ($id -eq 'studio-voice') {
            Press '长语音'
            FindControl 'scene_user_box_confirm_long' -Partial | Out-Null
            Press '试听'
            Press '编辑语音资料'
            FindControl '封面预览' -Role Image | Out-Null
        }
        Press '校验与导出'
        FindControl '所有资源均通过检查' -Partial | Out-Null
        Press '选择位置并导出'
        Choose '选择导出的父目录' $exports
        FindControl '已导出到' -Partial | Out-Null
        if (!(Test-Path -LiteralPath (Join-Path $exports "$id-export/data/$relative"))) { throw "Missing export $id" }
        $results.Add("PASS Desktop import, preview and export: $id")
        Press '首页'
        FindControl '新建工程' | Out-Null
    }
    Press '打开工程'
    Choose '打开 project.json' (Join-Path $repository 'examples/studio-hits/project.json')
    FindControl 'Studio Pulse' | Out-Null
    Press '试听'
    $results.Add('PASS Reopen a portable project and play its audio')
    Fill '显示名称' 'Unsaved edit'
    $window.GetCurrentPattern([Windows.Automation.WindowPattern]::Pattern).Close()
    FindControl '保存当前工程？' | Out-Null
    Press '放弃更改'
    if (!$application.WaitForExit(5000)) { throw 'Studio did not close after discarding changes' }
    $results.Add('PASS Native window close protects unsaved changes')
} catch {
    $results.Add('FAIL ' + $_.Exception.Message)
    throw
} finally {
    $results | Set-Content -Encoding utf8 -LiteralPath (Join-Path $outputPath 'results.txt')
    $results
}
