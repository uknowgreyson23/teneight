# Builds TenEight and puts a ready-to-copy folder in dist\TenEight (and the release zip next to it).
#   .\build.ps1              build everything
#   .\build.ps1 -Install     also copy it into the game's mods folder (-Game to pick the game folder)
#
# local\ids (not in the repository) holds the ID card made from your own game files with
# tools\Make-IdCard.ps1; -Install copies it into the game's mods folder too. It never goes into
# dist or the zip.
param(
    [switch]$Install,
    [string]$Game = 'C:\Games\GTA6\Grand Theft Auto VI'
)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$out = Join-Path $root 'dist\TenEight'
$version = 'v' + (Select-String (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value

# Folder under mods\, crate's DLL name, the name it ships as.
$parts = @(
    @('duty', 'teneight_duty', 'TenEight.Duty'),
    @('uniform', 'teneight_uniform', 'TenEight.Uniform'),
    @('loadout', 'teneight_loadout', 'TenEight.Loadout'),
    @('patrol', 'teneight_patrol', 'TenEight.Patrol'),
    @('idcheck', 'teneight_idcheck', 'TenEight.IdCheck'),
    @('detain', 'teneight_detain', 'TenEight.Detain'),
    @('backup', 'teneight_backup', 'TenEight.Backup')
)

foreach ($p in $parts) {
    Push-Location (Join-Path $root "mods\$($p[0])")
    try {
        cargo build --release
        if ($LASTEXITCODE) { throw "mod $($p[0]) failed to build" }
    } finally { Pop-Location }
}
Push-Location $root
try {
    cargo build --release -p teneight-launcher
    if ($LASTEXITCODE) { throw 'launcher failed to build' }
} finally { Pop-Location }

if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory -Force $out, (Join-Path $out 'ids') | Out-Null
$rel = 'target\x86_64-pc-windows-msvc\release'
foreach ($p in $parts) {
    Copy-Item (Join-Path $root "mods\$($p[0])\$rel\$($p[1]).dll") (Join-Path $out "$($p[2]).asi")
}
Copy-Item (Join-Path $root 'target\release\TenEight.exe') $out
Copy-Item (Join-Path $root 'config\*.toml') $out
Copy-Item (Join-Path $root 'config\README.txt') $out
Copy-Item (Join-Path $root 'CHANGELOG.md') (Join-Path $out 'CHANGELOG.txt')
Copy-Item (Join-Path $root 'tools\Make-IdCard.ps1') (Join-Path $out 'ids')
Set-Content -Path (Join-Path $out 'VERSION.txt') -Value "TenEight $version" -Encoding ascii
$zip = Join-Path $root "dist\TenEight-$version.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path $out -DestinationPath $zip
Write-Host "Built $version`: $out and $zip"

if ($Install) {
    $dest = Join-Path $Game 'mods\TenEight'
    New-Item -ItemType Directory -Force $dest | Out-Null
    # Settings you changed in the game folder are kept: only new .toml files are copied over.
    Get-ChildItem $out | Where-Object { $_.Extension -ne '.toml' -or -not (Test-Path (Join-Path $dest $_.Name)) } |
        ForEach-Object { Copy-Item $_.FullName $dest -Recurse -Force }
    $local = Join-Path $root 'local\ids'
    foreach ($f in Get-ChildItem $local -File -ErrorAction SilentlyContinue | Where-Object { $_.Extension -in '.bmp', '.toml' }) {
        Copy-Item $f.FullName (Join-Path $dest 'ids') -Force
    }
    # Up to 0.0.3 this was called Badge305.
    $old = Join-Path $Game 'mods\Badge305'
    if (Test-Path (Join-Path $old 'Badge305.exe')) {
        Remove-Item $old -Recurse -Force
        Write-Host "Removed the old Badge305 folder"
    }
    Write-Host "Installed: $dest"
}
