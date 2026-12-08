# Copies the failure lines of Windows test logs into the GitHub job summary and the step log.
# The Actions log tail is clipped, so a flaky test used to leave no readable name. One source for
# ci.yml (Windows job) and windows-pr.yml. Runs on the runner only; reads logs under RUNNER_TEMP.
#
#   scripts/ci/windows-failing-tests.ps1 -Logs tests.log,doctests.log [-Heading 'Windows tests']
#
# -Heading replaces the per-file heading "Windows <log name>" (windows-pr.yml has one log).
param(
  [Parameter(Mandatory = $true)][string[]]$Logs,
  [string]$Heading = ''
)
$pattern = '^test .* \.\.\. FAILED$|panicked at|error: test failed|error: could not compile|STATUS_|process didn''t exit successfully|^\s*(FAIL|TIMEOUT|SIGSEGV|SIGABRT|LEAK-FAIL|FLAKY) \[|^\s*Summary \['
foreach ($f in $Logs) {
  $path = Join-Path $env:RUNNER_TEMP $f
  if (-not (Test-Path $path)) { continue }
  $bad = Get-Content $path | Where-Object { $_ -match $pattern }
  if (-not $bad) { continue }
  $title = if ($Heading) { $Heading } else { "Windows $f" }
  "### $title" | Out-File -Append $env:GITHUB_STEP_SUMMARY
  '```' | Out-File -Append $env:GITHUB_STEP_SUMMARY
  $bad | Select-Object -First 80 | Out-File -Append $env:GITHUB_STEP_SUMMARY
  # Also in the step log: it is the last step, so its output lands in the log tail the API returns.
  Write-Host "Failing tests in ${f}:"
  $bad | Select-Object -First 80 | ForEach-Object { Write-Host $_ }
  '```' | Out-File -Append $env:GITHUB_STEP_SUMMARY
}
