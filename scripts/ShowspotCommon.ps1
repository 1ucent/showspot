#requires -Version 5.1
# Showspot common helpers. Safe to dot-source from any other script.

$ErrorActionPreference = 'Stop'
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }

$script:ShowspotIcsSettingsKey  = 'HKLM:\SYSTEM\CurrentControlSet\Services\icssvc\Settings'
$script:ShowspotWcmTetheringKey = 'HKLM:\SOFTWARE\Microsoft\WcmSvc\TetheringManager'
$script:ShowspotDataDir         = Join-Path $env:LOCALAPPDATA 'Showspot'
$script:ShowspotUsageFile       = Join-Path $script:ShowspotDataDir 'usage.json'
$script:ShowspotAnalyticsFile   = Join-Path $script:ShowspotDataDir 'analytics.json'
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

function Resolve-ShowspotClientName {
    # Best-effort friendly name for a hotspot peer: reverse DNS, then NetBIOS.
    param([string]$Ip)
    if (-not $Ip) { return '' }
    try {
        $hostName = [System.Net.Dns]::GetHostEntry($Ip).HostName
        if ($hostName) { return ([string]$hostName).Split('.')[0] }
    } catch { }
    try {
        foreach ($line in @(nbtstat -A $Ip 2>$null)) {
            if ($line -match '^\s*(\S+)\s+<00>\s+UNIQUE') { return $Matches[1] }
        }
    } catch { }
    return ''
}

function Get-ShowspotClients {
    # Connected hotspot peers: MAC, friendly host name, IPv4 address.
    $clients = @()
    $analytics = $null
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
                if ($names.Count -gt 0) { $name = ([string]$names[0]).Split('.')[0] }
            } catch { }
            $macDash = $mac -replace ':', '-'
            $ip = ''
            if ($arp.ContainsKey($macDash)) { $ip = [string]$arp[$macDash] }
            if (-not $name) { $name = Resolve-ShowspotClientName -Ip $ip }
            if (-not $name) {
                if ($null -eq $analytics) { $analytics = Get-ShowspotAnalytics }
                if ($analytics.devices.ContainsKey($macDash)) { $name = [string]$analytics.devices[$macDash].name }
            }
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

# ---------------------------------------------------------------------------
# Analytics store (%LOCALAPPDATA%\Showspot\analytics.json)
#   bytes_total / sessions (history) / devices (lifetime per MAC) / days
# ---------------------------------------------------------------------------

function Get-ShowspotAnalytics {
    $a = @{
        first_seen  = [int64]0
        bytes_total = [int64]0
        sessions    = @()
        devices     = @{}
        days        = @{}
    }
    try {
        if (Test-Path $script:ShowspotAnalyticsFile) {
            $obj = Get-Content -Path $script:ShowspotAnalyticsFile -Raw | ConvertFrom-Json
            if ($null -ne $obj.first_seen)  { $a.first_seen  = [int64]$obj.first_seen }
            if ($null -ne $obj.bytes_total) { $a.bytes_total = [int64]$obj.bytes_total }
            if ($null -ne $obj.sessions) {
                foreach ($s in @($obj.sessions)) {
                    if ($null -eq $s) { continue }
                    $endVal = $null
                    if ($null -ne $s.end) { $endVal = [int64]$s.end }
                    $devList = @()
                    foreach ($d in @($s.devices)) { if ($d) { $devList += [string]$d } }
                    $a.sessions += @{
                        start        = [int64]$s.start
                        end          = $endVal
                        ssid         = [string]$s.ssid
                        peak_clients = [int]$s.peak_clients
                        bytes        = [int64]$s.bytes
                        devices      = $devList
                    }
                }
            }
            if ($null -ne $obj.devices) {
                foreach ($prop in $obj.devices.PSObject.Properties) {
                    $d = $prop.Value
                    $a.devices[$prop.Name] = @{
                        name        = [string]$d.name
                        first_seen  = [int64]$d.first_seen
                        last_seen   = [int64]$d.last_seen
                        bytes_total = [int64]$d.bytes_total
                        sessions    = [int]$d.sessions
                    }
                }
            }
            if ($null -ne $obj.days) {
                foreach ($prop in $obj.days.PSObject.Properties) {
                    $a.days[$prop.Name] = [int64]$prop.Value
                }
            }
        }
    } catch { }
    return $a
}

function Save-ShowspotAnalytics {
    param($Analytics)
    try {
        if (-not (Test-Path $script:ShowspotDataDir)) {
            New-Item -ItemType Directory -Path $script:ShowspotDataDir -Force | Out-Null
        }
        $out = [ordered]@{
            version     = 1
            first_seen  = [int64]$Analytics.first_seen
            bytes_total = [int64]$Analytics.bytes_total
            sessions    = @()
            devices     = [ordered]@{}
            days        = [ordered]@{}
        }
        $sessions = @($Analytics.sessions)
        if ($sessions.Count -gt 100) {
            $sessions = @($sessions[($sessions.Count - 100)..($sessions.Count - 1)])
        }
        foreach ($s in $sessions) {
            $out.sessions += [ordered]@{
                start        = [int64]$s.start
                end          = $s.end
                ssid         = [string]$s.ssid
                peak_clients = [int]$s.peak_clients
                bytes        = [int64]$s.bytes
                devices      = @($s.devices)
            }
        }
        foreach ($k in $Analytics.devices.Keys) {
            $d = $Analytics.devices[$k]
            $out.devices[$k] = [ordered]@{
                name        = [string]$d.name
                first_seen  = [int64]$d.first_seen
                last_seen   = [int64]$d.last_seen
                bytes_total = [int64]$d.bytes_total
                sessions    = [int]$d.sessions
            }
        }
        foreach ($k in $Analytics.days.Keys) {
            $out.days[$k] = [int64]$Analytics.days[$k]
        }
        $json = $out | ConvertTo-Json -Depth 6 -Compress
        $tmp = $script:ShowspotAnalyticsFile + '.tmp'
        Set-Content -Path $tmp -Value $json -Encoding UTF8
        Move-Item -Path $tmp -Destination $script:ShowspotAnalyticsFile -Force
    } catch { }
}
