param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$Notices,
    [Parameter(Mandatory)][string]$Destination
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$folder = Join-Path $Destination "Nuvra-0.6.0-Windows-x64"
$setup = "$folder-Setup.exe"
if ((Test-Path $folder) -or (Test-Path "$folder.zip") -or (Test-Path $setup)) {
    throw "Choose a fresh destination."
}
New-Item -ItemType Directory -Path $folder | Out-Null
Copy-Item -LiteralPath $Executable -Destination "$folder/Nuvra.exe"
Copy-Item -LiteralPath $Notices -Destination "$folder/NOTICES.txt"
Copy-Item -Path "$root/assets/fonts/*LICENSE.txt" -Destination $folder
Copy-Item -LiteralPath "$root/README.md" -Destination "$folder/README.txt"
Compress-Archive -LiteralPath $folder -DestinationPath "$folder.zip"
$compiler = Join-Path $env:WINDIR "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
& $compiler /nologo /target:winexe /platform:x64 /reference:System.IO.Compression.dll "/resource:$folder.zip,payload" "/out:$setup" "$PSScriptRoot\Setup.cs"
if ($LASTEXITCODE -ne 0) { throw "Setup compilation failed" }
Get-FileHash -LiteralPath "$folder.zip",$setup,"$folder/Nuvra.exe" | Format-List
