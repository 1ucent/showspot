#requires -Version 5.1
# Showspot placeholder filler: broadcast state + error code screen.
#
# Error codes:
#   0 - broadcasting, everything is fine
#   1 - "WIFI IS DISABLED, ASK THE OWNER TO ENABLE IT!"
#   2 - "FAILED TO INITIALIZE NETWORK (2)"
#   3 - "PARENT WIFI NETWORK IS UNAVAILABLE (3)"

if (-not (Get-Command Initialize-ShowspotTetheringInterop -ErrorAction SilentlyContinue)) {
    . (Join-Path $PSScriptRoot 'ShowspotCommon.ps1')
}

function Get-ShowspotStatus {
    $status = [ordered]@{
        state           = 'error'
        error_code      = 2
        error_text      = 'FAILED TO INITIALIZE NETWORK (2)'
        tethering_state = 'Unknown'
        parent_connected = $false
        parent_ssid     = ''
        computer_name   = $env:COMPUTERNAME
        elevated        = (Test-ShowspotElevated)
        ultra_active    = (Test-Path (Join-Path $script:ShowspotDataDir 'ultra.json'))
    }

    $parent = @{ Connected = $false; Ssid = ''; ProfileName = '' }
    try { $parent = Get-ShowspotParentConnection } catch { }
    $status.parent_connected = [bool]$parent.Connected
    $status.parent_ssid      = [string]$parent.Ssid

    $tm = $null
    try { $tm = Get-ShowspotTetheringManager } catch { $tm = $null }

    if ($null -eq $tm) {
        if (-not $parent.Connected) {
            $status.error_code = 3
            $status.error_text = 'PARENT WIFI NETWORK IS UNAVAILABLE (3)'
        } else {
            $status.error_code = 2
            $status.error_text = 'FAILED TO INITIALIZE NETWORK (2)'
        }
        return $status
    }

    $tstate = 'Unknown'
    try { $tstate = $tm.TetheringOperationalState.ToString() } catch { }
    $status.tethering_state = $tstate

    if ($tstate -eq 'On') {
        $status.state      = 'on'
        $status.error_code = 0
        $status.error_text = ''
    } elseif (-not $parent.Connected) {
        $status.state      = 'error'
        $status.error_code = 3
        $status.error_text = 'PARENT WIFI NETWORK IS UNAVAILABLE (3)'
    } else {
        $status.state      = 'error'
        $status.error_code = 1
        $status.error_text = 'WIFI IS DISABLED, ASK THE OWNER TO ENABLE IT!'
    }
    return $status
}

if ($MyInvocation.InvocationName -ne '.') { Write-ShowspotJson (Get-ShowspotStatus) }
