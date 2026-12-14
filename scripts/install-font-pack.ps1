# Installs the optional KoperCAD font pack, SIL Open Font License 1.1, from the Noto projects:
#   SC      Noto Sans SC (Chinese; other CJK fonts you put in the same folder work too). Default.
#   Hebrew  Noto Sans Hebrew (the letters in the program and in PDFs).
#   Emoji   Noto Emoji (one-colour emoji and symbols in PDFs and in the program).
#   Arabic  Noto Sans Arabic (joined letters in PDFs; the font needs the presentation forms).
#   All     every pack above.
# Any other .ttf, .otf or .ttc file in the folder is used too.
#
# No admin rights: it writes one font file and its licence under %APPDATA%\KoperCAD\fonts (the
# folder KoperCAD reads at start; with KOPERCAD_PROFILE_DIR set, its roaming\KoperCAD\fonts).
# This script is the only thing that contacts the network for this: KoperCAD itself never
# downloads a font. It contacts raw.githubusercontent.com once per file, only when you run it.
#
#   powershell -ExecutionPolicy Bypass -File scripts\install-font-pack.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\install-font-pack.ps1 -Pack Hebrew
#
# Restart KoperCAD afterwards. To remove the pack, delete the folder.
param([ValidateSet("SC", "Hebrew", "Arabic", "Emoji", "All")][string]$Pack = "SC")
$ErrorActionPreference = "Stop"
# Every file is pinned to a commit of its upstream repository (Url) and checked against the SHA-256 of
# that commit's file. If the pinned address fails (a repository moved), the Fallback address on the
# default branch is tried: that file is then only checked for size and format, and the script says so.
# The licence comes before its font, so a failed licence download never leaves a font without one.
$raw = "https://raw.githubusercontent.com"
$cjkC = "f8d157532fbfaeda587e826d4cd5b21a49186f7c"
$hebC = "3d639736161377dd9acf51441dd17e44daea0da4"
$araC = "f1ba474be91d6a5d2cfcc4374bb03cc5f1011088"
$webC = "697036293e33348e51314b5faaf0ae280b42b25d"
$gfC = "97b86ff6f36da243cc5de16185f9e82eebec2970"
function Item($pin, $fallback, $name, $min, $sha) {
    @{ Urls = @($pin, $fallback); Name = $name; MinBytes = $min; Sha256 = $sha }
}
$files = @()
if ($Pack -eq "SC" -or $Pack -eq "All") {
    $files += Item "$raw/notofonts/noto-cjk/$cjkC/Sans/LICENSE" "$raw/notofonts/noto-cjk/main/Sans/LICENSE" "NotoSansSC-LICENSE.txt" 1000 "6a73f9541c2de74158c0e7cf6b0a58ef774f5a780bf191f2d7ec9cc53efe2bf2"
    $files += Item "$raw/notofonts/noto-cjk/$cjkC/Sans/SubsetOTF/SC/NotoSansSC-Regular.otf" "$raw/notofonts/noto-cjk/main/Sans/SubsetOTF/SC/NotoSansSC-Regular.otf" "NotoSansSC-Regular.otf" 1000000 "faa6c9df652116dde789d351359f3d7e5d2285a2b2a1f04a2d7244df706d5ea9"
}
if ($Pack -eq "Emoji" -or $Pack -eq "All") {
    # One-colour outlines: colour emoji are not supported.
    $files += Item "$raw/google/fonts/$gfC/ofl/notoemoji/OFL.txt" "$raw/google/fonts/main/ofl/notoemoji/OFL.txt" "NotoEmoji-LICENSE.txt" 1000 "500bb1ccf43df7bbb522112f9133a52b16e1c35e809632f5d8609b179152de5b"
    $files += Item "$raw/google/fonts/$gfC/ofl/notoemoji/NotoEmoji%5Bwght%5D.ttf" "$raw/google/fonts/main/ofl/notoemoji/NotoEmoji%5Bwght%5D.ttf" "NotoEmoji.ttf" 100000 "de6c18832938afc99caf132b39d6a30a19bac7f2e812e28db2535b4608d27551"
}
if ($Pack -eq "Arabic" -or $Pack -eq "All") {
    # The licence lives in the script's own repository (notofonts/arabic), not next to the built font.
    $files += Item "$raw/notofonts/arabic/$araC/OFL.txt" "$raw/notofonts/arabic/main/OFL.txt" "NotoSansArabic-LICENSE.txt" 1000 "a7a5a25eb188bf1cd96982030d53e23c33485c69b1044a562254226857ee13af"
    $files += Item "$raw/notofonts/notofonts.github.io/$webC/fonts/NotoSansArabic/hinted/ttf/NotoSansArabic-Regular.ttf" "$raw/notofonts/notofonts.github.io/main/fonts/NotoSansArabic/hinted/ttf/NotoSansArabic-Regular.ttf" "NotoSansArabic-Regular.ttf" 20000 "bdff3e5659d67e67def05b33f749683b9376ae819d65d3dd62ac4640b3aaef48"
}
if ($Pack -eq "Hebrew" -or $Pack -eq "All") {
    # Same: the licence is OFL.txt in notofonts/hebrew (the old fonts/NotoSansHebrew/LICENSE address is gone).
    $files += Item "$raw/notofonts/hebrew/$hebC/OFL.txt" "$raw/notofonts/hebrew/main/OFL.txt" "NotoSansHebrew-LICENSE.txt" 1000 "e08036dbb38d9e7a033a721e0ca60befde2ed9d1a8075922dbd3429093dd793b"
    $files += Item "$raw/notofonts/notofonts.github.io/$webC/fonts/NotoSansHebrew/hinted/ttf/NotoSansHebrew-Regular.ttf" "$raw/notofonts/notofonts.github.io/main/fonts/NotoSansHebrew/hinted/ttf/NotoSansHebrew-Regular.ttf" "NotoSansHebrew-Regular.ttf" 20000 "cdefaf8efd47045f6820928eba84db5bed7557539328952b5f828315485e02ee"
}
$root = $env:KOPERCAD_PROFILE_DIR
if ($root) { $dir = Join-Path $root "roaming\KoperCAD\fonts" }
else { $dir = Join-Path $env:APPDATA "KoperCAD\fonts" }
New-Item -ItemType Directory -Force -Path $dir | Out-Null
foreach ($f in $files) {
    $target = Join-Path $dir $f.Name
    $tmp = "$target.part"
    $pinned = $false
    $got = $false
    $lastError = ""
    foreach ($url in $f.Urls) {
        Write-Host "Downloading $url"
        # A half-written file of an earlier failed try or run must never pass for this download.
        Remove-Item -Force -ErrorAction SilentlyContinue $tmp
        $ok = $false
        # A dropped connection ("closed unexpectedly") is common on company networks: retry with backoff.
        # A 404 is final for that address: go straight to the next one.
        for ($try = 1; $try -le 4; $try++) {
            try { Invoke-WebRequest -Uri $url -OutFile $tmp -UseBasicParsing; $ok = $true; break }
            catch {
                $lastError = $_.Exception.Message
                $status = $null
                if ($_.Exception.Response) { $status = [int]$_.Exception.Response.StatusCode }
                if ($status -eq 404 -or $try -eq 4) { Write-Host "  failed: $lastError"; break }
                $wait = 2 * $try * $try
                Write-Host "  failed ($lastError); trying again in $wait s"
                Start-Sleep -Seconds $wait
            }
        }
        if ($ok) { $got = $true; $pinned = ($url -eq $f.Urls[0]); break }
    }
    if (-not $got) { Remove-Item -Force -ErrorAction SilentlyContinue $tmp; throw "Could not download $($f.Name) from any address ($($f.Urls -join ', ')). Last error: $lastError. Nothing installed for it. If your network blocks github.com, download the file by hand into $dir." }
    $len = (Get-Item $tmp).Length
    if ($len -lt $f.MinBytes) { Remove-Item $tmp; throw "$($f.Name) is only $len bytes; not a font. Nothing installed for it." }
    if ($pinned) {
        $hash = (Get-FileHash -Algorithm SHA256 $tmp).Hash.ToLowerInvariant()
        if ($hash -ne $f.Sha256) { Remove-Item $tmp; throw "$($f.Name) does not match its expected SHA-256 (got $hash). Nothing installed for it." }
    } else { Write-Host "  note: used the fallback address; size and format are checked, the SHA-256 is not." }
    if ($f.Name.EndsWith(".otf") -or $f.Name.EndsWith(".ttf")) {
        $magic = [System.Text.Encoding]::ASCII.GetString([System.IO.File]::ReadAllBytes($tmp)[0..3])
        $want = if ($f.Name.EndsWith(".otf")) { @("OTTO") } else { @("true", "$([char]0)$([char]1)$([char]0)$([char]0)") }
        if ($want -notcontains $magic) { Remove-Item $tmp; throw "$($f.Name) is not a font file of the expected kind." }
    }
    Move-Item -Force $tmp $target
    Write-Host ("Saved {0} ({1:N1} MB)" -f $target, ($len / 1MB))
}
Write-Host "Done. Restart KoperCAD to see the new scripts. Any other .ttf, .otf or .ttc file in that folder is used too."
