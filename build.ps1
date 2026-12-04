# Builds TenEight: a ready-to-copy folder in dist\ten_eight, the release zip, and the setup
# program with all of it packed inside (dist\TenEight-Setup-v<version>.exe).
#   .\build.ps1              build everything
#   .\build.ps1 -Install     also install it into the game, the way setup does (-Game to pick the
#                            game folder): into mods\ten_eight, moving an older mods\TenEight over
#
# local\ids (not in the repository) holds the ID cards made from your own game files with
# tools\Make-IdCard.ps1; -Install copies them into the game's mods folder too. They never go into
# dist, the zip or the setup.
param(
    [switch]$Install,
    [string]$Game = 'C:\Games\GTA6\Grand Theft Auto VI'
)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$out = Join-Path $root 'dist\ten_eight'
$version = 'v' + (Select-String (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value

# Folder under mods\, crate's DLL name, the name it ships as.
$parts = @(
    @('duty', 'teneight_duty', 'TenEight.Duty'),
    @('uniform', 'teneight_uniform', 'TenEight.Uniform'),
    @('loadout', 'teneight_loadout', 'TenEight.Loadout'),
    @('patrol', 'teneight_patrol', 'TenEight.Patrol'),
    @('idcheck', 'teneight_idcheck', 'TenEight.IdCheck'),
    @('detain', 'teneight_detain', 'TenEight.Detain'),
    @('backup', 'teneight_backup', 'TenEight.Backup'),
    @('traffic', 'teneight_traffic', 'TenEight.Traffic'),
    @('els', 'teneight_els', 'TenEight.ELS'),
    @('cad', 'teneight_cad', 'TenEight.Cad')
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
New-Item -ItemType Directory -Force (Join-Path $out 'cad') | Out-Null
Copy-Item (Join-Path $root 'tools\Link-SpillmanCAD.ps1') (Join-Path $out 'cad')
Set-Content -Path (Join-Path $out 'VERSION.txt') -Value "TenEight $version" -Encoding ascii
$zip = Join-Path $root "dist\TenEight-$version.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path $out -DestinationPath $zip
# Since v0.3.4 the zip carries the Spillman CAD 6.3 app too (tools\Pack-SpillmanCAD.ps1 makes it,
# without the Motorola manuals). Not in dist\ten_eight, so Setup doesn't copy it into the game.
$cadPack = Join-Path $root 'target\cad-pack\SpillmanCAD'
if (Test-Path (Join-Path $cadPack 'SpillmanCAD.exe')) {
    $stage = Join-Path $root 'target\cad-zip'
    if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
    New-Item -ItemType Directory -Force (Join-Path $stage 'ten_eight\cad') | Out-Null
    Copy-Item $cadPack (Join-Path $stage 'ten_eight\cad\SpillmanCAD-6.3') -Recurse
    Compress-Archive -Path (Join-Path $stage 'ten_eight') -DestinationPath $zip -Update
    Write-Host "Spillman CAD 6.3 added to $zip"
}

# The setup program, with everything in dist\ten_eight packed into it.
Push-Location $root
try {
    $env:TENEIGHT_PAYLOAD = $out
    cargo build --release -p teneight-setup
    if ($LASTEXITCODE) { throw 'setup failed to build' }
} finally {
    Remove-Item Env:TENEIGHT_PAYLOAD -ErrorAction SilentlyContinue
    Pop-Location
}
$setup = Join-Path $root "dist\TenEight-Setup-$version.exe"
Copy-Item (Join-Path $root 'target\release\TenEight-Setup.exe') $setup -Force
Write-Host "Built $version`: $out, $zip and $setup"

if ($Install) {
    # The same install setup does, without its window: mods\ten_eight, an older mods\TenEight
    # moved over, settings you changed kept.
    $run = Start-Process $setup -ArgumentList @('--quiet', '--game', "`"$Game`"") -Wait -PassThru
    $log = Join-Path $env:TEMP 'TenEight-setup.log'
    if (Test-Path $log) { Get-Content $log | ForEach-Object { Write-Host "  $_" } }
    if ($run.ExitCode) { throw "setup --quiet failed (exit $($run.ExitCode))" }
    $dest = Join-Path $Game 'mods\ten_eight'
    $local = Join-Path $root 'local\ids'
    foreach ($f in Get-ChildItem $local -File -ErrorAction SilentlyContinue | Where-Object { $_.Extension -in '.bmp', '.toml' }) {
        Copy-Item $f.FullName (Join-Path $dest 'ids') -Force
    }
    Write-Host "Installed: $dest"
}
