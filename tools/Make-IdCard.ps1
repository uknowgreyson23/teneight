# Makes the TenEight ID cards from the game's own card textures, 1:1 with the game: the front of
# each card with its sample values taken out and every printed label left alone, plus a layout
# file saying where TenEight.IdCheck prints each value.
#
#   leonida_drivers_license_generic.png   -> leonida_license.bmp / .toml   (the Leonida license)
#     (+ _jason, _andy, _donnie)              their backgrounds clean the generic one up
#   liberty_state_drivers_license_lucia.png -> liberty_license.bmp / .toml (out-of-state visitors)
#   vice_city_police_id.png                 -> vcpd_id.bmp / .toml         (your own officer ID)
#
# Each comes with its back (_back.bmp / .toml: the back of the card, turned the right way up, with
# anything personal taken off) and a _preview.png to look at. The textures are the game's, so
# they are not part of TenEight: export them from your own copy (README.txt says where they are),
# put the PNGs in the ids folder and run this there:
#
#   powershell -ExecutionPolicy Bypass -File .\Make-IdCard.ps1
#
# -From is the folder with the PNGs (or the generic license PNG itself), -Out where the cards go;
# both default to this script's folder.
param(
    [string]$From = $PSScriptRoot,
    [string]$Out = '',
    [int]$Scale = 2,
    # The named characters' Leonida licenses, when -From is the generic PNG itself.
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
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

public static class IdCard
{
    // --- Pixels --------------------------------------------------------------------------------

    static double Lum(Color c) { return c.R * 0.299 + c.G * 0.587 + c.B * 0.114; }
    static int Spread(Color c) { return Math.Max(c.R, Math.Max(c.G, c.B)) - Math.Min(c.R, Math.Min(c.G, c.B)); }

    static Color[,] Load(string file, int size)
    {
        var src = new Bitmap(file);
        if (src.Width != size || src.Height != size) throw new Exception(file + ": expected a " + size + " x " + size + " texture");
        var px = new Color[size, size];
        var d = src.LockBits(new Rectangle(0, 0, size, size), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        var raw = new byte[size * size * 4];
        Marshal.Copy(d.Scan0, raw, 0, raw.Length);
        src.UnlockBits(d);
        src.Dispose();
        for (int y = 0; y < size; y++) for (int x = 0; x < size; x++)
        {
            int o = (y * size + x) * 4;
            px[x, y] = Color.FromArgb(255, raw[o + 2], raw[o + 1], raw[o]);
        }
        return px;
    }

    static Bitmap ToBitmap(Color[,] px)
    {
        int w = px.GetLength(0), h = px.GetLength(1);
        var b = new Bitmap(w, h, PixelFormat.Format32bppArgb);
        var raw = new byte[w * h * 4];
        for (int y = 0; y < h; y++) for (int x = 0; x < w; x++)
        {
            int o = (y * w + x) * 4; var c = px[x, y];
            raw[o] = c.B; raw[o + 1] = c.G; raw[o + 2] = c.R; raw[o + 3] = 255;
        }
        var d = b.LockBits(new Rectangle(0, 0, w, h), ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
        Marshal.Copy(raw, 0, d.Scan0, raw.Length);
        b.UnlockBits(d);
        return b;
    }

    // Pixels in box (x0, y0, x1, y1) that stand out from its background: darker (dark ink) or
    // lighter (light ink), by more than `by`, and grey enough when `grey`.
    static void MarkInk(Color[,] px, bool[,] mask, int x0, int y0, int x1, int y1, bool dark, int by, bool grey)
    {
        var lums = new List<double>();
        for (int y = y0; y < y1; y++) for (int x = x0; x < x1; x++) lums.Add(Lum(px[x, y]));
        lums.Sort();
        // The background is what most of the box is.
        double bg = dark ? lums[lums.Count * 3 / 4] : lums[lums.Count / 4];
        for (int y = y0; y < y1; y++) for (int x = x0; x < x1; x++)
        {
            var c = px[x, y]; double l = Lum(c);
            bool ink = dark ? l < bg - by : l > bg + by;
            if (ink && (!grey || Spread(c) < 45)) mask[x, y] = true;
        }
    }

    static bool[,] Grow(bool[,] m, int by)
    {
        int w = m.GetLength(0), h = m.GetLength(1);
        for (int i = 0; i < by; i++)
        {
            var g = new bool[w, h];
            for (int y = 1; y < h - 1; y++) for (int x = 1; x < w - 1; x++)
                if (m[x, y]) for (int dy = -1; dy <= 1; dy++) for (int dx = -1; dx <= 1; dx++) g[x + dx, y + dy] = true;
            m = g;
        }
        return m;
    }

    // Fills masked pixels along their row, from the nearest clean pixels left and right: the
    // guilloche on these cards runs sideways, so this keeps its lines.
    static void FillRows(Color[,] px, bool[,] mask)
    {
        int w = px.GetLength(0), h = px.GetLength(1);
        for (int y = 0; y < h; y++)
        {
            int x = 0;
            while (x < w)
            {
                if (!mask[x, y]) { x++; continue; }
                int a = x - 1, b = x;
                while (b < w && mask[b, y]) b++;
                Color ca = a >= 0 ? px[a, y] : (b < w ? px[b, y] : Color.Gray);
                Color cb = b < w ? px[b, y] : ca;
                // Average a few clean pixels on each side against noise.
                ca = Near(px, mask, a, y, -1, ca); cb = Near(px, mask, b, y, 1, cb);
                for (int i = x; i < b; i++)
                {
                    double t = (i - a) / (double)(b - a);
                    px[i, y] = Color.FromArgb(255, (int)(ca.R + (cb.R - ca.R) * t), (int)(ca.G + (cb.G - ca.G) * t), (int)(ca.B + (cb.B - ca.B) * t));
                }
                for (int i = x; i < b; i++) mask[i, y] = false;
                x = b;
            }
        }
    }

    static Color Near(Color[,] px, bool[,] mask, int x, int y, int step, Color fallback)
    {
        int w = px.GetLength(0), r = 0, g = 0, b = 0, n = 0;
        for (int k = 0; k < 3; k++)
        {
            int xx = x + k * step;
            if (xx < 0 || xx >= w || mask[xx, y]) break;
            var c = px[xx, y]; r += c.R; g += c.G; b += c.B; n++;
        }
        return n == 0 ? fallback : Color.FromArgb(255, r / n, g / n, b / n);
    }

    // Masked pixels filled in from the outside, ring by ring.
    static void FillOnion(Color[,] px, bool[,] mask)
    {
        int w = px.GetLength(0), h = px.GetLength(1);
        while (true)
        {
            var fill = new List<KeyValuePair<Point, Color>>();
            for (int y = 1; y < h - 1; y++) for (int x = 1; x < w - 1; x++)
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
    }

    // A plain box painted over in its own colour (the middle of its pixels by brightness), which
    // also takes out the compression halo around the old text.
    static void FlatFill(Color[,] px, int x0, int y0, int x1, int y1)
    {
        var all = new List<Color>();
        for (int y = y0; y < y1; y++) for (int x = x0; x < x1; x++) all.Add(px[x, y]);
        all.Sort((a, b) => Lum(a).CompareTo(Lum(b)));
        var c = all[all.Count * 2 / 3];
        for (int y = y0; y < y1; y++) for (int x = x0; x < x1; x++) px[x, y] = c;
    }

    // --- Output --------------------------------------------------------------------------------

    // The card front (cx, cy, cw, ch on the texture) at `scale`, corners rounded by `radius`
    // texture pixels.
    static Bitmap Front(Bitmap tex, int cx, int cy, int cw, int ch, int scale, int radius)
    {
        int W = cw * scale, H = ch * scale;
        var big = new Bitmap(W, H, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(big))
        {
            g.Clear(Color.Transparent);
            g.InterpolationMode = scale == 1 ? InterpolationMode.NearestNeighbor : InterpolationMode.HighQualityBicubic;
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            var path = new GraphicsPath();
            int r = radius * scale;
            path.AddArc(0, 0, r * 2, r * 2, 180, 90); path.AddArc(W - r * 2 - 1, 0, r * 2, r * 2, 270, 90);
            path.AddArc(W - r * 2 - 1, H - r * 2 - 1, r * 2, r * 2, 0, 90); path.AddArc(0, H - r * 2 - 1, r * 2, r * 2, 90, 90);
            path.CloseFigure();
            g.SetClip(path);
            using (var ia = new ImageAttributes())
            {
                ia.SetWrapMode(WrapMode.TileFlipXY);
                g.DrawImage(tex, new Rectangle(0, 0, W, H), cx, cy, cw, ch, GraphicsUnit.Pixel, ia);
            }
        }
        return big;
    }

    static void Write(Bitmap big, string outDir, string name, string toml)
    {
        Directory.CreateDirectory(outDir);
        int W = big.Width, H = big.Height;
        var d = big.LockBits(new Rectangle(0, 0, W, H), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        var rows = new byte[W * H * 4];
        Marshal.Copy(d.Scan0, rows, 0, rows.Length);
        big.UnlockBits(d);
        // 32-bit BMP, bottom-up BGRA, which TenEight.IdCheck reads.
        var data = new byte[W * H * 4];
        for (int y = 0; y < H; y++) Array.Copy(rows, y * W * 4, data, (H - 1 - y) * W * 4, W * 4);
        using (var bw = new BinaryWriter(File.Create(Path.Combine(outDir, name + ".bmp"))))
        {
            bw.Write((byte)'B'); bw.Write((byte)'M'); bw.Write(54 + data.Length); bw.Write(0); bw.Write(54);
            bw.Write(40); bw.Write(W); bw.Write(H); bw.Write((short)1); bw.Write((short)32); bw.Write(0);
            bw.Write(data.Length); bw.Write(2835); bw.Write(2835); bw.Write(0); bw.Write(0);
            bw.Write(data);
        }
        big.Save(Path.Combine(outDir, name + "_preview.png"), ImageFormat.Png);
        File.WriteAllText(Path.Combine(outDir, name + ".toml"), toml);
    }

    const string Header =
        "# \"x,y,h,w,style,width,spacing,ink,align\": top-left of the capitals, capital height and the room\n" +
        "# to the right (pixels); style bold / semibold / regular / sign (a handwritten signature in the\n" +
        "# box x,y,w,h); how wide the lettering runs (1 = as drawn), extra space between letters (in\n" +
        "# capital heights), the ink (#rrggbb, empty: the card's) and left or right. All but the first\n" +
        "# five may be left out.\n\n";

    static string F(double v) { return v.ToString("0.###", CultureInfo.InvariantCulture); }

    // A layout line: name, x, top, cap height, room (texture pixels), style, width, spacing, ink, align.
    static string Line(object[] s, int cx, int cy, int scale)
    {
        var sb = new StringBuilder();
        sb.AppendFormat("{0} = \"{1},{2},{3},{4},{5}", s[0], F(((int)s[1] - cx) * scale), F(((int)s[2] - cy) * scale),
            F((int)s[3] * scale), F((int)s[4] * scale), s[5]);
        if (s.Length > 6) sb.Append("," + F((double)s[6]));
        if (s.Length > 7) sb.Append("," + F((double)s[7]));
        if (s.Length > 8) sb.Append("," + s[8]);
        if (s.Length > 9) sb.Append("," + s[9]);
        sb.Append("\"\n");
        return sb.ToString();
    }

    // --- Leonida driver license ----------------------------------------------------------------

    // name, box on the 512 x 512 texture (x, y, w, h) holding the sample value
    static readonly int[][] LeonidaFields = {
        new[] { 197,  52, 165, 18 }, new[] { 197,  69, 140, 16 }, new[] { 197,  84, 140, 16 },
        new[] { 197, 100, 140, 16 }, new[] { 197, 115, 140, 16 }, new[] { 197, 130,  95, 16 },
        new[] { 197, 145,  95, 16 }, new[] { 197, 159,  95, 16 }, new[] { 316, 130,  40, 16 },
        new[] { 316, 145,  60, 16 }, new[] { 316, 159,  70, 16 }, new[] { 197, 197,  95, 14 },
        new[] { 197, 210, 105, 13 }, new[] { 409,  53,  22, 16 }, new[] {  24, 214, 115, 30 },
    };
    // name, x, top, cap height, room, style, width (texture pixels; measured from the game's own
    // printed licenses)
    static readonly object[][] LeonidaSlots = {
        new object[] { "dln",      199,  56, 11, 205, "semibold", 0.93 },
        new object[] { "surname",  199,  72, 10, 160, "semibold", 0.93 },
        new object[] { "forename", 200,  88, 10, 160, "semibold", 0.93 },
        new object[] { "address1", 200, 104, 10, 160, "semibold", 0.92 },
        new object[] { "address2", 200, 118, 10, 160, "semibold", 0.92 },
        new object[] { "dob",      199, 133, 10,  84, "semibold", 0.84 },
        new object[] { "exp",      199, 147, 10,  84, "semibold", 0.84 },
        new object[] { "rest",     200, 162,  9,  84, "semibold", 0.9 },
        new object[] { "sex",      318, 133, 10,  40, "semibold", 0.93 },
        new object[] { "hgt",      318, 147, 10,  52, "semibold", 0.85 },
        new object[] { "end",      319, 162,  9,  52, "semibold", 0.9 },
        new object[] { "iss",      199, 199, 10, 110, "semibold", 0.84 },
        new object[] { "dd",       199, 213,  7, 120, "semibold", 0.89 },
        new object[] { "class",    414,  56, 10,  20, "semibold", 0.93 },
        new object[] { "sign",      26, 210, 32, 118, "sign" },
    };

    public static string Leonida(string from, string[] others, string outDir, int scale)
    {
        var px = Load(from, 512);
        var mask = new bool[512, 512];
        foreach (var f in LeonidaFields) MarkInk(px, mask, f[0], f[1], f[0] + f[2], f[1] + f[3], true, 45, true);
        mask = Grow(mask, 1);
        // The other cards share this background with different text on it: where one of them shows
        // the background, take it from there (averaged over the ones that do).
        var cards = new List<Color[,]>(); var inks = new List<bool[,]>();
        foreach (var o in others)
        {
            var c = Load(o, 512); var m = new bool[512, 512];
            foreach (var f in LeonidaFields) MarkInk(c, m, f[0], f[1], f[0] + f[2], f[1] + f[3], true, 45, true);
            cards.Add(c); inks.Add(Grow(m, 1));
        }
        for (int y = 0; y < 512; y++) for (int x = 0; x < 512; x++)
        {
            if (!mask[x, y]) continue;
            int r = 0, g = 0, b = 0, n = 0;
            for (int k = 0; k < cards.Count; k++)
                if (!inks[k][x, y]) { var c = cards[k][x, y]; r += c.R; g += c.G; b += c.B; n++; }
            if (n > 0) { px[x, y] = Color.FromArgb(255, r / n, g / n, b / n); mask[x, y] = false; }
        }
        FillOnion(px, mask);

        const int CX = 3, CY = 3, CW = 440, CH = 248;
        var toml = new StringBuilder("# Where TenEight.IdCheck prints each value on leonida_license.bmp (made by Make-IdCard.ps1).\n");
        toml.Append(Header);
        foreach (var s in LeonidaSlots) toml.Append(Line(s, CX, CY, scale));
        using (var tex = ToBitmap(px))
        using (var big = Front(tex, CX, CY, CW, CH, scale, 14))
        {
            Write(big, outDir, "leonida_license", toml.ToString());
            return big.Width + " x " + big.Height;
        }
    }

    // --- Liberty State driver license (Lucia's) ------------------------------------------------

    static readonly object[][] LibertySlots = {
        new object[] { "lib_class",   35,  53, 8, 120, "semibold", 1.0, 0.22 },
        new object[] { "lib_name",    35,  67, 8, 225, "semibold", 1.0, 0.22 },
        new object[] { "lib_street",  35,  81, 8, 225, "semibold", 1.0, 0.22 },
        new object[] { "lib_city",    35,  95, 8, 225, "semibold", 1.0, 0.22 },
        new object[] { "lib_dob",     35, 123, 8, 170, "semibold", 1.0, 0.22 },
        new object[] { "lib_sex",     35, 137, 8,  80, "semibold", 1.0, 0.22 },
        new object[] { "lib_eyes",   119, 137, 8, 100, "semibold", 1.0, 0.22 },
        new object[] { "lib_hgt",     35, 151, 8,  80, "semibold", 1.0, 0.22 },
        new object[] { "lib_wgt",    119, 151, 8, 100, "semibold", 1.0, 0.22 },
        new object[] { "lib_issued",  35, 221, 8, 380, "semibold", 1.0, 0.2, "#f5efe9" },
        new object[] { "sign",       104, 186, 28, 110, "sign" },
    };

    public static string Liberty(string from, string outDir, int scale)
    {
        var px = Load(from, 512);
        var mask = new bool[512, 512];
        // The printed lines (labels too: they are printed again with the values), the signature,
        // and the white line on the brown band.
        MarkInk(px, mask, 33, 50, 215, 105, true, 22, false);
        MarkInk(px, mask, 33, 120, 210, 161, true, 22, false);
        MarkInk(px, mask, 104, 189, 200, 216, true, 22, false);
        MarkInk(px, mask, 113, 180, 200, 190, true, 22, false);
        MarkInk(px, mask, 33, 219, 305, 232, false, 35, false);
        mask = Grow(mask, 1);
        FillRows(px, mask);

        using (var tex = ToBitmap(px))
        {
            // No photo of a stranger: the frame holds a placeholder instead of Lucia.
            using (var g = Graphics.FromImage(tex)) Placeholder(g, new Rectangle(269, 56, 127, 157));
            const int CX = 6, CY = 6, CW = 434, CH = 247;
            var toml = new StringBuilder("# Where TenEight.IdCheck prints each value on liberty_license.bmp (made by Make-IdCard.ps1).\n");
            toml.Append(Header);
            foreach (var s in LibertySlots) toml.Append(Line(s, CX, CY, scale));
            using (var big = Front(tex, CX, CY, CW, CH, scale, 11))
            {
                Write(big, outDir, "liberty_license", toml.ToString());
                return big.Width + " x " + big.Height;
            }
        }
    }

    // The "no photo on file" picture: head and shoulders in grey on the photo backdrop.
    static void Placeholder(Graphics g, Rectangle r)
    {
        g.SmoothingMode = SmoothingMode.AntiAlias;
        using (var bg = new LinearGradientBrush(r, Color.FromArgb(232, 235, 238), Color.FromArgb(205, 211, 217), 90f))
            g.FillRectangle(bg, r);
        float cx = r.X + r.Width / 2f, w = r.Width, h = r.Height;
        var body = new GraphicsPath();
        body.AddBezier(r.X + w * 0.04f, r.Bottom, r.X + w * 0.06f, r.Y + h * 0.78f, cx - w * 0.30f, r.Y + h * 0.70f, cx - w * 0.13f, r.Y + h * 0.66f);
        body.AddLine(cx - w * 0.13f, r.Y + h * 0.66f, cx - w * 0.11f, r.Y + h * 0.56f);
        body.AddLine(cx + w * 0.11f, r.Y + h * 0.56f, cx + w * 0.13f, r.Y + h * 0.66f);
        body.AddBezier(cx + w * 0.13f, r.Y + h * 0.66f, cx + w * 0.30f, r.Y + h * 0.70f, r.Right - w * 0.06f, r.Y + h * 0.78f, r.Right - w * 0.04f, r.Bottom);
        body.CloseFigure();
        var head = new RectangleF(cx - w * 0.2f, r.Y + h * 0.13f, w * 0.4f, h * 0.48f);
        using (var fill = new LinearGradientBrush(r, Color.FromArgb(168, 174, 181), Color.FromArgb(132, 138, 146), 70f))
        {
            g.FillPath(fill, body);
            g.FillEllipse(fill, head);
        }
        using (var edge = new Pen(Color.FromArgb(150, 196, 200, 204), 1f)) g.DrawRectangle(edge, r.X, r.Y, r.Width - 1, r.Height - 1);
    }

    // --- Vice City Police Department ID --------------------------------------------------------

    static readonly object[][] VcpdSlots = {
        new object[] { "badge",      46, 284, 16, 280, "regular", 1.0, 0.1, "#5f5f62" },
        new object[] { "sign",       40, 349, 44, 205, "sign" },
        new object[] { "sign_name", 337, 384, 9,  80, "regular", 0.93, 0.0, "#2e2e30", "right" },
        new object[] { "name",      509, 326, 17, 335, "regular", 0.93, 0.0, "#2e2e30" },
        new object[] { "rank",      509, 368, 17, 335, "regular", 0.93, 0.0, "#2e2e30" },
    };

    public static string Vcpd(string from, string outDir)
    {
        var px = Load(from, 1024);
        var mask = new bool[1024, 1024];
        FlatFill(px, 36, 277, 339, 310);
        FlatFill(px, 36, 346, 339, 396);
        MarkInk(px, mask, 500, 315, 852, 351, true, 25, true);
        MarkInk(px, mask, 500, 358, 852, 394, true, 25, true);
        mask = Grow(mask, 1);
        FillRows(px, mask);
        const int CX = 13, CY = 11, CW = 870, CH = 495;
        var toml = new StringBuilder("# Where TenEight.IdCheck prints your details on vcpd_id.bmp (made by Make-IdCard.ps1).\n");
        toml.Append(Header);
        foreach (var s in VcpdSlots) toml.Append(Line(s, CX, CY, 1));
        using (var tex = ToBitmap(px))
        using (var big = Front(tex, CX, CY, CW, CH, 1, 20))
        {
            Write(big, outDir, "vcpd_id", toml.ToString());
            return big.Width + " x " + big.Height;
        }
    }

    // --- Card backs ----------------------------------------------------------------------------
    // Each card's back is under its front on the texture, upside down. It's cut out (bx, by, bw,
    // bh on the texture), turned the right way up, and anything personal on it is taken off: the
    // mod prints the person's own. The back slots are in the upright card's pixels at scale 1.

    static Bitmap Back(Bitmap tex, int bx, int by, int bw, int bh, int scale, int radius)
    {
        var big = Front(tex, bx, by, bw, bh, scale, radius);
        big.RotateFlip(RotateFlipType.Rotate180FlipNone);
        return big;
    }

    public static string LeonidaBack(string from, string outDir, int scale)
    {
        // Nothing personal on this one: the barcode, the seal and the small print are the same on
        // everyone's.
        using (var tex = ToBitmap(Load(from, 512)))
        using (var big = Back(tex, 5, 258, 436, 250, scale, 14))
        {
            Write(big, outDir, "leonida_license_back", "# The back of leonida_license.bmp (made by Make-IdCard.ps1). Nothing is printed on it.\n");
            return big.Width + " x " + big.Height;
        }
    }

    static readonly object[][] LibertyBackSlots = {
        new object[] { "back_mrz1",  16, 204, 12, 408, "regular", 1.0, 0.0, "#2f3330", "mono" },
        new object[] { "back_mrz2",  16, 223, 12, 408, "regular", 1.0, 0.0, "#2f3330", "mono" },
        new object[] { "back_no1",  414,  99,  6,  96, "regular", 1.0, 0.06, "#3a3d38", "right" },
        new object[] { "back_no2",  414, 110,  6,  96, "regular", 1.0, 0.06, "#3a3d38", "right" },
    };

    public static string LibertyBack(string from, string outDir, int scale)
    {
        var px = Load(from, 512);
        var mask = new bool[512, 512];
        // The two machine-readable lines (Lucia's name and number), and the numbers under the
        // small photo.
        MarkInk(px, mask, 16, 264, 432, 308, true, 22, false);
        MarkInk(px, mask, 20, 384, 114, 416, true, 22, false);
        mask = Grow(mask, 1);
        FillRows(px, mask);
        using (var tex = ToBitmap(px))
        using (var big = Back(tex, 6, 258, 435, 249, scale, 11))
        {
            // The small ghost photo: no stranger's face, the same grey placeholder as the front.
            using (var g = Graphics.FromImage(big)) RoundPlaceholder(g, 368 * scale, 161 * scale, 37 * scale);
            var toml = new StringBuilder("# Where TenEight.IdCheck prints on liberty_license_back.bmp (made by Make-IdCard.ps1).\n");
            toml.Append(Header);
            foreach (var s in LibertyBackSlots) toml.Append(Line(s, 0, 0, scale));
            Write(big, outDir, "liberty_license_back", toml.ToString());
            return big.Width + " x " + big.Height;
        }
    }

    // A round photo with a white rim, the placeholder inside, centred on (cx, cy).
    static void RoundPlaceholder(Graphics g, int cx, int cy, int r)
    {
        g.SmoothingMode = SmoothingMode.AntiAlias;
        int inner = r * 90 / 100;
        using (var rim = new SolidBrush(Color.FromArgb(250, 250, 248))) g.FillEllipse(rim, cx - r, cy - r, r * 2, r * 2);
        var clip = new GraphicsPath();
        clip.AddEllipse(cx - inner, cy - inner, inner * 2, inner * 2);
        var old = g.Clip;
        g.SetClip(clip);
        Placeholder(g, new Rectangle(cx - inner, cy - inner, inner * 2, inner * 2));
        g.Clip = old;
    }

    static readonly object[][] VcpdBackSlots = {
        new object[] { "back_name", 435, 226, 21, 560, "bold", 1.0, 0.0, "#3c3c3e", "center" },
    };

    public static string VcpdBack(string from, string outDir)
    {
        var px = Load(from, 1024);
        var mask = new bool[1024, 1024];
        // The officer's name in the middle of the back.
        MarkInk(px, mask, 320, 752, 576, 800, true, 25, true);
        mask = Grow(mask, 1);
        FillRows(px, mask);
        using (var tex = ToBitmap(px))
        using (var big = Back(tex, 12, 516, 871, 498, 1, 20))
        {
            var toml = new StringBuilder("# Where TenEight.IdCheck prints your name on vcpd_id_back.bmp (made by Make-IdCard.ps1).\n");
            toml.Append(Header);
            foreach (var s in VcpdBackSlots) toml.Append(Line(s, 0, 0, 1));
            Write(big, outDir, "vcpd_id_back", toml.ToString());
            return big.Width + " x " + big.Height;
        }
    }
}
'@

if (-not $Out) { $Out = if (Test-Path $From -PathType Container) { $From } else { Split-Path (Resolve-Path $From) } }
$Out = [IO.Path]::GetFullPath($Out)
$made = 0

# The Leonida license: the generic texture, cleaned up with the named characters' ones.
$Others = @($Others | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
if (Test-Path $From -PathType Container) {
    $dir = (Resolve-Path $From).Path
    $generic = Join-Path $dir 'leonida_drivers_license_generic.png'
    if (-not $Others) {
        $Others = @('jason', 'andy', 'donnie' | ForEach-Object { Join-Path $dir "leonida_drivers_license_$_.png" } | Where-Object { Test-Path $_ })
    }
} else {
    $dir = Split-Path (Resolve-Path $From).Path
    $generic = (Resolve-Path $From).Path
}
if (Test-Path $generic) {
    $size = [IdCard]::Leonida($generic, [string[]]@($Others | ForEach-Object { (Resolve-Path $_).Path }), $Out, $Scale)
    Write-Host "leonida_license.bmp ($size), cleaned with $($Others.Count) other card(s)"
    $size = [IdCard]::LeonidaBack($generic, $Out, $Scale)
    Write-Host "leonida_license_back.bmp ($size)"
    $made++
}
$liberty = Join-Path $dir 'liberty_state_drivers_license_lucia.png'
if (Test-Path $liberty) {
    $size = [IdCard]::Liberty($liberty, $Out, $Scale)
    Write-Host "liberty_license.bmp ($size)"
    $size = [IdCard]::LibertyBack($liberty, $Out, $Scale)
    Write-Host "liberty_license_back.bmp ($size)"
    $made++
}
$vcpd = Join-Path $dir 'vice_city_police_id.png'
if (Test-Path $vcpd) {
    $size = [IdCard]::Vcpd($vcpd, $Out)
    Write-Host "vcpd_id.bmp ($size)"
    $size = [IdCard]::VcpdBack($vcpd, $Out)
    Write-Host "vcpd_id_back.bmp ($size)"
    $made++
}
if (-not $made) { throw "No card textures in $dir (see README.txt, The ID card pictures)" }
Write-Host "Wrote $made card(s), front and back, with their .toml layouts and _preview.png pictures, to $Out"
