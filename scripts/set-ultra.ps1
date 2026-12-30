#requires -Version 5.1
# Showspot ULTRA MODE: turns the machine into a pure hotspot.
#
#   on : closes every other app in this session (explorer included), stops heavy
#        and unneeded services, switches Windows visual effects off, makes sure
#        the hotspot is broadcasting, and records everything it changed in
#        %LOCALAPPDATA%\Showspot\ultra.json so it can be undone.
#   off: starts the stopped services again, restores the visual-effect values
#        and restarts explorer, then removes ultra.json.
#
# Engaging needs administrator rights (Showspot's "Relaunch as admin").
# Leaving is best-effort even without them.

param([Parameter(Mandatory = $true)][ValidateSet('on', 'off')][string]$State)

. (Join-Path $PSScriptRoot 'ShowspotCommon.ps1')

$ultraFile = Join-Path $script:ShowspotDataDir 'ultra.json'

$result = [ordered]@{
    ok               = $false
    action           = 'set-ultra'
    state            = $State
    closed_apps      = 0
    stopped_services = 0
    message          = ''
    error            = ''
}

# Services that are safe to stop for hotspot duty. None of them is needed for
# tethering / networking (WlanSvc, icssvc, Dhcp, Dnscache, NlaSvc, Wcmsvc, ... 
# are deliberately absent here) and none is stopped by force if it refuses.
$servicesToStop = @(
    'WSearch', 'SysMain', 'Spooler', 'PrintNotify', 'Fax', 'WerSvc', 'DiagTrack', 'MapsBroker',
    'RetailDemo', 'WMPNetworkSvc', 'XblAuthManager', 'XblGameSave', 'XboxGipSvc', 'XboxNetApiSvc',
    'GamingServices', 'GamingServicesNet', 'TrkWks', 'storsvc', 'wuauserv', 'UsoSvc', 'WaaSMedicSvc',
    'DoSvc', 'BITS', 'CDPSvc', 'WpnService', 'PushToInstall', 'InstallService', 'ClipSVC', 'AppXSvc',
    'TokenBroker', 'OneSyncSvc', 'PimIndexMaintenanceSvc', 'UnistoreSvc', 'UserDataSvc', 'contactdata',
    'MessagingService', 'ShellHWDetection', 'stisvc', 'WiaRpc', 'lfsvc', 'WalletService', 'CaptureService',
    'WbioSrvc', 'SemGrSvc', 'SCardSvr', 'ScDeviceEnum'
)

# Never killed: core system processes + the hotspot/tethering stack. This
# script's own process ($PID) and showspot itself are also protected.
$keepProcs = @(
    'system', 'idle', 'registry', 'memory compression', 'smss', 'csrss', 'wininit', 'winlogon',
    'services', 'lsass', 'lsaiso', 'svchost', 'dwm', 'fontdrvhost', 'conhost', 'showspot'
)

# Visual-effect values engaged by ultra mode (path -> name -> [type, new value]).
$visualTargets = [ordered]@{
    'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects' = @{ 'VisualFXSetting' = @('DWord', 2) }
    'HKCU:\Control Panel\Desktop\WindowMetrics'                              = @{ 'MinAnimate' = @('String', '0') }
    'HKCU:\Control Panel\Desktop'                                            = @{ 'DragFullWindows' = @('String', '0') }
    'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'     = @{ 'EnableTransparency' = @('DWord', 0) }
    'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'      = @{ 'TaskbarAnimations' = @('DWord', 0); 'ListviewAlphaSelect' = @('DWord', 0); 'ListviewShadow' = @('DWord', 0) }
}

function Get-ShowspotRegEntry {
    param([string]$Path, [string]$Name)
    try {
        $key = Get-Item -LiteralPath $Path -ErrorAction Stop
        $kind = $key.GetValueKind($Name)
        $value = $key.GetValue($Name, $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
        if ($null -ne $value) {
            return @{ type = $kind.ToString(); value = $value }
        }
    } catch { }
    return $null
}
if ($State -eq 'on') {
    if (-not (Test-ShowspotElevated)) {
        $result.error = 'admin_required'
        $result.message = 'Ultra mode needs administrator rights - use Relaunch as admin in settings.'
    } elseif (Test-Path $ultraFile) {
        $result.ok = $true
        $result.message = 'Ultra mode is already active.'
    } else {
        try {
            # 1. save + apply visual-effect changes (HKCU - no admin needed)
            $savedVisual = [ordered]@{}
            foreach ($path in $visualTargets.Keys) {
                $savedVisual[$path] = [ordered]@{}
                foreach ($name in $visualTargets[$path].Keys) {
                    $savedVisual[$path][$name] = Get-ShowspotRegEntry -Path $path -Name $name
                    $target = $visualTargets[$path][$name]
                    try {
                        if ($target[0] -eq 'DWord') {
                            Set-ItemProperty -Path $path -Name $name -Value ([int]$target[1]) -Type DWord -ErrorAction SilentlyContinue
                        } else {
                            Set-ItemProperty -Path $path -Name $name -Value ([string]$target[1]) -ErrorAction SilentlyContinue
                        }
                    } catch { }
                }
            }

            # 2. make sure the hotspot is broadcasting before the UI goes away
            try {
                $tm = Get-ShowspotTetheringManager
                if ($null -ne $tm -and $tm.TetheringOperationalState.ToString() -ne 'On') {
                    $tm.StartTetheringAsync() | Out-Null
                    for ($i = 0; $i -lt 40; $i++) {
                        Start-Sleep -Milliseconds 500
                        if ($tm.TetheringOperationalState.ToString() -eq 'On') { break }
                    }
                }
            } catch { }

            # 3. close every other app in this session (explorer included)
            $myPid = $PID
            $session = (Get-Process -Id $myPid).SessionId
            $closed = 0
            foreach ($proc in @(Get-Process -ErrorAction SilentlyContinue)) {
                try {
                    if ($proc.Id -eq $myPid) { continue }
                    if ($proc.SessionId -ne $session) { continue }
                    if ($keepProcs -contains $proc.Name.ToLowerInvariant()) { continue }
                    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
                    $closed++
                } catch { }
            }
            $result.closed_apps = $closed

            # 4. stop the heavy / unneeded services (only those actually running)
            $stopped = @()
            foreach ($name in $servicesToStop) {
                try {
                    $svc = Get-Service -Name $name -ErrorAction SilentlyContinue
                    if ($null -eq $svc -or $svc.Status -ne 'Running') { continue }
                    Stop-Service -Name $name -Force -ErrorAction SilentlyContinue
                    Start-Sleep -Milliseconds 150
                    $after = Get-Service -Name $name -ErrorAction SilentlyContinue
                    if ($null -ne $after -and $after.Status -eq 'Stopped') { $stopped += $name }
                } catch { }
            }
            $result.stopped_services = $stopped.Count

            # 5. remember what was changed so "off" can undo it
            if (-not (Test-Path $script:ShowspotDataDir)) {
                New-Item -ItemType Directory -Path $script:ShowspotDataDir -Force | Out-Null
            }
            $record = [ordered]@{
                since    = [int64]([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())
                services = @($stopped)
                visual   = $savedVisual
                explorer = $true
            }
            ($record | ConvertTo-Json -Depth 8) | Set-Content -Path $ultraFile -Encoding UTF8

            $result.ok = $true
            $result.message = 'Ultra mode engaged: closed ' + $closed + ' processes, stopped ' + $stopped.Count + ' services.'
        } catch {
            $result.error = 'exception'
            $result.message = $_.Exception.Message
        }
    }
} else {
    # ---- leave ultra mode ------------------------------------------------
    if (-not (Test-Path $ultraFile)) {
        $result.ok = $true
        $result.message = 'Ultra mode is not active.'
    } else {
        try {
            $st = Get-Content -Path $ultraFile -Raw | ConvertFrom-Json

            # 1. restart the services that were stopped
            $started = 0
            foreach ($name in @($st.services)) {
                if (-not $name) { continue }
                try {
                    Start-Service -Name ([string]$name) -ErrorAction SilentlyContinue
                    $started++
                } catch { }
            }

            # 2. restore the saved visual-effect values
            if ($null -ne $st.visual) {
                foreach ($pathProp in $st.visual.PSObject.Properties) {
                    $path = $pathProp.Name
                    foreach ($valProp in $pathProp.Value.PSObject.Properties) {
                        $name = $valProp.Name
                        $entry = $valProp.Value
                        try {
                            if ($null -eq $entry -or $null -eq $entry.value) {
                                Remove-ItemProperty -Path $path -Name $name -ErrorAction SilentlyContinue
                            } elseif ($entry.type -eq 'DWord') {
                                Set-ItemProperty -Path $path -Name $name -Value ([int]$entry.value) -Type DWord -ErrorAction SilentlyContinue
                            } else {
                                Set-ItemProperty -Path $path -Name $name -Value ([string]$entry.value) -ErrorAction SilentlyContinue
                            }
                        } catch { }
                    }
                }
            }

            # 3. bring explorer back
            if ($st.explorer -and -not (Get-Process -Name explorer -ErrorAction SilentlyContinue)) {
                try { Start-Process -FilePath 'explorer.exe' } catch { }
            }

            Remove-Item -Path $ultraFile -Force -ErrorAction SilentlyContinue
            $result.ok = $true
            $result.message = 'Ultra mode off: restarted ' + $started + ' services, restored visuals and explorer.'
        } catch {
            $result.error = 'exception'
            $result.message = $_.Exception.Message
        }
    }
}

Write-ShowspotJson $result
