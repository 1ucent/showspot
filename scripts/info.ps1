#requires -Version 5.1
# Showspot placeholder filler: auto-detected machine / adapter / hotspot info (MORE INFO panel).

if (-not (Get-Command Initialize-ShowspotTetheringInterop -ErrorAction SilentlyContinue)) {
    . (Join-Path $PSScriptRoot 'ShowspotCommon.ps1')
}

function Get-ShowspotInfo {
    $out = [ordered]@{
        adapter_name        = ''
        adapter_description = ''
        adapter_mac         = ''
        adapter_driver      = ''
        adapter_speed       = ''
        adapter_status      = ''
        uptime_seconds      = 0
        computer_model      = ''
        computer_name       = $env:COMPUTERNAME
        windows_version     = ''
        password            = ''
        max_peers           = 0
        max_peers_registry  = 0
        parent_ssid         = ''
    }

    # Adapter: the interface tethering publishes on (PreferredPublicInterface), else the Wi-Fi NIC.
    try {
        $adapter = $null
        $allAdapters = @(Get-NetAdapter -ErrorAction SilentlyContinue)
        $reg = Get-ItemProperty -Path $script:ShowspotIcsSettingsKey -ErrorAction SilentlyContinue
        if ($null -ne $reg -and $null -ne $reg.PreferredPublicInterface -and $reg.PreferredPublicInterface.Length -ge 16) {
            $guidBytes = [byte[]]$reg.PreferredPublicInterface[0..15]
            $guid = '{' + ([guid]::new($guidBytes)).ToString() + '}'
            $adapter = $allAdapters | Where-Object { $_.InterfaceGuid -eq $guid } | Select-Object -First 1
        }
        if ($null -eq $adapter) {
            $adapter = $allAdapters |
                Where-Object { $_.PhysicalMediaType -like '*802.11*' -or $_.InterfaceDescription -match 'Wi-Fi|Wireless|WLAN' } |
                Select-Object -First 1
        }
        if ($null -ne $adapter) {
            $out.adapter_name        = [string]$adapter.Name
            $out.adapter_description = [string]$adapter.InterfaceDescription
            $out.adapter_mac         = [string]$adapter.MacAddress
            $out.adapter_driver      = [string]$adapter.DriverVersion
            $out.adapter_speed       = [string]$adapter.LinkSpeed
            $out.adapter_status      = [string]$adapter.Status
        }
    } catch { }

    try {
        $os = Get-CimInstance -ClassName Win32_OperatingSystem
        $out.uptime_seconds  = [int64]((Get-Date) - $os.LastBootUpTime).TotalSeconds
        $out.windows_version = ("{0} ({1})" -f $os.Caption, $os.Version)
    } catch { }

    try {
        $cs = Get-CimInstance -ClassName Win32_ComputerSystem
        $out.computer_model = ([string]$cs.Model).Trim()
    } catch { }

    try {
        $tm = Get-ShowspotTetheringManager
        if ($null -ne $tm) {
            $out.max_peers = [int]$tm.MaxClientCount
            $cfg = $tm.GetCurrentAccessPointConfiguration()
            if ($null -ne $cfg) { $out.password = [string]$cfg.Passphrase }
        }
    } catch { }

    try {
        $reg2 = Get-ItemProperty -Path $script:ShowspotIcsSettingsKey -ErrorAction SilentlyContinue
        if ($null -ne $reg2 -and $null -ne $reg2.WifiMaxPeers) { $out.max_peers_registry = [int]$reg2.WifiMaxPeers }
    } catch { }

    try {
        $parent = Get-ShowspotParentConnection
        $out.parent_ssid = [string]$parent.Ssid
    } catch { }

    return $out
}

if ($MyInvocation.InvocationName -ne '.') { Write-ShowspotJson (Get-ShowspotInfo) }
