# Starts the game like Start.ps1, but for tracking down a crash: with D3D12's GPU breadcrumbs (DRED,
# LARP_D3D12_DRED=1), which show which command was stuck when the GPU fails, and with the whole log in
# logs\larp-<date>.log. Costs a little performance. Run through Start-Diagnostics.cmd.
# -DiagBuild (or LARP_DIAG_BUILD=1): the diagnostics build target\diag\larp.exe instead
# (cargo build --profile diag -p larp --features diagnostics), which also checks, among other things,
# whether a descriptor shows a texture that was already destroyed, but runs at only a few frames a second.
param([string]$GameFolder, [switch]$DiagBuild)
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "GameFolder.ps1")
$project = $script:Project
$game = Get-GameFolder $GameFolder

$larp = Join-Path $project "target\release\larp.exe"
$diag = Join-Path $project "target\diag\larp.exe"
if (($DiagBuild -or $env:LARP_DIAG_BUILD -eq "1") -and (Test-Path $diag)) { $larp = $diag }
if (-not (Test-Path $larp)) { Write-Host "MISSING: target\release\larp.exe - run Build.cmd first." -ForegroundColor Red; exit 2 }

$folder = Join-Path $project "logs"
New-Item -ItemType Directory -Force $folder | Out-Null
$name = "larp-" + (Get-Date -Format "yyyy-MM-dd_HH-mm-ss")
$log = Join-Path $folder "$name.log"
$out = Join-Path $folder "$name.out.log"
Set-PlayerOptions
$env:LARP_D3D12_DRED = "1"
if (-not $env:LARP_LOG) { $env:LARP_LOG = "info" }

Write-Host "larp: $larp"
Write-Host "Diagnostics start: GPU breadcrumbs on, log goes to" -ForegroundColor Yellow
Write-Host "  $log"
Write-Host "  $out"
Write-Host "This window stays empty while the game runs."
$p = Start-Process -FilePath $larp -ArgumentList @("run", "`"$(Join-Path $game $script:GameExe)`"", "--execute") `
    -WorkingDirectory $project -RedirectStandardError $log -RedirectStandardOutput $out -PassThru -NoNewWindow
$p.WaitForExit()
$code = $p.ExitCode
Write-Host ""
Write-Host "larp ended with code $code." -ForegroundColor $(if ($code -eq 0) { "Green" } else { "Red" })
$errors = Select-String -Path $log, $out -Pattern "device removed|GPU failure|panic|unhandled exception|destroyed objects" | Select-Object -First 5
foreach ($e in $errors) { Write-Host $e.Line -ForegroundColor Red }
Write-Host "Log: $log"
exit $code
