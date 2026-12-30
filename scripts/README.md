# Showspot scripts

Every placeholder on the Showspot dashboard is filled by a PowerShell script in
this folder. The Showspot app runs `collect.ps1` on a loop (and the `set-*.ps1`
scripts when you press **APPLY** in the settings panel). You can also run any of
them by hand — each prints a single JSON object.

| Script | Fills in | Notes |
| --- | --- | --- |
| `collect.ps1` | everything (one snapshot) | calls the four collectors below |
| `status.ps1` | broadcast state + error screen | error codes: 0 ok, 1 disabled by owner, 2 failed to initialise network, 3 parent wifi unavailable |
| `hotspot.ps1` | `MY SSID IS:` + QR payload + connected device list | SSID/passphrase from the WinRT tethering API; peer names resolved via WinRT host names → reverse DNS → NetBIOS (`nbtstat`) → remembered names from the analytics store |
| `stats.ps1` | `DATA STATISTICS` pie chart + legend + `All-time:` line | per-device bytes (session ledger `usage.json`) and the persistent analytics store `analytics.json` (sessions, lifetime per-device totals, names, per-day bytes) |
| `info.ps1` | `MORE INFO` panel | adapter, MAC, driver, link speed, uptime, **battery % / charging state** (WinRT battery report, `Win32_Battery` fallback), computer model, Windows version, password, max peers — all auto-detected |
| `set-ssid.ps1 -Ssid <name>` | settings: hotspot name | WinRT `ConfigureAccessPointAsync` + registry `SSID` |
| `set-password.ps1 -Password <pass>` | settings: hotspot password | WinRT `ConfigureAccessPointAsync` + registry `Passphrase` |
| `set-max-peers.ps1 -Max <1-12>` | settings: max connected devices | registry `WifiMaxPeers` (DWORD); 9-12 is "bump it up" mode — **needs an elevated process** |
| `set-enabled.ps1 -State on\|off` | settings: hotspot on/off switch | WinRT `StartTetheringAsync` / `StopTetheringAsync` |
| `set-ultra.ps1 -State on\|off` | settings: **ultra mode** | closes every other app, stops heavy services, disables visual effects, keeps the hotspot up; records changes in `ultra.json` so `off` can restore them — `on` needs an elevated process |
| `ShowspotCommon.ps1` | shared helpers | dot-sourced by the others |

## Where Windows keeps the hotspot settings

Everything lives under:

```
HKLM\SYSTEM\CurrentControlSet\Services\icssvc\Settings
```

| Value | Type | Meaning |
| --- | --- | --- |
| `WifiMaxPeers` | REG_DWORD | maximum connected Wi-Fi devices (1–8, or 9–12 in "bump it up" mode) |
| `SSID` | REG_SZ | hotspot name (mirrored after a WinRT change) |
| `Passphrase` | REG_SZ | hotspot password (mirrored after a WinRT change) |
| `PrivateConnectionSettings` | REG_BINARY | ICS blob that actually stores the SSID + passphrase Windows uses |
| `PreferredPublicInterface` | REG_BINARY | GUID of the adapter being shared (the Wi-Fi NIC) |
| `PeerlessTimeoutEnabled` | REG_DWORD | "turn off hotspot if no devices connected" |

The SSID and password are really owned by the tethering service, so the scripts
change them through the supported WinRT API (`NetworkOperatorTetheringManager`)
— which works without administrator rights — and then mirror the values into the
registry when the process is elevated. The device limit has no WinRT setter at
all, so `set-max-peers.ps1` writes `WifiMaxPeers` straight to the registry and
restarts the hotspot service.

## Why the data statistics are an estimate

Windows does not expose per-client byte counters for Mobile Hotspot peers.
`stats.ps1` therefore keeps a small ledger in
`%LOCALAPPDATA%\Showspot\usage.json`: on every poll it measures the total bytes
that crossed the hotspot interface (`192.168.137.1`) and splits the delta between
the connected peers, weighted by how many TCP connections each peer has open.
The numbers are close to reality for typical browsing, but they are not a
billing meter — `stats.estimated` is always `true`.

## Error codes

| Code | Screen text | When |
| --- | --- | --- |
| 0 | — | hotspot is broadcasting, dashboard shown |
| 1 | `WIFI IS DISABLED, ASK THE OWNER TO ENABLE IT!` | hotspot off, parent network fine |
| 2 | `FAILED TO INITIALIZE NETWORK (2)` | tethering manager could not be created |
| 3 | `PARENT WIFI NETWORK IS UNAVAILABLE (3)` | no parent Wi-Fi connection to repeat |
