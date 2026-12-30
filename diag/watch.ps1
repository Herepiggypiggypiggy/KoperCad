# Started detached, so it holds none of the step's handles. Records what is running while the update
# step runs, and after four minutes ends what KoperCAD's tests started.
param($Out)
function Snap($label) {
    "===== $label $(Get-Date -Format HH:mm:ss)" | Add-Content $Out
    $all = Get-CimInstance Win32_Process
    $all | Where-Object { $_.Name -match 'kopercad|setup|unins|_iu|powershell|pwsh|cmd|conhost|reg\.exe' -or $_.Name -like '*.tmp' } | ForEach-Object {
        $h = Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue
        $owner = (Invoke-CimMethod -InputObject $_ -MethodName GetOwner -ErrorAction SilentlyContinue).User
        "$($_.ProcessId) parent=$($_.ParentProcessId) user=$owner $($_.Name) window='$($h.MainWindowTitle)' $($_.CommandLine)" } | Add-Content $Out
}
Start-Sleep -Seconds 60; Snap 'after 60 s'
Start-Sleep -Seconds 120; Snap 'after 180 s'
Start-Sleep -Seconds 60
Get-Process | Where-Object { $_.Name -match '^kopercad|KoperCAD-.*setup' -or $_.Name -like '*.tmp' } | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Seconds 10; Snap 'after ending kopercad and setup'
