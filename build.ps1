# Builds Badge305 and puts a ready-to-copy folder in dist\Badge305.
#   .\build.ps1              build everything
#   .\build.ps1 -Install     also copy it into the game's mods folder (-Game to pick the game folder)
param(
    [switch]$Install,
    [string]$Game = 'C:\Games\GTA6\Grand Theft Auto VI'
)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$out = Join-Path $root 'dist\Badge305'

function Build-Mod($dir) {
    Push-Location (Join-Path $root "mods\$dir")
    try {
        cargo build --release
        if ($LASTEXITCODE) { throw "mod $dir failed to build" }
    } finally { Pop-Location }
}

Build-Mod duty
Build-Mod loadout
Push-Location $root
try {
    cargo build --release -p badge305-launcher
    if ($LASTEXITCODE) { throw 'launcher failed to build' }
} finally { Pop-Location }

New-Item -ItemType Directory -Force $out | Out-Null
$rel = 'target\x86_64-pc-windows-msvc\release'
Copy-Item (Join-Path $root "mods\duty\$rel\badge305_duty.dll") (Join-Path $out 'Badge305.Duty.asi') -Force
Copy-Item (Join-Path $root "mods\loadout\$rel\badge305_loadout.dll") (Join-Path $out 'Badge305.Loadout.asi') -Force
Copy-Item (Join-Path $root 'target\release\Badge305.exe') $out -Force
Copy-Item (Join-Path $root 'config\Badge305.Loadout.toml') $out -Force
Copy-Item (Join-Path $root 'config\README.txt') $out -Force
Write-Host "Built: $out"

if ($Install) {
    $dest = Join-Path $Game 'mods\Badge305'
    New-Item -ItemType Directory -Force $dest | Out-Null
    Copy-Item (Join-Path $out '*') $dest -Force
    Write-Host "Installed: $dest"
}
