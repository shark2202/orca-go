#!/usr/bin/env pwsh
# Worktree/Branch Archive + Cleanup Script
# Usage: pwsh worktree-archive.ps1 <branch-name> [options]
#   branch-name: e.g. feature/20260703/virtual-desktop-computer-use
#   -NoDelete:    create archive only, don't delete worktree/branch
#   -BaseBranch:  base branch for diff (default: dev)
#
# Flow: format-patch + bundle → remove worktree → delete branch → prune
# Safety: archives committed to git before any deletion

param(
    [Parameter(Mandatory=$true)][string]$BranchName,
    [switch]$NoDelete,
    [string]$BaseBranch = "dev"
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $ProjectRoot

# ── 1. Validate branch exists ──
$branchExists = git branch --list $BranchName
if (-not $branchExists) {
    Write-Host "[ERROR] Branch '$BranchName' not found" -ForegroundColor Red
    Write-Host "Available branches:" -ForegroundColor Yellow
    git branch
    exit 1
}

# ── 2. Find worktree for this branch ──
$worktreeList = git worktree list --porcelain
$worktreePath = ""
$inWorktree = $false
foreach ($line in $worktreeList) {
    if ($line.StartsWith("worktree ")) {
        $wt = $line.Substring(9)
        $inWorktree = $true
        $currentWt = $wt
    } elseif ($line.StartsWith("branch ") -and $inWorktree) {
        if ($line.Substring(7) -eq $BranchName -or $line.Substring(7) -eq "refs/heads/$BranchName") {
            $worktreePath = $currentWt
        }
        $inWorktree = $false
    } elseif ($line -eq "") {
        $inWorktree = $false
    }
}

$commitCount = (git rev-list "$BaseBranch..$BranchName" --count).Trim()
Write-Host "[INFO] Branch: $BranchName" -ForegroundColor Cyan
Write-Host "[INFO] Worktree: $(if($worktreePath){$worktreePath}else{'(none)'})" -ForegroundColor Cyan
Write-Host "[INFO] Commits on branch (not in $BaseBranch): $commitCount" -ForegroundColor Cyan

if ($commitCount -eq 0) {
    Write-Host "[WARN] No unique commits on this branch. Nothing to archive." -ForegroundColor Yellow
    if (-not $NoDelete) {
        Write-Host "[INFO] Skipping deletion of empty branch." -ForegroundColor Yellow
    }
    exit 0
}

# ── 3. Create archive directory ──
$archiveDir = Join-Path $ProjectRoot "archives"
if (-not (Test-Path $archiveDir)) { New-Item -ItemType Directory -Path $archiveDir | Out-Null }

# ── 4. Export patches ──
Write-Host "[STEP 1/4] Exporting $commitCount patches..." -ForegroundColor Green
$patchFiles = git format-patch "$BaseBranch..$BranchName" -o $archiveDir --start-number=1 2>&1
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] format-patch failed: $patchFiles" -ForegroundColor Red
    exit 1
}
$patchCount = ($patchFiles | Measure-Object).Count
Write-Host "  -> $patchCount patch files in $archiveDir" -ForegroundColor Gray

# ── 5. Create bundle ──
Write-Host "[STEP 2/4] Creating git bundle..." -ForegroundColor Green
$safeName = $BranchName -replace '[/\\]','-'
$bundlePath = Join-Path $archiveDir "$safeName.bundle"
git bundle create $bundlePath "$BaseBranch..$BranchName" 2>&1 | Out-Null
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] bundle create failed" -ForegroundColor Red
    exit 1
}
$bundleSize = [math]::Round((Get-Item $bundlePath).Length / 1KB, 1)
Write-Host "  -> $safeName.bundle ($bundleSize KB)" -ForegroundColor Gray

# ── 6. Commit archives ──
Write-Host "[STEP 3/4] Committing archives to git..." -ForegroundColor Green
git add $archiveDir
$shortBranch = $BranchName.Split('/')[-1]
git commit -m "chore: archive branch $BranchName before deletion

Archived $patchCount patches + bundle for reference.
Branch can be restored via: git bundle unbundle $safeName.bundle

Co-Authored-By: GenericAgent <bot@gaagent.ai>"
if ($LASTEXITCODE -eq 0) {
    Write-Host "  -> Archives committed" -ForegroundColor Gray
} else {
    Write-Host "  -> Nothing new to commit (archives may already be tracked)" -ForegroundColor Yellow
}

# ── 7. Cleanup ──
if ($NoDelete) {
    Write-Host "[STEP 4/4] -NoDelete flag: skipping worktree/branch deletion" -ForegroundColor Yellow
} else {
    Write-Host "[STEP 4/4] Cleaning up worktree and branch..." -ForegroundColor Green

    # Remove worktree
    if ($worktreePath -and (Test-Path $worktreePath)) {
        git worktree remove $worktreePath 2>$null
        if ($LASTEXITCODE -eq 0) {
            Write-Host "  -> Worktree removed: $worktreePath" -ForegroundColor Gray
        } else {
            Write-Host "  -> Worktree remove failed (locked), running prune..." -ForegroundColor Yellow
            git worktree prune
            # Try force delete directory
            try {
                Remove-Item -Recurse -Force $worktreePath -ErrorAction Stop
                Write-Host "  -> Directory force-deleted: $worktreePath" -ForegroundColor Gray
            } catch {
                Write-Host "  -> [MANUAL] Directory locked, close terminals and run:" -ForegroundColor Red
                Write-Host "     Remove-Item -Recurse -Force `"$worktreePath`"" -ForegroundColor Red
            }
        }
    }

    # Delete branch
    git branch -D $BranchName 2>&1
    if ($LASTEXITCODE -eq 0) {
        Write-Host "  -> Branch deleted: $BranchName" -ForegroundColor Gray
    } else {
        Write-Host "  -> Branch delete failed" -ForegroundColor Red
    }

    # Final prune
    git worktree prune
}

Write-Host ""
Write-Host "========================================" -ForegroundColor Cyan
Write-Host "  Archive Complete" -ForegroundColor Cyan
Write-Host "========================================" -ForegroundColor Cyan
Write-Host "  Patches: $patchCount files in archives/"
Write-Host "  Bundle:  $safeName.bundle ($bundleSize KB)"
Write-Host "  Branch:  $(if($NoDelete){'kept'}else{'deleted'}) $BranchName"
Write-Host "========================================" -ForegroundColor Cyan
