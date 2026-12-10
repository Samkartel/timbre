# Genere l'icone de Timbre : tuile encre, trois motifs de reperage QR en papier.
# Sortie : assets/icon/<taille>.png et assets/icon/icon.bgra (256x256, BGRA).

Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
$outDir = Join-Path $root "assets\icon"
New-Item -ItemType Directory -Force $outDir | Out-Null

function New-Icon([int]$size) {
    $bmp = New-Object System.Drawing.Bitmap $size, $size
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::None
    $g.Clear([System.Drawing.Color]::FromArgb(16, 16, 20))

    $ink = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(242, 241, 238))
    $dark = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(16, 16, 20))

    # Grille de 25 modules, 2 de silence : un QR stylise.
    $quiet = 2
    $modules = 21
    $m = $size / ($modules + 2 * $quiet)

    function Module([int]$mx, [int]$my, $brush) {
        $x = ($mx + $quiet) * $m
        $y = ($my + $quiet) * $m
        $g.FillRectangle($brush, [single]$x, [single]$y, [single]($m + 0.2), [single]($m + 0.2))
    }

    function Finder([int]$ox, [int]$oy) {
        for ($y = 0; $y -lt 7; $y++) {
            for ($x = 0; $x -lt 7; $x++) {
                $edge = ($x -eq 0 -or $x -eq 6 -or $y -eq 0 -or $y -eq 6)
                $core = ($x -ge 2 -and $x -le 4 -and $y -ge 2 -and $y -le 4)
                if ($edge -or $core) { Module ($ox + $x) ($oy + $y) $ink }
            }
        }
    }

    Finder 0 0
    Finder 14 0
    Finder 0 14

    # Quelques modules de donnees, fixes (pas d'aleatoire : l'icone doit etre stable).
    $dots = @(
        @(9,9), @(11,9), @(13,9), @(15,9),
        @(9,11), @(13,11), @(17,11),
        @(9,13), @(11,13), @(15,13), @(17,13),
        @(9,15), @(13,15), @(15,15),
        @(11,17), @(13,17), @(17,17)
    )
    foreach ($d in $dots) { Module $d[0] $d[1] $ink }

    $ink.Dispose()
    $dark.Dispose()
    $g.Dispose()
    return $bmp
}

foreach ($size in 16, 24, 32, 48, 64, 128, 256) {
    $icon = New-Icon $size
    $icon.Save((Join-Path $outDir "$size.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    if ($size -eq 256) {
        $rect = New-Object System.Drawing.Rectangle 0, 0, 256, 256
        $data = $icon.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::ReadOnly, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $bytes = New-Object byte[] ($data.Stride * 256)
        [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $bytes, 0, $bytes.Length)
        $icon.UnlockBits($data)
        [System.IO.File]::WriteAllBytes((Join-Path $outDir "icon.bgra"), $bytes)
    }
    $icon.Dispose()
}

Write-Output "icones generees dans $outDir"
