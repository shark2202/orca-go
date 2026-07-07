# Package go-orca CEF into a distributable zip.
# Usage:
#   .\build-cef.ps1          # first: build the binary + deploy to Release/
#   .\dist.ps1               # then: create zip package
#
# Output: dist/go-orca-cef-windows-amd64.zip (~150MB compressed)

param(
    [string]$CEFDir = $env:CEF_DIR,
    [string]$OutDir = "dist"
)

$ErrorActionPreference = "Stop"

if (-not $CEFDir) {
    Write-Error "Set CEF_DIR first, e.g.: `$env:CEF_DIR = 'C:\Users\me\.go-orca\cef\cef_binary_..._windows64'"
    exit 1
}

$CEFDir = (Resolve-Path $CEFDir).Path

# Determine Release dir (flat or standard layout)
$releaseDir = $CEFDir
if (Test-Path (Join-Path $CEFDir "Release\libcef.dll")) {
    $releaseDir = Join-Path $CEFDir "Release"
}

if (-not (Test-Path (Join-Path $releaseDir "go-orca-cef.exe"))) {
    Write-Error "go-orca-cef.exe not found in $releaseDir. Run build-cef.ps1 first."
    exit 1
}

# Build version string
$version = "dev"
try {
    $v = git describe --tags --always --dirty 2>$null
    if ($v) { $version = $v.Trim() }
} catch { }

$pkgName = "go-orca-cef-windows-amd64-$version"
$pkgDir = Join-Path $OutDir $pkgName

Write-Host "=== Packaging $pkgName ===" -ForegroundColor Cyan

Remove-Item $pkgDir -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Path $pkgDir -Force | Out-Null

# --- CEF DLLs ---
$dlls = @(
    "libcef.dll",
    "chrome_elf.dll",
    "d3dcompiler_47.dll",
    "dxcompiler.dll",
    "dxil.dll",
    "libEGL.dll",
    "libGLESv2.dll",
    "vk_swiftshader.dll",
    "vulkan-1.dll",
    "vk_swiftshader_icd.json"
)

# --- CEF resources ---
$resources = @(
    "icudtl.dat",
    "v8_context_snapshot.bin",
    "chrome_100_percent.pak",
    "chrome_200_percent.pak",
    "resources.pak"
)

Write-Host "  Copying CEF DLLs..."
foreach ($f in $dlls) {
    $src = Join-Path $releaseDir $f
    if (Test-Path $src) {
        Copy-Item $src $pkgDir
    } else {
        Write-Warning "  Missing: $f"
    }
}

Write-Host "  Copying CEF resources..."
foreach ($f in $resources) {
    $src = Join-Path $releaseDir $f
    if (Test-Path $src) {
        Copy-Item $src $pkgDir
    } else {
        Write-Warning "  Missing: $f"
    }
}

# locales/
$localesSrc = Join-Path $releaseDir "locales"
if (Test-Path $localesSrc) {
    Write-Host "  Copying locales..."
    Copy-Item $localesSrc (Join-Path $pkgDir "locales") -Recurse
}

# Our binaries
Write-Host "  Copying binaries..."
Copy-Item (Join-Path $releaseDir "go-orca-cef.exe") $pkgDir
if (Test-Path ".\go-orca.exe") {
    Copy-Item ".\go-orca.exe" $pkgDir
}

# Launch script
$launchBat = @"
@echo off
REM go-orca CEF — Chromium-embedded terminal + browser
REM
REM Start:  go-orca-cef.exe gui
REM Daemon:  go-orca-cef.exe serve
REM CLI:     go-orca.exe terminal create --project p1
REM
REM See PRD.md for full CLI reference.

start "go-orca" /B "%~dp0go-orca-cef.exe" gui
"@
Set-Content -Path (Join-Path $pkgDir "launch.bat") -Value $launchBat

# Zip
$zipPath = Join-Path $OutDir "$pkgName.zip"
Write-Host "  Creating $zipPath..."
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
Compress-Archive -Path "$pkgDir\*" -DestinationPath $zipPath -CompressionLevel Optimal

# Clean up temp dir
Remove-Item $pkgDir -Recurse -Force

$zipSize = [math]::Round((Get-Item $zipPath).Length / 1MB, 1)
Write-Host ""
Write-Host "=== Done ===" -ForegroundColor Green
Write-Host "  $zipPath ($zipSize MB)"
Write-Host ""
Write-Host "User install: unzip → run launch.bat, or:"
Write-Host "  .\go-orca-cef.exe gui"