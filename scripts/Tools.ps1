# Part of Build.ps1: checks the tools needed to build (Visual Studio C++, Windows SDK with dxc.exe, Rust)
# and installs missing ones with winget if the user agrees. Without winget, or on No, it says what to
# install by hand.

# Visual Studio 2022 Build Tools with C++ and (through the recommended parts) the Windows 11 SDK; larp
# was built and tested with these.
$script:VsPackage = "Microsoft.VisualStudio.2022.BuildTools"
$script:VsSelection = "--add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
$script:SdkPackage = "Microsoft.WindowsSDK.10.0.26100"
$script:RustPackage = "Rustlang.Rustup"

# Reads PATH again from the registry (after an install in this window), plus Rust's folder.
function Update-Path {
    $parts = @()
    $cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
    if (Test-Path (Join-Path $cargoBin "cargo.exe")) { $parts += $cargoBin }
    $parts += [Environment]::GetEnvironmentVariable("Path", "Machine") -split ';'
    $parts += [Environment]::GetEnvironmentVariable("Path", "User") -split ';'
    $parts += $env:Path -split ';'
    $env:Path = (($parts | Where-Object { $_ }) | Select-Object -Unique) -join ';'
}

function Get-VsWhere { Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe" }

# Path of a Visual Studio with the C++ compiler, else $null.
function Find-VisualStudio {
    $vswhere = Get-VsWhere
    if (-not (Test-Path $vswhere)) { return $null }
    $path = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    return ($path | Select-Object -First 1)
}

# Path of a Visual Studio without the C++ compiler (to add it to), else $null.
function Find-VisualStudioWithoutCpp {
    $vswhere = Get-VsWhere
    if (-not (Test-Path $vswhere)) { return $null }
    return (& $vswhere -latest -products * -property installationPath | Select-Object -First 1)
}

# dxc.exe from the DXC environment variable or the newest Windows SDK, else $null.
function Find-Dxc {
    if ($env:DXC -and (Test-Path $env:DXC)) { return $env:DXC }
    return (Get-ChildItem (Join-Path ${env:ProgramFiles(x86)} "Windows Kits\10\bin\*\x64\dxc.exe") -ErrorAction SilentlyContinue |
        Sort-Object FullName | Select-Object -Last 1 -ExpandProperty FullName)
}

function Find-Rust {
    $cargo = Get-Command cargo -ErrorAction SilentlyContinue
    if ($cargo -and (Get-Command rustup -ErrorAction SilentlyContinue)) { return $cargo.Source }
    return $null
}

function Find-Winget { return (Get-Command winget -ErrorAction SilentlyContinue) }

# Installs a winget package; $true on success (also: it was already there).
function Install-Package([string]$Id, [string]$Override) {
    $arguments = @("install", "--id", $Id, "--exact", "--source", "winget",
        "--accept-package-agreements", "--accept-source-agreements")
    if ($Override) { $arguments += @("--override", $Override) }
    Write-Host "winget $($arguments -join ' ')" -ForegroundColor DarkGray
    & winget @arguments | Out-Host
    # 0 = installed; -1978335189 (0x8A15002B) = already installed, nothing newer.
    return ($LASTEXITCODE -eq 0 -or $LASTEXITCODE -eq -1978335189)
}

# Adds the C++ compiler and the SDK to an existing Visual Studio (asks for administrator rights).
function Add-CppToVisualStudio([string]$Path) {
    $setup = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\setup.exe"
    if (-not (Test-Path $setup)) { return $false }
    $arguments = "modify --installPath `"$Path`" $script:VsSelection --passive --norestart"
    Write-Host "$setup $arguments" -ForegroundColor DarkGray
    try {
        $p = Start-Process -FilePath $setup -ArgumentList $arguments -Verb RunAs -Wait -PassThru
        return ($p.ExitCode -eq 0 -or $p.ExitCode -eq 3010)
    } catch {
        Write-Host "The Visual Studio Installer did not start: $_" -ForegroundColor Yellow
        return $false
    }
}

# What is missing: objects with Name, Key, Install (text) and Manual (how to install by hand).
function Get-MissingTools {
    $missing = @()
    if (-not (Find-VisualStudio)) {
        $existing = Find-VisualStudioWithoutCpp
        $missing += [pscustomobject]@{
            Name = "Visual Studio C++ compiler (MSVC)"
            Key = "vs"
            Install = if ($existing) { "add C++ to the Visual Studio already installed ($existing)" } else { "Visual Studio 2022 Build Tools with C++ and the Windows SDK (about 3-6 GB)" }
            Manual = @(
                "Visual Studio 2022 Build Tools: https://visualstudio.microsoft.com/downloads/ (under 'Tools for Visual Studio'),",
                "  tick 'Desktop development with C++' when installing (it includes the Windows SDK).",
                "or in PowerShell:",
                "  winget install --id $script:VsPackage --exact --override `"--wait --passive $script:VsSelection`"")
        }
    }
    if (-not (Find-Dxc)) {
        $missing += [pscustomobject]@{
            Name = "Windows SDK (shader compiler dxc.exe)"
            Key = "sdk"
            Install = "Windows SDK 10.0.26100"
            Manual = @(
                "Windows SDK: https://developer.microsoft.com/windows/downloads/windows-sdk/",
                "or in the Visual Studio Installer under 'Modify' tick a 'Windows 11 SDK',",
                "or in PowerShell:  winget install --id $script:SdkPackage --exact")
        }
    }
    if (-not (Find-Rust)) {
        $missing += [pscustomobject]@{
            Name = "Rust (rustup and cargo)"
            Key = "rust"
            Install = "Rustup (Build.cmd then fetches the right Rust version itself)"
            Manual = @(
                "Rust: https://rustup.rs (run rustup-init.exe, accept the defaults with Enter),",
                "or in PowerShell:  winget install --id $script:RustPackage --exact")
        }
    }
    return $missing
}

function Show-ManualSteps($Missing) {
    Write-Host ""
    Write-Host "Please install by hand:" -ForegroundColor Yellow
    foreach ($t in $Missing) {
        Write-Host ""
        Write-Host "- $($t.Name)" -ForegroundColor Yellow
        foreach ($line in $t.Manual) { Write-Host "  $line" }
    }
    Write-Host ""
    Write-Host "Then close this window and run Build.cmd again."
}

# Checks everything; if something is missing, offers to install it with winget. $true when everything
# is there afterwards. $Answer replaces the question (Y or N), for runs without input.
function Confirm-Tools([string]$Answer) {
    Update-Path
    $missing = @(Get-MissingTools)
    if (-not $missing) { return $true }

    Write-Host ""
    Write-Host "Still missing to build:" -ForegroundColor Yellow
    foreach ($t in $missing) { Write-Host "  - $($t.Name): $($t.Install)" }

    if (-not (Find-Winget)) {
        Write-Host ""
        Write-Host "winget (the Windows package manager) is not there, so Build.cmd cannot install anything itself." -ForegroundColor Yellow
        Write-Host "winget comes with the 'App Installer' from the Microsoft Store."
        Show-ManualSteps $missing
        return $false
    }

    Write-Host ""
    Write-Host "Build.cmd can install this now with winget. That needs internet, a few GB of space and"
    Write-Host "time (Visual Studio: 10-30 minutes). Windows will ask for administrator rights."
    Write-Host "With Y you accept the licenses of the packages (Microsoft Visual Studio / Windows SDK, Rust)."
    if (-not $Answer) { $Answer = Read-Host "Install now? [Y/n]" }
    if ($Answer -match '^\s*n') {
        Show-ManualSteps $missing
        return $false
    }

    # Visual Studio first: Rust uses its linker, and the SDK usually comes with it.
    foreach ($t in $missing) {
        Write-Host ""
        Write-Host "Installing: $($t.Name)" -ForegroundColor Cyan
        switch ($t.Key) {
            "vs" {
                $existing = Find-VisualStudioWithoutCpp
                if ($existing) { $null = Add-CppToVisualStudio $existing }
                else { $null = Install-Package $script:VsPackage "--wait --passive $script:VsSelection" }
            }
            "sdk" { if (-not (Find-Dxc)) { $null = Install-Package $script:SdkPackage } }
            "rust" { $null = Install-Package $script:RustPackage }
        }
        Update-Path
    }

    $missing = @(Get-MissingTools)
    if (-not $missing) {
        Write-Host ""
        Write-Host "All tools are installed now." -ForegroundColor Green
        return $true
    }
    Write-Host ""
    Write-Host "Not everything could be installed:" -ForegroundColor Red
    foreach ($t in $missing) { Write-Host "  - $($t.Name)" -ForegroundColor Red }
    Write-Host "A restart of the PC sometimes helps; otherwise please install by hand."
    Show-ManualSteps $missing
    return $false
}
