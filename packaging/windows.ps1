param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$Notices,
    [Parameter(Mandatory)][string]$Destination
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$manifest = Get-Content -Raw -LiteralPath "$root/Cargo.toml"
if ($manifest -notmatch '(?ms)^\[package\]\s*(?<body>.*?)(?=^\[|\z)' -or
    $Matches.body -notmatch '(?m)^version\s*=\s*"(?<ver>\d+\.\d+\.\d+)"\s*$') {
    throw "Expected a numeric Cargo package version."
}
$version = $Matches.ver
$folder = Join-Path $Destination "Nuvra-$version-Windows-x64"
$setup = "$folder-Setup.exe"
if ((Test-Path $folder) -or (Test-Path "$folder.zip") -or (Test-Path $setup)) {
    throw "Choose a fresh destination."
}
New-Item -ItemType Directory -Path $folder | Out-Null
Copy-Item -LiteralPath $Executable -Destination "$folder/Nuvra.exe"
Copy-Item -LiteralPath $Notices -Destination "$folder/NOTICES.txt"
Copy-Item -Path "$root/assets/fonts/*LICENSE.txt" -Destination $folder
Copy-Item -LiteralPath "$root/LICENSE" -Destination "$folder/LICENSE.txt"
Copy-Item -LiteralPath "$root/README.md" -Destination "$folder/README.txt"
Compress-Archive -LiteralPath $folder -DestinationPath "$folder.zip"
$compiler = Join-Path $env:WINDIR "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
$metadata = Join-Path $Destination ("Build-" + [guid]::NewGuid() + ".cs")
$remover = Join-Path $Destination ("Remove-" + [guid]::NewGuid() + ".exe")
try {
    $docs = foreach ($doc in Get-ChildItem -LiteralPath $folder -Filter '*.txt' -File) {
        if ($doc.Name -notmatch '^[a-zA-Z0-9_.-]+$') { throw "Unsupported documentation filename." }
        '        { "' + $doc.Name + '", "' + (Get-FileHash -Algorithm SHA256 -LiteralPath $doc.FullName).Hash + '" },'
    }
    @"
using System.Reflection;
using System.Collections.Generic;
[assembly: AssemblyVersion("$version.0")]
[assembly: AssemblyProduct("Nuvra")]
internal static class Build {
    internal const string Version = "$version";
    internal static readonly Dictionary<string,string> Docs = new Dictionary<string,string> {
$($docs -join [Environment]::NewLine)
    };
}
"@ | Set-Content -Encoding UTF8 -LiteralPath $metadata
    $flags = @('/nologo','/target:winexe','/platform:x64','/reference:System.IO.Compression.dll')
    & $compiler @flags /define:UNINSTALL "/out:$remover" "$PSScriptRoot\Setup.cs" $metadata
    if ($LASTEXITCODE -ne 0) { throw "Uninstaller compilation failed" }
    & $compiler @flags "/resource:$folder.zip,payload" "/resource:$remover,uninstaller" "/out:$setup" "$PSScriptRoot\Setup.cs" $metadata
    if ($LASTEXITCODE -ne 0) { throw "Setup compilation failed" }
} finally {
    Remove-Item -LiteralPath $metadata,$remover -ErrorAction SilentlyContinue
}
Get-FileHash -LiteralPath "$folder.zip",$setup,"$folder/Nuvra.exe" | Format-List
