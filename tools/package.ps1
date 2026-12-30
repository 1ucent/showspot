# Showspot packaging: builds the app, fills installer\payload, builds the setup
# executable and produces:
#   dist\ShowspotSetup-<version>.exe        (installer)
#   dist\showspot-<version>-windows-x64.zip (portable)
#
# Usage:  powershell -NoProfile -ExecutionPolicy Bypass -File tools\package.ps1 [-SkipApp]
param([switch]$SkipApp)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $root

$cargo = 'cargo'
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $fallback = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
    if (Test-Path $fallback) { $cargo = $fallback } else { throw 'cargo not found on PATH' }
}

$versionLine = Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
if (-not $versionLine) { throw 'could not read version from Cargo.toml' }
$version = $versionLine.Matches[0].Groups[1].Value
"Packaging Showspot $version"

if (-not $SkipApp) {
    & $cargo build --release -p showspot
    if ($LASTEXITCODE -ne 0) { throw 'app build failed' }
}

$payload = Join-Path $root 'installer\payload'
if (Test-Path $payload) { Remove-Item $payload -Recurse -Force }
New-Item -ItemType Directory -Force -Path (Join-Path $payload 'scripts'), (Join-Path $payload 'assets\fonts') | Out-Null
Copy-Item (Join-Path $root 'target\release\showspot.exe') $payload
Copy-Item (Join-Path $root 'scripts\*.ps1'), (Join-Path $root 'scripts\README.md') (Join-Path $payload 'scripts')
Copy-Item (Join-Path $root 'assets\fonts\*') (Join-Path $payload 'assets\fonts')
Copy-Item (Join-Path $root 'README.md'), (Join-Path $root 'LICENSE') $payload

& $cargo build --release -p showspot-setup
if ($LASTEXITCODE -ne 0) { throw 'installer build failed' }

$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force -Path $dist | Out-Null

$setup = Join-Path $dist "ShowspotSetup-$version.exe"
Copy-Item (Join-Path $root 'target\release\showspot-setup.exe') $setup -Force

$portable = Join-Path $dist "showspot-$version-windows-x64"
if (Test-Path $portable) { Remove-Item $portable -Recurse -Force }
New-Item -ItemType Directory -Force -Path $portable | Out-Null
Copy-Item (Join-Path $payload '*') $portable -Recurse
$zip = Join-Path $dist "showspot-$version-windows-x64.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path (Join-Path $portable '*') -DestinationPath $zip

# Stable unversioned aliases for the site's "latest" download links:
#   https://github.com/1ucent/showspot/releases/latest/download/ShowspotSetup.exe
#   https://github.com/1ucent/showspot/releases/latest/download/showspot-windows-x64.zip
Copy-Item $setup (Join-Path $dist 'ShowspotSetup.exe') -Force
Copy-Item $zip (Join-Path $dist 'showspot-windows-x64.zip') -Force

"Built:"
"  $setup ($([math]::Round((Get-Item $setup).Length / 1MB, 2)) MB)"
"  $zip ($([math]::Round((Get-Item $zip).Length / 1MB, 2)) MB)"
"  aliases: dist\ShowspotSetup.exe, dist\showspot-windows-x64.zip"
