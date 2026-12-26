param([string]$Source = "$PSScriptRoot\..\Image.jpeg")
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$original = [System.Drawing.Image]::FromFile((Resolve-Path -LiteralPath $Source).Path)
try {
    if ($original.Width -ne $original.Height) { throw 'Expected a square logo' }
    $sizes = @(16,20,24,32,40,48,64,96,128,256)
    $file = [System.IO.BinaryWriter]::new([System.IO.File]::Create("$PSScriptRoot\brand.ico"))
    try {
        $file.Write([uint16]0)
        $file.Write([uint16]1)
        $file.Write([uint16]$sizes.Count)
        $offset = 6 + $sizes.Count * 16
        foreach ($size in $sizes) {
            $bitmap = [System.Drawing.Bitmap]::new($size, $size)
            $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
            $memory = [System.IO.MemoryStream]::new()
            try {
                $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::Half
                $graphics.DrawImage($original, 0, 0, $size, $size)
                $bitmap.Save($memory,[System.Drawing.Imaging.ImageFormat]::Png)
                $file.Write([byte]($size % 256))
                $file.Write([byte]($size % 256))
                $file.Write([uint16]0)
                $file.Write([uint16]1)
                $file.Write([uint16]32)
                $file.Write([uint32]$memory.Length)
                $file.Write([uint32]$offset)
                $entry = $file.BaseStream.Position
                $file.BaseStream.Position = $offset
                $file.Write($memory.ToArray())
                $offset += $memory.Length
                $file.BaseStream.Position = $entry
            } finally {
                $memory.Dispose()
                $graphics.Dispose()
                $bitmap.Dispose()
            }
        }
    } finally { $file.Dispose() }
} finally { $original.Dispose() }
