# Generates sample images for manual testing in dist/test.
# Run: powershell -NoProfile -ExecutionPolicy Bypass -File scripts/make-test-samples.ps1

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

$out = Join-Path (Join-Path $PSScriptRoot "..") "dist/test"
New-Item -ItemType Directory -Force $out | Out-Null

$bmp = New-Object System.Drawing.Bitmap 400, 240
$g = [System.Drawing.Graphics]::FromImage($bmp)
$bg = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
    (New-Object System.Drawing.Rectangle 0, 0, 400, 240),
    [System.Drawing.Color]::FromArgb(40, 120, 200),
    [System.Drawing.Color]::FromArgb(220, 80, 60),
    45)
$g.FillRectangle($bg, 0, 0, 400, 240)
$font = New-Object System.Drawing.Font "Segoe UI", 28, ([System.Drawing.FontStyle]::Bold)
$white = [System.Drawing.Brushes]::White
$g.DrawString("Morph", $font, $white, 130, 90)
$g.Dispose()

$png = Join-Path $out "sample.png"
$jpg = Join-Path $out "sample.jpg"
$bmpPath = Join-Path $out "sample.bmp"
$bmp.Save($png, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Save($jpg, [System.Drawing.Imaging.ImageFormat]::Jpeg)
$bmp.Save($bmpPath, [System.Drawing.Imaging.ImageFormat]::Bmp)
$bmp.Dispose()

Write-Host "samples written to $out"
Get-ChildItem $out | Select-Object Name, Length
