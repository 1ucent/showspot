# Showspot

**A minimalistic fullscreen idle screen for Windows Mobile Hotspot.**

When your laptop is broadcasting its Wi-Fi hotspot, Showspot takes over the screen and shows everything a
guest needs at a glance: the network name, a stylised transparent QR code, who is connected, how much data
they used, and auto-detected machine info. When the hotspot is off, it shows the "WIFI OFF" screen with a
reason code instead.

> Site: **https://showspot.novaris.icu** · Code: **https://github.com/1ucent/showspot**

![Showspot dashboard](docs/assets/screenshot.png)

## What's on the screen

| Panel | Filled in by | Contents |
| --- | --- | --- |
| `MY SSID IS: …` | `scripts/hotspot.ps1` | hotspot SSID, the parent network being repeated, a rounded-dot **transparent QR code** (`WIFI:T:WPA;S:…;P:…;;`) tinted with the theme |
| `CONNECTED DEVICES:` | `scripts/hotspot.ps1` | device count + each peer's **actual name** (WinRT host name → reverse DNS → NetBIOS via `nbtstat` → name remembered in the analytics store) and MAC address |
| `DATA STATISTICS` | `scripts/stats.ps1` | pie chart + legend of estimated per-device traffic, plus **All-time** totals from the analytics store |
| `MORE INFO` | `scripts/info.ps1` | Wi-Fi adapter, link speed, driver, uptime, **battery % (and charging state)**, computer model, Windows version, hotspot password, max peer connections — **all auto-detected** |
| Error screen | `scripts/status.ps1` | big status + error code when not broadcasting |

On launch Showspot opens a **centred window**, plays a short **first-start animation** (the SHOWSPOT
wordmark rises in, then fades away — click or press any key to skip it; `SHOWSPOT_INTRO_MS=<ms>` overrides
its length, 0 disables it) and then switches to **fullscreen**. After 4 s without input the mouse cursor
hides itself. The exe, setup, shortcuts and window all carry the **branded QR-tile icon**
(`assets/icon/showspot.ico`).

## Error codes

| Code | Title | Subtitle |
| --- | --- | --- |
| 1 | `WIFI OFF` | `WIFI IS DISABLED, ASK THE OWNER TO ENABLE IT!` |
| 2 | `NETWORK ERROR` | `FAILED TO INITIALIZE NETWORK (2)` |
| 3 | `WIFI OFF` | `PARENT WIFI NETWORK IS UNAVAILABLE (3)` |

## Settings

Click **Click here for settings** (on the dashboard or on an error screen) to open the overlay:

- **Theme** — 7 gradients (`Sunset`, `Lagoon`, `Sakura`, `Citrus`, `Midnight`, `Meadow`, `Graphite`). Text turns
  white or near-black automatically, whichever is more visible on the gradient; the QR fill and pie colours
  follow the theme. The choice is saved to `%APPDATA%\Showspot\config.json`.
- **Hotspot name (SSID)** / **Password** — applied live through WinRT
  (`NetworkOperatorTetheringManager.ConfigureAccessPointAsync`) and mirrored into the registry values
  `SSID` / `Passphrase`.
- **Max connected devices (1–8)** — Windows has no API for this one, so it is written straight to
  `HKLM\SYSTEM\CurrentControlSet\Services\icssvc\Settings\WifiMaxPeers` (DWORD) and the hotspot service is
  restarted. **Needs administrator rights** — the settings panel offers *Relaunch as admin*.
- **BUMP IT UP** — one click pushes that same `WifiMaxPeers` value past Windows' usual 8 up to **12** (the
  stepper then spans 1–12; click again to drop back to 8). Same admin requirement.
- **Turn hotspot on/off** — WinRT `StartTetheringAsync` / `StopTetheringAsync`.

### Ultra mode (hotspot only)

Settings → **ULTRA MODE** — two-step: click, then **CONFIRM: CLOSE EVERYTHING** (disarms itself after 8 s without
confirmation). Also available as `showspot.exe --ultra`. Engaging needs administrator rights.

It strips the machine down to hotspot duty:

- closes **every other app** in the session (explorer included)
- stops heavy / unneeded services — Windows Search, SysMain, Spooler, Windows Update, Delivery Optimization,
  telemetry, Xbox, UWP background services, smart card, camera/phone linkage… (nothing networking or
  tethering related is touched: WlanSvc, icssvc, Dhcp, Dnscache, NlaSvc, Wcmsvc stay up)
- switches Windows visual effects off (animations, transparency, full-window drag, shadows)
- makes sure the hotspot is broadcasting, then keeps Showspot fullscreen on top
- records everything it changed in `%LOCALAPPDATA%\Showspot\ultra.json`

While ultra mode is on, `Esc` does not quit the app — it opens Settings, where **LEAVE ULTRA MODE** restarts the
stopped services, restores the previous visual-effect values and relaunches explorer.

### Registry values used

```
HKLM\SYSTEM\CurrentControlSet\Services\icssvc\Settings
  WifiMaxPeers                REG_DWORD   max connected devices (1-8, bump it up = 12)
  SSID                        REG_SZ      hotspot name (mirror of WinRT config)
  Passphrase                  REG_SZ      hotspot password (mirror of WinRT config)
  PrivateConnectionSettings   REG_BINARY  ICS blob that actually holds SSID + passphrase
  PreferredPublicInterface    REG_BINARY  GUID of the shared (Wi-Fi) adapter
```

More detail in [`scripts/README.md`](scripts/README.md).

### Analytics storage

`scripts/stats.ps1` keeps a persistent analytics file at
**`%LOCALAPPDATA%\Showspot\analytics.json`** (written atomically, last 100 sessions kept):

```json
{
  "version": 1,
  "first_seen": 1798639795,
  "bytes_total": 17499,
  "sessions": [
    { "start": 1798639795, "end": null, "ssid": "Lovelier Link", "peak_clients": 2, "bytes": 17499, "devices": ["AA-BB-…"] }
  ],
  "devices": {
    "AA-BB-CC-DD-EE-FF": { "name": "Pixel-7", "first_seen": 1798639800, "last_seen": 1798640000, "bytes_total": 1234, "sessions": 1 }
  },
  "days": { "2026-12-30": 17499 }
}
```

- `sessions` — every broadcast: start/end timestamps, SSID, peak connected devices, bytes, MACs seen
- `devices` — lifetime totals + the **remembered device names** used by the dashboard
- `days` — bytes per calendar day (UTC-local date)
- `bytes_total` — lifetime figure shown as `All-time: …` under the pie chart (session-level per-device
  numbers stay in `usage.json`, as before)

## Scripts

Every placeholder is filled by a PowerShell script in [`scripts/`](scripts/README.md). The app runs
`scripts/collect.ps1` on a loop in a background thread and parses the JSON snapshot it prints. You can run any
script by hand to see exactly what the app sees:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\collect.ps1
```

## Fonts

The concept art uses **Abolition** (Fort Foundry) for headings and **Carlmax** for the small text. Those are
Adobe Fonts licences, so they are *not* bundled. Showspot ships open-licensed lookalikes instead:

- headings: **Anton** (`assets/fonts/Anton-Regular.ttf`)
- body: **Barlow Condensed** (`assets/fonts/BarlowCondensed-*.ttf`)

Both are under the SIL Open Font License 1.1 (licence texts included). To use the real fonts, drop
`abolition.otf/ttf` and `carlmax.ttf` into `assets/fonts` next to the exe (or into the repo's `assets/fonts`
when running from source) — Showspot prefers them automatically, no rebuild needed.

## Install

Download **`ShowspotSetup-<version>.exe`** from [GitHub Releases](https://github.com/1ucent/showspot/releases/latest)
and run it. The setup is a small GUI (same theme as the app) that:

- installs per-user to `%LOCALAPPDATA%\Programs\Showspot` — **no administrator rights needed**
- writes the app, `scripts\` and `assets\fonts\` plus `uninstall.ps1` into the install folder
- creates Start Menu shortcuts (`Showspot`, `Uninstall Showspot`) and optionally a desktop shortcut
- registers an uninstall entry in *Settings → Apps* (and `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Showspot`)
- optional **Start Showspot when I sign in** (`HKCU\...\Run\Showspot`)
- optional **Launch Showspot after install**

It also runs headless:

```powershell
ShowspotSetup-0.2.0.exe --silent --dir "D:\Apps\Showspot" --desktop --log install.log
```

`--startup` and `--launch` are accepted too; exit code 0 = success, the `--log` file lists each step.

Prefer a zip? The release also ships `showspot-<version>-windows-x64.zip` — unzip it anywhere and run
`showspot.exe` (keep `scripts\` and `assets\` next to the exe).

## Running

```powershell
showspot.exe             # centred intro window -> fullscreen dashboard (Esc to quit)
showspot.exe --windowed  # normal window (centred), handy while developing
```

The app is a Rust + `eframe`/`egui` program. Release layout:

```
showspot.exe
assets/fonts/...
scripts/*.ps1
```

## Building from source

Requirements: Rust (stable) and PowerShell 5.1 (built into Windows).

```powershell
cargo build --release
# binary: target\release\showspot.exe
```

Notes on toolchains:

- **MSVC toolchain** (`x86_64-pc-windows-msvc`) works out of the box if you have Visual Studio Build Tools.
- **GNU toolchain** (`x86_64-pc-windows-gnu`) needs `as.exe` (GNU binutils) available to `dlltool`, because
  current rustc generates the Windows system import libraries at build time. Installing MSYS2's
  `mingw-w64-x86_64-binutils` + `libiconv` + `gettext-runtime` + `zlib` + `zstd` (or a full MinGW-w64 on
  `PATH`) is enough.

## Roadmap

- **v1.2** — tray menu support: run in the background with a notification-area icon (show dashboard, open settings,
  toggle hotspot, quit) instead of only the fullscreen window.
  *Not started yet — current release is v0.2.0 (adds the installer).*

## Licence

MIT (see [`LICENSE`](LICENSE)). Bundled fonts: SIL OFL 1.1. Not affiliated with Adobe or Fort Foundry.
