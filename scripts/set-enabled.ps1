#requires -Version 5.1
# Showspot settings: turn the Wi-Fi hotspot network on or off.

param(
    [Parameter(Mandatory = $true)][ValidateSet('on', 'off')][string]$State
)

. (Join-Path $PSScriptRoot 'ShowspotCommon.ps1')

$result = [ordered]@{
    ok            = $false
    action        = 'set-enabled'
    requested     = $State
    hotspot_state = ''
    error         = ''
    message       = ''
}

try {
    $tm = Get-ShowspotTetheringManager
    if ($null -eq $tm) {
        $result.error = 'tethering_unavailable'
        $result.message = 'Could not reach the Mobile Hotspot service (is a parent network connected?).'
    } else {
        if ($State -eq 'on') {
            $tm.StartTetheringAsync() | Out-Null
            for ($i = 0; $i -lt 40; $i++) {
                Start-Sleep -Milliseconds 500
                if ($tm.TetheringOperationalState.ToString() -eq 'On') { break }
            }
        } else {
            $tm.StopTetheringAsync() | Out-Null
            for ($i = 0; $i -lt 30; $i++) {
                Start-Sleep -Milliseconds 500
                if ($tm.TetheringOperationalState.ToString() -eq 'Off') { break }
            }
        }
        $final = $tm.TetheringOperationalState.ToString()
        $result.hotspot_state = $final
        if (($State -eq 'on' -and $final -eq 'On') -or ($State -eq 'off' -and $final -eq 'Off')) {
            $result.ok = $true
            if ($State -eq 'on') { $result.message = 'Hotspot is broadcasting.' }
            else { $result.message = 'Hotspot is off.' }
        } else {
            $result.error = 'transition_failed'
            if ($State -eq 'on') { $result.message = 'Windows refused to start the hotspot (parent Wi-Fi unavailable or adapter busy).' }
            else { $result.message = 'Windows did not stop the hotspot.' }
        }
    }
} catch {
    $result.error = 'exception'
    $result.message = $_.Exception.Message
}

Write-ShowspotJson $result
