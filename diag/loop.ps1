$seen = "$env:RUNNER_TEMP\seen"
$setup = (Get-ChildItem dist\KoperCAD-*-setup.exe)[0].FullName
$dir = Join-Path $env:RUNNER_TEMP "KC update"
$quiet = "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/DIR=`"$dir`"", "/TASKS="
function Note($t) { $l = "$(Get-Date -Format HH:mm:ss.fff) $t"; Write-Host $l; $l | Add-Content "$seen\results.txt" }
$p = Start-Process $setup -ArgumentList $quiet -PassThru; if (-not $p.WaitForExit(120000)) { throw 'first install' }
# Can a running copy's exe be renamed at all? The installer's lock check assumes it cannot.
$app = Start-Process "$dir\kopercad.exe" -WorkingDirectory $dir -PassThru; Start-Sleep 8
try { Rename-Item "$dir\kopercad.exe" kopercad.exe.x -ErrorAction Stop; Rename-Item "$dir\kopercad.exe.x" kopercad.exe; Note 'PROBE a running exe CAN be renamed' } catch { Note "PROBE a running exe cannot be renamed: $_" }
Stop-Process -Id $app.Id -Force; Start-Sleep 2
for ($i = 1; $i -le 30; $i++) {
  Remove-Item "$env:TEMP\kc-close.txt" -ErrorAction SilentlyContinue
  $app = Start-Process "$dir\kopercad.exe" -WorkingDirectory $dir -PassThru
  $age = 8, 8, 3, 20 | Select-Object -Index ($i % 4)
  Start-Sleep -Seconds $age
  $sw = [Diagnostics.Stopwatch]::StartNew()
  $p = Start-Process $setup -ArgumentList ($quiet + "/LOG=$seen\upd-$i.log") -PassThru
  if (-not $p.WaitForExit(90000)) { Note "$i HUNG"; Get-Process kopercad, 'KoperCAD-*' -ErrorAction SilentlyContinue | Stop-Process -Force; continue }
  $close = (Get-Content "$env:TEMP\kc-close.txt" -ErrorAction SilentlyContinue) -join ' ; '
  $diag = (Select-String -Path "$seen\upd-$i.log" -Pattern 'DIAG' | ForEach-Object { $_.Line -replace '^.*?DIAG', 'DIAG' }) -join ' ; '
  Note "$i age=$age exit=$($p.ExitCode) secs=$([int]$sw.Elapsed.TotalSeconds) oldRunning=$(-not $app.HasExited) | $close | $diag"
  if ($p.ExitCode -eq 0) { Remove-Item "$seen\upd-$i.log" }
  Get-Process kopercad -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
}
