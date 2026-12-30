$ErrorActionPreference = "Stop"
# Install, start the program, then install the same setup over it
# silently, as an update does. Inno's CloseApplications should close
# the running copy. Whether a window with unsaved work can refuse
# to close is a question for a real desktop. Recorded, not gating yet.
function Wait-Bounded($proc, [int]$seconds, $what) {
  if (-not $proc.WaitForExit($seconds * 1000)) {
    Get-Process -Name kopercad, 'KoperCAD-*-setup', unins000 -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    try { $proc.Kill() } catch { }
    throw "$what did not finish in $seconds s; killed it"
  }
}
function Note($text) { $l = "$(Get-Date -Format HH:mm:ss) $text"; Write-Host $l; $l | Add-Content "$env:RUNNER_TEMP\seen\progress.txt" }
$setup = (Get-ChildItem dist\KoperCAD-*-setup.exe)[0].FullName
$dir = Join-Path $env:RUNNER_TEMP "KC update"
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
Note 'first install'
$p = Start-Process $setup -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/DIR=`"$dir`"", "/TASKS=", "/LOG=$env:RUNNER_TEMP\seen\upd1.log" -PassThru
Wait-Bounded $p 120 'the first install'
if ($p.ExitCode -ne 0) { throw "first install exited with $($p.ExitCode)" }
Note 'start the installed copy'
$app = Start-Process "$dir\kopercad.exe" -WorkingDirectory $dir -PassThru
Start-Sleep -Seconds 8
if ($app.HasExited) { throw "the installed copy did not stay running" }
Note 'install over the running copy'
try {
  $p = Start-Process $setup -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/DIR=`"$dir`"", "/TASKS=", "/LOG=$env:RUNNER_TEMP\seen\upd2.log" -PassThru
  Wait-Bounded $p 150 'the update'
  Get-Content "$env:RUNNER_TEMP\seen\upd2.log" -ErrorAction SilentlyContinue | Select-String -Pattern 'clos|Restart|in use|running|Replac' | Select-Object -Last 15
  $line = "- update over a running copy: setup exit code $($p.ExitCode), old process still running afterwards: $(-not $app.HasExited)"
  $line | Add-Content $env:GITHUB_STEP_SUMMARY
  $line
  if ($p.ExitCode -ne 0) { throw "the update over a running copy exited with $($p.ExitCode)" }
  if (-not $app.HasExited) { throw "the update left the old copy running" }
}
finally {
  Note 'update step leaving'
  Get-Process kopercad -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}

