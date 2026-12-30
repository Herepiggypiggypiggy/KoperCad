# Runs the step's script in a process of its own and watches it, so a hang leaves a log.
$env:GITHUB_STEP_SUMMARY = "$env:RUNNER_TEMP\summary.txt"
$out = "$env:RUNNER_TEMP\step.out"
$child = Start-Process pwsh -ArgumentList '-NoProfile', '-File', 'diag\step.ps1' -PassThru -RedirectStandardOutput $out -RedirectStandardError "$env:RUNNER_TEMP\step.err"
function Tree {
    Get-CimInstance Win32_Process | Where-Object { $_.Name -match 'kopercad|setup|unins|_iu|powershell|pwsh|conhost|werfault' -or $_.Name -like '*.tmp' } |
        ForEach-Object { $h = Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue
            "  $($_.ProcessId) parent $($_.ParentProcessId) $($_.Name) window='$($h.MainWindowTitle)' $($_.CommandLine)" }
}
for ($i = 0; $i -lt 24 -and -not $child.HasExited; $i++) {
    Start-Sleep -Seconds 20
    "=== $(Get-Date -Format HH:mm:ss)"
    Get-Content $out -ErrorAction SilentlyContinue | Select-Object -Last 4
    Tree
}
"=== end: child exited=$($child.HasExited)"
Get-Content $out, "$env:RUNNER_TEMP\step.err" -ErrorAction SilentlyContinue
foreach ($l in 'upd1.log', 'upd2.log') { "=== $l"; Get-Content "$env:RUNNER_TEMP\$l" -ErrorAction SilentlyContinue | Select-Object -Last 60 }
"=== processes"; Tree
Get-Process | Where-Object { $_.Name -match 'kopercad|setup|_iu|unins' -or $_.Name -like '*.tmp' } | Stop-Process -Force -ErrorAction SilentlyContinue
if (-not $child.HasExited) { $child.Kill(); throw 'the step hung' }
