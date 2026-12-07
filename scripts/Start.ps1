# Starts the game through larp with the remembered game folder (game-folder.txt, from Build.cmd or the
# first start); it asks only when none is remembered or it is no longer right, or with -New.
# Run through Start.cmd or Americas.exe in the project folder (Start.cmd -New: choose the folder again).
param([string]$GameFolder, [switch]$New)
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "GameFolder.ps1")
$project = $script:Project

$game = if ($New) { Read-GameFolder $GameFolder } else { Get-GameFolder $GameFolder }

$larp = Join-Path $project "target\release\larp.exe"
$missing = @()
if (-not (Test-Path $larp)) { $missing += "target\release\larp.exe" }
foreach ($dll in "D3D12Core.dll", "d3d12SDKLayers.dll") {
    if (-not (Test-Path (Join-Path $project "target\release\D3D12\$dll"))) { $missing += "target\release\D3D12\$dll" }
}
if (-not (Test-Path (Join-Path $project "target\shader-replace\views-2097152"))) { $missing += "target\shader-replace\views-2097152" }
if ($missing) {
    Write-Host ""
    foreach ($m in $missing) { Write-Host "MISSING: $m" -ForegroundColor Red }
    Write-Host "Run Build.cmd first."
    exit 2
}

Write-Host ""
Write-Host "Starting Americas from $game" -ForegroundColor Green
Set-PlayerOptions
Write-Host "At the start screen the game waits until all shaders are prepared (see README.md)."
Write-Host "This window shows the log; it closes with the game."
Write-Host ""
Push-Location $project
try {
    & $larp run (Join-Path $game $script:GameExe) --execute
    $code = $LASTEXITCODE
} finally {
    Pop-Location
}
if ($code -ne 0) {
    Write-Host ""
    Write-Host "larp ended with code $code. The messages above say why." -ForegroundColor Red
}
exit $code
