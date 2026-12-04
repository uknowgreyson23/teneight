# Makes the copy of Spillman CAD 6.3 that goes in the release zip (since v0.3.4), from the one
# installed on this PC, in target\cad-pack\SpillmanCAD. build.ps1 adds it to the zip as
# ten_eight\cad\SpillmanCAD-6.3 when it's there.
#
# Left out: the Motorola Flex manuals (library\ and the manuals folder with the user manual PDF),
# and TenEight's link patches (the original pages from the *.teneight-backup files go in instead,
# so Setup links the CAD the usual way). The personal Flex Mobile login's password hash is taken
# out, so nothing of the password is published; that copy signs in with any password.

param([string]$Cad = '')

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
if (-not $Cad) {
    $Cad = Get-ChildItem (Join-Path $env:LOCALAPPDATA 'Programs') -Directory -Filter 'Spillman CAD*' |
        Where-Object { Test-Path (Join-Path $_.FullName 'SpillmanCAD.exe') } |
        Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName
}
if (-not $Cad -or -not (Test-Path (Join-Path $Cad 'SpillmanCAD.exe'))) { throw 'No Spillman CAD installed.' }

$out = Join-Path $root 'target\cad-pack\SpillmanCAD'
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory -Force $out | Out-Null

$base = (Resolve-Path $Cad).Path.TrimEnd('\')
Get-ChildItem $base -Recurse -File | ForEach-Object {
    $rel = $_.FullName.Substring($base.Length + 1)
    if ($rel -like 'library\*' -or $rel -like '*\manuals\*') { return }
    # Motorola's logos and emblem: not ours to publish.
    if ($_.Name -like '*motorola*' -or $_.Name -like '*emblem*') { return }
    if ($rel -like '*.teneight-backup') { $rel = $rel.Substring(0, $rel.Length - '.teneight-backup'.Length) }
    elseif (Test-Path -LiteralPath "$($_.FullName).teneight-backup") { return }   # patched page: the backup goes in
    $dest = Join-Path $out $rel
    New-Item -ItemType Directory -Force -Path ([IO.Path]::GetDirectoryName($dest)) | Out-Null
    Copy-Item -LiteralPath $_.FullName -Destination $dest -Force
}

# No password hash in a published copy.
$mobile = Join-Path $out 'web\ui\modules\apps\BlueLineOS\os\apps\engines\flexmobile.js'
if (Test-Path $mobile) {
    $js = [IO.File]::ReadAllText($mobile)
    $js = [regex]::Replace($js, 'salt: "[0-9a-f]+", hash: "[0-9a-f]+", iterations: \d+ \};',
        'salt: "", hash: "", iterations: 0 }; // TenEight release copy: no password stored, any password signs in.')
    $js = [regex]::Replace($js, '(  function verifyPersonalLogin\(user, pass\) \{)(\r?\n)',
        '$1$2    if (!PERSONAL_ACCOUNT.hash) return Promise.resolve(String(user || "").trim().toLowerCase() === PERSONAL_ACCOUNT.username.toLowerCase());$2')
    [IO.File]::WriteAllText($mobile, $js)
    if ($js -match 'hash: "[0-9a-f]{16,}"') { throw 'The password hash is still in flexmobile.js.' }
    if ($js -notmatch 'if \(!PERSONAL_ACCOUNT.hash\)') { throw 'The sign-in change did not go into flexmobile.js.' }
}

Copy-Item (Join-Path $PSScriptRoot 'SpillmanCAD-READ-FIRST.txt') (Join-Path $out 'READ-FIRST-TenEight.txt') -Force
if (Get-ChildItem $out -Recurse -Include *.pdf) { throw 'A PDF is still in the pack.' }
$mb = (Get-ChildItem $out -Recurse -File | Measure-Object Length -Sum).Sum / 1MB
Write-Host ("Spillman CAD packed: {0} ({1:N0} MB)" -f $out, $mb)
