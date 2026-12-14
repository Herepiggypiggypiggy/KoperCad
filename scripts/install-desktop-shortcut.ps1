# Installs the experimental launcher and puts "KoperCAD (latest)" on the
# desktop. Run once:  powershell -ExecutionPolicy Bypass -File scripts\install-desktop-shortcut.ps1

$ErrorActionPreference = 'Stop'
$Root = Join-Path $env:LOCALAPPDATA 'NovoElectric\experimental'
New-Item -ItemType Directory -Force -Path $Root | Out-Null
$Launcher = Join-Path $Root 'run-latest.ps1'
$Builder = Join-Path $Root 'build-local.ps1'
try {
    Copy-Item -Force (Join-Path $PSScriptRoot 'run-latest.ps1') $Launcher
    Copy-Item -Force (Join-Path $PSScriptRoot 'build-local.ps1') $Builder
}
catch {
    Write-Host "Could not update the launcher files ($($_.Exception.Message))." -ForegroundColor Red
    Write-Host 'A KoperCAD launcher is probably running right now: close it and run this again.' -ForegroundColor Red
    exit 1
}

# One implementation of the shortcuts, in the launcher itself (it also refreshes them on
# every start, so a renamed exe or a moved profile never leaves a blank icon behind).
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $Launcher -RefreshShortcutsOnly
Write-Host "Shortcuts created on the desktop; launcher at $Launcher"
