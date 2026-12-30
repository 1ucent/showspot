#requires -Version 5.1
# Showspot settings: maximum number of connected devices.
#
# Windows has no WinRT setter for this - the limit lives in the registry:
#   HKLM\SYSTEM\CurrentControlSet\Services\icssvc\Settings\WifiMaxPeers (REG_DWORD)
# The Windows UI stops at 8; Showspot's "bump it up" mode pushes the same value
# to 12 (the tethering service honours the value as written, the adapter decides
# how many peers it can actually hold).
# Writing HKLM needs an elevated process (the Showspot release build runs as admin).
# The hotspot service is restarted afterwards so the new limit is picked up.

param(
    [Parameter(Mandatory = $true)][int]$Max
)

. (Join-Path $PSScriptRoot 'ShowspotCommon.ps1')

$result = [ordered]@{
    ok               = $false
    action           = 'set-max-peers'
    max              = $Max
    bumped           = ($Max -gt 8)
    registry_written = $false
    registry_error   = ''
    effective_max    = 0
    hotspot_state    = ''
    error            = ''
    message          = ''
}

if ($Max -lt 1 -or $Max -gt 12) {
    $result.error = 'invalid_max'
    $result.message = 'Showspot supports 1-12 connected devices (1-8 standard, 9-12 in bump-it-up mode).'
} elseif (-not (Test-ShowspotElevated)) {
    $result.error = 'admin_required'
    $result.message = 'Changing the device limit writes a registry value, so Showspot must run as administrator.'
} else {
    try {
        $reg = Set-ShowspotRegistryValue -Name 'WifiMaxPeers' -Value $Max -Type DWord
        $result.registry_written = [bool]$reg.ok
        $result.registry_error   = [string]$reg.error
        if (-not $reg.ok) {
            $result.error = 'registry_failed'
            $result.message = [string]$reg.error
        } else {
            $tm = Get-ShowspotTetheringManager
            $wasOn = ($null -ne $tm -and $tm.TetheringOperationalState.ToString() -eq 'On')
            if ($wasOn) {
                $tm.StopTetheringAsync() | Out-Null
                for ($i = 0; $i -lt 20; $i++) {
                    Start-Sleep -Milliseconds 500
                    if ($tm.TetheringOperationalState.ToString() -eq 'Off') { break }
                }
            }
            try { Stop-Service -Name 'icssvc' -Force -ErrorAction SilentlyContinue } catch { }
            Start-Sleep -Milliseconds 800
            if ($wasOn) {
                $tm2 = Get-ShowspotTetheringManager
                if ($null -ne $tm2) {
                    $tm2.StartTetheringAsync() | Out-Null
                    for ($i = 0; $i -lt 40; $i++) {
                        Start-Sleep -Milliseconds 500
                        if ($tm2.TetheringOperationalState.ToString() -eq 'On') { break }
                    }
                    $result.hotspot_state = $tm2.TetheringOperationalState.ToString()
                }
            } else {
                $result.hotspot_state = 'Off'
            }
            $tm3 = Get-ShowspotTetheringManager
            if ($null -ne $tm3) { try { $result.effective_max = [int]$tm3.MaxClientCount } catch { } }
            $result.ok = $true
            if ($Max -gt 8) {
                $result.message = 'Bumped the device limit up to ' + $Max + ' (Windows reports max ' + $result.effective_max + ').'
            } else {
                $result.message = 'Device limit set to ' + $Max + ' (Windows reports max ' + $result.effective_max + ').'
            }
        }
    } catch {
        $result.error = 'exception'
        $result.message = $_.Exception.Message
    }
}

Write-ShowspotJson $result
