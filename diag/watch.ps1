# Detached: snapshots every process, then ends ours one kind at a time and notes it.
param($Dir)
$out = "$Dir\watch.txt"
function Snap($label) {
    "===== $label $(Get-Date -Format HH:mm:ss)" | Add-Content $out
    Get-CimInstance Win32_Process | ForEach-Object {
        $h = Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue
        "$($_.ProcessId) parent=$($_.ParentProcessId) $($_.Name) window='$($h.MainWindowTitle)' $($_.CommandLine)" } | Add-Content $out
}
Start-Sleep -Seconds 100; Snap 'after 100 s'
Start-Sleep -Seconds 100; Snap 'after 200 s'
foreach ($pattern in '^kopercad', 'KoperCAD-.*setup|\.tmp$', '^WerFault') {
    $found = Get-CimInstance Win32_Process | Where-Object { $_.Name -match $pattern }
    "===== ending $pattern : $($found.Name -join ', ') $(Get-Date -Format HH:mm:ss)" | Add-Content $out
    $found | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    Start-Sleep -Seconds 20; Snap "after ending $pattern"
}
