#Requires -Version 5.1
<#
.SYNOPSIS
    zipalign -> apksigner sign -> apksigner verify -> optional adb install.

.DESCRIPTION
    Signing helper for menghunote Android builds. Uses the Android SDK build-tools
    that are already installed on this machine; no Gradle invocation here.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts\android\sign-apk.ps1 `
        -Apk android\app\build\outputs\apk\debug\app-debug.apk -Install

.NOTES
    Default keystore is the standard Android debug certificate at
    %USERPROFILE%\.android\debug.keystore (alias androiddebugkey / password android).
    For a distributable APK, generate a release keystore with keytool and pass
    -Keystore / -StorePass / -KeyPass / -Alias explicitly. NEVER commit a keystore.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string] $Apk,

    [string] $Keystore  = "$env:USERPROFILE\.android\debug.keystore",
    [string] $StorePass = "android",
    [string] $KeyPass   = "android",
    [string] $Alias     = "androiddebugkey",
    [string] $BuildTools = "35.0.1",

    [switch] $Install
)

$ErrorActionPreference = "Stop"

# Android Studio in this machine ships its own JBR; gradle/apksigner need java.exe.
if (-not $env:JAVA_HOME) {
    $env:JAVA_HOME = "D:\ProgramFiles\AndroidStudio\jbr"
}
if (-not (Test-Path (Join-Path $env:JAVA_HOME "bin\java.exe"))) {
    throw "JAVA_HOME is not a valid JDK: $env:JAVA_HOME"
}

# NOTE: the SDK is NOT under D:\ProgramFiles\AndroidStudio (that is IDE only).
if (-not $env:ANDROID_HOME) {
    $env:ANDROID_HOME = Join-Path $env:LOCALAPPDATA "Android\Sdk"
}

$bt        = Join-Path $env:ANDROID_HOME "build-tools\$BuildTools"
$zipalign  = Join-Path $bt "zipalign.exe"
$apksigner = Join-Path $bt "apksigner.bat"
$adb       = Join-Path $env:ANDROID_HOME "platform-tools\adb.exe"

foreach ($tool in @($zipalign, $apksigner)) {
    if (-not (Test-Path $tool)) {
        throw "Missing build-tools $BuildTools component: $tool"
    }
}
if (-not (Test-Path $Apk)) {
    throw "APK not found: $Apk"
}
if (-not (Test-Path $Keystore)) {
    throw "Keystore not found: $Keystore"
}

$apkItem = Get-Item -LiteralPath $Apk
$dir     = $apkItem.DirectoryName
$base    = [System.IO.Path]::GetFileNameWithoutExtension($apkItem.Name)
$aligned = Join-Path $dir "$base-aligned.apk"
$signed  = Join-Path $dir "$base-signed.apk"

Write-Host "[1/4] zipalign (-p -f 4, page-align native .so) ..."
& $zipalign -p -f 4 $apkItem.FullName $aligned
if ($LASTEXITCODE -ne 0) { throw "zipalign failed with exit code $LASTEXITCODE" }

# apksigner picks the schemes from the APK's minSdk automatically: with
# minSdk 26 (Android 8.0) v2 + v3 are used and v1 (JAR signing) is skipped.
# The verify step below prints the schemes that were actually applied.
Write-Host "[2/4] apksigner sign ..."
& $apksigner sign `
    --ks $Keystore `
    --ks-key-alias $Alias `
    --ks-pass "pass:$StorePass" `
    --key-pass "pass:$KeyPass" `
    --out $signed `
    $aligned
if ($LASTEXITCODE -ne 0) { throw "apksigner sign failed with exit code $LASTEXITCODE" }

Write-Host "[3/4] apksigner verify ..."
& $apksigner verify --verbose --print-certs $signed
if ($LASTEXITCODE -ne 0) { throw "apksigner verify failed with exit code $LASTEXITCODE" }

if ($Install) {
    Write-Host "[4/4] adb install -r ..."
    if (-not (Test-Path $adb)) { throw "adb not found: $adb" }
    & $adb install -r $signed
    if ($LASTEXITCODE -ne 0) { throw "adb install failed with exit code $LASTEXITCODE" }
}
else {
    Write-Host "[4/4] skipped adb install (pass -Install to push to a connected device)"
}

$hash = (Get-FileHash -LiteralPath $signed -Algorithm SHA256).Hash
Write-Host ""
Write-Host "Signed APK : $signed"
Write-Host "Size       : $((Get-Item -LiteralPath $signed).Length) bytes"
Write-Host "SHA-256    : $hash"
