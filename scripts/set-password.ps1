#requires -Version 5.1
# Showspot settings: change the hotspot password (WPA2 passphrase).
#
# 1. Stop the hotspot if it is running (a live SoftAP reverts pending config on stop)
# 2. WinRT ConfigureAccessPointAsync -> applies immediately (no admin needed)
# 3. HKLM\SYSTEM\CurrentControlSet\Services\icssvc\Settings\Passphrase -> registry mirror
# 4. Start the hotspot again and verify the new key stuck.

param(
    [Parameter(Mandatory = $true)][string]$Password
)

. (Join-Path $PSScriptRoot 'ShowspotCommon.ps1')

$result = [ordered]@{
    ok               = $false
    action           = 'set-password'
    registry_written = $false
    registry_error   = ''
    hotspot_state    = ''
    error            = ''
    message          = ''
}

$clean = $Password.Trim()
if ($clean.Length -lt 8 -or $clean.Length -gt 63) {
    $result.error = 'invalid_password'
    $result.message = 'The password must be 8-63 characters long (WPA2).'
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
                $cfg.Passphrase = $clean
                $tm.ConfigureAccessPointAsync($cfg) | Out-Null
                $applied = $false
                for ($i = 0; $i -lt 20; $i++) {
                    Start-Sleep -Milliseconds 250
                    $check = $tm.GetCurrentAccessPointConfiguration()
                    if ([string]$check.Passphrase -eq $clean) { $applied = $true; break }
                }
                if (-not $applied) {
                    $result.error = 'apply_failed'
                    $result.message = 'Windows did not accept the new password.'
                } else {
                    $reg = Set-ShowspotRegistryValue -Name 'Passphrase' -Value $clean -Type String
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
                        if ([string]$after.Passphrase -ne $clean) {
                            $result.ok = $false
                            $result.error = 'reverted'
                            $result.message = 'The hotspot restarted but kept the old password.'
                            Write-ShowspotJson $result
                            exit 0
                        }
                    } else {
                        $result.hotspot_state = 'Off'
                    }
                    $result.ok = $true
                    $result.message = 'Password updated.'
                }
            }
        }
    } catch {
        $result.error = 'exception'
        $result.message = $_.Exception.Message
    }
}

Write-ShowspotJson $result

