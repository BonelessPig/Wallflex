<#
.SYNOPSIS
Draws a widget look's SVG (assets\tvs\<name>.svg, or players or
monitors, guide, props or wallpapers) as the PNG Wallflex uses; a
wallpaper becomes a JPEG, which is far smaller.

.DESCRIPTION
Uses Edge, which comes with Windows, so the picture keeps its
transparent parts. The PNG is the size given by the SVG's width and
height. Rebuild Wallflex afterwards: built-in looks are part of the exe.

.EXAMPLE
powershell -ExecutionPolicy Bypass -File tools\render-tv.ps1 vintage

.EXAMPLE
powershell -ExecutionPolicy Bypass -File tools\render-tv.ps1 cassette players
#>
param(
    [Parameter(Mandatory)][ValidatePattern('^[a-z0-9-]+$')][string]$Name,
    [ValidateSet('tvs', 'players', 'monitors', 'guide', 'props',
        'wallpapers')][string]$Folder = 'tvs')

$ErrorActionPreference = 'Stop'
$assets = (Resolve-Path (Join-Path $PSScriptRoot "..\assets\$Folder")).Path
$svg = Join-Path $assets "$Name.svg"
$png = Join-Path $assets "$Name.png"
[xml]$drawing = Get-Content -Raw -Encoding utf8 $svg
$size = "$($drawing.svg.width),$($drawing.svg.height)"
$edge = Join-Path ${env:ProgramFiles(x86)} `
    'Microsoft\Edge\Application\msedge.exe'
$edgeData = Join-Path ([IO.Path]::GetTempPath()) 'wallflex-render-tv'
$timeoutMs = 30000

if (Test-Path $png) { Remove-Item $png }
$run = Start-Process $edge -PassThru -ArgumentList @(
    '--headless', '--disable-gpu', '--hide-scrollbars',
    '--force-device-scale-factor=1',
    '--default-background-color=00000000', "--window-size=$size",
    "--user-data-dir=`"$edgeData`"", "--screenshot=`"$png`"",
    "`"$(([Uri]$svg).AbsoluteUri)`"")
if (-not $run.WaitForExit($timeoutMs)) {
    $run.Kill()
    throw 'Edge took too long'
}
if (-not (Test-Path $png)) { throw "Edge didn't write $png" }
if ($Folder -eq 'wallpapers') {
    Add-Type -AssemblyName System.Drawing
    $jpg = [IO.Path]::ChangeExtension($png, '.jpg')
    $codec = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() |
        Where-Object MimeType -EQ 'image/jpeg'
    $options = New-Object Drawing.Imaging.EncoderParameters 1
    $options.Param[0] = New-Object Drawing.Imaging.EncoderParameter (
        [Drawing.Imaging.Encoder]::Quality, [long]90)
    $picture = [Drawing.Image]::FromFile($png)
    try { $picture.Save($jpg, $codec, $options) }
    finally { $picture.Dispose() }
    Remove-Item $png
    $png = $jpg
}
Write-Host "== $png ($([math]::Round((Get-Item $png).Length / 1KB)) KB)"
