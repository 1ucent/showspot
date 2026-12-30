#requires -Version 5.1
# Showspot settings: change the hotspot network name (SSID).
#
# 1. Stop the hotspot if it is running (a live SoftAP reverts pending config on stop)
# 2. WinRT ConfigureAccessPointAsync -> applies immediately (no admin needed)
# 3. HKLM\SYSTEM\CurrentControlSet\Services\icssvc\Settings\SSID -> registry mirror
# 4. Start the hotspot again and verify the new name stuck.

param(
    [Parameter(Mandatory = $true)][string]$Ssid
)

. (Join-Path $PSScriptRoot 'ShowspotCommon.ps1')

$result = [ordered]@{
    ok               = $false
    action           = 'set-ssid'
    ssid             = $Ssid
    registry_written = $false
    registry_error   = ''
    hotspot_state    = ''
    error            = ''
    message          = ''
}

$clean = $Ssid.Trim()
if ($clean.Length -lt 1 -or $clean.Length -gt 32) {
    $result.error = 'invalid_ssid'
    $result.message = 'The network name must be 1-32 characters long.'
} else {
    try {
        $tm = Get-ShowspotTetheringManager
        if ($null -eq $tm) {
            $result.error = 'tethering_unavailable'
            $result.message = 'Could not reach the Mobile Hotspot service.'
        } else {
            $wasOn = ($tm.TetheringOperationalState.ToString() -eq 'On')
            if ($wasOn) {
                $tm.StopTetheringAsync() | Out-Null
                for ($i = 0; $i -lt 24; $i++) {
                    Start-Sleep -Milliseconds 500
                    if ($tm.TetheringOperationalState.ToString() -eq 'Off') { break }
                }
                $tm = Get-ShowspotTetheringManager
            }
            if ($null -eq $tm) {
                $result.error = 'tethering_unavailable'
                $result.message = 'The Mobile Hotspot service went away while stopping.'
            } else {
                $cfg = $tm.GetCurrentAccessPointConfiguration()
                $cfg.Ssid = $clean
                $tm.ConfigureAccessPointAsync($cfg) | Out-Null
                $applied = $false
                for ($i = 0; $i -lt 20; $i++) {
                    Start-Sleep -Milliseconds 250
                    $check = $tm.GetCurrentAccessPointConfiguration()
                    if ([string]$check.Ssid -eq $clean) { $applied = $true; break }
                }
                if (-not $applied) {
                    $result.error = 'apply_failed'
                    $result.message = 'Windows did not accept the new network name.'
                } else {
                    $reg = Set-ShowspotRegistryValue -Name 'SSID' -Value $clean -Type String
                    $result.registry_written = [bool]$reg.ok
                    $result.registry_error   = [string]$reg.error
                    if ($wasOn) {
                        $tm = Get-ShowspotTetheringManager
                        $tm.StartTetheringAsync() | Out-Null
                        for ($i = 0; $i -lt 40; $i++) {
                            Start-Sleep -Milliseconds 500
                            if ($tm.TetheringOperationalState.ToString() -eq 'On') { break }
                        }
                        $result.hotspot_state = $tm.TetheringOperationalState.ToString()
                        $after = $tm.GetCurrentAccessPointConfiguration()
                        if ([string]$after.Ssid -ne $clean) {
                            $result.ok = $false
                            $result.error = 'reverted'
                            $result.message = 'The hotspot restarted but kept the old network name "' + [string]$after.Ssid + '".'
                            Write-ShowspotJson $result
                            exit 0
                        }
                    } else {
                        $result.hotspot_state = 'Off'
                    }
                    $result.ok = $true
                    $result.message = 'Network name updated to "' + $clean + '".'
                }
            }
        }
    } catch {
        $result.error = 'exception'
        $result.message = $_.Exception.Message
    }
}

Write-ShowspotJson $result

