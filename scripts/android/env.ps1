#Requires -Version 5.1
<#
.SYNOPSIS
    Set up the Android NDK cross-compilation environment for menghunote.

.DESCRIPTION
    Must be DOT-SOURCED so the environment variables survive in the caller:

        . scripts\android\env.ps1
        cargo build --target aarch64-linux-android -p menghunote-android-bridge --release

    This is deliberately machine-local (absolute paths to the installed NDK) and
    is NOT written into .cargo/config.toml, so desktop builds stay untouched.

.NOTES
    Verified 2026-11-29 with NDK 28.0.12674087 / build-tools 35.0.1 / android-34.
    Target API 34 matches minSdk 26 + targetSdk 34 in ADR 0036.
#>
$ErrorActionPreference = "Stop"

if (-not $env:JAVA_HOME) {
    $env:JAVA_HOME = "D:\ProgramFiles\AndroidStudio\jbr"
}
if (-not $env:ANDROID_HOME) {
    $env:ANDROID_HOME = Join-Path $env:LOCALAPPDATA "Android\Sdk"
}

$sdk = $env:ANDROID_HOME
$ndk = Join-Path $sdk "ndk\28.0.12674087"
$bin = Join-Path $ndk "toolchains\llvm\prebuilt\windows-x86_64\bin"

if (-not (Test-Path $bin)) {
    throw "NDK toolchain not found: $bin"
}

$env:NDK_HOME = $ndk

# aarch64-linux-android (arm64-v8a) -- the only ABI in ADR 0036 P0.
$env:CC_aarch64_linux_android                     = Join-Path $bin "aarch64-linux-android34-clang.cmd"
$env:CXX_aarch64_linux_android                    = Join-Path $bin "aarch64-linux-android34-clang++.cmd"
$env:AR_aarch64_linux_android                     = Join-Path $bin "llvm-ar.exe"
$env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER   = Join-Path $bin "aarch64-linux-android34-clang.cmd"
$env:CARGO_TARGET_AARCH64_LINUX_ANDROID_AR       = Join-Path $bin "llvm-ar.exe"

# Other installed Rust Android targets (not built by P0, listed for completeness).
$env:CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER = Join-Path $bin "armv7a-linux-androideabi34-clang.cmd"
$env:CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER    = Join-Path $bin "x86_64-linux-android34-clang.cmd"
$env:CARGO_TARGET_I686_LINUX_ANDROID_LINKER      = Join-Path $bin "i686-linux-android34-clang.cmd"

Write-Host "JAVA_HOME     = $env:JAVA_HOME"
Write-Host "ANDROID_HOME  = $env:ANDROID_HOME"
Write-Host "NDK_HOME      = $env:NDK_HOME"
Write-Host "Android CC    = $env:CC_aarch64_linux_android"
Write-Host ""
Write-Host "Now run: cargo build --target aarch64-linux-android -p menghunote-android-bridge --release"
