# Clicks "Yes" on the uninstaller's data question and compares the data folders before and after.
# It deletes real per-user data, so it refuses to run anywhere but a throwaway GitHub runner.
#   scripts\uninstall-yes-test.ps1 -Setup dist\KoperCAD-<version>-setup.exe
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][ValidateSet('Yes','No')][string]$Answer)
$ErrorActionPreference = 'Stop'
$ev = Join-Path (Get-Location) 'evidence'
New-Item -ItemType Directory -Force $ev | Out-Null
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
function Shot($name) {
    Start-Sleep -Seconds 1
    $r = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = New-Object System.Drawing.Bitmap $r.Width, $r.Height
    $g = [System.Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen($r.Location, [System.Drawing.Point]::Empty, $r.Size)
    $b.Save((Join-Path $ev "$($Answer.ToLower())-$name.png"))
    $g.Dispose(); $b.Dispose()
}
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'This test removes KoperCAD data. It only runs on a GitHub-hosted runner.'
}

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
    Put 'Roaming\KoperCAD' 'data\app.ron'
    Put 'Roaming\KoperCAD' 'keymap.txt'
    Put 'Roaming\KoperCAD' 'traceparts.json'
    Put 'Roaming\NovoElectric' 'app.ron'
)
$theirs = @(
    Put 'Roaming\KoperCAD' 'parts.json'
    Put 'Roaming\NovoElectric' 'parts.json'
    Put 'Roaming\KoperCAD' 'Macros\m\a.kcmacro'
    Put 'Roaming\KoperCAD' 'templates\a.kdt.json'
    Put 'Roaming\KoperCAD' 'symbols\a.kcdevice'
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
$before | Set-Content (Join-Path $ev "$($Answer.ToLower())-files-before.txt")

# The uninstaller asks "are you sure", then the data question, then says it is done. It runs as a
# copy of itself in the temp folder (_unins.tmp). Its log names each question and the answer given;
# the button is pressed by sending the dialog the same message a click sends.
Add-Type -Namespace Win32 -Name Dialog -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr window, uint message, System.IntPtr w, System.IntPtr l);
[DllImport("user32.dll")] public static extern System.IntPtr FindWindowEx(System.IntPtr parent, System.IntPtr after, System.IntPtr cls, System.IntPtr title);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr window, out uint process);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr window);
'@
# Every visible top-level window of the uninstaller: the question is its own window, above the
# progress form, so the process's main window is not enough.
function Windows-Of($ids) {
    $w = [System.IntPtr]::Zero
    while (($w = [Win32.Dialog]::FindWindowEx([System.IntPtr]::Zero, $w, [System.IntPtr]::Zero, [System.IntPtr]::Zero)) -ne [System.IntPtr]::Zero) {
        $owner = [uint32]0
        [Win32.Dialog]::GetWindowThreadProcessId($w, [ref]$owner) | Out-Null
        if ($ids -contains [int]$owner -and [Win32.Dialog]::IsWindowVisible($w)) { $w }
    }
}
$log = "$env:RUNNER_TEMP\uninstall-yes.log"
Remove-Item $log -ErrorAction SilentlyContinue
Start-Process (Join-Path $dir 'unins000.exe') -ArgumentList '/NORESTART', "/LOG=$log" | Out-Null
$asked = $false
$done = $false
$shotQuestion = $false
$deadline = (Get-Date).AddMinutes(3)
while (-not $done -and (Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 1000
    $text = "$(Get-Content $log -Raw -ErrorAction SilentlyContinue)"
    if ($text -match 'could not be removed') { throw "FAIL: $text" }
    if ($text -match 'Also remove KoperCAD data') { $asked = $true }
    $procs = @(Get-Process | Where-Object { $_.ProcessName -like '*unins*' -or $_.ProcessName -like '_iu*' })
    if ($procs.Count -eq 0) { $done = $asked; continue }
    # The data is removed before this last notice; the notice itself needs no answer.
    if ($asked -and $text -match 'successfully removed') { Shot '2-after'; $procs | Stop-Process -Force -ErrorAction SilentlyContinue; $done = $true; continue }
    $boxes = [regex]::Matches($text, 'Message box \(([^)]*)\):')
    if ($boxes.Count -le [regex]::Matches($text, 'User chose ').Count) { continue }
    # IDYES is 6, IDOK is 1; 0x466 presses a task dialog button, 0x111 a plain message box button.
    $id = if ($boxes[$boxes.Count - 1].Groups[1].Value -match 'Yes') { 6 } else { 1 }
    if ($asked -and $id -eq 6) {
        if (-not $shotQuestion) { Shot '1-question'; $shotQuestion = $true }
        if ($Answer -eq 'No') { $id = 7 }
    }
    foreach ($w in @(Windows-Of @($procs | ForEach-Object Id))) {
        Write-Host "pressing $id on window $w (question $($boxes.Count))"
        [Win32.Dialog]::PostMessage($w, 0x466, [System.IntPtr]$id, [System.IntPtr]::Zero) | Out-Null
        [Win32.Dialog]::PostMessage($w, 0x111, [System.IntPtr]$id, [System.IntPtr]::Zero) | Out-Null
    }
}
Get-Content $log -ErrorAction SilentlyContinue | Select-Object -Last 30
if (-not $asked) { Get-Process | Where-Object { $_.MainWindowTitle } | Format-Table Id, ProcessName, MainWindowTitle | Out-String | Write-Host; throw 'the data question never appeared' }
if (-not $done) { throw 'the uninstaller did not finish' }
Start-Sleep -Seconds 3

$after = Listing
$after | Set-Content (Join-Path $ev "$($Answer.ToLower())-files-after.txt")
Copy-Item $log (Join-Path $ev "$($Answer.ToLower())-uninstall.log")
Write-Host '--- before'; $before | Write-Host
Write-Host '--- after'; $after | Write-Host
$lost = @($theirs | Where-Object { -not (Test-Path $_) })
if ($lost.Count) { throw "FAIL: removed: $($lost -join ', ')" }
$left = @($ours | Where-Object { Test-Path $_ })
if ($Answer -eq 'Yes' -and $left.Count) { throw "FAIL: left behind: $($left -join ', ')" }
if ($Answer -eq 'No' -and $left.Count -ne $ours.Count) { throw "FAIL: No removed $($ours.Count - $left.Count) files" }
$bases.Values | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
"answered $Answer : $($before.Count) files before, $($after.Count) after, the $($theirs.Count) own files all there" | Tee-Object -Append -FilePath $env:GITHUB_STEP_SUMMARY
