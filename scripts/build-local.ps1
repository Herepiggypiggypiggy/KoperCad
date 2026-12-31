# Builds KoperCAD on this PC and refreshes the "KoperCAD (latest)"
# shortcut's copy, so the newest build needs no GitHub Actions minutes.
#
#   powershell -ExecutionPolicy Bypass -File scripts\build-local.ps1 [-Ref main] [-NoLaunch]
#
# No admin rights: everything lives under %LOCALAPPDATA%\NovoElectric\local-build
# and the process environment. It uses the GNU Rust target with a portable
# MinGW-w64 (WinLibs) because the MSVC target needs the Visual Studio Build
# Tools, whose installer asks for elevation. The repository is public, so the
# source is fetched without a GitHub sign-in or the GitHub CLI.
#
# First run downloads rustup (about 15 MB, then about 300 MB of Rust) and
# WinLibs (about 250 MB) and compiles every dependency; later runs reuse
# them and rebuild only what changed.
#
# -Ref picks the branch, tag or pull request to build: main (default),
# claude/some-branch or pull/175/head. Open pull requests are not merged into
# main here; the release built by Actions does that.

param(
    [string]$Ref = 'main',
    [switch]$NoLaunch
)

# The shortcut opens a console that would vanish on an error; keep it open.
trap {
    Write-Host "`nBuild failed: $($_.Exception.Message)" -ForegroundColor Red
    if (-not $NoLaunch) { Read-Host 'Press Enter to close' }
    exit 1
}
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$Repo = 'Herepiggypiggypiggy/kopercad'
$Base = Join-Path $env:LOCALAPPDATA 'NovoElectric'
$Work = Join-Path $Base 'local-build'
$Target = 'x86_64-pc-windows-gnu'
$Experimental = Join-Path $Base 'experimental'
New-Item -ItemType Directory -Force -Path $Work, $Experimental | Out-Null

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

function Invoke-Checked([string]$what, [scriptblock]$run) {
    & $run
    if ($LASTEXITCODE -ne 0) { throw "$what failed (exit code $LASTEXITCODE)" }
}

# 1. Rust, installed for this user only and kept out of the system PATH.
$env:RUSTUP_HOME = Join-Path $Work 'rustup'
$env:CARGO_HOME = Join-Path $Work 'cargo'
$cargoBin = Join-Path $env:CARGO_HOME 'bin'
$env:Path = "$cargoBin;$env:Path"
if (-not (Test-Path (Join-Path $cargoBin 'cargo.exe'))) {
    Write-Host 'Installing Rust for this user...'
    $init = Join-Path $Work 'rustup-init.exe'
    Invoke-WebRequest 'https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe' -OutFile $init -UseBasicParsing
    Invoke-Checked 'rustup-init' { & $init -y --no-modify-path --profile minimal --default-host $Target --default-toolchain stable }
    Remove-Item -Force $init
}
else {
    Invoke-Checked 'rustup update' { rustup update stable --no-self-update }
}

# 2. A portable MinGW-w64 toolchain: the linker for the GNU target and the C
# compiler that rusqlite's bundled SQLite needs.
$mingw = Join-Path $Work 'mingw64'
if (-not (Test-Path (Join-Path $mingw 'bin\gcc.exe'))) {
    Write-Host 'Downloading a portable MinGW-w64 (WinLibs)...'
    $rel = Invoke-RestMethod 'https://api.github.com/repos/brechtsanders/winlibs_mingw/releases/latest'
    $asset = $rel.assets |
        Where-Object { $_.name -match '^winlibs-x86_64-posix-seh-gcc-[\d\.]+-mingw-w64ucrt-[\d\.]+-r\d+\.zip$' } |
        Select-Object -First 1
    if (-not $asset) { throw 'Could not find a WinLibs zip in the latest release.' }
    $zip = Join-Path $Work $asset.name
    Invoke-WebRequest $asset.browser_download_url -OutFile $zip -UseBasicParsing
    # WinLibs publishes a .sha256 file next to each zip; refuse a corrupt or
    # tampered download. Without that file, say so rather than skip silently.
    $sumAsset = $rel.assets | Where-Object { $_.name -eq "$($asset.name).sha256" } | Select-Object -First 1
    if ($sumAsset) {
        # Windows PowerShell 5.1 can hand back bytes for a binary content type.
        $raw = (Invoke-WebRequest $sumAsset.browser_download_url -UseBasicParsing).Content
        if ($raw -is [byte[]]) { $raw = [Text.Encoding]::ASCII.GetString($raw) }
        $expected = (($raw.Trim() -split '\s+')[0]).ToLower()
        if ($expected -notmatch '^[0-9a-f]{64}$') {
            Write-Warning "Could not read a SHA-256 for $($asset.name); the download is unchecked."
        }
        else {
            $actual = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
            if ($actual -ne $expected) {
                Remove-Item -Force $zip
                throw "WinLibs download failed its SHA-256 check (expected $expected, got $actual)."
            }
        }
    }
    else {
        Write-Warning "No SHA-256 file published for $($asset.name); the download is unchecked."
    }
    $unpack = Join-Path $Work 'mingw-unpack'
    Remove-Item -Recurse -Force $unpack -ErrorAction SilentlyContinue
    Expand-Archive -Path $zip -DestinationPath $unpack
    Remove-Item -Recurse -Force $mingw -ErrorAction SilentlyContinue
    Move-Item (Join-Path $unpack 'mingw64') $mingw
    Remove-Item -Recurse -Force $unpack, $zip
}
$env:Path = "$(Join-Path $mingw 'bin');$env:Path"

# 3. The source: a tarball of the ref from the public repository (no sign-in,
# no git needed). tar.exe ships with Windows 10 and later.
Write-Host "Fetching $Ref..."
$src = Join-Path $Work 'src'
$archive = Join-Path $Work 'source.tar.gz'
Remove-Item -Recurse -Force $src -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $src | Out-Null
Invoke-WebRequest "https://api.github.com/repos/$Repo/tarball/$Ref" -OutFile $archive -UseBasicParsing
Invoke-Checked 'unpack' { tar -xzf $archive -C $src --strip-components=1 }
Remove-Item -Force $archive
# The tarball keeps commit times. Cargo skips a file that is older than its
# last build, so a change from an earlier commit would ship a stale binary.
# Stamp everything now; only the workspace crates recompile, not dependencies.
$now = Get-Date
Get-ChildItem -Recurse -Force -File $src | ForEach-Object { $_.LastWriteTime = $now }
$commit = (Invoke-RestMethod "https://api.github.com/repos/$Repo/commits/$Ref").sha

# 4. Build. The target folder is kept between runs so only changes recompile.
# No LTO and 16 codegen units, as in the experimental release: the build is
# unverified anyway and links faster this way.
$env:CARGO_TARGET_DIR = Join-Path $Work 'target'
$env:CARGO_PROFILE_RELEASE_LTO = 'false'
$env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '16'
Write-Host 'Building (the first run takes a while)...'
Push-Location $src
try { Invoke-Checked 'cargo build' { cargo build --release -p novo-app --target $Target } }
finally { Pop-Location }
$built = Join-Path $env:CARGO_TARGET_DIR "$Target\release\kopercad.exe"
if (-not (Test-Path $built)) { throw 'The build finished without kopercad.exe.' }

# 5. Put it where run-latest.ps1 starts it from, with a newer `built` time so
# the stale release does not replace it.
$stamp = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
$next = Join-Path $Experimental 'next'
Remove-Item -Recurse -Force $next -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $next | Out-Null
Copy-Item $built (Join-Path $next 'kopercad.exe')
# The GNU target links the WebView2 loader dynamically (the MSVC build links it
# statically), so kopercad.exe will not start without this DLL beside it.
$loader = Get-ChildItem -Path (Join-Path $env:CARGO_TARGET_DIR "$Target\release\build") -Recurse -Filter WebView2Loader.dll -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -match 'webview2-com-sys[-\\][^\\]+\\out\\x64\\' } | Select-Object -First 1
if (-not $loader) { throw 'The build finished but WebView2Loader.dll was not found; kopercad.exe would not start.' }
Copy-Item $loader.FullName (Join-Path $next 'WebView2Loader.dll')
Set-Content -Path (Join-Path $next 'BUILD_INFO.txt') -Value "KoperCAD local build $stamp`nSource: $Ref at $commit`nBuilt on this PC with the GNU toolchain."
$current = Join-Path $Experimental 'current'
try { Swap-Build $next $current }
catch { throw "$($_.Exception.Message) Close KoperCAD and run this again." }
$info = @{ built = $stamp; source = 'local'; ref = $Ref; commit = $commit } | ConvertTo-Json -Compress
Set-Content -NoNewline -Path (Join-Path $Experimental 'build-info.json') -Value $info
Write-Host "Done: $Ref at $($commit.Substring(0, 7))."

if (-not $NoLaunch) {
    Start-Process -FilePath (Join-Path $current 'kopercad.exe') -WorkingDirectory $current
}
