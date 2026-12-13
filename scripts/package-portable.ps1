# Portable bundle packager for Morph.
#
# Produces a self-contained folder (no system install, no download at first use):
#   dist/Morph/Morph.exe
#   dist/Morph/ffmpeg.exe
# then zips it to dist/Morph-portable.zip, ready to run anywhere / from a USB.
#
# Microsoft Word cannot be bundled: users need Office installed for document
# conversion (Morph detects it at startup). FFmpeg is downloaded once, here,
# not on the user's first conversion. The URL tracks src/converter/tools.rs.

$ErrorActionPreference = "Stop"

$root = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $root

# Only the latest release lives under stable/; this must track it.
$FFMPEG_URL = "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip"

function Get-File($url, $dest) {
    Write-Host "   downloading $url"
    # Mirror connections reset intermittently; retry and resume (`-C -`).
    for ($i = 1; $i -le 8; $i++) {
        curl.exe -L --fail --silent --show-error -C - -o $dest $url
        if ($LASTEXITCODE -eq 0 -and (Test-Path $dest)) { return }
        Write-Host "   attempt $i failed (exit $LASTEXITCODE); retrying/resuming..."
        Start-Sleep -Seconds 3
    }
    throw "download failed after retries: $url"
}

Write-Host "== building release =="
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$dist = Join-Path $root "dist"
$out  = Join-Path $dist "Morph"
Remove-Item -Recurse -Force $dist -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $out | Out-Null

Write-Host "== app =="
Copy-Item (Join-Path $root "target/release/morph.exe") (Join-Path $out "Morph.exe")

Write-Host "== ffmpeg =="
$ffZip = Join-Path $env:TEMP "morph-ffmpeg.zip"
Get-File $FFMPEG_URL $ffZip
$ffDir = Join-Path $env:TEMP "morph-ffmpeg-extract"
Remove-Item -Recurse -Force $ffDir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $ffDir | Out-Null
tar.exe -xf $ffZip -C $ffDir
$ff = Get-ChildItem -Path $ffDir -Recurse -Filter ffmpeg.exe | Select-Object -First 1
if (-not $ff) { throw "ffmpeg.exe not found in archive" }
Copy-Item $ff.FullName (Join-Path $out "ffmpeg.exe")

Write-Host "== zipping =="
$zip = Join-Path $dist "Morph-portable.zip"
Compress-Archive -Path (Join-Path $out "*") -DestinationPath $zip -Force
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash
$checksum = Join-Path $dist "Morph-portable.sha256"
"$hash  Morph-portable.zip" | Out-File -FilePath $checksum -Encoding ascii
Write-Host "done: $zip"
Write-Host "sha256: $hash"
Write-Host "checksum file: $checksum"
