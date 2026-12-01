# Installs the optional KoperCAD font pack: Noto Sans SC (Chinese; other CJK fonts you
# put in the same folder work too), SIL Open Font License 1.1, from the Noto CJK project.
#
# No admin rights: it writes one font file and its licence under %APPDATA%\KoperCAD\fonts (the
# folder KoperCAD reads at start; with KOPERCAD_PROFILE_DIR set, its roaming\KoperCAD\fonts).
# This script is the only thing that contacts the network for this: KoperCAD itself never
# downloads a font. It contacts github.com once per file, only when you run it.
#
#   powershell -ExecutionPolicy Bypass -File scripts\install-font-pack.ps1
#
# Restart KoperCAD afterwards. To remove the pack, delete the folder.
$ErrorActionPreference = "Stop"
$base = "https://github.com/notofonts/noto-cjk/raw/main/Sans"
$files = @(
    @{ Url = "$base/SubsetOTF/SC/NotoSansSC-Regular.otf"; Name = "NotoSansSC-Regular.otf"; MinBytes = 1000000 },
    @{ Url = "$base/LICENSE"; Name = "NotoSansSC-LICENSE.txt"; MinBytes = 1000 }
)
$root = $env:KOPERCAD_PROFILE_DIR
if ($root) { $dir = Join-Path $root "roaming\KoperCAD\fonts" }
else { $dir = Join-Path $env:APPDATA "KoperCAD\fonts" }
New-Item -ItemType Directory -Force -Path $dir | Out-Null
foreach ($f in $files) {
    $target = Join-Path $dir $f.Name
    $tmp = "$target.part"
    Write-Host "Downloading $($f.Url)"
    Invoke-WebRequest -Uri $f.Url -OutFile $tmp -UseBasicParsing
    $len = (Get-Item $tmp).Length
    if ($len -lt $f.MinBytes) { Remove-Item $tmp; throw "$($f.Name) is only $len bytes; not a font. Nothing installed for it." }
    if ($f.Name.EndsWith(".otf")) {
        $magic = [System.Text.Encoding]::ASCII.GetString([System.IO.File]::ReadAllBytes($tmp)[0..3])
        if ($magic -ne "OTTO") { Remove-Item $tmp; throw "$($f.Name) is not an OpenType font file." }
    }
    Move-Item -Force $tmp $target
    Write-Host ("Saved {0} ({1:N1} MB)" -f $target, ($len / 1MB))
}
Write-Host "Done. Restart KoperCAD to see Chinese text. Any other .ttf, .otf or .ttc file in that folder is used too."
