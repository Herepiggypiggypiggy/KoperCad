# One entry point for the Windows test run. Per user, no admin rights, nothing installed system wide.
#
#   powershell -ExecutionPolicy Bypass -File scripts\windows-test.ps1                  # Quick
#   powershell -ExecutionPolicy Bypass -File scripts\windows-test.ps1 -Mode Install    # installer, update, uninstall
#   powershell -ExecutionPolicy Bypass -File scripts\windows-test.ps1 -Mode Full       # every scenario, hours
#   powershell -ExecutionPolicy Bypass -File scripts\windows-test.ps1 -Mode Soak -SoakHours 20
#
# It downloads the newest build (latest-build branch of the public repository) and the source of the commit
# it was built from (for the scenario files), unpacks both under %LOCALAPPDATA%\KoperCAD-tests, records the
# machine (Windows, GPU and driver, display scale), runs the chosen part, and writes results.json, summary.md,
# the QA reports and screenshots and one zip into the results folder (Documents\KoperCAD-tests\results).
# What each mode proves and what stays manual: docs/testing/windows-test.md.
#
# Modes
#   Quick    machine facts, build and CLI check, start and graphics adapter, curated QA scenarios at 1366x768 and
#            1920x1080, examples built and exported (PDF, xlsx, CSV opened by real Excel when installed),
#            font pack, frame times of the 600-page project when that file is given.
#   Install  per-user installer run silently: no UAC, file association in HKCU only, Start menu entries, update
#            over a running copy, uninstall. Refuses when KoperCAD is already installed for this account unless
#            -IAcceptReplace (the installer shares one uninstall entry, so a test would replace your install).
#   Full     every scenario that is not marked slow at both sizes (the slow ones too with -Slow).
#   Soak     one long GUI session of mixed work for -SoakHours with the memory of kopercad.exe sampled every
#            minute; fails on growth over -SoakGrowthMaxPercent or a stop.
param(
    [ValidateSet('Quick', 'Install', 'Full', 'Soak')][string]$Mode = 'Quick',
    [string]$Out,
    [double]$SoakHours = 1,
    [string]$ScaleProject,
    [string]$AppDir,        # use this folder (kopercad.exe, kopercad-cli.exe) instead of downloading
    [string]$Installer,     # Install mode: use this setup .exe instead of downloading one
    [string]$SourceDir,     # use this checkout (qa\scenarios) instead of downloading the source
    [switch]$Slow,
    [switch]$IAcceptReplace,
    [double]$FrameP95BudgetMs = 33.4,   # whole-frame p95 on a real GPU (provisional until the perf lane sets budgets)
    [double]$SoakGrowthMaxPercent = 25  # working set growth from minute 10 to the end
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$Repo = 'Herepiggypiggypiggy/kopercad'
$Stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$Docs = [Environment]::GetFolderPath('MyDocuments')
if (-not $Out) {
    # Documents can be a network share where the folder does not exist yet: create it, and say so when
    # the share cannot be written and the results go to the local profile instead.
    $base = Join-Path $Docs 'KoperCAD-tests\results'
    try { New-Item -ItemType Directory -Force -Path $base | Out-Null }
    catch {
        $base = Join-Path $env:LOCALAPPDATA 'KoperCAD-tests\results'
        Write-Host "NOTE: $Docs is not writable here; results go to $base"
    }
    $Out = Join-Path $base $Stamp
}
$Work = Join-Path $env:LOCALAPPDATA "KoperCAD-tests\work\$Stamp"
New-Item -ItemType Directory -Force -Path $Out, $Work | Out-Null
$Log = Join-Path $Out 'windows-test.log'
$Results = New-Object System.Collections.ArrayList
$script:AppRoot = $null; $script:Src = $null; $script:BuildInfo = ''

function Say($text) {
    $line = "{0}  {1}" -f (Get-Date -Format 'HH:mm:ss'), $text
    Write-Host $line
    Add-Content -Path $Log -Value $line -Encoding UTF8
}
# status: pass, fail, skip (could not run, with the reason), info
function Record($id, $title, $status, $detail) {
    [void]$Results.Add([pscustomobject]@{ id = $id; title = $title; status = $status; detail = "$detail" })
    Say ("[{0}] {1}: {2}  {3}" -f $status.ToUpper(), $id, $title, $detail)
}
# A body that throws 'SKIP: reason' is recorded as skipped, any other throw as failed.
function Step($id, $title, [scriptblock]$body) {
    try {
        $r = & $body
        Record $id $title 'pass' ($r | Out-String).Trim()
    }
    catch {
        $m = $_.Exception.Message
        if ($m -like 'SKIP:*') { Record $id $title 'skip' $m.Substring(5).Trim() } else { Record $id $title 'fail' $m }
    }
}
function Download($url, $dest) {
    for ($i = 1; $i -le 3; $i++) {
        try { Invoke-WebRequest $url -OutFile $dest -UseBasicParsing; return }
        catch { if ($i -eq 3) { throw "download failed: $url ($($_.Exception.Message))" }; Start-Sleep -Seconds (3 * $i) }
    }
}

# ---- 1. The machine -------------------------------------------------------------------------------
Add-Type -Namespace KC -Name Win -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern uint GetDpiForSystem();
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
'@
[void][KC.Win]::SetProcessDPIAware()
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$gpus = @(Get-CimInstance Win32_VideoController | ForEach-Object { "$($_.Name) (driver $($_.DriverVersion))" })
$scalePct = [math]::Round([KC.Win]::GetDpiForSystem() * 100 / 96)
$screen = "{0}x{1}" -f [KC.Win]::GetSystemMetrics(0), [KC.Win]::GetSystemMetrics(1)
$os = Get-CimInstance Win32_OperatingSystem
$free = [math]::Round((Get-PSDrive ($env:LOCALAPPDATA.Substring(0, 1))).Free / 1GB, 1)
Record 'ENV-01' 'Machine' 'info' ("{0} build {1}; GPU: {2}; screen {3} at {4}% scale; {5} GB free; PowerShell {6}" -f $os.Caption, $os.BuildNumber, ($gpus -join ' | '), $screen, $scalePct, $free, $PSVersionTable.PSVersion)
if ($isAdmin) {
    Record 'ENV-02' 'Runs as a standard user' 'fail' 'this PowerShell is elevated; run it as the normal user so the no-admin result means something'
    Write-Host 'Stopped: start PowerShell normally (not as administrator) and run the script again.'
    exit 2
}
Record 'ENV-02' 'Runs as a standard user' 'pass' ''
if ($free -lt 5) { Record 'ENV-03' 'Disk space' 'fail' "$free GB free, need about 5" }
if ($gpus | Where-Object { $_ -match 'Basic Render|Remote Display|Hyper-V' }) { Record 'ENV-04' 'Real GPU present' 'fail' 'only a software or remote adapter is listed' }

# ---- 2. The build and the source ---------------------------------------------------------------------
if ($Mode -ne 'Install') {
    Step 'BLD-01' 'Newest build downloaded and unpacked' {
        if ($AppDir) { $script:AppRoot = (Resolve-Path $AppDir).Path; return "using $AppDir" }
        $base = "https://github.com/$Repo/raw/latest-build"
        $zip = Join-Path $Work 'kopercad-latest.zip'
        Download "$base/kopercad-latest.zip" $zip
        Download "$base/BUILD_INFO.txt" (Join-Path $Work 'BUILD_INFO.txt')
        $script:AppRoot = Join-Path $Work 'app'
        Expand-Archive -Path $zip -DestinationPath $script:AppRoot -Force
        $script:BuildInfo = (Get-Content (Join-Path $Work 'BUILD_INFO.txt') -TotalCount 3) -join ' / '
        Copy-Item (Join-Path $Work 'BUILD_INFO.txt') $Out
        foreach ($f in 'kopercad.exe', 'kopercad-cli.exe') { if (-not (Test-Path (Join-Path $script:AppRoot $f))) { throw "$f is not in the build" } }
        "$script:BuildInfo; sha256 $((Get-FileHash $zip -Algorithm SHA256).Hash)"
    }
    Step 'BLD-02' 'Source of that commit (scenario files)' {
        if ($SourceDir) { $script:Src = (Resolve-Path $SourceDir).Path; return "using $SourceDir" }
        $ref = 'main'
        $bi = Join-Path $Work 'BUILD_INFO.txt'
        if (Test-Path $bi) {
            $m = Select-String -Path $bi -Pattern '^main ([0-9a-f]{7,40})' | Select-Object -First 1
            if ($m) { $ref = $m.Matches[0].Groups[1].Value }
        }
        $zip = Join-Path $Work 'source.zip'
        Download "https://codeload.github.com/$Repo/zip/$ref" $zip
        Expand-Archive -Path $zip -DestinationPath (Join-Path $Work 'source') -Force
        $script:Src = (Get-ChildItem (Join-Path $Work 'source') -Directory | Select-Object -First 1).FullName
        "scenarios from $ref (the build may also hold open pull requests, so a scenario of one of those can differ)"
    }
}
$Exe = $null; $Cli = $null
if ($script:AppRoot) { $Exe = Join-Path $script:AppRoot 'kopercad.exe'; $Cli = Join-Path $script:AppRoot 'kopercad-cli.exe' }
$Src = $script:Src

# Runs the QA suite, folds its results.json into ours, returns the parsed json (or $null).
function Run-Qa($id, $title, $files, $sizes, [string[]]$extra) {
    $dir = Join-Path $Out "qa-$id"
    $argList = @('qa', 'run') + $files + @('--out', $dir, '--app', $Exe, '--root', $Src)
    foreach ($s in $sizes) { $argList += @('--size', $s) }
    if ($extra) { $argList += $extra }
    Say "kopercad-cli qa run: $(@($files).Count) path(s), sizes $($sizes -join ' ')"
    $p = Start-Process -FilePath $Cli -ArgumentList ($argList | ForEach-Object { '"' + $_ + '"' }) -WorkingDirectory $Src -NoNewWindow -PassThru -Wait -RedirectStandardOutput (Join-Path $Out "$id.stdout.txt") -RedirectStandardError (Join-Path $Out "$id.stderr.txt")
    $rj = Join-Path $dir 'results.json'
    if (-not (Test-Path $rj)) { Record $id $title 'fail' "the runner wrote no results.json (exit $($p.ExitCode)); see $id.stderr.txt"; return $null }
    $j = Get-Content $rj -Raw | ConvertFrom-Json
    $bad = @($j.scenarios | Where-Object { $_.status -ne 'pass' })
    $detail = "{0} runs, {1} not passing, {2} findings, exit {3}" -f @($j.scenarios).Count, $bad.Count, @($j.findings).Count, $p.ExitCode
    if ($bad.Count -gt 0) { $detail += '; first: ' + (($bad | Select-Object -First 5 | ForEach-Object { "$($_.name)@$($_.size)" }) -join ', ') + '; details in ' + $dir + '\report.md' }
    if ($bad.Count -eq 0 -and $p.ExitCode -eq 0) { Record $id $title 'pass' $detail } else { Record $id $title 'fail' $detail }
    return $j
}
function Pick($patterns) {
    $all = Get-ChildItem (Join-Path $Src 'qa\scenarios') -Filter '*.qa'
    $hit = @()
    foreach ($p in $patterns) { $hit += @($all | Where-Object { $_.Name -like $p }) }
    return @($hit | Sort-Object FullName -Unique | ForEach-Object { $_.FullName })
}
function Stop-App($p) {
    if (-not $p.HasExited) { [void]$p.CloseMainWindow(); [void]$p.WaitForExit(6000) }
    if (-not $p.HasExited) { Stop-Process $p -Force; return $false }
    return $true
}

# ---- 3. Modes -----------------------------------------------------------------------------------------------
if ($Mode -eq 'Quick' -or $Mode -eq 'Full') {
    Step 'CLI-01' 'kopercad-cli runs on Windows' { $ErrorActionPreference = 'Continue'; $all = @(& $Cli --help 2>&1); $v = $all | Select-Object -First 1; if ($LASTEXITCODE -ne 0) { throw "exit $LASTEXITCODE" }; "$v" }
    Step 'APP-01' 'Starts, names its graphics adapter, closes on request' {
        $prof = Join-Path $Work 'profile-start'
        $env:KOPERCAD_PROFILE_DIR = $prof
        try {
            $p = Start-Process $Exe -PassThru
            Start-Sleep -Seconds 12
            if ($p.HasExited) { throw "exited at once with code $($p.ExitCode)" }
            $title = $p.MainWindowTitle
            $closed = Stop-App $p
        }
        finally { Remove-Item Env:KOPERCAD_PROFILE_DIR -ErrorAction SilentlyContinue }
        $logs = Get-ChildItem $prof -Recurse -Filter '*.log' -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1
        $line = $null
        if ($logs) { $line = Select-String -Path $logs.FullName -Pattern 'Using graphics adapter' | Select-Object -First 1 }
        if (-not $closed) { throw "did not close when asked (window title '$title')" }
        if (-not $line) { throw "window title '$title', but no 'Using graphics adapter' line in a log under $prof" }
        # Only the adapter the app selected counts: the log also lists every adapter it found, Microsoft Basic Render Driver included.
        if ($line.Line -match 'Basic Render|llvmpipe|WARP|software|Microsoft Basic') { throw "software adapter: $($line.Line.Trim())" }
        $line.Line.Trim()
    }
    Step 'CLI-02' 'Examples build and export (PDF, xlsx, CSV) on Windows paths' {
        $ErrorActionPreference = 'Continue'  # native stderr must not become a terminating error in Windows PowerShell 5.1
        $dir = Join-Path $Work 'exports with spaces'; New-Item -ItemType Directory -Force -Path $dir | Out-Null
        $n = 0
        foreach ($id in 'motor-starter', 'pump-station', 'conveyor-line') {
            $proj = Join-Path $dir "$id.kopercad"
            & $Cli example build $id -o $proj *>&1 | Out-File -Append -Encoding utf8 -FilePath $Log; if ($LASTEXITCODE -ne 0) { throw "example build $id exit $LASTEXITCODE" }
            & $Cli export pdf $proj -o (Join-Path $dir "$id.pdf") *>&1 | Out-File -Append -Encoding utf8 -FilePath $Log; if ($LASTEXITCODE -ne 0) { throw "export pdf $id exit $LASTEXITCODE" }
            & $Cli export reports $proj -o (Join-Path $dir "$id.xlsx") *>&1 | Out-File -Append -Encoding utf8 -FilePath $Log; if ($LASTEXITCODE -ne 0) { throw "export reports $id exit $LASTEXITCODE" }
            foreach ($f in "$id.pdf", "$id.xlsx") { if ((Get-Item (Join-Path $dir $f)).Length -lt 1000) { throw "$f is empty" } }
            $n++
        }
        & $Cli export devices (Join-Path $dir 'motor-starter.kopercad') -o (Join-Path $dir 'devices.csv') --delimiter ';' *>&1 | Out-File -Append -Encoding utf8 -FilePath $Log
        if ($LASTEXITCODE -ne 0) { throw "export devices exit $LASTEXITCODE" }
        Copy-Item $dir (Join-Path $Out 'exports') -Recurse -Force
        "$n examples built, each exported to PDF and xlsx; CSV written"
    }
    Step 'XLS-01' 'Real Excel opens the CSV and the xlsx' {
        $csv = Join-Path $Out 'exports\devices.csv'
        if (-not (Test-Path $csv)) { throw 'SKIP: CLI-02 wrote no CSV' }
        $excel = $null
        try { $excel = New-Object -ComObject Excel.Application } catch { throw 'SKIP: Excel is not installed or not registered for COM' }
        try {
            $excel.Visible = $false; $excel.DisplayAlerts = $false
            $wb = $excel.Workbooks.Open($csv)
            $cols = $wb.Worksheets.Item(1).UsedRange.Columns.Count; $rows = $wb.Worksheets.Item(1).UsedRange.Rows.Count
            $firstTag = [string]$wb.Worksheets.Item(1).Cells.Item(2, 1).Value2
            $wb.Close($false)
            $wb = $excel.Workbooks.Open((Join-Path $Out 'exports\motor-starter.xlsx'))
            $sheets = $wb.Worksheets.Count; $wb.Close($false)
        }
        finally { $excel.Quit() }
        if ($cols -lt 2) { throw "Excel read the CSV as $cols column (separator or encoding wrong)" }
        "CSV $rows rows x $cols columns (first cell '$firstTag'), xlsx $sheets sheets"
    }
    Step 'FNT-01' 'Font pack installs per user (scripts\install-font-pack.ps1)' {
        $ErrorActionPreference = 'Continue'
        $tmp = Join-Path $Work 'fontprofile'; $env:KOPERCAD_PROFILE_DIR = $tmp
        try { & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $Src 'scripts\install-font-pack.ps1') -Pack Hebrew *>&1 | Out-File -Append -Encoding utf8 -FilePath $Log; if ($LASTEXITCODE -ne 0) { throw "exit $LASTEXITCODE" } }
        finally { Remove-Item Env:KOPERCAD_PROFILE_DIR -ErrorAction SilentlyContinue }
        $f = @(Get-ChildItem $tmp -Recurse -Include *.ttf, *.otf -ErrorAction SilentlyContinue)
        if ($f.Count -eq 0) { throw "no font file under $tmp" }
        "$($f.Count) font file(s)"
    }
    if ($Mode -eq 'Quick') {
        $files = Pick @('01-*', '02-workspaces*', '03-menus*', '04-command-search*', '05-*', '08-*', '20-regressions*', '30-heat-cabinet*',
            '*escape*', '*f10*', '620-*', '1149-*', '21041-*', '7395-*', '21501-*', '21504-*', '50-3d-heat*')
        # 21504 forces display scale 1.25 with a Linux-only variable (WINIT_X11_SCALE_FACTOR); on Windows the
        # screen's own scale applies, so the scenario can only pass on a 125 % screen.
        if ($scalePct -ne 125) { $files = @($files | Where-Object { $_ -notlike '*21504-*' }); Say "Quick: skipping 21504 (needs a 125 % screen, this one is $scalePct %)" }
        Say "Quick: $($files.Count) scenario files"
        [void](Run-Qa 'QA-QUICK' 'Curated scenarios at 1366x768 and 1920x1080' $files @('1366x768', '1920x1080') @())
    }
    else {
        $extra = @(); if ($Slow) { $extra += '--slow' }
        [void](Run-Qa 'QA-FULL' 'Every scenario' @((Join-Path $Src 'qa\scenarios')) @('1366x768', '1920x1080') $extra)
    }
    # Frame times need the generated 600-page project, which is not shipped.
    $scale = $ScaleProject
    if (-not $scale) { $c = Join-Path $Src 'target\scale600.novo'; if (Test-Path $c) { $scale = $c } }
    if ($scale) {
        $dst = Join-Path $Src 'target\scale600.novo'
        New-Item -ItemType Directory -Force -Path (Join-Path $Src 'target') | Out-Null
        if ((Resolve-Path $scale).Path -ne $dst) { Copy-Item $scale $dst -Force }
        $j = Run-Qa 'PERF-01' 'Frame times on the 600-page project (real GPU)' (Pick @('21077-*')) @('1920x1080') @('--slow')
        if ($j) {
            $notes = @($j.scenarios | ForEach-Object { $_.steps } | Where-Object { $_.note } | ForEach-Object { $_.note })
            foreach ($n in $notes) {
                $m = [regex]::Match($n, 'whole frame [\d.]+ mean, [\d.]+ median, ([\d.]+) p95')
                if ($m.Success -and [double]$m.Groups[1].Value -gt $FrameP95BudgetMs) { Record 'PERF-02' 'Frame budget' 'fail' "p95 $($m.Groups[1].Value) ms over $FrameP95BudgetMs ms: $n" }
            }
            Record 'PERF-03' 'Frame times recorded' 'info' ($notes -join ' || ')
        }
    }
    else { Record 'PERF-01' 'Frame times on the 600-page project' 'skip' 'target\scale600.novo is not shipped: pass -ScaleProject <file> (written by scripts/qa-generate.sh on a machine with Rust)' }
}

if ($Mode -eq 'Soak') {
    $secs = [int]($SoakHours * 3600)
    $cycles = [math]::Max(3, [int]([math]::Ceiling($secs / 40)))  # one cycle of the block below is about 40 s
    $sc = New-Object System.Text.StringBuilder
    foreach ($l in @('@title Soak: mixed work in one session', '@area Soak', '@sizes 1920x1080', '@slow', 'open_starter_example', 'wait 20')) { [void]$sc.AppendLine($l) }
    for ($i = 0; $i -lt $cycles; $i++) {
        foreach ($l in @('click_text Cabinet #1', 'wait 30', 'click_text 3D', 'wait 60', 'frame_stats none 30', 'click_text Reports #2', 'wait 30',
                'click_text Schematic', 'wait 30', 'key ctrl+z', 'key ctrl+y', 'wait 30')) { [void]$sc.AppendLine($l) }
        if ($i % 10 -eq 0) { [void]$sc.AppendLine('check_layout') }
    }
    $scDir = Join-Path $Work 'soak'; New-Item -ItemType Directory -Force -Path $scDir | Out-Null
    $scFile = Join-Path $scDir '99999-soak.qa'; [IO.File]::WriteAllText($scFile, $sc.ToString(), (New-Object Text.UTF8Encoding $false))  # no BOM: the scenario parser does not skip one
    $samples = Join-Path $Out 'soak-memory.csv'; 'time,minutes,workingset_mb,private_mb,handles' | Set-Content $samples
    $job = Start-Job -ScriptBlock {
        param($samples, $t0, $secs)
        while (((Get-Date) - $t0).TotalSeconds -lt ($secs * 2 + 900)) {
            Get-Process kopercad -ErrorAction SilentlyContinue | ForEach-Object {
                '{0},{1:N1},{2:N0},{3:N0},{4}' -f (Get-Date -Format s), ((Get-Date) - $t0).TotalMinutes, ($_.WorkingSet64 / 1MB), ($_.PrivateMemorySize64 / 1MB), $_.HandleCount | Add-Content $samples
            }
            Start-Sleep -Seconds 60
        }
    } -ArgumentList $samples, (Get-Date), $secs
    [void](Run-Qa 'SOAK-01' "GUI soak, about $SoakHours h of mixed work in one session" @($scFile) @('1920x1080') @('--slow'))
    Stop-Job $job -ErrorAction SilentlyContinue; Remove-Job $job -Force -ErrorAction SilentlyContinue
    $rows = @(Import-Csv $samples)
    $ref = $rows | Where-Object { [double]$_.minutes -ge 10 } | Select-Object -First 1
    if ($rows.Count -ge 12 -and $ref) {
        $last = $rows[-1]
        $growth = ([double]$last.workingset_mb / [double]$ref.workingset_mb - 1) * 100
        $s = 'pass'; if ($growth -gt $SoakGrowthMaxPercent) { $s = 'fail' }
        Record 'SOAK-02' 'Memory growth after warm-up' $s ("{0:N0} MB at minute {1:N0} to {2:N0} MB at minute {3:N0} ({4:N1} %, limit {5} %)" -f [double]$ref.workingset_mb, [double]$ref.minutes, [double]$last.workingset_mb, [double]$last.minutes, $growth, $SoakGrowthMaxPercent)
    }
    else { Record 'SOAK-02' 'Memory growth after warm-up' 'skip' "only $($rows.Count) memory samples (run is shorter than 10 minutes or the app did not start)" }
}

if ($Mode -eq 'Install') {
    $uninstKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{AEB465B9-04F0-475B-AD7F-091D638587B5}_is1'
    $dir = Join-Path $env:LOCALAPPDATA 'Programs\KoperCAD'
    if (((Test-Path $uninstKey) -or (Test-Path $dir)) -and -not $IAcceptReplace) {
        Record 'INS-00' 'Clean account' 'skip' 'KoperCAD is already installed for this user; the installer shares one uninstall entry, so this test would replace and then remove it. Re-run with -IAcceptReplace, or use a fresh Windows account.'
    }
    else {
        $setup = Join-Path $Work 'setup.exe'
        $silent = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART')
        Step 'INS-01' 'Installer available, checksum matches' {
            if ($Installer) { Copy-Item (Resolve-Path $Installer).Path $setup; return "using $Installer" }
            # Public, no sign-in: the experimental pre-release carries KoperCAD-setup.exe once the "Windows installer"
            # workflow was started on main (release candidate installers are drafts, which anonymous users cannot see).
            $base = "https://github.com/$Repo/releases/download/experimental"
            try { Download "$base/KoperCAD-setup.exe" $setup } catch { Remove-Item $setup -ErrorAction SilentlyContinue; throw "SKIP: no public installer: $base/KoperCAD-setup.exe is missing. Start the 'Windows installer' workflow on main, or pass -Installer <path>." }
            try {
                $t = Join-Path $Work 'setup.sha256'; Download "$base/KoperCAD-setup.exe.sha256" $t
                $want = ((Get-Content $t -TotalCount 1) -split '\s+')[0]
                if ((Get-FileHash $setup -Algorithm SHA256).Hash -ne $want.ToUpper()) { throw 'SHA-256 differs' }
            } catch { if ($_.Exception.Message -eq 'SHA-256 differs') { throw }; "downloaded; no checksum file to compare" }
        }
        if (-not (Test-Path $setup)) {
            # Nothing below can say anything true without the installer: do not inspect an existing install.
            foreach ($r in @(@('INS-02', 'Silent per-user install'), @('INS-03', 'File association in HKCU only'), @('INS-04', 'Start menu entries'), @('INS-05', 'Installed copy starts'), @('INS-06', 'Update over a running copy'), @('INS-07', 'Uninstall'), @('INS-08', 'Remove user data'))) {
                Record $r[0] $r[1] 'skip' 'no installer to test (see INS-01)'
            }
        }
        else {
        Step 'INS-02' 'Silent per-user install: no UAC, finishes, files in the profile' {
            $p = Start-Process $setup -ArgumentList ($silent + '/TASKS=associate', "/LOG=$Out\installer.log") -PassThru
            if (-not $p.WaitForExit(180000)) { Stop-Process $p -Force; throw 'did not finish in 3 minutes (a UAC prompt waiting for a click looks like this)' }
            if ($p.ExitCode -ne 0) { throw "installer exit code $($p.ExitCode)" }
            if (-not (Test-Path (Join-Path $dir 'kopercad.exe'))) { throw "no kopercad.exe under $dir" }
            'installed under %LOCALAPPDATA%\Programs\KoperCAD'
        }
        $installed = Test-Path (Join-Path $dir 'kopercad.exe')
        if (-not $installed) {
            foreach ($r in @(@('INS-03', 'File association in HKCU only'), @('INS-04', 'Start menu entries'), @('INS-05', 'Installed copy starts'), @('INS-06', 'Update over a running copy'), @('INS-07', 'Uninstall'), @('INS-08', 'Remove user data'))) {
                Record $r[0] $r[1] 'skip' 'INS-02 did not install, so there is nothing of this run to inspect'
            }
        }
        else {
        Step 'INS-03' 'File association is in HKCU only' {
            $o = (Get-ItemProperty 'HKCU:\Software\Classes\.kopercad' -ErrorAction Stop).'(default)'
            if ($o -ne 'KoperCAD.Project') { throw "HKCU .kopercad is '$o'" }
            $cmd = (Get-ItemProperty 'HKCU:\Software\Classes\KoperCAD.Project\shell\open\command').'(default)'
            if ($cmd -notmatch 'kopercad\.exe') { throw "open command is $cmd" }
            if (Test-Path 'HKLM:\Software\Classes\KoperCAD.Project') { throw 'a machine-wide HKLM key exists' }
            $cmd
        }
        Step 'INS-04' 'Start menu entries; no old product name left' {
            $m = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
            foreach ($n in 'KoperCAD.lnk', 'KoperCAD (safe graphics).lnk') { if (-not (Test-Path (Join-Path $m $n))) { throw "$n missing" } }
            if (Test-Path (Join-Path $m 'NovoElectric.lnk')) { throw 'NovoElectric.lnk is still there' }
            if (Test-Path (Join-Path $dir 'novoelectric.exe')) { throw 'novoelectric.exe is still in the install folder' }
        }
        Step 'INS-05' 'Installed copy starts; safe-graphics entry starts' {
            $out = @()
            foreach ($flags in @(@(), @("--safe-graphics"))) {
                $exe = Join-Path $dir 'kopercad.exe'
                # Start-Process throws on an empty -ArgumentList in PowerShell 5.1.
                if ($flags.Count -gt 0) { $p = Start-Process $exe -ArgumentList $flags -PassThru }
                else { $p = Start-Process $exe -PassThru }
                Start-Sleep -Seconds 12
                if ($p.HasExited) { throw "exited with $($p.ExitCode) (arguments: $($flags -join ' '))" }
                $out += "'" + $p.MainWindowTitle + "'"
                if (-not (Stop-App $p)) { throw 'did not close when asked' }
            }
            "window titles $($out -join ', ')"
        }
        # Files that are not the program's, and projects, in every data folder: the update and the
        # silent uninstall below must leave all of them. The names are unique to this run.
        $canaries = foreach ($base in (Join-Path $env:LOCALAPPDATA 'KoperCAD'), (Join-Path $env:LOCALAPPDATA 'NovoElectric'), (Join-Path $env:APPDATA 'KoperCAD'), (Join-Path $env:APPDATA 'NovoElectric')) {
            New-Item -ItemType Directory -Force $base | Out-Null
            foreach ($n in "not-kopercad-$Stamp.bin", "my-plant-$Stamp.kopercad") {
                $f = Join-Path $base $n; Set-Content $f 'keep me'; $f
            }
        }
        function Test-Canaries($after) { foreach ($f in $canaries) { if (-not (Test-Path $f)) { throw "$after removed $f" } } }
        Step 'INS-06' 'Update over a running copy closes it and replaces the files' {
            $p = Start-Process (Join-Path $dir 'kopercad.exe') -PassThru; Start-Sleep -Seconds 8
            $q = Start-Process $setup -ArgumentList ($silent + '/CLOSEAPPLICATIONS', "/LOG=$Out\installer-update.log") -PassThru
            if (-not $q.WaitForExit(180000)) { Stop-Process $q -Force; throw 'update did not finish' }
            if ($q.ExitCode -ne 0) { throw "update exit code $($q.ExitCode)" }
            Start-Sleep -Seconds 3
            if (-not $p.HasExited) { Stop-Process $p -Force; throw 'the running copy was not closed by the update' }
            if (-not (Test-Path (Join-Path $dir 'kopercad.exe'))) { throw 'kopercad.exe missing after update' }
            Test-Canaries 'the update'
            'running copy closed, files replaced, data kept'
        }
        Step 'INS-08' 'Removing user data takes only what the program made' {
            $l = Join-Path $Work 'ud-local'; $r = Join-Path $Work 'ud-roaming'
            $ours = (Join-Path $l 'KoperCAD\logs\kopercad.log'), (Join-Path $r 'KoperCAD\keymap.txt')
            $keep = (Join-Path $l 'KoperCAD\mine.bin'), (Join-Path $l 'KoperCAD\logs\my.kopercad'), (Join-Path $l 'NovoElectric\tool.exe'), (Join-Path $r 'KoperCAD\mine.bin'), (Join-Path $r 'KoperCAD\parts.json')
            foreach ($f in $ours + $keep) { New-Item -ItemType Directory -Force (Split-Path $f) | Out-Null; Set-Content $f 'x' }
            & (Join-Path $dir 'kopercad-cli.exe') remove-user-data --local $l --roaming $r | Out-Null
            if ($LASTEXITCODE -ne 0) { throw "remove-user-data exit code $LASTEXITCODE" }
            foreach ($f in $ours) { if (Test-Path $f) { throw "left behind: $f" } }
            foreach ($f in $keep) { if (-not (Test-Path $f)) { throw "removed: $f" } }
            'own files removed, others kept'
        }
        Step 'INS-07' 'Uninstall removes the program and the HKCU keys' {
            $p = Start-Process (Join-Path $dir 'unins000.exe') -ArgumentList $silent -PassThru
            if (-not $p.WaitForExit(120000)) { Stop-Process $p -Force; throw 'uninstall did not finish' }
            Start-Sleep -Seconds 3
            if (Test-Path (Join-Path $dir 'kopercad.exe')) { throw 'kopercad.exe is still there' }
            if (Test-Path 'HKCU:\Software\Classes\KoperCAD.Project') { throw 'association key left behind' }
            if (Test-Path (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\KoperCAD.lnk')) { throw 'Start menu entry left behind' }
            Test-Canaries 'the silent uninstall'
        }
        $canaries | Remove-Item -Force -ErrorAction SilentlyContinue
        }
        }
    }
}

# ---- 4. Report ----------------------------------------------------------------------------------------------------
$manual = @(
    'Look and feel with your own eyes: spacing, colours, anything clunky. The script only checks layout rules.',
    'One real job end to end in KoperCAD (readiness plan exit criterion 1). Needs you.',
    "Display scale: this run was at $scalePct %. To cover 125, 150 or 200 %: change Windows scale, sign out and in, run Quick again.",
    'Real keyboard: F10, Escape and Alt from a physical keyboard (the scenarios send keys in-process).',
    'Browser download of the zip or setup: SmartScreen and antivirus on a file marked from the internet.',
    'Installer wizard pages and the uninstall data question (the silent run skips both).',
    'Third-party sources that need your accounts or licences: supplier browser, PARTcommunity, RiTherm, openEMS.'
)
$failed = @($Results | Where-Object { $_.status -eq 'fail' })
$skipped = @($Results | Where-Object { $_.status -eq 'skip' })
$passed = @($Results | Where-Object { $_.status -eq 'pass' })
$md = New-Object System.Text.StringBuilder
[void]$md.AppendLine("# KoperCAD Windows test run $Stamp, mode $Mode")
[void]$md.AppendLine('')
[void]$md.AppendLine("Build: $($script:BuildInfo)")
$head = 'no failures'; if ($failed.Count -gt 0) { $head = "$($failed.Count) failed" }
[void]$md.AppendLine("Result: **$head**, $($skipped.Count) skipped (reason in the table), $($passed.Count) passed.")
[void]$md.AppendLine('')
[void]$md.AppendLine('| Id | Check | Result | Detail |'); [void]$md.AppendLine('|---|---|---|---|')
foreach ($r in $Results) { [void]$md.AppendLine("| $($r.id) | $($r.title) | $($r.status) | $(($r.detail -replace '\|', '/') -replace "`r?`n", ' ') |") }
[void]$md.AppendLine(''); [void]$md.AppendLine('## Still for you (docs/testing/windows-test.md has the checklist)')
foreach ($m in $manual) { [void]$md.AppendLine("- $m") }
Set-Content (Join-Path $Out 'summary.md') $md.ToString() -Encoding UTF8
$Results | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $Out 'results.json') -Encoding UTF8
$zipPath = Join-Path (Split-Path $Out -Parent) "KoperCAD-windows-test-$Mode-$Stamp.zip"
try { Compress-Archive -Path "$Out\*" -DestinationPath $zipPath -Force; Say "zip: $zipPath" } catch { Say "could not zip: $($_.Exception.Message)" }
Say "summary: $Out\summary.md"
if (-not $env:KOPERCAD_KEEP_WORK) { Remove-Item -Recurse -Force $Work -ErrorAction SilentlyContinue }
if ($failed.Count -gt 0) { exit 1 } else { exit 0 }
