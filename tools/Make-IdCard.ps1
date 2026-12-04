# Turns the game's own blank Leonida driver license texture into the ID check card, 1:1 with the
# game: the front of the card, with the sample values (XXX-000-..., SURNAME, 00/00/0000, ...)
# taken out and every printed label left alone. Writes, into -Out:
#   leonida_license.bmp           the card front, 2x size, 32-bit with rounded corners
#   leonida_license.toml          where each value goes on it (TenEight.IdCheck reads this)
#   leonida_license_preview.png   the same card, to look at
#
# The texture is the game's, so it is not part of TenEight: export it from your own copy
# (data\ttdb\props\ttdb_props_3_3.ttpf, texture 31) and point -From at the PNG.
#
#   .\Make-IdCard.ps1 -From leonida_drivers_license_generic.png -Out "<game>\mods\TenEight\ids"
param(
    [Parameter(Mandatory)][string]$From,
    [Parameter(Mandatory)][string]$Out,
    [int]$Scale = 2,
    # Other cards with the same background (the named characters' licenses): used to rebuild it.
    [string[]]$Others = @()
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using System.Text;

public static class IdCard
{
    // name, box on the 512 x 512 texture (x, y, w, h), font
    static readonly object[][] Fields = {
        new object[] { "dln",      197,  52, 165, 18, "bold" },
        new object[] { "surname",  197,  69, 140, 16, "bold" },
        new object[] { "forename", 197,  84, 140, 16, "bold" },
        new object[] { "address1", 197, 100, 140, 16, "bold" },
        new object[] { "address2", 197, 115, 140, 16, "bold" },
        new object[] { "dob",      197, 130,  95, 16, "bold" },
        new object[] { "exp",      197, 145,  95, 16, "bold" },
        new object[] { "rest",     197, 159,  95, 16, "bold" },
        new object[] { "sex",      316, 130,  40, 16, "bold" },
        new object[] { "hgt",      316, 145,  60, 16, "bold" },
        new object[] { "end",      316, 159,  70, 16, "bold" },
        new object[] { "iss",      197, 197,  95, 14, "bold" },
        new object[] { "dd",       197, 210, 105, 13, "bold" },
        new object[] { "class",    409,  53,  22, 16, "bold" },
        new object[] { "sign",      24, 214, 115, 30, "regular" },
    };
    // name, x, top, cap height, room, style, width factor (texture pixels)
    static readonly object[][] Slots = {
        new object[] { "dln",      199,  56, 11, 205, "bold", 0.95 },
        new object[] { "surname",  199,  72, 10, 160, "bold", 0.95 },
        new object[] { "forename", 200,  88, 10, 160, "bold", 0.95 },
        new object[] { "address1", 200, 104, 10, 160, "bold", 0.94 },
        new object[] { "address2", 200, 118, 10, 160, "bold", 0.94 },
        new object[] { "dob",      199, 133, 10,  84, "bold", 0.84 },
        new object[] { "exp",      199, 147, 10,  84, "bold", 0.84 },
        new object[] { "rest",     200, 162,  9,  84, "bold", 0.91 },
        new object[] { "sex",      318, 133, 10,  40, "bold", 0.95 },
        new object[] { "hgt",      318, 147, 10,  52, "bold", 0.85 },
        new object[] { "end",      319, 162,  9,  52, "bold", 0.91 },
        new object[] { "iss",      199, 199, 10, 110, "bold", 0.84 },
        new object[] { "dd",       199, 213,  7, 120, "bold", 0.89 },
        new object[] { "class",    414,  56, 10,  20, "bold", 0.95 },
        new object[] { "sign",      30, 224, 10, 108, "script", 1.0 },
    };
    // The card front on the texture.
    const int CX = 3, CY = 3, CW = 440, CH = 248;

    static double Lum(Color c) { return c.R * 0.299 + c.G * 0.587 + c.B * 0.114; }
    static int Spread(Color c) { return Math.Max(c.R, Math.Max(c.G, c.B)) - Math.Min(c.R, Math.Min(c.G, c.B)); }

    static Color[,] Load(string file)
    {
        var src = new Bitmap(file);
        if (src.Width != 512 || src.Height != 512) throw new Exception(file + ": expected a 512 x 512 texture");
        var px = new Color[512, 512];
        for (int y = 0; y < 512; y++) for (int x = 0; x < 512; x++) px[x, y] = src.GetPixel(x, y);
        src.Dispose();
        return px;
    }

    // The grey ink of the values in one texture, grown a pixel for anti-aliasing.
    static bool[,] Ink(Color[,] px)
    {
        var m = new bool[512, 512];
        foreach (var f in Fields)
        {
            int x0 = (int)f[1], y0 = (int)f[2], x1 = x0 + (int)f[3], y1 = y0 + (int)f[4];
            var lums = new List<double>();
            for (int y = y0; y < y1; y++) for (int x = x0; x < x1; x++) lums.Add(Lum(px[x, y]));
            lums.Sort(); lums.Reverse();
            double bg = lums[lums.Count / 4];
            for (int y = y0; y < y1; y++) for (int x = x0; x < x1; x++)
                if (Lum(px[x, y]) < bg - 45 && Spread(px[x, y]) < 45) m[x, y] = true;
        }
        var g = new bool[512, 512];
        for (int y = 1; y < 511; y++) for (int x = 1; x < 511; x++)
            if (m[x, y]) for (int dy = -1; dy <= 1; dy++) for (int dx = -1; dx <= 1; dx++) g[x + dx, y + dy] = true;
        return g;
    }

    public static string Make(string from, string[] others, string outDir, int scale)
    {
        var px = Load(from);

        var mask = new bool[512, 512];
        var toml = new StringBuilder();
        toml.AppendLine("# Where TenEight.IdCheck prints each value on leonida_license.bmp (made by Make-IdCard.ps1).");
        toml.AppendLine("# \"x,y,h,w,style,width\": top-left of the capitals, capital height, room to the right (pixels),");
        toml.AppendLine("# bold / regular / script, and a width factor for the lettering.");
        toml.AppendLine();
        foreach (var f in Fields)
        {
            string name = (string)f[0]; int x0 = (int)f[1], y0 = (int)f[2], x1 = x0 + (int)f[3], y1 = y0 + (int)f[4];
            var lums = new List<double>();
            for (int y = y0; y < y1; y++) for (int x = x0; x < x1; x++) lums.Add(Lum(px[x, y]));
            lums.Sort(); lums.Reverse();
            double bg = lums[lums.Count / 4];
            int minX = 9999, minY = 9999, maxX = -1, maxY = -1;
            for (int y = y0; y < y1; y++)
                for (int x = x0; x < x1; x++)
                {
                    var c = px[x, y];
                    // Grey ink only: the labels are green and SAFE DRIVER is red.
                    if (Lum(c) < bg - 45 && Spread(c) < 45)
                    {
                        mask[x, y] = true;
                        minX = Math.Min(minX, x); maxX = Math.Max(maxX, x); minY = Math.Min(minY, y); maxY = Math.Max(maxY, y);
                    }
                }
            if (maxX < 0) { minX = x0; minY = y0 + 2; maxY = y0 + 11; }
        }

        // Where the values go: the sample text's solid ink measured on the texture (first column, top
        // row of the capitals, capital height), the room up to the next printed thing, and how much
        // narrower than DejaVu Sans the game's lettering runs for what the field holds.
        foreach (var s in Slots)
            toml.AppendFormat("{0} = \"{1},{2},{3},{4},{5},{6}\"\n", s[0], ((int)s[1] - CX) * scale, ((int)s[2] - CY) * scale,
                (int)s[3] * scale, (int)s[4] * scale, s[5], ((double)s[6]).ToString(System.Globalization.CultureInfo.InvariantCulture));

        // One pixel more for the anti-aliased edges.
        var grown = new bool[512, 512];
        for (int y = 1; y < 511; y++) for (int x = 1; x < 511; x++)
            if (mask[x, y]) for (int dy = -1; dy <= 1; dy++) for (int dx = -1; dx <= 1; dx++) grown[x + dx, y + dy] = true;
        mask = grown;
        // The other cards share this background with different text on it: where one of them shows
        // the background, take it from there (averaged over the ones that do).
        var cards = new List<Color[,]>(); var inks = new List<bool[,]>();
        foreach (var o in others) { var c = Load(o); cards.Add(c); inks.Add(Ink(c)); }
        int restored = 0, left = 0;
        for (int y = 0; y < 512; y++) for (int x = 0; x < 512; x++)
        {
            if (!mask[x, y]) continue;
            int r = 0, g = 0, b = 0, n = 0;
            for (int k = 0; k < cards.Count; k++)
                if (!inks[k][x, y]) { var c = cards[k][x, y]; r += c.R; g += c.G; b += c.B; n++; }
            if (n > 0) { px[x, y] = Color.FromArgb(255, r / n, g / n, b / n); mask[x, y] = false; restored++; } else left++;
        }
        Console.WriteLine("background from the other cards: " + restored + " pixels, " + left + " left to fill");
        // What no card shows: filled in from the outside.
        while (true)
        {
            var fill = new List<KeyValuePair<Point, Color>>();
            for (int y = 1; y < 511; y++) for (int x = 1; x < 511; x++)
            {
                if (!mask[x, y]) continue;
                int r = 0, g = 0, b = 0, n = 0;
                for (int dy = -1; dy <= 1; dy++) for (int dx = -1; dx <= 1; dx++)
                    if (!mask[x + dx, y + dy]) { var c = px[x + dx, y + dy]; r += c.R; g += c.G; b += c.B; n++; }
                if (n >= 2) fill.Add(new KeyValuePair<Point, Color>(new Point(x, y), Color.FromArgb(255, r / n, g / n, b / n)));
            }
            if (fill.Count == 0) break;
            foreach (var p in fill) { px[p.Key.X, p.Key.Y] = p.Value; mask[p.Key.X, p.Key.Y] = false; }
        }

        var front = new Bitmap(CW, CH, PixelFormat.Format32bppArgb);
        for (int y = 0; y < CH; y++) for (int x = 0; x < CW; x++) front.SetPixel(x, y, px[x + CX, y + CY]);
        int W = CW * scale, H = CH * scale;
        var big = new Bitmap(W, H, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(big))
        {
            g.Clear(Color.Transparent);
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            var path = new GraphicsPath();
            int r = 14 * scale;
            path.AddArc(0, 0, r * 2, r * 2, 180, 90); path.AddArc(W - r * 2 - 1, 0, r * 2, r * 2, 270, 90);
            path.AddArc(W - r * 2 - 1, H - r * 2 - 1, r * 2, r * 2, 0, 90); path.AddArc(0, H - r * 2 - 1, r * 2, r * 2, 90, 90);
            path.CloseFigure();
            g.SetClip(path);
            g.DrawImage(front, new Rectangle(0, 0, W, H));
        }
        front.Dispose();

        Directory.CreateDirectory(outDir);
        // 32-bit BMP, bottom-up BGRA, which TenEight.IdCheck reads.
        var data = new byte[W * H * 4];
        for (int y = 0; y < H; y++) for (int x = 0; x < W; x++)
        {
            var c = big.GetPixel(x, y); int o = ((H - 1 - y) * W + x) * 4;
            data[o] = c.B; data[o + 1] = c.G; data[o + 2] = c.R; data[o + 3] = c.A;
        }
        using (var bw = new BinaryWriter(File.Create(Path.Combine(outDir, "leonida_license.bmp"))))
        {
            bw.Write((byte)'B'); bw.Write((byte)'M'); bw.Write(54 + data.Length); bw.Write(0); bw.Write(54);
            bw.Write(40); bw.Write(W); bw.Write(H); bw.Write((short)1); bw.Write((short)32); bw.Write(0);
            bw.Write(data.Length); bw.Write(2835); bw.Write(2835); bw.Write(0); bw.Write(0);
            bw.Write(data);
        }
        big.Save(Path.Combine(outDir, "leonida_license_preview.png"), ImageFormat.Png);
        big.Dispose();
        File.WriteAllText(Path.Combine(outDir, "leonida_license.toml"), toml.ToString());
        return W + " x " + H;
    }
}
'@
$Others = @($Others | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
$size = [IdCard]::Make((Resolve-Path $From).Path, [string[]]@($Others | % { (Resolve-Path $_).Path }), [IO.Path]::GetFullPath($Out), $Scale)
Write-Host "wrote leonida_license.bmp ($size), leonida_license.toml and a preview to $Out"
