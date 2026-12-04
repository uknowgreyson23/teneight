# Links Spillman CAD 6.3 to GTA VI through TenEight.
#
# Adds one line to the CAD's pages that loads TenEight's link script from TenEight.exe
# (http://127.0.0.1:8190/teneight-cad-link.js). With TenEight.exe open and the game running,
# your unit logs on in the CAD when you go on duty, moves on the CAD map, and your traffic
# stops, ID checks, citations and arrests become calls in it. With TenEight.exe closed the CAD
# works exactly as before.
#
#   powershell -ExecutionPolicy Bypass -File .\Link-SpillmanCAD.ps1           link it
#   powershell -ExecutionPolicy Bypass -File .\Link-SpillmanCAD.ps1 -Remove   undo it
#   -Cad <folder>   where Spillman CAD is installed (found by itself if left out)
#
# Each page changed is kept as it was in a .teneight-backup file next to it, and -Remove puts
# those back. Close Spillman CAD before running this.
param(
    [string]$Cad = '',
    [switch]$Remove
)
$ErrorActionPreference = 'Stop'

if (-not $Cad) {
    $root = Join-Path $env:LOCALAPPDATA 'Programs'
    $found = @(Get-ChildItem $root -Directory -Filter 'Spillman CAD*' -ErrorAction SilentlyContinue |
        Where-Object { Test-Path (Join-Path $_.FullName 'SpillmanCAD.exe') } | Sort-Object Name -Descending)
    if (-not $found) { throw "Spillman CAD isn't installed in $root. Give its folder with -Cad." }
    $Cad = $found[0].FullName
}
$web = Join-Path $Cad 'web'
if (-not (Test-Path (Join-Path $Cad 'SpillmanCAD.exe')) -or -not (Test-Path $web)) { throw "No Spillman CAD in $Cad." }
if (Get-Process SpillmanCAD -ErrorAction SilentlyContinue) { throw 'Close Spillman CAD first.' }

# The pages that run the CAD, its windows and its maps.
$pages = @(
    'bmdt\native.html', 'flex.html', 'index.html', 'touch\index.html',
    'ui\modules\apps\BlueLineOS\os\index.html', 'ui\modules\apps\BlueLineOS\os\apps\app.html',
    'ui\modules\apps\BlueLineOS\os\apps\flexwin.html'
)
$line = '<script src="http://127.0.0.1:8190/teneight-cad-link.js"></script>'
$utf8 = New-Object System.Text.UTF8Encoding $false
$changed = 0
foreach ($p in $pages) {
    $file = Join-Path $web $p
    if (-not (Test-Path $file)) { continue }
    $backup = "$file.teneight-backup"
    if ($Remove) {
        if (Test-Path $backup) { Move-Item $backup $file -Force; $changed++ }
        continue
    }
    $text = [IO.File]::ReadAllText($file)
    if ($text.Contains('teneight-cad-link.js')) { continue }
    if (-not (Test-Path $backup)) { Copy-Item $file $backup }
    # First thing in <head>, so it's there before the maps load.
    $m = [regex]::Match($text, '<head[^>]*>', 'IgnoreCase')
    $text = if ($m.Success) { $text.Insert($m.Index + $m.Length, "`n  $line") } else { "$line`n$text" }
    [IO.File]::WriteAllText($file, $text, $utf8)
    $changed++
}
if ($Remove) { Write-Host "Spillman CAD in $Cad is back as it was ($changed page(s))." }
else { Write-Host "Linked Spillman CAD in $Cad ($changed page(s)). Open TenEight.exe, then Spillman CAD." }
