# Builds Badge305 and puts a ready-to-copy folder in dist\Badge305 (and the release zip next to it).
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
$out = Join-Path $root 'dist\Badge305'
$version = (Select-String (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value

function Build-Mod($dir) {
    Push-Location (Join-Path $root "mods\$dir")
    try {
        cargo build --release
        if ($LASTEXITCODE) { throw "mod $dir failed to build" }
    } finally { Pop-Location }
}

Build-Mod duty
Build-Mod loadout
Build-Mod idcheck
Build-Mod patrol
Build-Mod detain
Push-Location $root
try {
    cargo build --release -p badge305-launcher
    if ($LASTEXITCODE) { throw 'launcher failed to build' }
} finally { Pop-Location }

if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory -Force $out, (Join-Path $out 'ids') | Out-Null
$rel = 'target\x86_64-pc-windows-msvc\release'
Copy-Item (Join-Path $root "mods\duty\$rel\badge305_duty.dll") (Join-Path $out 'Badge305.Duty.asi')
Copy-Item (Join-Path $root "mods\loadout\$rel\badge305_loadout.dll") (Join-Path $out 'Badge305.Loadout.asi')
Copy-Item (Join-Path $root "mods\idcheck\$rel\badge305_idcheck.dll") (Join-Path $out 'Badge305.IdCheck.asi')
Copy-Item (Join-Path $root "mods\patrol\$rel\badge305_patrol.dll") (Join-Path $out 'Badge305.Patrol.asi')
Copy-Item (Join-Path $root "mods\detain\$rel\badge305_detain.dll") (Join-Path $out 'Badge305.Detain.asi')
Copy-Item (Join-Path $root 'target\release\Badge305.exe') $out
Copy-Item (Join-Path $root 'config\*.toml') $out
Copy-Item (Join-Path $root 'config\README.txt') $out
Copy-Item (Join-Path $root 'tools\Make-IdCard.ps1') (Join-Path $out 'ids')
$zip = Join-Path $root "dist\Badge305-$version.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path $out -DestinationPath $zip
Write-Host "Built: $out and $zip"

if ($Install) {
    $dest = Join-Path $Game 'mods\Badge305'
    New-Item -ItemType Directory -Force $dest | Out-Null
    Copy-Item (Join-Path $out '*') $dest -Recurse -Force
    $local = Join-Path $root 'local\ids'
    foreach ($f in 'leonida_license.bmp', 'leonida_license.toml') {
        if (Test-Path (Join-Path $local $f)) { Copy-Item (Join-Path $local $f) (Join-Path $dest 'ids') -Force }
    }
    Write-Host "Installed: $dest"
}
