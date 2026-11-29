<#
.SYNOPSIS
    Generate Android launcher icons from the desktop app icon.

.DESCRIPTION
    Source: crates/app/assets/app-icon-512.png (the same art the desktop window
    uses). Emits legacy mipmap PNGs plus adaptive-icon foregrounds into
    android/app/src/main/res. The legacy icons keep ~14% transparent padding so
    launcher masks do not clip the artwork; adaptive foregrounds use the
    66/108 dp safe zone from the Android icon spec.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts\android\gen-icons.ps1
#>
[CmdletBinding()]
param(
    [string] $Source = "",
    [string] $ResDir = ""
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

$root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
if (-not $Source) { $Source = Join-Path $root "crates\app\assets\app-icon-512.png" }
if (-not $ResDir) { $ResDir = Join-Path $root "android\app\src\main\res" }

$src = [System.Drawing.Bitmap]::FromFile((Resolve-Path $Source).Path)

# Background colour for the adaptive icon: sample near the top centre, which is
# inside the rounded-square plate (the four corners are transparent).
$bg = $src.GetPixel([int]($src.Width / 2), [int]($src.Height * 0.04))
if ($bg.A -lt 16) { $bg = [System.Drawing.Color]::FromArgb(255, 245, 235, 217) }
$bgHex = "#{0:X2}{1:X2}{2:X2}" -f $bg.R, $bg.G, $bg.B
Write-Host "adaptive background: $bgHex"

function Save-Icon {
    param([int] $Size, [double] $ContentRatio, [string] $Path)

    $bmp = New-Object System.Drawing.Bitmap($Size, $Size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)
    $inner = [int]($Size * $ContentRatio)
    $off = [int](($Size - $inner) / 2)
    $g.DrawImage($src, $off, $off, $inner, $inner)
    $g.Dispose()

    $dir = Split-Path -Parent $Path
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

$densities = [ordered]@{ mdpi = 48; hdpi = 72; xhdpi = 96; xxhdpi = 144; xxxhdpi = 192 }
foreach ($name in $densities.Keys) {
    $size = $densities[$name]
    # Legacy icon (Android 7 fallback / launchers that ignore adaptive icons).
    Save-Icon -Size $size -ContentRatio 0.86 -Path (Join-Path $ResDir "mipmap-$name\ic_launcher.png")
    # Adaptive foreground: 108 dp canvas, 66 dp safe zone => 66/108.
    $fgSize = [int]($size * 108 / 48)
    Save-Icon -Size $fgSize -ContentRatio 0.62 -Path (Join-Path $ResDir "mipmap-$name\ic_launcher_foreground.png")
}

$src.Dispose()

$colors = @"
<?xml version="1.0" encoding="utf-8"?>
<resources>
    <!-- Adaptive icon background, sampled from the desktop icon plate. -->
    <color name="ic_launcher_background">$bgHex</color>
</resources>
"@
New-Item -ItemType Directory -Force -Path (Join-Path $ResDir "values") | Out-Null
[System.IO.File]::WriteAllText((Join-Path $ResDir "values\colors.xml"), $colors, (New-Object System.Text.UTF8Encoding($false)))

Write-Host "icons written to $ResDir"
