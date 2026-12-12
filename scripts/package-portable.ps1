# Portable bundle packager for Morph.
#
# Produces a self-contained folder (no system install, no download at first use):
#   dist/Morph/Morph.exe
#   dist/Morph/ffmpeg.exe
#   dist/Morph/LibreOffice/... (soffice.exe, extracted via `msiexec /a`)
# then zips it to dist/Morph-portable.zip, ready to run anywhere / from a USB.
#
# Run from PowerShell on Windows. Downloads happen once, here, not on the user's
# first conversion. URLs are kept in sync with src/converter/tools.rs.

$ErrorActionPreference = "Stop"

$root = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $root

$FFMPEG_URL = "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip"
$LIBREOFFICE_URL = "https://download.documentfoundation.org/libreoffice/stable/25.2.5/win/x86_64/LibreOffice_25.2.5_Win_x86-64.msi"

Write-Host "== building release =="
cargo build --release

$dist = Join-Path $root "dist"
$out  = Join-Path $dist "Morph"
Remove-Item -Recurse -Force $dist -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $out | Out-Null

Write-Host "== app =="
Copy-Item (Join-Path $root "target/release/morph.exe") (Join-Path $out "Morph.exe")

Write-Host "== ffmpeg =="
$ffZip = Join-Path $env:TEMP "morph-ffmpeg.zip"
curl.exe -L --fail -o $ffZip $FFMPEG_URL
$ffDir = Join-Path $env:TEMP "morph-ffmpeg"
Remove-Item -Recurse -Force $ffDir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $ffDir | Out-Null
tar.exe -xf $ffZip -C $ffDir
$ff = Get-ChildItem -Path $ffDir -Recurse -Filter ffmpeg.exe | Select-Object -First 1
Copy-Item $ff.FullName (Join-Path $out "ffmpeg.exe")

Write-Host "== libreoffice (administrative extract, no system install) =="
$msi = Join-Path $env:TEMP "morph-libreoffice.msi"
curl.exe -L --fail -o $msi $LIBREOFFICE_URL
Start-Process msiexec.exe -Wait -ArgumentList "/a `"$msi`" /qn TARGETDIR=`"$out\LibreOffice`""

Write-Host "== zipping =="
$zip = Join-Path $dist "Morph-portable.zip"
Compress-Archive -Path (Join-Path $out "*") -DestinationPath $zip -Force
Write-Host "done: $zip"