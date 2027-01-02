<#
.SYNOPSIS
Plays silence as a song in Windows' media controls, for testing what works
them (`cargo test works_an_app -- --ignored`).
#>
param(
    [int]$Seconds = 60,
    # Where to put the sound file; it's deleted at the end.
    [string]$Wav = (Join-Path ([IO.Path]::GetTempPath()) "wallflex-silence-$PID.wav")
)

$ErrorActionPreference = 'Stop'
$rate = 8000; $n = $rate * 180
$w = New-Object IO.BinaryWriter([IO.File]::Create($Wav)); $a = [Text.Encoding]::ASCII
$w.Write($a.GetBytes('RIFF'))
$w.Write([int](36 + $n * 2))
$w.Write($a.GetBytes('WAVEfmt '))
$w.Write(16)
$w.Write([int16]1)
$w.Write([int16]1)
$w.Write($rate)
$w.Write($rate * 2)
$w.Write([int16]2)
$w.Write([int16]16)
$w.Write($a.GetBytes('data'))
$w.Write([int]($n * 2))
$w.Write((New-Object byte[] ($n * 2))); $w.Close()
$null = [Windows.Media.Playback.MediaPlayer,Windows.Media.Playback,ContentType=WindowsRuntime]
$null = [Windows.Media.Core.MediaSource,Windows.Media.Core,ContentType=WindowsRuntime]
$source = [Windows.Media.Core.MediaSource]::CreateFromUri([Uri]$Wav)
$item = New-Object Windows.Media.Playback.MediaPlaybackItem $source
$p = $item.GetDisplayProperties()
$p.Type = 'Music'
$p.MusicProperties.Title = 'Silence'
$p.MusicProperties.Artist = 'Test'
$item.ApplyDisplayProperties($p)
$player = New-Object Windows.Media.Playback.MediaPlayer
$player.Source = $item
$player.Play()
Start-Sleep $Seconds
$player.Dispose()
Remove-Item $Wav
