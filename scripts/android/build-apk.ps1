#Requires -Version 5.1
<#
.SYNOPSIS
    Build a signed, installable menghunote Android APK without Gradle.

.DESCRIPTION
    ADR 0036 P0 host package. Uses the locally installed SDK tools directly
    (javac -> d8 -> aapt2 link -> inject classes.dex + arm64 .so -> sign-apk.ps1),
    so the build is fully offline and reproducible. No Gradle / AGP / network.

.EXAMPLE
    . scripts\android\env.ps1
    cargo build --target aarch64-linux-android -p menghunote-android-bridge --release
    powershell -ExecutionPolicy Bypass -File scripts\android\build-apk.ps1 -Install

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts\android\build-apk.ps1 -BuildRust -Configuration Release -Install
#>
[CmdletBinding()]
param(
    [ValidateSet("Debug", "Release")]
    [string] $Configuration = "Release",
    [string] $BuildTools = "35.0.1",
    [string] $Platform = "android-34",
    [string] $NdkVersion = "28.0.12674087",
    [switch] $BuildRust,
    [switch] $NoStrip,
    [switch] $Install
)

$ErrorActionPreference = "Stop"

$root      = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$androidDir = Join-Path $root "android"
$work      = Join-Path $androidDir "build"
$classes   = Join-Path $work "classes"
$dexDir    = Join-Path $work "dex"
$outDir    = Join-Path $work "out"

if (-not $env:JAVA_HOME) {
    $env:JAVA_HOME = "D:\ProgramFiles\AndroidStudio\jbr"
}
if (-not $env:ANDROID_HOME) {
    $env:ANDROID_HOME = Join-Path $env:LOCALAPPDATA "Android\Sdk"
}
# javac / java / keytool are used by d8.bat and apksigner.bat.
$env:PATH = "$env:JAVA_HOME\bin;$env:PATH"

$bt         = Join-Path $env:ANDROID_HOME "build-tools\$BuildTools"
$aapt2      = Join-Path $bt "aapt2.exe"
$d8         = Join-Path $bt "d8.bat"
$javac      = Join-Path $env:JAVA_HOME "bin\javac.exe"
$androidJar = Join-Path $env:ANDROID_HOME "platforms\$Platform\android.jar"

foreach ($tool in @($aapt2, $d8, $javac, $androidJar)) {
    if (-not (Test-Path $tool)) { throw "Missing tool: $tool" }
}

if ($BuildRust) {
    Write-Host "[0/6] cargo build (aarch64-linux-android) ..."
    . (Join-Path $PSScriptRoot "env.ps1")
    $cargoArgs = @("build", "--target", "aarch64-linux-android", "-p", "menghunote-android-bridge")
    if ($Configuration -eq "Release") { $cargoArgs += "--release" }
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
}

$targetCfg = if ($Configuration -eq "Release") { "release" } else { "debug" }
$so = Join-Path $root "target\aarch64-linux-android\$targetCfg\libmenghunote_android.so"
if (-not (Test-Path $so)) {
    throw "JNI library not found: $so`nRun: . scripts\android\env.ps1 ; cargo build --target aarch64-linux-android -p menghunote-android-bridge --release`n(or pass -BuildRust)"
}

foreach ($dir in @($classes, $dexDir, $outDir)) {
    if (Test-Path $dir) { Remove-Item -LiteralPath $dir -Recurse -Force }
    New-Item -ItemType Directory -Path $dir -Force | Out-Null
}

# Release .so from Cargo still carries ~34 MB of symbol tables. Strip a *copy*
# (never the target/ artifact, so incremental builds and crash symbolisation
# stay intact) while keeping the exported JNI entry points required by
# android-activity / GpuiInputActivity.
$soToInject = $so
if ($Configuration -eq "Release" -and -not $NoStrip) {
    $ndkHome = if ($env:NDK_HOME) { $env:NDK_HOME } else { Join-Path $env:ANDROID_HOME "ndk\$NdkVersion" }
    $llvmBin = Join-Path $ndkHome "toolchains\llvm\prebuilt\windows-x86_64\bin"
    $llvmStrip = Join-Path $llvmBin "llvm-strip.exe"
    $llvmNm = Join-Path $llvmBin "llvm-nm.exe"
    if (-not (Test-Path $llvmStrip)) { throw "llvm-strip not found: $llvmStrip" }

    $nativeDir = Join-Path $work "native"
    if (Test-Path $nativeDir) { Remove-Item -LiteralPath $nativeDir -Recurse -Force }
    New-Item -ItemType Directory -Path $nativeDir -Force | Out-Null
    $stripped = Join-Path $nativeDir "libmenghunote_android.so"
    Copy-Item -LiteralPath $so -Destination $stripped -Force

    $before = (Get-Item -LiteralPath $so).Length
    Write-Host "[0a/6] llvm-strip --strip-unneeded (release) ..."
    & $llvmStrip --strip-unneeded $stripped
    if ($LASTEXITCODE -ne 0) { throw "llvm-strip failed with exit code $LASTEXITCODE" }
    $after = (Get-Item -LiteralPath $stripped).Length
    Write-Host ("       .so {0:N1} MiB -> {1:N1} MiB" -f ($before / 1MB), ($after / 1MB))

    if (Test-Path $llvmNm) {
        $syms = (& $llvmNm -D --defined-only $stripped 2>$null | Out-String)
        foreach ($required in @("android_main", "Java_dev_gpui_mobile_GpuiInputActivity_nativeIme")) {
            if ($syms -notmatch [regex]::Escape($required)) {
                throw "strip removed required exported symbol: $required"
            }
        }
    }
    $soToInject = $stripped
}

$javaRoot = Join-Path $androidDir "app\src\main\java"
$manifest = Join-Path $androidDir "app\src\main\AndroidManifest.xml"
$unsigned = Join-Path $outDir "menghunote-0.2.0-arm64-v8a.apk"

Write-Host "[1/6] javac (--release 8) ..."
# -Xlint:-options silences javac's "--release 8 is obsolete" warnings, which
# PowerShell 5.1 would otherwise surface as NativeCommandError under -ErrorAction Stop.
$javaFiles = @(Get-ChildItem -LiteralPath $javaRoot -Recurse -Filter "*.java" | ForEach-Object { $_.FullName })
if ($javaFiles.Count -eq 0) { throw "no .java sources under $javaRoot" }
& $javac --release 8 -Xlint:-options -encoding UTF-8 -classpath $androidJar -d $classes @javaFiles
if ($LASTEXITCODE -ne 0) { throw "javac failed with exit code $LASTEXITCODE" }

Write-Host "[2/6] d8 -> classes.dex ..."
$classFiles = @(Get-ChildItem -LiteralPath $classes -Recurse -Filter "*.class" | ForEach-Object { $_.FullName })
if ($classFiles.Count -eq 0) { throw "javac produced no .class files" }
& $d8 --lib $androidJar --min-api 26 --output $dexDir @classFiles
if ($LASTEXITCODE -ne 0) { throw "d8 failed with exit code $LASTEXITCODE" }
$dex = Join-Path $dexDir "classes.dex"
if (-not (Test-Path $dex)) { throw "d8 did not produce classes.dex" }

$resDir = Join-Path $androidDir "app\src\main\res"
$compiledRes = Join-Path $outDir "resources.zip"
if (Test-Path $resDir) {
    Write-Host "[3/6] aapt2 compile (res) -> resources.zip ..."
    & $aapt2 compile --dir $resDir -o $compiledRes
    if ($LASTEXITCODE -ne 0) { throw "aapt2 compile failed with exit code $LASTEXITCODE" }
}

Write-Host "[3/6] aapt2 link -> unsigned APK ..."
$linkArgs = @(
    "-o", $unsigned,
    "-I", $androidJar,
    "--manifest", $manifest,
    "--min-sdk-version", "26",
    "--target-sdk-version", "34",
    "--version-code", "1",
    "--version-name", "0.2.0",
    # Compiled res/ arrives as an overlay package; without this aapt2 rejects
    # values/*.arsc.flat with "does not override an existing resource".
    "--auto-add-overlay"
)
if (Test-Path $compiledRes) { $linkArgs += @("-R", $compiledRes) }
& $aapt2 link @linkArgs
if ($LASTEXITCODE -ne 0) { throw "aapt2 link failed with exit code $LASTEXITCODE" }

$stripNote = if ($soToInject -ne $so) { "(stripped copy)" } else { "" }
Write-Host "[4/6] inject classes.dex + lib/arm64-v8a/libmenghunote_android.so $stripNote ..."
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

function Add-ApkEntry {
    param(
        [System.IO.Compression.ZipArchive] $Zip,
        [string] $Name,
        [string] $Path,
        [System.IO.Compression.CompressionLevel] $Level
    )
    $entry = $Zip.CreateEntry($Name, $Level)
    $stream = $entry.Open()
    try {
        $bytes = [System.IO.File]::ReadAllBytes($Path)
        $stream.Write($bytes, 0, $bytes.Length)
    }
    finally { $stream.Dispose() }
}

$zip = [System.IO.Compression.ZipFile]::Open($unsigned, [System.IO.Compression.ZipArchiveMode]::Update)
try {
    # Native libs must be stored uncompressed so zipalign -p can page-align them.
    Add-ApkEntry $zip "classes.dex" $dex ([System.IO.Compression.CompressionLevel]::Optimal)
    Add-ApkEntry $zip "lib/arm64-v8a/libmenghunote_android.so" $soToInject ([System.IO.Compression.CompressionLevel]::NoCompression)
}
finally { $zip.Dispose() }

Write-Host "[5/6] zipalign + apksigner sign + verify ..."
& (Join-Path $PSScriptRoot "sign-apk.ps1") -Apk $unsigned -BuildTools $BuildTools -Install:$Install
if ($LASTEXITCODE -ne 0 -and $LASTEXITCODE -ne $null) {
    throw "sign-apk.ps1 failed with exit code $LASTEXITCODE"
}

$signed = Join-Path $outDir "menghunote-0.2.0-arm64-v8a-signed.apk"
Write-Host "[6/6] done."
Write-Host "Signed APK: $signed"
Write-Host "Install   : adb install -r `"$signed`""
