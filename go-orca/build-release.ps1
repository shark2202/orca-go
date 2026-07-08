#!/usr/bin/env pwsh
# go-orca Release Build + Zip Portable Package Script
# Usage: pwsh build-release.ps1 [version]
#   version: optional, defaults to Cargo.toml workspace.package.version

param(
    [string]$Version = ""
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent $MyInvocation.MyCommand.Path

# ── 1. Read version from Cargo.toml if not specified ──
if (-not $Version) {
    $cargoToml = Get-Content "$ProjectRoot\Cargo.toml" -Raw
    $match = [regex]::Match($cargoToml, 'version\s*=\s*"([^"]+)"')
    if ($match.Success) {
        $Version = $match.Groups[1].Value
    } else {
        Write-Error "Cannot find version in Cargo.toml"
        exit 1
    }
}
Write-Host "==> Building go-orca v$Version (release)" -ForegroundColor Cyan

# ── 2. Cargo release build ──
Write-Host "==> Running cargo build --release ..." -ForegroundColor Yellow
Push-Location $ProjectRoot
cargo build --release 2>&1
if ($LASTEXITCODE -ne 0) {
    Write-Error "cargo build --release failed (exit $LASTEXITCODE)"
    Pop-Location
    exit 1
}
Pop-Location

$exePath = "$ProjectRoot\target\release\go-orca.exe"
if (-not (Test-Path $exePath)) {
    Write-Error "Release binary not found: $exePath"
    exit 1
}
$exeSize = [math]::Round((Get-Item $exePath).Length / 1MB, 2)
Write-Host "==> go-orca.exe: $exeSize MB" -ForegroundColor Green

# ── 3. Prepare dist directory ──
$distDir = "$ProjectRoot\dist"
$pkgDir = "$distDir\go-orca-$Version"

if (Test-Path $distDir) {
    Remove-Item -Recurse -Force $distDir
}
New-Item -ItemType Directory -Force -Path $pkgDir | Out-Null

# ── 4. Copy binary ──
Copy-Item $exePath $pkgDir
Write-Host "==> Copied go-orca.exe" -ForegroundColor Green

# ── 5. Copy docs ──
$docsSrc = "$ProjectRoot\docs"
if (Test-Path $docsSrc) {
    $docsDst = "$pkgDir\docs"
    New-Item -ItemType Directory -Force -Path $docsDst | Out-Null
    Copy-Item "$docsSrc\*.md" $docsDst
    
    # Copy superpowers subdirectory if exists
    $spSrc = "$docsSrc\superpowers"
    if (Test-Path $spSrc) {
        $spDst = "$docsDst\superpowers"
        New-Item -ItemType Directory -Force -Path "$spDst\plans" -ErrorAction SilentlyContinue | Out-Null
        New-Item -ItemType Directory -Force -Path "$spDst\specs" -ErrorAction SilentlyContinue | Out-Null
        if (Test-Path "$spSrc\plans") { Copy-Item "$spSrc\plans\*.md" "$spDst\plans" -ErrorAction SilentlyContinue }
        if (Test-Path "$spSrc\specs") { Copy-Item "$spSrc\specs\*.md" "$spDst\specs" -ErrorAction SilentlyContinue }
    }
    Write-Host "==> Copied docs/" -ForegroundColor Green
} else {
    Write-Host "==> No docs/ directory found, skipping" -ForegroundColor Yellow
}

# ── 6. Generate README.txt ──
$gitHash = (git -C $ProjectRoot rev-parse --short HEAD 2>&1).Trim()
$buildTime = Get-Date -Format 'yyyy-MM-dd HH:mm:ss'

$readme = @"
go-orca v$Version — Portable Distribution
==========================================

CONTENTS
  go-orca.exe    — Release-optimized binary (x86_64-windows)
  docs/          — Product documentation
    01-build-guide.md       — Build instructions
    02-packaging-guide.md   — Packaging guide
    03-install-guide.md     — Installation guide
    04-usage-guide.md       — Usage manual
    05-configuration-guide.md — Configuration reference
    06-operations-guide.md  — Operations/runbook

QUICK START
  1. Extract this zip to any directory
  2. Run: go-orca.exe
  3. See docs/04-usage-guide.md for detailed usage

REQUIREMENTS
  - Windows 10+ (x86_64)
  - CEF runtime (for browser mode)
  - No installer needed — this is a portable package

VERSION: $Version
BUILD:   $buildTime
COMMIT:  $gitHash
"@
Set-Content "$pkgDir\README.txt" $readme -Encoding UTF8
Write-Host "==> Generated README.txt" -ForegroundColor Green

# ── 7. Create zip ──
$zipPath = "$distDir\go-orca-$Version-win-x64.zip"
Compress-Archive -Path $pkgDir -DestinationPath $zipPath -Force
$zipSize = [math]::Round((Get-Item $zipPath).Length / 1MB, 2)
Write-Host "==> Created zip: $zipPath ($zipSize MB)" -ForegroundColor Green

# ── 8. Summary ──
Write-Host ""
Write-Host "========================================" -ForegroundColor Cyan
Write-Host "  go-orca v$Version Release Build Complete" -ForegroundColor Cyan
Write-Host "========================================" -ForegroundColor Cyan
Write-Host "  Binary: go-orca.exe ($exeSize MB)" 
Write-Host "  Package: go-orca-$Version-win-x64.zip ($zipSize MB)"
Write-Host "  Location: $distDir"
Write-Host "  Commit: $gitHash"
Write-Host "========================================" -ForegroundColor Cyan
