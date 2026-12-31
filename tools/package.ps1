<#
.SYNOPSIS
Builds a release of Wallflex and zips it for sharing.

.DESCRIPTION
Runs the checks (fmt, clippy, tests), builds the release exes, and puts
dist\wallflex-<version>.zip together with wallflex.exe, the optional
wallflex-settings.exe, wallflex-reader.exe and wallflex-player.exe, the
setup guide, the default settings and the licences. Then builds the installer,
dist\wallflex-<version>-setup.exe, from installer\wallflex.iss with
Inno Setup 6 (winget install JRSoftware.InnoSetup). Nothing personal
goes in: settings, Discord tokens and logs live in %APPDATA%\Wallflex,
not in the repo.

.EXAMPLE
powershell -ExecutionPolicy Bypass -File tools\package.ps1
#>
param(
    # Skip fmt, clippy and the tests (for a quick rebuild).
    [switch]$SkipChecks,
    # Only make the zip (for a PC without Inno Setup).
    [switch]$NoInstaller
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Push-Location $root
try {
    function Invoke-Step([string]$Name, [scriptblock]$Step) {
        Write-Host "== $Name"
        & $Step
        if ($LASTEXITCODE -ne 0) { throw "$Name failed ($LASTEXITCODE)" }
    }

    # A syntax error in a page's script leaves that whole page blank, and
    # cargo never runs them, so check each one with Node (skipped, with a
    # warning, if Node isn't installed).
    function Test-PageScripts {
        $node = Get-Command node -ErrorAction SilentlyContinue
        if (-not $node) {
            Write-Warning 'node not found: page scripts not checked'
            return
        }
        $pages = @(
            'src\bin\wallflex-reader\shell.html',
            'src\bin\wallflex-settings\ui.html'
        )
        $temp = Join-Path ([IO.Path]::GetTempPath()) 'wallflex-page-check.js'
        try {
            foreach ($page in $pages) {
                $html = [IO.File]::ReadAllText((Join-Path $root $page))
                $found = [regex]::Matches(
                    $html, '(?s)<script>(.*?)</script>')
                $index = 0
                foreach ($script in $found) {
                    $index++
                    [IO.File]::WriteAllText($temp, $script.Groups[1].Value)
                    Invoke-Step "node --check $page (script $index)" {
                        node --check $temp
                    }
                }
            }
            $media = 'src\bin\wallflex-player\media.js'
            Invoke-Step "node --check $media" {
                node --check (Join-Path $root $media)
            }
        } finally {
            Remove-Item -Force $temp -ErrorAction SilentlyContinue
        }
    }

    if (-not $SkipChecks) {
        Invoke-Step 'cargo fmt --check' { cargo fmt --check }
        Invoke-Step 'cargo clippy' {
            cargo clippy --all-targets -- -D warnings
        }
        Invoke-Step 'cargo test' { cargo test }
        Test-PageScripts
    }
    Invoke-Step 'cargo build --release' { cargo build --release }

    $match = Select-String -Path 'Cargo.toml' -Pattern '^version = "(.+)"' |
        Select-Object -First 1
    if (-not $match) { throw 'no version in Cargo.toml' }
    $version = $match.Matches[0].Groups[1].Value
    $name = "wallflex-$version"
    $stage = Join-Path $root "dist\$name"
    $zip = Join-Path $root "dist\$name.zip"

    if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
    if (Test-Path $zip) { Remove-Item -Force $zip }
    New-Item -ItemType Directory -Force $stage | Out-Null

    $files = @{
        'target\release\wallflex.exe' = 'wallflex.exe'
        'target\release\wallflex-settings.exe' = 'wallflex-settings.exe'
        'target\release\wallflex-reader.exe' = 'wallflex-reader.exe'
        'target\release\wallflex-player.exe' = 'wallflex-player.exe'
        'docs\SETUP.md'               = 'SETUP.md'
        'docs\STYLES.md'              = 'STYLES.md'
        'config.default.toml'         = 'config.example.toml'
        'LICENSE-MIT'                 = 'LICENSE-MIT'
        'LICENSE-APACHE'              = 'LICENSE-APACHE'
    }
    foreach ($source in $files.Keys) {
        Copy-Item $source (Join-Path $stage $files[$source])
    }
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip

    $size = [math]::Round((Get-Item $zip).Length / 1KB)
    Write-Host "== $zip ($size KB)"

    if (-not $NoInstaller) {
        # winget installs it per user; the Inno Setup installer itself
        # defaults to Program Files.
        $iscc = (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
        $candidates = @(
            (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
            (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
            (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
        )
        if (-not $iscc) {
            $iscc = $candidates | Where-Object { Test-Path $_ } |
                Select-Object -First 1
        }
        if (-not $iscc) {
            throw ('Inno Setup 6 is needed for the installer ' +
                '(winget install JRSoftware.InnoSetup), or pass -NoInstaller')
        }
        Invoke-Step 'installer' {
            & $iscc /Qp "/DAppVersion=$version" 'installer\wallflex.iss'
        }
        $setup = Join-Path $root "dist\$name-setup.exe"
        $size = [math]::Round((Get-Item $setup).Length / 1KB)
        Write-Host "== $setup ($size KB)"
    }
}
finally {
    Pop-Location
}
