# Builds Americas.exe (the launcher in the project folder) from Americas.cs with the C# compiler of
# .NET Framework 4, which comes with every Windows 10/11, and the icon Americas.ico beside this script.
# Only needed after a change to Americas.cs; Americas.exe ships ready in the project.
$ErrorActionPreference = "Stop"
$here = $PSScriptRoot
$project = Split-Path -Parent (Split-Path -Parent $here)
$csc = Join-Path $env:WINDIR "Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if (-not (Test-Path $csc)) { $csc = Join-Path $env:WINDIR "Microsoft.NET\Framework\v4.0.30319\csc.exe" }
$exe = Join-Path $project "Americas.exe"
& $csc /nologo /target:exe /optimize+ /platform:anycpu "/win32icon:$(Join-Path $here 'Americas.ico')" "/out:$exe" (Join-Path $here "Americas.cs")
if ($LASTEXITCODE -ne 0) { throw "csc failed ($LASTEXITCODE)" }
Write-Host "Built: $exe"
