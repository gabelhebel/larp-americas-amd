# Shared by Build.ps1 and Start.ps1: asks for the game folder (the folder with
# game_scarlett_master.exe) and remembers it in game-folder.txt in the project folder.

$script:Project = Split-Path -Parent $PSScriptRoot
$script:GameExe = "game_scarlett_master.exe"
$script:RememberFile = Join-Path $script:Project "game-folder.txt"

function Get-RememberedGameFolder {
    if (Test-Path -LiteralPath $script:RememberFile) {
        $remembered = (Get-Content -LiteralPath $script:RememberFile -Raw -ErrorAction SilentlyContinue)
        if ($remembered) { return $remembered.Trim() }
    }
    return $null
}

# A path as typed: quotes removed; the exe itself becomes its folder.
function ConvertTo-GameFolder([string]$Text) {
    $path = $Text.Trim().Trim('"').Trim("'").Trim()
    if (-not $path) { return $null }
    $path = [Environment]::ExpandEnvironmentVariables($path)
    if ($path -match '\.exe$') { $path = Split-Path -Parent $path }
    return $path.TrimEnd('\', '/')
}

function Test-GameFolder([string]$Folder) {
    return $Folder -and (Test-Path -LiteralPath (Join-Path $Folder $script:GameExe) -PathType Leaf)
}

function Select-FolderByDialog {
    try {
        Add-Type -AssemblyName System.Windows.Forms
        $dialog = New-Object System.Windows.Forms.FolderBrowserDialog
        $dialog.Description = "Choose the game folder (the folder with $script:GameExe)"
        $dialog.ShowNewFolderButton = $false
        if ($dialog.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { return $dialog.SelectedPath }
    } catch {
        Write-Host "The folder picker did not open: $_" -ForegroundColor Yellow
    }
    return $null
}

# The remembered game folder if it is still valid; otherwise asks (Read-GameFolder).
function Get-GameFolder([string]$Given) {
    if (-not $Given) {
        $remembered = Get-RememberedGameFolder
        if (Test-GameFolder $remembered) { return $remembered }
        if ($remembered) { Write-Host "The remembered game folder '$remembered' no longer contains $script:GameExe." -ForegroundColor Yellow }
    }
    return Read-GameFolder $Given
}

# Asks for the game folder until one with game_scarlett_master.exe is given, and remembers it.
# $Given (the scripts' -GameFolder parameter) replaces the question.
function Read-GameFolder([string]$Given) {
    if ($Given) {
        $folder = ConvertTo-GameFolder $Given
        if (-not (Test-GameFolder $folder)) {
            throw "There is no $script:GameExe in '$folder'."
        }
        Set-Content -LiteralPath $script:RememberFile -Value $folder -Encoding UTF8
        return $folder
    }
    $remembered = Get-RememberedGameFolder
    if (-not (Test-GameFolder $remembered)) { $remembered = $null }
    Write-Host ""
    Write-Host "Where is the game? This means the folder with $script:GameExe" -ForegroundColor Cyan
    Write-Host "(e.g. D:\Games\Americas\Gamedata). You can also drag the folder into this window."
    while ($true) {
        if ($remembered) {
            $answer = Read-Host "Game folder [Enter = $remembered]"
            if (-not $answer.Trim()) { $answer = $remembered }
        } else {
            $answer = Read-Host "Game folder [Enter = choose a folder]"
            if (-not $answer.Trim()) {
                $answer = Select-FolderByDialog
                if (-not $answer) { Write-Host "No folder chosen." -ForegroundColor Yellow; continue }
            }
        }
        $folder = ConvertTo-GameFolder $answer
        if (Test-GameFolder $folder) {
            Set-Content -LiteralPath $script:RememberFile -Value $folder -Encoding UTF8
            Write-Host "Game folder: $folder" -ForegroundColor Green
            return $folder
        }
        Write-Host "There is no $script:GameExe in '$folder'. Please give the right folder." -ForegroundColor Red
    }
}

function New-DesktopShortcut([string]$GameFolder) {
    $desktop = [Environment]::GetFolderPath("Desktop")
    $link = Join-Path $desktop "Americas (larp).lnk"
    $shell = New-Object -ComObject WScript.Shell
    $shortcut = $shell.CreateShortcut($link)
    # Americas.exe (the launcher), else Start.cmd; both run scripts\Start.ps1.
    $target = Join-Path $script:Project "Americas.exe"
    if (-not (Test-Path -LiteralPath $target)) { $target = Join-Path $script:Project "Start.cmd" }
    $shortcut.TargetPath = $target
    $shortcut.WorkingDirectory = $script:Project
    $shortcut.IconLocation = (Join-Path $GameFolder $script:GameExe) + ",0"
    $shortcut.Description = "Start Americas through larp"
    $shortcut.Save()
    return $link
}
