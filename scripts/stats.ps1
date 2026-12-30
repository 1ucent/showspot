#requires -Version 5.1
# Showspot placeholder filler: DATA STATISTICS pie chart.
#
# Windows does not expose per-client byte counters for Mobile Hotspot peers, so
# this script keeps a small session ledger (%LOCALAPPDATA%\Showspot\usage.json).
# Every poll it measures how many bytes the hotspot interface moved and splits
# that delta between the connected peers, weighted by their active TCP
# connections. Numbers are therefore a close estimate, not a billing meter.

if (-not (Get-Command Initialize-ShowspotTetheringInterop -ErrorAction SilentlyContinue)) {
    . (Join-Path $PSScriptRoot 'ShowspotCommon.ps1')
}

function Read-ShowspotUsageLedger {
    $ledger = @{ session_total = [int64]0; devices = @{} }
    try {
        if (Test-Path $script:ShowspotUsageFile) {
            $raw = Get-Content -Path $script:ShowspotUsageFile -Raw -ErrorAction SilentlyContinue
            if ($raw) {
                $obj = $raw | ConvertFrom-Json
                if ($null -ne $obj.session_total) { $ledger.session_total = [int64]$obj.session_total }
                if ($null -ne $obj.devices) {
                    foreach ($prop in $obj.devices.PSObject.Properties) {
                        $d = $prop.Value
                        $ledger.devices[$prop.Name] = @{
                            bytes    = [int64]$d.bytes
                            name     = [string]$d.name
                            lastSeen = [int64]$d.lastSeen
                        }
                    }
                }
            }
        }
    } catch { }
    return $ledger
}

function Save-ShowspotUsageLedger {
    param($Ledger)
    try {
        if (-not (Test-Path $script:ShowspotDataDir)) {
            New-Item -ItemType Directory -Path $script:ShowspotDataDir -Force | Out-Null
        }
        $obj = [ordered]@{ session_total = [int64]$Ledger.session_total; devices = [ordered]@{} }
        foreach ($k in $Ledger.devices.Keys) {
            $d = $Ledger.devices[$k]
            $obj.devices[$k] = [ordered]@{ bytes = [int64]$d.bytes; name = [string]$d.name; lastSeen = [int64]$d.lastSeen }
        }
        ($obj | ConvertTo-Json -Depth 6 -Compress) | Set-Content -Path $script:ShowspotUsageFile -Encoding UTF8
    } catch { }
}

function Get-ShowspotHotspotAdapterTotal {
    # Total bytes that went through the hotspot interface (192.168.137.1); $null when idle.
    try {
        $addr = Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue |
            Where-Object { $_.IPAddress -eq '192.168.137.1' } | Select-Object -First 1
        if ($null -eq $addr) { return $null }
        $adapter = Get-NetAdapter -ErrorAction SilentlyContinue |
            Where-Object { $_.ifIndex -eq $addr.InterfaceIndex } | Select-Object -First 1
        if ($null -eq $adapter) { return $null }
        $stats = $adapter | Get-NetAdapterStatistics -ErrorAction SilentlyContinue
        if ($null -eq $stats) { return $null }
        return [int64]($stats.ReceivedBytes + $stats.SentBytes)
    } catch { return $null }
}
function Get-ShowspotStats {
    $now   = [int64]([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())
    $today = (Get-Date).ToString('yyyy-MM-dd')
    $out   = [ordered]@{
        estimated      = $true
        total_bytes    = [int64]0
        slices         = @()
        session_active = $false
        lifetime_bytes = [int64]0
        sessions_count = 0
    }
    $total = Get-ShowspotHotspotAdapterTotal
    $clients = @()
    try { $clients = @(Get-ShowspotClients) } catch { }
    $ledger = Read-ShowspotUsageLedger
    $onAir = ((Get-ShowspotTetheringState) -eq 'On')

    # ---- analytics store: open/close the broadcast session ----------------
    $analytics = Get-ShowspotAnalytics
    if ($analytics.first_seen -eq 0) { $analytics.first_seen = $now }
    $dirty = $false
    $open = $null
    if ($analytics.sessions.Count -gt 0) {
        $last = $analytics.sessions[$analytics.sessions.Count - 1]
        if ($null -eq $last.end) { $open = $last }
    }
    if ($onAir -and $null -eq $open) {
        $ssid = ''
        try {
            $tmSession = Get-ShowspotTetheringManager
            if ($null -ne $tmSession) { $ssid = [string]$tmSession.GetCurrentAccessPointConfiguration().Ssid }
        } catch { }
        $open = @{ start = $now; end = $null; ssid = $ssid; peak_clients = 0; bytes = [int64]0; devices = @() }
        $analytics.sessions += $open
        $dirty = $true
    }
    if (-not $onAir -and $null -ne $open) {
        $isEmptyShort = ((($now - [int64]$open.start) -lt 20) -and (@($open.devices).Count -eq 0) -and ([int64]$open.bytes -eq 0))
        if ($isEmptyShort) {
            if ($analytics.sessions.Count -le 1) { $analytics.sessions = @() }
            else { $analytics.sessions = @($analytics.sessions[0..($analytics.sessions.Count - 2)]) }
        } else {
            $open.end = $now
        }
        $dirty = $true
    }

    $shares = @{}
    if ($null -ne $total) {
        $out.session_active = $true
        if ($total -lt [int64]$ledger.session_total) {
            # Interface counters restarted -> new tethering session.
            $ledger.session_total = [int64]0
            $ledger.devices = @{}
        }
        $delta = [int64]($total - [int64]$ledger.session_total)
        $ledger.session_total = $total

        if ($delta -gt 0 -and $clients.Count -gt 0) {
            # Weight peers by how many TCP connections they currently have open
            # (parsed from netstat: fast, unlike Get-NetTCPConnection).
            $connCount = @{}
            try {
                foreach ($line in @(netstat -ano -p tcp 2>$null)) {
                    if ($line -match '^\s*TCP\s+\S+\s+(192\.168\.137\.\d+):\d+\s+ESTABLISHED') {
                        $ra = $Matches[1]
                        if ($connCount.ContainsKey($ra)) { $connCount[$ra] = $connCount[$ra] + 1 } else { $connCount[$ra] = 1 }
                    }
                }
            } catch { }

            $weights = @()
            $sumW = 0
            foreach ($cl in $clients) {
                $w = 1
                if ($cl.ip -and $connCount.ContainsKey([string]$cl.ip)) { $w = 1 + [int]$connCount[[string]$cl.ip] }
                $weights += $w
                $sumW += $w
            }
            if ($sumW -le 0) { $sumW = $clients.Count }
            for ($i = 0; $i -lt $clients.Count; $i++) {
                $cl  = $clients[$i]
                $mac = [string]$cl.mac
                $share = [int64][math]::Floor($delta * $weights[$i] / $sumW)
                if (-not $ledger.devices.ContainsKey($mac)) {
                    $ledger.devices[$mac] = @{ bytes = [int64]0; name = ''; lastSeen = $now }
                }
                $ledger.devices[$mac].bytes    = [int64]$ledger.devices[$mac].bytes + $share
                $ledger.devices[$mac].name     = [string]$cl.name
                $ledger.devices[$mac].lastSeen = $now
                $shares[$mac] = $share
            }
        }

        # Forget peers that have not been seen for 12 hours.
        foreach ($k in @($ledger.devices.Keys)) {
            if (($now - [int64]$ledger.devices[$k].lastSeen) -gt 43200) { $ledger.devices.Remove($k) }
        }
        Save-ShowspotUsageLedger $ledger
    }

    # ---- analytics store: lifetime per-device totals, names, days ---------
    if ($onAir) {
        foreach ($cl in $clients) {
            $akey = ([string]$cl.mac) -replace ':', '-'
            if (-not $akey) { continue }
            if (-not $analytics.devices.ContainsKey($akey)) {
                $analytics.devices[$akey] = @{ name = ''; first_seen = $now; last_seen = $now; bytes_total = [int64]0; sessions = 0 }
                $dirty = $true
            }
            $adev = $analytics.devices[$akey]
            if ($cl.name -and $adev.name -ne [string]$cl.name) { $adev.name = [string]$cl.name; $dirty = $true }
            if ($adev.last_seen -ne $now) { $adev.last_seen = $now; $dirty = $true }
            if ($null -ne $open -and (@($open.devices) -notcontains $akey)) {
                $open.devices += $akey
                $adev.sessions = [int]$adev.sessions + 1
                $dirty = $true
            }
            $share = [int64]0
            if ($shares.ContainsKey([string]$cl.mac)) { $share = [int64]$shares[[string]$cl.mac] }
            if ($share -gt 0) {
                $adev.bytes_total = [int64]$adev.bytes_total + $share
                $analytics.bytes_total = [int64]$analytics.bytes_total + $share
                if ($analytics.days.ContainsKey($today)) { $analytics.days[$today] = [int64]$analytics.days[$today] + $share }
                else { $analytics.days[$today] = [int64]$share }
                $dirty = $true
            }
        }
        if ($null -ne $open) {
            $newBytes = [int64]$ledger.session_total
            if ([int64]$open.bytes -ne $newBytes) { $open.bytes = $newBytes; $dirty = $true }
            if ([int]$open.peak_clients -lt $clients.Count) { $open.peak_clients = $clients.Count; $dirty = $true }
        }
    }
    if ($dirty) { Save-ShowspotAnalytics $analytics }
    $out.lifetime_bytes = [int64]$analytics.bytes_total
    $out.sessions_count = [int]$analytics.sessions.Count

    $slices = @()
    foreach ($cl in $clients) {
        $mac = [string]$cl.mac
        $bytes = [int64]0
        if ($ledger.devices.ContainsKey($mac)) { $bytes = [int64]$ledger.devices[$mac].bytes }
        $label = [string]$cl.name
        if (-not $label) { $label = $mac }
        if (-not $label) { $label = 'Device' }
        $slices += [pscustomobject]@{ label = $label; mac = $mac; bytes = $bytes }
    }
    if ($slices.Count -eq 0) {
        # Nothing connected right now: show the most recent session from the ledger.
        foreach ($k in $ledger.devices.Keys) {
            $d = $ledger.devices[$k]
            $label = [string]$d.name
            if (-not $label) { $label = $k }
            if (-not $label) { $label = 'Device' }
            $slices += [pscustomobject]@{ label = $label; mac = $k; bytes = [int64]$d.bytes }
        }
    }
    $slices = @($slices | Sort-Object -Property { $_.bytes } -Descending | Select-Object -First 6)
    $out.slices = @($slices)
    $sum = ($slices | Measure-Object -Property bytes -Sum).Sum
    if ($null -ne $sum) { $out.total_bytes = [int64]$sum }
    return $out
}

if ($MyInvocation.InvocationName -ne '.') { Write-ShowspotJson (Get-ShowspotStats) }
