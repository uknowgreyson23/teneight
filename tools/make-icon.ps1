# Draws the TenEight icon (a shield with a star, "10-8" on the big sizes) and writes
# launcher\res\teneight.ico with 16 to 256 pixel images. Run it again after changing the drawing.
#   powershell -ExecutionPolicy Bypass -File tools\make-icon.ps1
param([string]$Out = (Join-Path $PSScriptRoot '..\launcher\res\teneight.ico'))
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

function Shield([float]$s) {
    # A police shield: flat top with notched corners, sides curving into a point.
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath
    $l = 0.12 * $s; $r = 0.88 * $s; $t = 0.08 * $s
    $p.AddLine($l + 0.08 * $s, $t, $r - 0.08 * $s, $t)
    $p.AddLine($r - 0.08 * $s, $t, $r, $t + 0.08 * $s)
    $p.AddBezier($r, $t + 0.08 * $s, $r, 0.55 * $s, 0.72 * $s, 0.80 * $s, 0.5 * $s, 0.94 * $s)
    $p.AddBezier(0.5 * $s, 0.94 * $s, 0.28 * $s, 0.80 * $s, $l, 0.55 * $s, $l, $t + 0.08 * $s)
    $p.CloseFigure()
    $p
}

function Star([float]$cx, [float]$cy, [float]$ro, [float]$ri) {
    $pts = New-Object 'System.Drawing.PointF[]' 10
    for ($i = 0; $i -lt 10; $i++) {
        $a = -[Math]::PI / 2 + $i * [Math]::PI / 5
        $rad = if ($i % 2 -eq 0) { $ro } else { $ri }
        $pts[$i] = New-Object System.Drawing.PointF ([float]($cx + $rad * [Math]::Cos($a))), ([float]($cy + $rad * [Math]::Sin($a)))
    }
    $pts
}

function Draw([int]$n) {
    $bmp = New-Object System.Drawing.Bitmap $n, $n, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'
    $g.TextRenderingHint = 'AntiAliasGridFit'
    $g.Clear([System.Drawing.Color]::Transparent)
    $s = [float]$n
    $shield = Shield $s
    $fill = New-Object System.Drawing.Drawing2D.LinearGradientBrush (New-Object System.Drawing.PointF 0, 0), (New-Object System.Drawing.PointF 0, $s), ([System.Drawing.Color]::FromArgb(255, 44, 110, 220)), ([System.Drawing.Color]::FromArgb(255, 16, 40, 96))
    $g.FillPath($fill, $shield)
    $edge = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(255, 226, 184, 74)), ([float][Math]::Max(1.0, $s * 0.055))
    $edge.LineJoin = 'Round'
    $g.DrawPath($edge, $shield)
    $gold = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 244, 206, 96))
    $big = $n -ge 48
    $cy = if ($big) { 0.39 * $s } else { 0.47 * $s }
    $g.FillPolygon($gold, (Star (0.5 * $s) $cy (0.25 * $s) (0.105 * $s)))
    if ($big) {
        $font = New-Object System.Drawing.Font 'Segoe UI', ([float](0.15 * $s)), ([System.Drawing.FontStyle]::Bold), ([System.Drawing.GraphicsUnit]::Pixel)
        $fmt = New-Object System.Drawing.StringFormat
        $fmt.Alignment = 'Center'
        $white = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 236, 240, 248))
        $g.DrawString('10-8', $font, $white, (New-Object System.Drawing.RectangleF 0, ([float](0.60 * $s)), $s, ([float](0.2 * $s))), $fmt)
    }
    $g.Dispose()
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    , $ms.ToArray()
}

$sizes = 16, 24, 32, 48, 64, 128, 256
$images = foreach ($n in $sizes) { , (Draw $n) }
$fs = [System.IO.File]::Create([System.IO.Path]::GetFullPath($Out))
$w = New-Object System.IO.BinaryWriter $fs
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $n = $sizes[$i]; $len = $images[$i].Length
    $dim = if ($n -ge 256) { 0 } else { $n }
    $w.Write([byte]$dim); $w.Write([byte]$dim); $w.Write([byte]0); $w.Write([byte]0)
    $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$len); $w.Write([uint32]$offset)
    $offset += $len
}
foreach ($img in $images) { $w.Write($img) }
$w.Close()
Write-Host "Wrote $Out"
