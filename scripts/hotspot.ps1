#requires -Version 5.1
# Showspot placeholder filler: hotspot SSID, password, QR payload and connected devices.

if (-not (Get-Command Initialize-ShowspotTetheringInterop -ErrorAction SilentlyContinue)) {
    . (Join-Path $PSScriptRoot 'ShowspotCommon.ps1')
}

function Protect-ShowspotWifiQrValue {
    # Escape the characters that are special inside a WIFI: QR payload.
    param([string]$Value)
    if ($null -eq $Value) { return '' }
    return ($Value -replace '([\\;,":])', '\$1')
}

function Get-ShowspotHotspot {
    $out = [ordered]@{
        ssid            = ''
        passphrase      = ''
        qr_payload      = ''
        max_clients     = 0
        client_count    = 0
        clients         = @()
        tethering_state = 'Unknown'
    }
    try {
        $tm = Get-ShowspotTetheringManager
        if ($null -eq $tm) { return $out }
        $cfg = $tm.GetCurrentAccessPointConfiguration()
        if ($null -ne $cfg) {
            $out.ssid       = [string]$cfg.Ssid
            $out.passphrase = [string]$cfg.Passphrase
            $out.qr_payload = 'WIFI:T:WPA;S:' + (Protect-ShowspotWifiQrValue $out.ssid) + ';P:' + (Protect-ShowspotWifiQrValue $out.passphrase) + ';;'
        }
        try { $out.max_clients = [int]$tm.MaxClientCount } catch { }
        try { $out.tethering_state = $tm.TetheringOperationalState.ToString() } catch { }
        try { $out.client_count = [int]$tm.ClientCount } catch { }
        $out.clients = @(Get-ShowspotClients)
    } catch { }
    return $out
}

if ($MyInvocation.InvocationName -ne '.') { Write-ShowspotJson (Get-ShowspotHotspot) }
