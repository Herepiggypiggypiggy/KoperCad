# Starts the newest experimental KoperCAD build.
#
# Downloads the `experimental` pre-release (main plus every open pull
# request, built by .github/workflows/experimental.yml) when it is newer than
# the local copy, then starts it. Offline or on any download error it starts
# the last copy it has. The repository is public: nothing to sign in to and no
# GitHub CLI needed, only a normal internet connection.
#
# A build made on this PC by build-local.ps1 carries a newer `built` time than
# a stale release, so it is kept until the release catches up.

param([switch]$RefreshShortcutsOnly)

# Bump when this file changes: the experimental release carries a copy, and an installed
# launcher replaces itself with it when the number there is higher (a stale copy used to
# keep running for weeks and look for an exe name that no longer exists).
$LauncherVersion = 3

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue' # Invoke-WebRequest is very slow with it
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$Repo = 'Herepiggypiggypiggy/kopercad'
$ReleaseUrl = "https://github.com/$Repo/releases/download/experimental"
function Show-Error($text) {
    Add-Type -AssemblyName PresentationFramework
    [System.Windows.MessageBox]::Show($text, 'KoperCAD') | Out-Null
}
# The shortcut starts this script hidden: an unusable profile folder must say so, not do nothing.
try {
    if (-not $env:LOCALAPPDATA) { throw '%LOCALAPPDATA% is not set.' }
    $Root = Join-Path $env:LOCALAPPDATA 'NovoElectric\experimental'
    New-Item -ItemType Directory -Force -Path $Root | Out-Null
}
catch {
    Show-Error "KoperCAD cannot use its folder under %LOCALAPPDATA%.`n`n$($_.Exception.Message)`n`nThe folder may be missing, read-only or on an unreachable network location."
    exit 1
}
$Current = Join-Path $Root 'current'
$Stamp = Join-Path $Root 'build-info.json'
# Builds from before the rename (and a copy made by build-local.ps1 of that
# time) only have novoelectric.exe.
function Get-Exe {
    foreach ($name in 'kopercad.exe', 'novoelectric.exe') {
        $path = Join-Path $Current $name
        if (Test-Path $path) { return $path }
    }
    return Join-Path $Current 'kopercad.exe'
}

# Rewrites the desktop shortcuts so they always point at this launcher and show the icon of
# the exe that exists now (the old name, novoelectric.exe, or kopercad.exe).
function Update-Shortcuts {
    try {
        $desktop = [Environment]::GetFolderPath('Desktop')
        if (-not $desktop -or -not (Test-Path $desktop)) { return }
        foreach ($old in 'NovoElectric (latest).lnk', 'NovoElectric (build here).lnk') {
            Remove-Item -Force -ErrorAction SilentlyContinue (Join-Path $desktop $old)
        }
        $shell = New-Object -ComObject WScript.Shell
        $ps = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
        $exe = Get-Exe
        $launcher = Join-Path $Root 'run-latest.ps1'
        $builder = Join-Path $Root 'build-local.ps1'
        $specs = @(
            @{ Name = 'KoperCAD (latest).lnk'; Args = "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$launcher`""; Desc = 'Start the newest experimental KoperCAD build' },
            @{ Name = 'KoperCAD (build here).lnk'; Args = "-NoProfile -ExecutionPolicy Bypass -File `"$builder`""; Desc = 'Build the newest main on this PC and start it' }
        )
        foreach ($spec in $specs) {
            $link = $shell.CreateShortcut((Join-Path $desktop $spec.Name))
            $link.TargetPath = $ps
            $link.Arguments = $spec.Args
            $link.WorkingDirectory = $Root
            $link.Description = $spec.Desc
            if (Test-Path $exe) { $link.IconLocation = "$exe,0" }
            $link.Save()
        }
    }
    catch { } # a shortcut that cannot be refreshed must never stop the app from starting
}

# Fetches the launcher and the local build script of the newest release and replaces the
# installed copies when the release one has a higher $LauncherVersion. Runs after the app has
# started, so a failure here costs nothing; the new copy is used from the next start.
function Update-Launcher {
    try {
        $scratch = Join-Path $Root 'launcher-new'
        Remove-Item -Recurse -Force $scratch -ErrorAction SilentlyContinue
        New-Item -ItemType Directory -Force -Path $scratch | Out-Null
        $newLauncher = Join-Path $scratch 'run-latest.ps1'
        $newBuilder = Join-Path $scratch 'build-local.ps1'
        Invoke-WebRequest "$ReleaseUrl/run-latest.ps1" -OutFile $newLauncher -UseBasicParsing
        Invoke-WebRequest "$ReleaseUrl/build-local.ps1" -OutFile $newBuilder -UseBasicParsing
        # A proxy page or a half file must never replace a working launcher: it has to parse.
        foreach ($file in $newLauncher, $newBuilder) {
            $errors = $null
            [System.Management.Automation.Language.Parser]::ParseFile($file, [ref]$null, [ref]$errors) | Out-Null
            if ($errors -and $errors.Count -gt 0) { throw "$file does not parse" }
        }
        $m = [regex]::Match((Get-Content -Raw $newLauncher), '\$LauncherVersion\s*=\s*(\d+)')
        if (-not $m.Success) { throw 'the release launcher has no version' }
        if ([int]$m.Groups[1].Value -gt $LauncherVersion) {
            Copy-Item -Force $newBuilder (Join-Path $Root 'build-local.ps1')
            # Copy last: the running copy is only replaced once everything else worked.
            Copy-Item -Force $newLauncher (Join-Path $Root 'run-latest.ps1')
        }
    }
    catch { }
    finally {
        # Also after a failed download (release without the files yet, proxy page): no empty folder left.
        if ($scratch) { Remove-Item -Recurse -Force $scratch -ErrorAction SilentlyContinue }
    }
}

# Replaces $Current with $Next without ever leaving a half-emptied folder.
# Windows refuses to rename a folder that holds a running exe, so the rename is
# the "is it in use?" check: nothing is deleted before it succeeds, and the old
# build comes back if the new one cannot be moved into place (INS-068).
function Swap-Build([string]$Next, [string]$Current) {
    $previous = "$Current.previous"
    # A crash between the two moves of an earlier run: put the old build back.
    if ((Test-Path $previous) -and -not (Test-Path $Current)) { Move-Item $previous $Current }
    Remove-Item -Recurse -Force $previous -ErrorAction SilentlyContinue
    if (Test-Path $previous) { throw 'The old build copy could not be cleaned up; keeping the current build.' }
    $hadCurrent = Test-Path $Current
    if ($hadCurrent) {
        try { Rename-Item -Path $Current -NewName (Split-Path $previous -Leaf) -ErrorAction Stop }
        catch { throw 'KoperCAD is running (or the folder is open elsewhere); the current build is kept untouched.' }
    }
    try { Move-Item $Next $Current -ErrorAction Stop }
    catch {
        if ($hadCurrent) {
            Remove-Item -Recurse -Force $Current -ErrorAction SilentlyContinue
            Move-Item $previous $Current
        }
        throw "The new build could not be put in place ($($_.Exception.Message)); the old build is kept."
    }
    Remove-Item -Recurse -Force $previous -ErrorAction SilentlyContinue
}

if ($RefreshShortcutsOnly) { Update-Shortcuts; exit 0 }

# Two launchers at once (a double click) would wipe each other's download: the second waits
# for the first to finish, then finds the build current and just starts it.
$lock = New-Object System.Threading.Mutex($false, 'Local\KoperCAD-run-latest')
$haveLock = $false
try { $haveLock = $lock.WaitOne(180000) } catch [System.Threading.AbandonedMutexException] { $haveLock = $true }

try {
    $tmp = Join-Path $Root 'download'
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force -Path $tmp | Out-Null

    $infoFile = Join-Path $tmp 'build-info.json'
    Invoke-WebRequest "$ReleaseUrl/build-info.json" -OutFile $infoFile -UseBasicParsing
    $remote = Get-Content -Raw $infoFile
    # A proxy or sign-in page can answer 200 with HTML: never store that as the stamp.
    $remoteBuilt = try { ($remote | ConvertFrom-Json).built } catch { '' }
    if (-not $remoteBuilt) { throw 'The build information from GitHub could not be read (a proxy or sign-in page may have answered).' }
    $local = if (Test-Path $Stamp) { Get-Content -Raw $Stamp } else { '' }
    # Only a release built after the local copy replaces it (ISO times compare as text).
    $localBuilt = try { ($local | ConvertFrom-Json).built } catch { '' }
    $newer = ($remote -ne $local) -and ((-not $localBuilt) -or ($remoteBuilt -gt $localBuilt))

    if ($newer -or -not (Test-Path (Get-Exe))) {
        Invoke-WebRequest "$ReleaseUrl/novoelectric-experimental-windows.zip" -OutFile (Join-Path $tmp 'novoelectric-experimental-windows.zip') -UseBasicParsing
        $next = Join-Path $Root 'next'
        Remove-Item -Recurse -Force $next -ErrorAction SilentlyContinue
        Expand-Archive -Path (Join-Path $tmp 'novoelectric-experimental-windows.zip') -DestinationPath $next
        # A running copy cannot be replaced: the old build stays whole and the
        # update is retried at the next start.
        Swap-Build $next $Current
        Set-Content -NoNewline -Path $Stamp -Value $remote
    }
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
catch {
    if (-not (Test-Path (Get-Exe))) {
        Show-Error "Could not download the experimental build and no earlier copy exists.`n`n$($_.Exception.Message)`n`nCheck the internet connection (a proxy or firewall may block github.com)."
        if ($haveLock) { $lock.ReleaseMutex() }
        exit 1
    }
    # An old copy still starts, by design, but a stale build must not go unnoticed for weeks.
    $age = try { ((Get-Date).ToUniversalTime() - [datetime]::Parse(((Get-Content -Raw $Stamp) | ConvertFrom-Json).built).ToUniversalTime()).Days } catch { 0 }
    if ($age -ge 14) {
        Show-Error "KoperCAD could not look for a newer build ($($_.Exception.Message)).`n`nThe copy that starts now is $age days old."
    }
}
if ($haveLock) { $lock.ReleaseMutex() }

$exe = Get-Exe
if (-not (Test-Path $exe)) {
    Show-Error "KoperCAD could not be started: neither kopercad.exe nor novoelectric.exe is in`n$Current`n`nRun scripts\install-desktop-shortcut.ps1 again, or delete that folder so the next start downloads a fresh build."
    exit 1
}
try { Start-Process -FilePath $exe -WorkingDirectory $Current }
catch {
    Show-Error "KoperCAD could not be started.`n`n$($_.Exception.Message)`n`n$exe`n`nSecurity software may have blocked the file."
    exit 1
}
Update-Shortcuts
Update-Launcher
