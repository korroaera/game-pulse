# Dessine assets/icon.ico (6 tailles) : carre arrondi sombre, arc neon et battement de coeur.
# Utilisation : powershell -ExecutionPolicy Bypass -File assets\make_icon.ps1
Add-Type -AssemblyName System.Drawing
$root = Split-Path -Parent $MyInvocation.MyCommand.Path

function New-IconBitmap([int]$s) {
    $bmp = New-Object System.Drawing.Bitmap($s, $s, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.Clear([System.Drawing.Color]::Transparent)

    $m = $s * 0.04
    $w = $s - 2 * $m
    $d = $s * 0.44
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $path.AddArc([single]$m, [single]$m, [single]$d, [single]$d, 180, 90)
    $path.AddArc([single]($m + $w - $d), [single]$m, [single]$d, [single]$d, 270, 90)
    $path.AddArc([single]($m + $w - $d), [single]($m + $w - $d), [single]$d, [single]$d, 0, 90)
    $path.AddArc([single]$m, [single]($m + $w - $d), [single]$d, [single]$d, 90, 90)
    $path.CloseFigure()

    $from = New-Object System.Drawing.PointF(0, 0)
    $to = New-Object System.Drawing.PointF([single]$s, [single]$s)
    $c1 = [System.Drawing.ColorTranslator]::FromHtml('#0e1126')
    $c2 = [System.Drawing.ColorTranslator]::FromHtml('#080a12')
    $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush($from, $to, $c1, $c2)
    $g.FillPath($brush, $path)
    $border = New-Object System.Drawing.Pen([System.Drawing.ColorTranslator]::FromHtml('#262d5a'), [single]($s * 0.02))
    $g.DrawPath($border, $path)

    $arc = New-Object System.Drawing.Pen([System.Drawing.ColorTranslator]::FromHtml('#00e5ff'), [single]($s * 0.07))
    $arc.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $arc.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $g.DrawArc($arc, [single]($s * 0.2), [single]($s * 0.2), [single]($s * 0.6), [single]($s * 0.6), 135, 270)

    $pulse = New-Object System.Drawing.Pen([System.Drawing.ColorTranslator]::FromHtml('#ff2bd6'), [single]($s * 0.05))
    $pulse.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pulse.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pulse.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
    $coords = @(@(0.22, 0.55), @(0.40, 0.55), @(0.47, 0.35), @(0.55, 0.72), @(0.62, 0.50), @(0.78, 0.50))
    $points = New-Object 'System.Collections.Generic.List[System.Drawing.PointF]'
    foreach ($c in $coords) {
        $points.Add((New-Object System.Drawing.PointF([single]($s * $c[0]), [single]($s * $c[1]))))
    }
    $g.DrawLines($pulse, $points.ToArray())
    $g.Dispose()
    return $bmp
}

$sizes = @(16, 32, 48, 64, 128, 256)
$images = New-Object 'System.Collections.Generic.List[byte[]]'
foreach ($s in $sizes) {
    $bmp = New-IconBitmap $s
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $images.Add($ms.ToArray())
    $bmp.Dispose()
}

$out = New-Object System.IO.MemoryStream
$bw = New-Object System.IO.BinaryWriter($out)
$bw.Write([uint16]0)
$bw.Write([uint16]1)
$bw.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $s = $sizes[$i]
    $dim = if ($s -ge 256) { 0 } else { $s }
    $bw.Write([byte]$dim)
    $bw.Write([byte]$dim)
    $bw.Write([byte]0)
    $bw.Write([byte]0)
    $bw.Write([uint16]1)
    $bw.Write([uint16]32)
    $bw.Write([uint32]$images[$i].Length)
    $bw.Write([uint32]$offset)
    $offset += $images[$i].Length
}
foreach ($bytes in $images) { $bw.Write($bytes) }
$bw.Flush()
[IO.File]::WriteAllBytes((Join-Path $root 'icon.ico'), $out.ToArray())
Write-Output ("icone ecrite : " + (Join-Path $root 'icon.ico') + " (" + $out.Length + " octets)")
