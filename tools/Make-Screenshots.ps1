# Makes the ID card pictures in docs\screenshots from the cards in local\ids, filled in with sample
# people by card-preview (the mod's own drawing code), as the game shows them.
#   powershell -ExecutionPolicy Bypass -File tools\Make-Screenshots.ps1
#
# Only filled-in cards go in the repository, never a blank one: the blank cards are made from the
# game's own textures and stay in local\ids.
param(
    [string]$Ids = (Join-Path $PSScriptRoot '..\local\ids'),
    [string]$Out = (Join-Path $PSScriptRoot '..\docs\screenshots')
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"

$tool = Join-Path $PSScriptRoot 'card-preview'
Push-Location $tool
try {
    cargo build --release -q
    if ($LASTEXITCODE) { throw 'card-preview failed to build' }
} finally { Pop-Location }

$tmp = Join-Path ([IO.Path]::GetTempPath()) 'teneight-shots'
if (Test-Path $tmp) { Remove-Item $tmp -Recurse -Force }
& (Join-Path $tool 'target\release\card-preview.exe') $Ids $tmp
if ($LASTEXITCODE) { throw 'card-preview failed' }

New-Item -ItemType Directory -Force $Out | Out-Null
# card-preview writes plain uncompressed PNGs; saving them again through .NET compresses them.
$names = @{
    'leonida_license_shot.png' = 'leonida.png'; 'liberty_license_shot.png' = 'liberty.png'; 'vcpd_id_shot.png' = 'vcpd.png'
    'liberty_license_back_shot.png' = 'liberty_back.png'; 'vcpd_id_back_shot.png' = 'vcpd_back.png'
    'citation_shot.png' = 'citation.png'
}
foreach ($n in $names.Keys) {
    $src = Join-Path $tmp $n
    if (-not (Test-Path $src)) { continue }
    $img = [Drawing.Image]::FromFile($src)
    try { $img.Save((Join-Path $Out $names[$n]), [Drawing.Imaging.ImageFormat]::Png) } finally { $img.Dispose() }
    Write-Host "$($names[$n])"
}
Remove-Item $tmp -Recurse -Force
