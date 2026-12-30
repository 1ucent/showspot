# Showspot uninstaller (per-user install).
# Removes shortcuts, the startup entry, the Apps & Features registration and the
# install folder (the folder removal is handed to a detached cmd so this script
# can exit first).
param([switch]$Quiet)

$ErrorActionPreference = 'SilentlyContinue'
$dir = Split-Path -Parent $MyInvocation.MyCommand.Path

$startMenu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
$desktop = [Environment]::GetFolderPath('Desktop')
$shortcuts = @(
    (Join-Path $startMenu 'Showspot.lnk'),
    (Join-Path $startMenu 'Uninstall Showspot.lnk'),
    (Join-Path $desktop 'Showspot.lnk')
)
foreach ($lnk in $shortcuts) {
    if (Test-Path -LiteralPath $lnk) { Remove-Item -LiteralPath $lnk -Force }
}

Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'Showspot'
Remove-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Showspot' -Recurse -Force

Get-Process -Name showspot | Where-Object {
    $_.Path -and $_.Path.StartsWith($dir, [System.StringComparison]::OrdinalIgnoreCase)
} | Stop-Process -Force

if (-not $Quiet) { Write-Host 'Showspot has been removed.' }

$cmd = 'ping -n 3 127.0.0.1 >nul & rmdir /s /q "' + $dir + '"'
Start-Process -FilePath 'cmd.exe' -ArgumentList '/c', $cmd -WindowStyle Hidden
