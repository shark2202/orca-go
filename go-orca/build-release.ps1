#!/usr/bin/env pwsh
# go-orca Release Build + Zip Portable Package Script
# Usage: pwsh build-release.ps1 [-Version <ver>] [-SkipBuild] [-SkipTests] [-Platform win|linux|macos]
#
# Produces: dist/go-orca-{version}-{platform}-x64.zip

param(
    [string]$Version = "",
    [switch]$SkipBuild = $false,
    [switch]$SkipTests = $false,
    [string]$Platform = "win"
)

$ErrorActionPreference = "Stop"
$ProjectRoot = $PSScriptRoot
$TargetDir = "$ProjectRoot\target\release"

# Resolve cargo
$CargoExe = (Get-Command cargo -ErrorAction SilentlyContinue)?.Source
if (-not $CargoExe) {
    $ch = "$env:USERPROFILE\.cargo\bin\cargo.exe"
    if (Test-Path $ch) { $CargoExe = $ch }
    else { Write-Error "cargo not found"; exit 1 }
}

# ── Version ──
if (-not $Version) {
    $ct = Get-Content "$ProjectRoot\Cargo.toml" -Raw
    if ($ct -match 'version\s*=\s*"([^"]+)"') { $Version = $Matches[1] }
    else { Write-Error "Cannot find version in Cargo.toml"; exit 1 }
}
$pkgName = "go-orca-$Version-$($Platform)-x64"
$distDir = "$ProjectRoot\dist"
$pkgDir = "$distDir\$pkgName"

Write-Host "== go-orca Release Build v$Version ($Platform) ==" -ForegroundColor Cyan

# ── Clean ──
if (Test-Path $distDir) { Remove-Item -Recurse -Force $distDir -ErrorAction SilentlyContinue }
New-Item -ItemType Directory -Force -Path $pkgDir | Out-Null

# ── Build ──
if (-not $SkipBuild) {
    Write-Host "== Building release ..." -ForegroundColor Yellow
    Push-Location $ProjectRoot
    & $CargoExe build --release
    if ($LASTEXITCODE -ne 0) { Write-Error "build failed"; Pop-Location; exit 1 }
    Pop-Location
    Write-Host "   OK" -ForegroundColor Green
}

# ── Tests ──
if (-not $SkipTests) {
    Write-Host "== Running tests ..." -ForegroundColor Yellow
    Push-Location $ProjectRoot
    & $CargoExe test -p terminal -p daemon -p gui -p project 2>&1 | Select-Object -Last 3
    if ($LASTEXITCODE -ne 0) { Write-Error "tests failed"; Pop-Location; exit 1 }
    Pop-Location
    Write-Host "   OK" -ForegroundColor Green
}

# ── Copy binary ──
$exeName = if ($Platform -eq "win") { "go-orca.exe" } else { "go-orca" }
$exePath = "$TargetDir\$exeName"
if (-not (Test-Path $exePath)) { Write-Error "Binary not found: $exePath"; exit 1 }

$exeSize = [math]::Round((Get-Item $exePath).Length / 1MB, 2)
$exeHash = (Get-FileHash $exePath -Algorithm SHA256).Hash
Copy-Item $exePath $pkgDir
Write-Host "== Binary: $exeName ($exeSize MB)" -ForegroundColor Green
Write-Host "   SHA256: $exeHash" -ForegroundColor Gray

# ── Copy docs ──
Write-Host "== Copying docs ..." -ForegroundColor Yellow
@("PRD.md", "README.md", "AGENTS.md", "CLAUDE.md") | ForEach-Object {
    $src = "$ProjectRoot\$_"
    if (Test-Path $src) { Copy-Item $src $pkgDir; Write-Host "   + $_" -ForegroundColor Gray }
}
$docsSrc = "$ProjectRoot\docs"
if (Test-Path $docsSrc) {
    $docsDst = "$pkgDir\docs"
    New-Item -ItemType Directory -Force -Path $docsDst | Out-Null
    Get-ChildItem $docsSrc -Recurse -File -Filter "*.md" | ForEach-Object {
        $rel = $_.FullName.Substring($docsSrc.Length + 1)
        $dst = "$docsDst\$rel"
        New-Item -ItemType Directory -Force -Path (Split-Path $dst) | Out-Null
        Copy-Item $_.FullName $dst
    }
    $docCount = (Get-ChildItem $docsDst -Recurse -File).Count
    Write-Host "   + docs/ ($docCount files)" -ForegroundColor Gray
}

# ── VERSION.txt ──
$gitHash = try { (git -C $ProjectRoot rev-parse --short HEAD 2>&1).Trim() } catch { "unknown" }
$gitBranch = try { (git -C $ProjectRoot rev-parse --abbrev-ref HEAD 2>&1).Trim() } catch { "unknown" }
$buildTime = Get-Date -Format 'yyyy-MM-dd HH:mm:ss zzz'
$rustVer = try { (& $CargoExe --version 2>&1).Trim() } catch { "unknown" }

@"
go-orca $Version
Build: $buildTime
Platform: $Platform (x86_64)
Git: $gitBranch @ $gitHash
Rust: $rustVer
"@ | Set-Content "$pkgDir\VERSION.txt" -Encoding UTF8

# ── README.txt ──
$readme = @"
go-orca v$Version — Portable Distribution ($Platform)
=====================================================

QUICK START
  go-orca.exe tui        Interactive terminal
  go-orca.exe gui        Graphical terminal workbench
  go-orca.exe serve      Start daemon
  go-orca.exe terminal   Terminal session management
  go-orca.exe project    Manage projects

ARCHITECTURE
  daemon (tokio)         RPC server, manages PTY + projects
  CLI (clap)            All subcommands via Unix socket / named pipe
  GUI (wxdragon)        wxWidgets native window + terminal tabs
  Terminal (portable-pty) Real PTY + ANSI grid + ratatui TUI

VERSION:  $Version
BUILD:    $buildTime
PLATFORM: $Platform (x86_64)
COMMIT:   $gitHash
RUST:     $rustVer
"@
Set-Content "$pkgDir\README.txt" $readme -Encoding UTF8

# ── Zip ──
Write-Host "== Creating archive ..." -ForegroundColor Yellow
$archivePath = "$distDir\$pkgName.zip"
if ($Platform -eq "win") {
    Compress-Archive -Path "$pkgDir\*" -DestinationPath $archivePath -Force
} else {
    tar -czf $archivePath -C $distDir $pkgName 2>&1 | Out-Null
}
$archiveSize = [math]::Round((Get-Item $archivePath).Length / 1MB, 2)
$fileCount = (Get-ChildItem $pkgDir -Recurse -File).Count

# ── Summary ──
Write-Host ""
Write-Host "========================================" -ForegroundColor Cyan
Write-Host "  RELEASE BUILD COMPLETE" -ForegroundColor Cyan
Write-Host "========================================" -ForegroundColor Cyan
Write-Host "  Version:  $Version"
Write-Host "  Binary:   $exeName ($exeSize MB)"
Write-Host "  Package:  $archivePath ($archiveSize MB)"
Write-Host "  Files:    $fileCount"
Write-Host "  SHA256:   $exeHash"
Write-Host "========================================" -ForegroundColor Cyan

# ── Metadata ──
@{
    version = $Version
    platform = $Platform
    binarySizeMB = $exeSize
    archiveSizeMB = $archiveSize
    sha256 = $exeHash
    commit = $gitHash
    branch = $gitBranch
    buildTime = $buildTime
    fileCount = $fileCount
} | ConvertTo-Json | Set-Content "$distDir\build-metadata.json" -Encoding UTF8
Write-Host "  Metadata: dist/build-metadata.json" -ForegroundColor Green
