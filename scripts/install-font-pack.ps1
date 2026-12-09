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
# downloads a font. It contacts github.com once per file, only when you run it.
#
#   powershell -ExecutionPolicy Bypass -File scripts\install-font-pack.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\install-font-pack.ps1 -Pack Hebrew
#
# Restart KoperCAD afterwards. To remove the pack, delete the folder.
param([ValidateSet("SC", "Hebrew", "Arabic", "Emoji", "All")][string]$Pack = "SC")
$ErrorActionPreference = "Stop"
$cjk = "https://github.com/notofonts/noto-cjk/raw/main/Sans"
$noto = "https://github.com/notofonts/notofonts.github.io/raw/main/fonts"
# The licence comes before its font, so a failed licence download never leaves a font without one.
$files = @()
if ($Pack -eq "SC" -or $Pack -eq "All") {
    $files += @{ Url = "$cjk/LICENSE"; Name = "NotoSansSC-LICENSE.txt"; MinBytes = 1000 }
    $files += @{ Url = "$cjk/SubsetOTF/SC/NotoSansSC-Regular.otf"; Name = "NotoSansSC-Regular.otf"; MinBytes = 1000000 }
}
if ($Pack -eq "Emoji" -or $Pack -eq "All") {
    # Not yet tried against the live site from a Windows machine. One-colour outlines: colour emoji are not supported.
    $files += @{ Url = "https://github.com/google/fonts/raw/main/ofl/notoemoji/OFL.txt"; Name = "NotoEmoji-LICENSE.txt"; MinBytes = 1000 }
    $files += @{ Url = "https://github.com/google/fonts/raw/main/ofl/notoemoji/NotoEmoji%5Bwght%5D.ttf"; Name = "NotoEmoji.ttf"; MinBytes = 100000 }
}
if ($Pack -eq "Arabic" -or $Pack -eq "All") {
    # Not yet tried against the live site from a Windows machine.
    $files += @{ Url = "$noto/NotoSansArabic/LICENSE"; Name = "NotoSansArabic-LICENSE.txt"; MinBytes = 1000 }
    $files += @{ Url = "$noto/NotoSansArabic/hinted/ttf/NotoSansArabic-Regular.ttf"; Name = "NotoSansArabic-Regular.ttf"; MinBytes = 20000 }
}
if ($Pack -eq "Hebrew" -or $Pack -eq "All") {
    # Not yet tried against the live site from a Windows machine: a wrong address stops here with a clear message.
    $files += @{ Url = "$noto/NotoSansHebrew/LICENSE"; Name = "NotoSansHebrew-LICENSE.txt"; MinBytes = 1000 }
    $files += @{ Url = "$noto/NotoSansHebrew/hinted/ttf/NotoSansHebrew-Regular.ttf"; Name = "NotoSansHebrew-Regular.ttf"; MinBytes = 20000 }
}
$root = $env:KOPERCAD_PROFILE_DIR
if ($root) { $dir = Join-Path $root "roaming\KoperCAD\fonts" }
else { $dir = Join-Path $env:APPDATA "KoperCAD\fonts" }
New-Item -ItemType Directory -Force -Path $dir | Out-Null
foreach ($f in $files) {
    $target = Join-Path $dir $f.Name
    $tmp = "$target.part"
    Write-Host "Downloading $($f.Url)"
    # A dropped connection ("closed unexpectedly") is common on company networks: retry with backoff.
    for ($try = 1; $try -le 4; $try++) {
        try { Invoke-WebRequest -Uri $f.Url -OutFile $tmp -UseBasicParsing; break }
        catch {
            if ($try -eq 4) { throw "Could not download $($f.Url) after 4 tries: $($_.Exception.Message)" }
            $wait = 2 * $try * $try
            Write-Host "  failed ($($_.Exception.Message)); trying again in $wait s"
            Start-Sleep -Seconds $wait
        }
    }
    $len = (Get-Item $tmp).Length
    if ($len -lt $f.MinBytes) { Remove-Item $tmp; throw "$($f.Name) is only $len bytes; not a font. Nothing installed for it." }
    if ($f.Name.EndsWith(".otf") -or $f.Name.EndsWith(".ttf")) {
        $magic = [System.Text.Encoding]::ASCII.GetString([System.IO.File]::ReadAllBytes($tmp)[0..3])
        $want = if ($f.Name.EndsWith(".otf")) { @("OTTO") } else { @("true", "$([char]0)$([char]1)$([char]0)$([char]0)") }
        if ($want -notcontains $magic) { Remove-Item $tmp; throw "$($f.Name) is not a font file of the expected kind." }
    }
    Move-Item -Force $tmp $target
    Write-Host ("Saved {0} ({1:N1} MB)" -f $target, ($len / 1MB))
}
Write-Host "Done. Restart KoperCAD to see the new scripts. Any other .ttf, .otf or .ttc file in that folder is used too."
