# Builds larp: checks the tools (and installs missing ones if you agree), asks for the game folder, builds,
# puts the D3D12 and FidelityFX DLLs beside it and checks the result. Run through Build.cmd in the project folder.
param(
    [string]$GameFolder,
    # Without asking: create the desktop shortcut (-Shortcut) or not (-NoShortcut).
    [switch]$Shortcut,
    [switch]$NoShortcut,
    # Without asking: install missing tools (Y) or not (N).
    [ValidateSet("", "Y", "N")][string]$Install = ""
)
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "GameFolder.ps1")
. (Join-Path $PSScriptRoot "Tools.ps1")
$project = $script:Project

function Step([string]$Text) { Write-Host ""; Write-Host "== $Text" -ForegroundColor Cyan }
function Missing([string]$What, [string[]]$Help) {
    Write-Host ""
    Write-Host "MISSING: $What" -ForegroundColor Red
    foreach ($line in $Help) { Write-Host "  $line" }
    Write-Host ""
    Write-Host "Then run Build.cmd again (after installing tools, best after a restart)."
    exit 2
}

Write-Host "Building larp for Americas" -ForegroundColor White
Write-Host "Project folder: $project"

Step "1/6 Checking the tools (Visual Studio C++, Windows SDK, Rust)"
if (-not [Environment]::Is64BitOperatingSystem) { Missing "a 64-bit Windows" @("larp only runs on Windows 10/11 x64.") }
$redist = Join-Path $project "redist\D3D12"
foreach ($dll in "D3D12Core.dll", "d3d12SDKLayers.dll") {
    if (-not (Test-Path (Join-Path $redist $dll))) { Missing "redist\D3D12\$dll" @("The file belongs to the project: unpack the ZIP again, completely.") }
}
# AMD FidelityFX (FSR 4 upscaler and FSR frame generation); larp finds it in target\release\FidelityFX.
$fsrSource = Join-Path $project "redist\FidelityFX"
$fsrFiles = @("amd_fidelityfx_loader_dx12.dll", "amd_fidelityfx_upscaler_dx12.dll", "amd_fidelityfx_framegeneration_dx12.dll")
foreach ($file in $fsrFiles + "license.md") {
    if (-not (Test-Path (Join-Path $fsrSource $file))) { Missing "redist\FidelityFX\$file" @("The file belongs to the project: unpack the ZIP again, completely.") }
}
if (-not (Confirm-Tools $Install)) { exit 2 }
Write-Host "Visual Studio:   $(Find-VisualStudio)"
Write-Host "Shader compiler: $(Find-Dxc)"
Write-Host "Rust:            $(Find-Rust)"
# Files downloaded from the internet are marked; the mark does not stop the build or the DLLs from
# loading, but it can make Windows ask questions.
Get-ChildItem -LiteralPath $project -Recurse -File -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -notlike "$project\target\*" } | Unblock-File -ErrorAction SilentlyContinue

Step "2/6 Game folder"
$game = Read-GameFolder $GameFolder

Step "3/6 Building (5 to 15 minutes the first time; downloads Rust and libraries from the internet)"
Push-Location $project
try {
    # The Rust version from rust-toolchain.toml, installed explicitly (newer rustup versions no longer
    # fetch it by themselves).
    $channel = (Select-String -LiteralPath (Join-Path $project "rust-toolchain.toml") -Pattern 'channel\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
    Write-Host "Installing Rust $channel (if not there yet) ..."
    & rustup toolchain install $channel --profile minimal --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { Missing "Rust $channel" @("rustup could not install the version (internet connection?).") }
    & cargo build --release -p larp
    $code = $LASTEXITCODE
} finally {
    Pop-Location
}
if ($code -ne 0) {
    Write-Host ""
    Write-Host "The build failed (code $code). The messages above say why." -ForegroundColor Red
    exit 3
}

Step "4/6 Adding the D3D12 runtime (Agility SDK) and AMD FidelityFX (FSR 4, frame generation)"
$target = Join-Path $project "target\release\D3D12"
New-Item -ItemType Directory -Force $target | Out-Null
foreach ($dll in "D3D12Core.dll", "d3d12SDKLayers.dll") { Copy-Item (Join-Path $redist $dll) $target -Force }
Write-Host "to $target"
$fsrTarget = Join-Path $project "target\release\FidelityFX"
New-Item -ItemType Directory -Force $fsrTarget | Out-Null
foreach ($file in $fsrFiles + "license.md") { Copy-Item (Join-Path $fsrSource $file) $fsrTarget -Force }
Write-Host "to $fsrTarget"

Step "5/6 Checking the result"
$errors = @()
$larp = Join-Path $project "target\release\larp.exe"
if (-not (Test-Path $larp)) { $errors += "target\release\larp.exe is missing" }
$sources = @(Get-ChildItem (Join-Path $project "shaders\replace\*.hlsl")).Count
$replace = Join-Path $project "target\shader-replace"
$small = @(Get-ChildItem (Join-Path $replace "*.dxil") -ErrorAction SilentlyContinue).Count
$large = @(Get-ChildItem (Join-Path $replace "views-2097152\*.dxil") -ErrorAction SilentlyContinue).Count
if ($small -ne $sources) { $errors += "replacement shaders: $small of $sources compiled" }
if ($large -ne $sources) { $errors += "replacement shaders for the large heap (AMD): $large of $sources compiled" }
foreach ($dll in "D3D12Core.dll", "d3d12SDKLayers.dll") { if (-not (Test-Path (Join-Path $target $dll))) { $errors += "target\release\D3D12\$dll is missing" } }
foreach ($dll in $fsrFiles) { if (-not (Test-Path (Join-Path $fsrTarget $dll))) { $errors += "target\release\FidelityFX\$dll is missing" } }
if ($errors) {
    foreach ($e in $errors) { Write-Host "ERROR: $e" -ForegroundColor Red }
    exit 4
}
Write-Host "larp.exe, $sources replacement shaders (both heap sizes), the D3D12 and the FidelityFX DLLs are there." -ForegroundColor Green

Step "6/6 Desktop shortcut"
$create = $Shortcut
if (-not $Shortcut -and -not $NoShortcut) {
    $answer = Read-Host "Create the desktop shortcut 'Americas (larp)'? [Y/n]"
    $create = -not ($answer -match '^\s*n')
}
if ($create) {
    $link = New-DesktopShortcut $game
    Write-Host "Created: $link"
}

Write-Host ""
Write-Host "Done. Start with Americas.exe, Start.cmd or the shortcut." -ForegroundColor Green
Write-Host "The first start takes long: the graphics driver compiles the shaders. See README.md."
exit 0
