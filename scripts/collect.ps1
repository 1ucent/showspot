#requires -Version 5.1
# Showspot aggregator: runs every placeholder filler once and prints one snapshot JSON.
# The Showspot app calls this script; each filler can still be run on its own.

$ErrorActionPreference = 'Stop'
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }

. (Join-Path $PSScriptRoot 'ShowspotCommon.ps1')
foreach ($part in @('status', 'hotspot', 'info', 'stats')) {
    $path = Join-Path $PSScriptRoot ($part + '.ps1')
    if (Test-Path $path) { . $path }
}

$snapshot = [ordered]@{
    ok           = $true
    generated_at = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    status       = $null
    hotspot      = $null
    info         = $null
    stats        = $null
    errors       = @()
}

try { $snapshot.status  = Get-ShowspotStatus }  catch { $snapshot.errors += ('status: '  + $_.Exception.Message) }
try { $snapshot.hotspot = Get-ShowspotHotspot } catch { $snapshot.errors += ('hotspot: ' + $_.Exception.Message) }
try { $snapshot.info    = Get-ShowspotInfo }    catch { $snapshot.errors += ('info: '    + $_.Exception.Message) }
try { $snapshot.stats   = Get-ShowspotStats }   catch { $snapshot.errors += ('stats: '   + $_.Exception.Message) }

Write-ShowspotJson $snapshot
