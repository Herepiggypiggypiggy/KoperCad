# Screenshots of an interactive update over a running copy: one that goes through, one that cannot.
# Only for a throwaway GitHub-hosted runner.
$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted') { throw 'hosted runners only' }
$ev = Join-Path (Get-Location) 'evidence'; New-Item -ItemType Directory -Force $ev | Out-Null
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
$shell = New-Object -ComObject WScript.Shell
function Shot($name) {
    $r = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = New-Object System.Drawing.Bitmap $r.Width, $r.Height
    $g = [System.Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen($r.Location, [System.Drawing.Point]::Empty, $r.Size)
    $b.Save((Join-Path $ev "$name.png")); $g.Dispose(); $b.Dispose()
}
function SetupProc { Get-Process | Where-Object { $_.ProcessName -like 'KoperCAD-*' -and $_.MainWindowHandle -ne 0 } | Select-Object -First 1 }
function Press($keys) { $s = SetupProc; if ($s) { $shell.AppActivate($s.Id) | Out-Null; Start-Sleep -Milliseconds 500; [System.Windows.Forms.SendKeys]::SendWait($keys) } }
$setup = (Get-ChildItem dist\KoperCAD-*-setup.exe)[0].FullName
$dir = Join-Path $env:LOCALAPPDATA 'Programs\KoperCAD'
$p = Start-Process $setup -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -PassThru -Wait
if ($p.ExitCode -ne 0) { throw "first install exited with $($p.ExitCode)" }

# 1: the update goes through.
$app = Start-Process "$dir\kopercad.exe" -WorkingDirectory $dir -PassThru; Start-Sleep 10
Shot 'update-ok-0-running'
$p = Start-Process $setup -ArgumentList '/NORESTART', "/LOG=$ev\update-ok.log" -PassThru
Start-Sleep 8
for ($i = 1; $i -le 8 -and -not $p.HasExited; $i++) { Shot "update-ok-$i"; Press '{ENTER}'; Start-Sleep 12 }
Start-Sleep 5; Shot 'update-ok-9-after'
if (-not $p.HasExited) { throw 'the update did not finish' }
"update through: setup exit $($p.ExitCode), old copy still running $(-not $app.HasExited)" | Tee-Object "$ev\outcome.txt"
Get-Process kopercad -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3

# 2: something holds the command-line tool and cannot be closed by the installer.
$hold = [System.IO.File]::Open("$dir\kopercad-cli.exe", 'Open', 'Read', 'Read')
$p = Start-Process $setup -ArgumentList '/NORESTART', "/LOG=$ev\update-held.log" -PassThru
Start-Sleep 8
for ($i = 1; $i -le 6; $i++) {
    if ((Get-Content "$ev\update-held.log" -Raw) -match 'Message box') { break }
    Press '{ENTER}'; Start-Sleep 15
}
Shot 'update-held-1-message'
Press '{ESC}'; Start-Sleep 5; Shot 'update-held-2-after-cancel'
$asked = (Get-Content "$ev\update-held.log" -Raw) -match 'still running'
"held: retry/cancel message shown $asked" | Tee-Object -Append "$ev\outcome.txt"
$hold.Close()
Get-Process | Where-Object { $_.ProcessName -like 'KoperCAD-*' } | Stop-Process -Force -ErrorAction SilentlyContinue
