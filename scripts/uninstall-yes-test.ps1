# Clicks "Yes" on the uninstaller's data question and compares the data folders before and after.
# It deletes real per-user data, so it refuses to run anywhere but a throwaway GitHub runner.
#   scripts\uninstall-yes-test.ps1 -Setup dist\KoperCAD-<version>-setup.exe
param([Parameter(Mandatory)][string]$Setup)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'This test removes KoperCAD data. It only runs on a GitHub-hosted runner.'
}
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

$bases = [ordered]@{
    'Local\KoperCAD'        = Join-Path $env:LOCALAPPDATA 'KoperCAD'
    'Local\NovoElectric'    = Join-Path $env:LOCALAPPDATA 'NovoElectric'
    'Roaming\KoperCAD'      = Join-Path $env:APPDATA 'KoperCAD'
    'Roaming\NovoElectric'  = Join-Path $env:APPDATA 'NovoElectric'
}
foreach ($b in $bases.Values) { if (Test-Path $b) { throw "$b exists before the test" } }

$p = Start-Process (Resolve-Path $Setup).Path -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -PassThru -Wait
if ($p.ExitCode -ne 0) { throw "install exited with $($p.ExitCode)" }
$dir = Join-Path $env:LOCALAPPDATA 'Programs\KoperCAD'

function Put($base, $relative) {
    $f = Join-Path $bases[$base] $relative
    New-Item -ItemType Directory -Force (Split-Path $f) | Out-Null
    Set-Content $f 'x'
    $f
}
$ours = @(
    Put 'Local\KoperCAD' 'logs\kopercad.log'
    Put 'Local\KoperCAD' 'ai\api-key'
    Put 'Local\KoperCAD' 'cache\meshes\a.kmsh'
    Put 'Local\KoperCAD' 'addons\registry.toml'
    Put 'Roaming\KoperCAD' 'parts.json'
    Put 'Roaming\KoperCAD' 'data\app.ron'
    Put 'Roaming\KoperCAD' 'Macros\m\a.kcmacro'
    Put 'Roaming\KoperCAD' 'templates\a.kdt.json'
    Put 'Roaming\NovoElectric' 'parts.json'
)
$theirs = @(
    foreach ($base in $bases.Keys) {
        Put $base 'not-kopercad.bin'
        Put $base 'My plant.kopercad'
        Put $base 'tools\bin\tool.exe'
    }
    Put 'Local\KoperCAD' 'logs\mine.txt'
    Put 'Local\KoperCAD' 'recovery\plant.autosave'
    Put 'Local\KoperCAD' 'keys\my.key'
    Put 'Local\NovoElectric' 'untitled\untitled-1.kopercad'
    Put 'Local\NovoElectric' 'logs\kopercad.log'
    Put 'Roaming\KoperCAD' 'Macros\my notes.txt'
    Put 'Roaming\KoperCAD' 'fonts\mine.ttf'
)
function Listing { @(foreach ($base in $bases.Keys) { if (Test-Path $bases[$base]) { Get-ChildItem $bases[$base] -Recurse -Force -File | ForEach-Object { "$base$($_.FullName.Substring($bases[$base].Length))" } } }) | Sort-Object }
$before = Listing

# The uninstaller asks "are you sure", then the data question, then says it is done. It runs as a
# copy of itself in the temp folder, so its windows are found by their text, not by process id.
Start-Process (Join-Path $dir 'unins000.exe') -ArgumentList '/NORESTART', "/LOG=$env:RUNNER_TEMP\uninstall-yes.log" | Out-Null
$tree = [System.Windows.Automation.TreeScope]
$all = [System.Windows.Automation.Condition]::TrueCondition
$asked = $false
$done = $false
$deadline = (Get-Date).AddMinutes(3)
while (-not $done -and (Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 700
    $ids = @(Get-Process | Where-Object { $_.ProcessName -like '*unins*' -or $_.ProcessName -like '_iu*' } | ForEach-Object Id)
    if ($ids.Count -eq 0) { $done = $asked; continue }
    foreach ($w in [System.Windows.Automation.AutomationElement]::RootElement.FindAll($tree::Children, $all)) {
        try {
            if ($ids -notcontains $w.Current.ProcessId) { continue }
            $parts = @($w.FindAll($tree::Descendants, $all))
            $text = ($parts | ForEach-Object { $_.Current.Name }) -join ' | '
            $buttons = @($parts | Where-Object { $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button })
            $press = $buttons | Where-Object { $_.Current.Name -in 'Yes', '&Yes' } | Select-Object -First 1
            if (-not $press) { $press = $buttons | Where-Object { $_.Current.Name -eq 'OK' } | Select-Object -First 1 }
            if (-not $press) { continue }
            Write-Host "window: $text"
            if ($text -match 'could not be removed') { throw "FAIL: $text" }
            if ($text -match 'Also remove KoperCAD data') { $asked = $true }
            $press.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
            Start-Sleep -Seconds 1
        }
        catch [System.Windows.Automation.ElementNotAvailableException] { }
    }
}
Get-Content "$env:RUNNER_TEMP\uninstall-yes.log" -ErrorAction SilentlyContinue | Select-Object -Last 15
if (-not $asked) { Get-Process | Where-Object { $_.MainWindowTitle } | Format-Table Id, ProcessName, MainWindowTitle | Out-String | Write-Host; throw 'the data question never appeared' }
if (-not $done) { throw 'the uninstaller did not finish' }
Start-Sleep -Seconds 3

$after = Listing
Write-Host '--- before'; $before | Write-Host
Write-Host '--- after'; $after | Write-Host
$left = @($ours | Where-Object { Test-Path $_ })
$lost = @($theirs | Where-Object { -not (Test-Path $_) })
if ($lost.Count) { throw "FAIL: removed: $($lost -join ', ')" }
if ($left.Count) { throw "FAIL: left behind: $($left -join ', ')" }
$bases.Values | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
"Yes on the data question: $($ours.Count) program files removed, $($theirs.Count) others kept" | Tee-Object -Append -FilePath $env:GITHUB_STEP_SUMMARY
