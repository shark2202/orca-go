#!/usr/bin/env pwsh
# Feature Branch → Dev Merge Script
# Usage: pwsh merge-feature.ps1 <feature-branch> [options]
#   feature-branch: e.g. feature/20260708/rust-daemon-core
#   -TargetBranch:  target branch (default: dev)
#   -NoCommit:      don't auto-commit uncommitted changes
#   -Message:       commit message for uncommitted changes
#
# Flow: check uncommitted → (optional) commit → switch target → merge → verify

param(
    [Parameter(Mandatory=$true)][string]$FeatureBranch,
    [string]$TargetBranch = "dev",
    [switch]$NoCommit,
    [string]$Message = "chore: commit pending changes before merge"
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $ProjectRoot

# ── 1. Validate branches ──
$featureExists = git branch --list $FeatureBranch
if (-not $featureExists) {
    Write-Host "[ERROR] Feature branch '$FeatureBranch' not found" -ForegroundColor Red
    git branch
    exit 1
}

$targetExists = git branch --list $TargetBranch
if (-not $targetExists) {
    Write-Host "[ERROR] Target branch '$TargetBranch' not found" -ForegroundColor Red
    git branch
    exit 1
}

$currentBranch = (git branch --show-current).Trim()
Write-Host "[INFO] Current branch: $currentBranch" -ForegroundColor Cyan
Write-Host "[INFO] Feature: $FeatureBranch → Target: $TargetBranch" -ForegroundColor Cyan

# ── 2. Check for uncommitted changes ──
$status = git status --porcelain
$hasChanges = $status.Length -gt 0

if ($hasChanges) {
    $changeCount = ($status | Measure-Object).Count
    Write-Host "[WARN] $changeCount uncommitted changes detected:" -ForegroundColor Yellow
    $status | ForEach-Object { Write-Host "  $_" -ForegroundColor Gray }

    if ($NoCommit) {
        Write-Host "[ERROR] Uncommitted changes exist and -NoCommit specified. Aborting." -ForegroundColor Red
        exit 1
    }

    Write-Host "[STEP 1/5] Committing pending changes..." -ForegroundColor Green
    git add -A
    git commit -m "$message

Co-Authored-By: GenericAgent <bot@gaagent.ai>"
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[WARN] Nothing to commit or commit failed" -ForegroundColor Yellow
    } else {
        Write-Host "  -> Changes committed" -ForegroundColor Gray
    }
} else {
    Write-Host "[STEP 1/5] No uncommitted changes. Clean." -ForegroundColor Green
}

# ── 3. Show commits to be merged ──
$commitCount = (git rev-list "$TargetBranch..$FeatureBranch" --count).Trim()
if ($commitCount -eq 0) {
    Write-Host "[WARN] No unique commits on $FeatureBranch vs $TargetBranch. Nothing to merge." -ForegroundColor Yellow
    exit 0
}

Write-Host "[STEP 2/5] $commitCount commits to merge:" -ForegroundColor Green
git log "$TargetBranch..$FeatureBranch" --oneline | ForEach-Object { Write-Host "  $_" -ForegroundColor Gray }

# ── 4. Switch to target branch ──
Write-Host "[STEP 3/5] Switching to $TargetBranch..." -ForegroundColor Green
git checkout $TargetBranch 2>&1 | Out-Null
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] Failed to checkout $TargetBranch" -ForegroundColor Red
    exit 1
}

# ── 5. Merge ──
Write-Host "[STEP 4/5] Merging $FeatureBranch into $TargetBranch..." -ForegroundColor Green
$mergeResult = git merge $FeatureBranch --no-ff -m "merge: $FeatureBranch into $TargetBranch

Co-Authored-By: GenericAgent <bot@gaagent.ai>" 2>&1
$mergeExit = $LASTEXITCODE

if ($mergeExit -ne 0) {
    Write-Host "[ERROR] Merge failed or has conflicts:" -ForegroundColor Red
    Write-Host $mergeResult
    Write-Host ""
    Write-Host "Resolve conflicts manually, then:" -ForegroundColor Yellow
    Write-Host "  git add -A && git commit" -ForegroundColor Yellow
    Write-Host "Or abort: git merge --abort" -ForegroundColor Yellow
    exit 1
}

Write-Host "  -> Merge successful" -ForegroundColor Gray

# ── 6. Verify ──
Write-Host "[STEP 5/5] Verifying merge..." -ForegroundColor Green
$mergeHash = (git rev-parse --short HEAD).Trim()
$totalCommits = (git rev-list --count HEAD).Trim()
Write-Host "  -> HEAD: $mergeHash" -ForegroundColor Gray
Write-Host "  -> Total commits: $totalCommits" -ForegroundColor Gray

# Check if cargo check works (if Cargo.toml exists)
if (Test-Path (Join-Path $ProjectRoot "Cargo.toml")) {
    Write-Host "  -> Running cargo check..." -ForegroundColor Gray
    $checkResult = cargo check 2>&1
    if ($LASTEXITCODE -eq 0) {
        Write-Host "  -> cargo check ✅" -ForegroundColor Green
    } else {
        Write-Host "  -> cargo check ❌ (merge may have broken compilation)" -ForegroundColor Red
        Write-Host $checkResult | Select-Object -Last 5
    }
}

Write-Host ""
Write-Host "========================================" -ForegroundColor Cyan
Write-Host "  Merge Complete" -ForegroundColor Cyan
Write-Host "========================================" -ForegroundColor Cyan
Write-Host "  $FeatureBranch → $TargetBranch"
Write-Host "  Commits merged: $commitCount"
Write-Host "  HEAD: $mergeHash"
Write-Host "========================================" -ForegroundColor Cyan
