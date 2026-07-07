# Build go-orca with CEF support on Windows (using zig cc + dynamic DLL loading).
# Usage:
#   $env:CEF_DIR = "C:\path\to\cef_binary_..._windows64"
#   .\build-cef.ps1
#
# Prerequisites:
#   1. CEF Windows binary extracted (libcef.dll + include/ at top level)
#   2. CEF_DIR env var pointing to that directory
#   3. zig on PATH (used as the C compiler — zig cc = clang 21)
#
# Windows uses LoadLibrary to load libcef.dll at runtime (no link-time
# dependency on MSVC's libcef.lib). This avoids zig/LLD crashing on the MSVC
# import library. See internal/cef/bridge.c for the dynamic-loading layer.

param([string]$CEFDir = $env:CEF_DIR)

$ErrorActionPreference = "Stop"

if (-not $CEFDir) {
    Write-Error "Set CEF_DIR first, e.g.: `$env:CEF_DIR = 'C:\Users\me\.go-orca\cef\cef_binary_..._windows64'"
    exit 1
}

$CEFDir = (Resolve-Path $CEFDir).Path

$libcef = Join-Path $CEFDir "libcef.dll"
if (-not (Test-Path $libcef)) {
    # Standard CEF layout: libcef.dll in Release/ subdir
    $libcef = Join-Path $CEFDir "Release\libcef.dll"
    if (-not (Test-Path $libcef)) {
        Write-Error "libcef.dll not found in $CEFDir or $CEFDir\Release\"
        exit 1
    }
}
if (-not (Test-Path "$CEFDir\include\capi\cef_app_capi.h")) {
    Write-Error "CEF headers not found: $CEFDir\include\capi\ missing"
    exit 1
}

# Verify zig is available
$zig = (Get-Command zig -ErrorAction SilentlyContinue)
if (-not $zig) {
    Write-Error "zig not found on PATH. Install via version-fox or https://ziglang.org"
    exit 1
}

$env:CEF_DIR     = $CEFDir
$env:CGO_ENABLED = "1"
$env:CC          = "zig cc"
$env:CGO_CFLAGS  = "-I$CEFDir -fno-sanitize=undefined"

# Determine where libcef.dll lives (flat: $CEFDir, or standard: $CEFDir\Release).
$releaseDir = $CEFDir
if (Test-Path (Join-Path $CEFDir "Release\libcef.dll")) {
    $releaseDir = Join-Path $CEFDir "Release"
}

Write-Host "=== Building go-orca with CEF (Windows / zig cc / dynamic loading) ===" -ForegroundColor Cyan
Write-Host "  CEF_DIR     = $CEFDir"
    Write-Host "  releaseDir  = $releaseDir"
Write-Host "  CC          = $env:CC"
Write-Host "  CGO_CFLAGS  = $env:CGO_CFLAGS"
Write-Host ""

go build -tags cef -o go-orca-cef.exe .
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host ""
Write-Host "=== Building go-orca (CLI-only, no CEF) ===" -ForegroundColor Cyan
go build -o go-orca.exe .
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# Deploy go-orca-cef.exe + CEF resources into the release dir so the exe
# finds libcef.dll and resource files (icudtl.dat, *.pak, locales/) next to
# itself. CEF on Windows ignores settings.resources_dir_path for icudtl.dat
# and loads it from the exe's directory instead.
Write-Host ""
Write-Host "=== Deploying to $releaseDir ===" -ForegroundColor Cyan
Copy-Item ".\go-orca-cef.exe" $releaseDir -Force

$resDir = Join-Path $CEFDir "Resources"
if (Test-Path $resDir) {
    foreach ($res in @("icudtl.dat", "*.pak")) {
        $src = Join-Path $resDir $res
        if (Test-Path $src) { Copy-Item $src $releaseDir -Force }
    }
    $localesSrc = Join-Path $resDir "locales"
    $localesDst = Join-Path $releaseDir "locales"
    if (Test-Path $localesSrc) {
        if (-not (Test-Path $localesDst)) { New-Item -ItemType Directory $localesDst | Out-Null }
        Copy-Item "$localesSrc\*" $localesDst -Force -Recurse
    }
}

Write-Host ""
Write-Host "=== Done ===" -ForegroundColor Green
Write-Host "  $releaseDir\go-orca-cef.exe — CEF embedded Chromium (ready to run)"
Write-Host "  .\go-orca.exe               — CLI-only (no CEF needed)"
Write-Host ""
Write-Host "Run CEF mode:"
Write-Host "  cd '$releaseDir'; .\go-orca-cef.exe gui"
