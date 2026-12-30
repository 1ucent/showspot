#requires -Version 5.1
# Showspot common helpers. Safe to dot-source from any other script.

$ErrorActionPreference = 'Stop'
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }

$script:ShowspotIcsSettingsKey  = 'HKLM:\SYSTEM\CurrentControlSet\Services\icssvc\Settings'
$script:ShowspotWcmTetheringKey = 'HKLM:\SOFTWARE\Microsoft\WcmSvc\TetheringManager'
$script:ShowspotDataDir         = Join-Path $env:LOCALAPPDATA 'Showspot'
$script:ShowspotUsageFile       = Join-Path $script:ShowspotDataDir 'usage.json'
$script:ShowspotInteropReady    = $false

# ---------------------------------------------------------------------------
# WinRT interop (Mobile Hotspot / tethering)
# ---------------------------------------------------------------------------

function Initialize-ShowspotTetheringInterop {
    if ($script:ShowspotInteropReady) { return }
    Add-Type -AssemblyName System.Runtime.WindowsRuntime
    [Windows.Networking.Connectivity.NetworkInformation, Windows.Networking.Connectivity, ContentType = WindowsRuntime] | Out-Null
    [Windows.Networking.NetworkOperators.NetworkOperatorTetheringManager, Windows.Networking.NetworkOperators, ContentType = WindowsRuntime] | Out-Null
    $script:ShowspotInteropReady = $true
}

function Get-ShowspotConnectionProfiles {
    Initialize-ShowspotTetheringInterop
    return [Windows.Networking.Connectivity.NetworkInformation]::GetConnectionProfiles()
}

function Get-ShowspotInternetProfile {
    Initialize-ShowspotTetheringInterop
    return [Windows.Networking.Connectivity.NetworkInformation]::GetInternetConnectionProfile()
}

function Get-ShowspotTetheringManager {
    param($Profile)
    Initialize-ShowspotTetheringInterop
    if ($null -eq $Profile) { $Profile = Get-ShowspotInternetProfile }
    if ($null -eq $Profile) { return $null }
    return [Windows.Networking.NetworkOperators.NetworkOperatorTetheringManager]::CreateFromConnectionProfile($Profile)
}

function Get-ShowspotParentConnection {
    # The network this laptop is repeating (the "parent" connection).
    $info = @{ Connected = $false; Ssid = ''; ProfileName = '' }
    try {
        foreach ($p in (Get-ShowspotConnectionProfiles)) {
            $level = 'None'
            try { $level = $p.GetNetworkConnectivityLevel().ToString() } catch { }
            if ($level -eq 'None') { continue }
            $ssid = ''
            try {
                $details = $p.WlanConnectionProfileDetails
                if ($null -ne $details) { $ssid = [string]$details.GetConnectedSsid() }
            } catch { }
            if ($ssid) {
                $info.Connected = $true
                $info.Ssid = $ssid
                $info.ProfileName = [string]$p.ProfileName
                break
            }
        }
    } catch { }
    return $info
}

function Get-ShowspotVector {
    # Enumerates a WinRT IVectorView / IVector into a PowerShell array.
    param($Vector)
    $items = @()
    if ($null -eq $Vector) { return $items }
    $count = $null
    try { $count = $Vector.Count } catch { }
    if ($null -eq $count) { try { $count = $Vector.Size } catch { } }
    if ($null -ne $count) {
        for ($i = 0; $i -lt [int]$count; $i++) {
            try { $items += $Vector.GetAt([uint32]$i) }
            catch { try { $items += $Vector[$i] } catch { } }
        }
    } else {
        foreach ($item in $Vector) { $items += $item }
    }
    return $items
}
function Get-ShowspotArpTable {
    # mac (AA-BB-..) -> ip, parsed from `arp -a` (much faster than Get-NetNeighbor).
    $map = @{}
    try {
        foreach ($line in @(arp -a 2>$null)) {
            if ($line -match '^\s*(\d{1,3}(?:\.\d{1,3}){3})\s+([0-9a-fA-F]{2}(?:-[0-9a-fA-F]{2}){5})') {
                $map[$Matches[2].ToUpperInvariant()] = $Matches[1]
            }
        }
    } catch { }
    return $map
}

function Get-ShowspotClients {
    # Connected hotspot peers: MAC, friendly host name, IPv4 address.
    $clients = @()
    try {
        $tm = Get-ShowspotTetheringManager
        if ($null -eq $tm) { return $clients }
        $arp = Get-ShowspotArpTable
        $vec = $tm.GetTetheringClients()
        foreach ($c in @(Get-ShowspotVector $vec)) {
            if ($null -eq $c) { continue }
            $mac = ([string]$c.MacAddress).ToUpperInvariant()
            if (-not $mac) { continue }   # transient entry while a peer is still associating
            $name = ''
            try {
                $names = @(Get-ShowspotVector ($c.HostNames))
                if ($names.Count -gt 0) { $name = [string]$names[0] }
            } catch { }
            $macDash = $mac -replace ':', '-'
            $ip = ''
            if ($arp.ContainsKey($macDash)) { $ip = [string]$arp[$macDash] }
            $clients += [pscustomobject]@{ mac = $mac; name = $name; ip = $ip }
        }
    } catch { }
    return $clients
}

# ---------------------------------------------------------------------------
# Misc helpers
# ---------------------------------------------------------------------------

function Test-ShowspotElevated {
    try {
        $id = [Security.Principal.WindowsIdentity]::GetCurrent()
        $p = New-Object Security.Principal.WindowsPrincipal($id)
        return $p.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    } catch { return $false }
}

function Write-ShowspotJson {
    param($Object)
    $Object | ConvertTo-Json -Depth 8 -Compress
}

function Set-ShowspotRegistryValue {
    # Writes a value under icssvc\Settings. Returns @{ ok = bool; error = string }.
    param([string]$Name, $Value, [string]$Type = 'String')
    try {
        if (-not (Test-Path $script:ShowspotIcsSettingsKey)) {
            New-Item -Path $script:ShowspotIcsSettingsKey -Force | Out-Null
        }
        if ($Type -eq 'DWord') {
            Set-ItemProperty -Path $script:ShowspotIcsSettingsKey -Name $Name -Value ([int]$Value) -Type DWord -Force
        } else {
            Set-ItemProperty -Path $script:ShowspotIcsSettingsKey -Name $Name -Value ([string]$Value) -Type String -Force
        }
        return @{ ok = $true; error = '' }
    } catch {
        $msg = $_.Exception.Message
        if (-not (Test-ShowspotElevated)) { $msg = 'Administrator rights are required to write registry values. (' + $msg + ')' }
        return @{ ok = $false; error = $msg }
    }
}

function Get-ShowspotTetheringState {
    try {
        $tm = Get-ShowspotTetheringManager
        if ($null -eq $tm) { return 'Unavailable' }
        return $tm.TetheringOperationalState.ToString()
    } catch { return 'Unknown' }
}

function Restart-ShowspotTethering {
    # Stops and starts the hotspot so new settings are applied. Returns the final state.
    $tm = Get-ShowspotTetheringManager
    if ($null -eq $tm) { return 'Unavailable' }
    try {
        if ($tm.TetheringOperationalState.ToString() -eq 'Off') { return 'Off' }
        $tm.StopTetheringAsync() | Out-Null
        for ($i = 0; $i -lt 20; $i++) {
            Start-Sleep -Milliseconds 500
            if ($tm.TetheringOperationalState.ToString() -eq 'Off') { break }
        }
        $tm = Get-ShowspotTetheringManager
        if ($null -eq $tm) { return 'Unavailable' }
        $tm.StartTetheringAsync() | Out-Null
        for ($i = 0; $i -lt 40; $i++) {
            Start-Sleep -Milliseconds 500
            if ($tm.TetheringOperationalState.ToString() -eq 'On') { break }
        }
        return $tm.TetheringOperationalState.ToString()
    } catch { return 'Error' }
}
