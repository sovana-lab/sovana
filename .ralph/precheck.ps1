# Orca Ralph Loop Precheck
# Exit 0 => run iteration; Exit 1 => skip iteration cleanly.
$ErrorActionPreference = "Stop"

if (Test-Path ".ralph/DONE") {
    Write-Output "SKIP: .ralph/DONE exists - all milestones completed."
    exit 1
}

if (Test-Path ".git/index.lock") {
    Write-Output "SKIP: .git/index.lock present - another git operation is active."
    exit 1
}

if (-not (Test-Path ".ralph/PROGRESS.json")) {
    Write-Output "SKIP: .ralph/PROGRESS.json missing."
    exit 1
}

$progress = Get-Content ".ralph/PROGRESS.json" -Raw | ConvertFrom-Json
$remaining = @()
foreach ($stage in $progress.stages) {
    foreach ($m in $stage.milestones) {
        if ($m.status -ne "done") {
            $remaining += "$($m.id): $($m.title) [$($m.status)]"
        }
    }
}

if ($remaining.Count -eq 0) {
    Write-Output "SKIP: All milestones marked done."
    exit 1
}

Write-Output "READY: $($remaining.Count) milestone(s) remaining. Next -> $($remaining[0])"
exit 0
