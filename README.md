<div align="center">

<img src="src/assets/island-logo.png" width="96" height="96" alt="Nimovay Logo" />

# Nimovay

**Dynamic Island, Liquid Glass Desktop Widgets, Smart Lunar/Google Calendar, Music Player & Windows Shell Suite**

[![Version](https://img.shields.io/badge/version-1.0.3-0a84ff?style=for-the-badge)](https://github.com/ThanhDuy-Dev2006/Nimovay-Island/releases/tag/v1.0.3)
[![Website](https://img.shields.io/badge/Website-Showcase-10b981?style=for-the-badge)](https://thanhduy-dev2006.github.io/Nimovay-Island/)
[![Platform](https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078d4?style=for-the-badge&logo=windows)](https://github.com/ThanhDuy-Dev2006/Nimovay-Island)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-ffc131?style=for-the-badge&logo=tauri&logoColor=111)](https://v2.tauri.app/)
[![License](https://img.shields.io/badge/License-GPL--3.0--only-6366f1?style=for-the-badge)](LICENSE)

<p>
  <strong>English</strong> &nbsp;·&nbsp; <a href="README.vi.md">Tiếng Việt</a> &nbsp;·&nbsp; <a href="https://thanhduy-dev2006.github.io/Nimovay-Island/"><strong>Product Showcase Website</strong></a>
</p>

<br />

<img src="docs/screenshots/hero-desktop.png" width="100%" alt="Nimovay Desktop — Dynamic Island, Liquid Glass Widgets & Floating Dock" />

</div>

---

## Download

| Package | Direct Download | Notes |
| :--- | :--- | :--- |
| **Windows x64 Installer** | [**Nimovay_1.0.3_x64-setup.exe**](https://github.com/ThanhDuy-Dev2006/Nimovay-Island/releases/latest/download/Nimovay_1.0.3_x64-setup.exe) | Recommended NSIS installer with Start Menu shortcut & native Taskbar Glass DLL |
| **Windows x64 Portable** | [**Nimovay.exe**](https://github.com/ThanhDuy-Dev2006/Nimovay-Island/releases/latest/download/Nimovay.exe) | Standalone portable app ([Release notes & SHA-256](https://github.com/ThanhDuy-Dev2006/Nimovay-Island/releases/tag/v1.0.3)) |

> [!NOTE]
> Unsigned open-source build — if Windows SmartScreen prompts, click **More info → Run anyway**.

---

## Interface Showcase

<table>
  <tr>
    <td width="50%" align="center">
      <strong>Dynamic Island &amp; Companion Pets</strong><br />
      <img src="docs/screenshots/dynamic-island.png" width="100%" alt="Dynamic Island collapsed and expanded views" />
    </td>
    <td width="50%" align="center">
      <strong>Liquid Glass Control Center &amp; Floating Dock</strong><br />
      <img src="docs/screenshots/control-center-dock.png" width="100%" alt="Liquid Glass Control Center and Floating Dock" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>Nimovay Music Studio</strong><br />
      <img src="docs/screenshots/music-studio.png" width="100%" alt="Nimovay Music Studio player and discovery UI" />
    </td>
    <td width="50%" align="center">
      <strong>Redesigned Settings &amp; Theme Manager</strong><br />
      <img src="docs/screenshots/settings-dashboard.png" width="100%" alt="Nimovay Settings and theme customization" />
    </td>
  </tr>
</table>

<details>
<summary><strong>Built-in Desktop Theme Presets (Rừng Xanh · Saiya · Robot · Pastel Bloom)</strong></summary>
<br />
<table>
  <tr>
    <td width="25%" align="center"><img src="src/themes/rung_xanh/preview.jpg" width="100%" alt="Rừng Xanh Theme" /><br /><sub>Rừng Xanh</sub></td>
    <td width="25%" align="center"><img src="src/themes/goku/preview.jpg" width="100%" alt="Saiya Theme" /><br /><sub>Saiya</sub></td>
    <td width="25%" align="center"><img src="src/themes/robot/preview.jpg" width="100%" alt="Robot Theme" /><br /><sub>Robot</sub></td>
    <td width="25%" align="center"><img src="src/themes/pastel_bloom/preview.jpg" width="100%" alt="Pastel Bloom Theme" /><br /><sub>Pastel Bloom</sub></td>
  </tr>
</table>
</details>

---

## Core Features (`v1.0.3`)

- **New in `v1.0.3` (Reliability, Zero-Secret Desktop Build & Cloud Failover):**
  - **Preserved Windows Autostart Across Upgrades:** Installer now preserves `HKCU\...\Run\Nimovay` and `StartupApproved` during `/UPDATE` installs (`$UpdateMode <> 1`), while boot reconciliation repairs stale executable paths automatically.
  - **Reliable Taskbar Hide & Taskbar Glass Toggles:** Instant recovery when exiting fullscreen, auto-recovery if Windows clears `ABS_AUTOHIDE`, direct race-safe IPC apply from Settings, immediate settings persistence, and a quick button to exit performance degraded mode.
  - **Zero-Secret Binary & Dual Cloudflare Workers Failover:** Desktop builds never embed API/OAuth secrets (`build.rs` always outputs an empty vault). Google Tasks/Calendar OAuth and AI Copilot automatically fail over between primary and backup Cloudflare Workers with multi-model Gemini failover and real-time web search.
- **Desktop Tools, Productivity, Hi-Fi UI & Anti-Lag Engine:**
  - **Quick Look (`Space`), Offline File Converter, 2-Way OLE Drag & Built-in Screenshot:** Press `Space` in File Explorer/Desktop for instant zero-focus GDI/DWM previews (images, UTF-8/UTF-16 text, Explorer thumbnails), convert Image/Audio/Video/PDF offline inside the File Shelf, drag-and-drop 2-way via native `DoDragDrop`, and capture regions/windows/screens into Clipboard & Shelf.
  - **Keep Awake & Always-Active Lightweight Widgets:** Prevent screen/system sleep via `SetThreadExecutionState` with mode selector, timer (`30/60/120 min`), and automatic low-battery pause (`<= 20%`); Time, Calendar & linked Checklist/Notes (`memo_checklist`, `notes_glass` ↔ Google Tasks) stay active even during fullscreen apps.
  - **Hi-Fi Settings & Music Studio + Seamless Video Loop & Async Anti-Lag:** Redesigned feature-map Settings, dedicated Wallpaper card (static image or D3D11 video without wiping active widgets), warm-charcoal Hi-Fi Music UI with expanded album art & inline playlist/queue actions, 160ms GPU video loop crossfade, and non-blocking async IPC + adaptive WebView2 memory tuning (`--renderer-process-limit=3`).

- **Dynamic Island (`11` Switchable Views + Smart Sleep):** Music & Synced Lyrics, Today & Schedule, GPS Weather (`13` sky effects), Dual Mini-Widgets, Pomodoro Focus, Hydration Reminder, File Shelf & Clipboard (Text / Color `#RRGGBB` / Images / QR), Todo & Google Tasks, Prayer Times, and Assistant.
  - Sculpted SVG S-curve notch or `999px` floating pill (`55%–150%` scale), `Capsule Idle`, 5-tier context-aware Companion Pets (`click`/`dblclick` reactions & multi-monitor sync), **Smart Sleep** (`0` background timers/polling when a page is disabled), compact width collapse, Camera/Mic indicators, and multi-monitor support (`notch_2..4`).
- **Liquid Glass Suite (`16` Widgets + Control Center + Floating Dock):**
  - `16` **Liquid Glass** widgets (`glass_strip` 4-in-1, `weather_hero`, offline astronomical `prayer_times`, `notes_glass`, `vinyl_media`, `water_ring`, `calendar_agenda`, etc.) + `3` preset boards, `0%–100%` opacity (crystal-clear `0%`), and `12` color presets.
  - **Control Center:** `24` hardware controls (Wi-Fi, Bluetooth audio, Hotspot, Display Project, WMI/DDC/Gamma Brightness, Per-App WASAPI Mixer, `Quiet Mode`), layout customizer v2, and optional **Windows 11 DWM Acrylic** (`quickPanelNativeAcrylic`).
  - **Floating Dock:** Left launcher & synced Windows pinned/running apps + Downloads Stack + Recycle Bin + compact right telemetry cluster (Wi-Fi, Volume, Quick Search, Battery, Clock/Date, optional CPU/RAM) with `deckMonitorScope`.
- **Smart Lunar/Solar Calendar & Full 2-Way Google Calendar + Tasks Sync:** Offline Vietnamese Lunar UTC+7 (`smart_calendar` with leap months & solar terms), automatic 2-way Google Calendar v3 sync (startup, wake, 90s & on-edit, `If-Match`/`412` conflict handling, deduplication & anti-OOM pruning), plus inline Google Tasks editing & completion on Desktop Widgets and the Island.
- **Nimovay Music Studio Workbench:** Tabbed Music settings, 10-band EQ curve, Artist profiles, persistent per-track `Continue Listening` resume across restarts, click-to-seek Now Playing lyrics, SoundCloud discovery shelves, 128 MB disk cache, and `"auto"` media source switching.
- **Desktop Widgets (`49+` Types, `13` Desktop Presets) & Multi-Monitor Video Wallpapers:** `33` classic/frameless + `16` Liquid Glass widgets, `4` full themes + `9` dual-monitor synced widget-only collections, bulk multi-select S/M/L/color/opacity editor with rollback, `HWND_BOTTOM` lock, shared D3D11/MF **video** or static (`IDesktopWallpaper`) wallpapers with instant full-screen/maximized auto-pause.
- **Taskbar Glass (`TapHost.v3`), Multi-Monitor Safe Hide & Signed Updater:** `4` Taskbar styles (`Default`, `Tinted`, `Blur`, `Dark Glass`) with display-wake retry, `3` Taskbar Hide modes including `CompleteNoAutohide` (prevents Explorer AppBar conflict dialogs on secondary monitor disconnect), signed in-app updater (Ed25519 + SHA-256), Quick Search (`Ctrl+1..5`), Rail, App Grid, Window Overview, Scene, 4 Hot Corners, LAN QR transfer, CSP no-eval, DPAPI & PKCE `S256`.

---

## Measured Resource Usage (RAM / CPU / GPU)

Measured across the entire process tree on **Intel Core i5-12450HX · 20 GB RAM · Intel UHD + RTX 3050 6GB · Windows 11 (Build 26300)**:

| Mode / Workload | CPU (System) | RAM (Private Bytes / Working Set) | GPU VRAM (Dedicated / Shared) | GPU Engine |
| :--- | :--- | :--- | :--- | :--- |
| **Idle (Nimovay + Widgets, static wallpaper)** | `~0.3% – 0.5%` | `~196 – 225 MB` | `~20 MB` / `—` | `VideoDecode 0%` |
| **Music Playback (Native audio engine)** | `~0.6%` (`0.2%` paused) | `~200 – 240 MB` | `~20 MB` / `—` | `VideoDecode 0%` |
| **1080p Video Decoder (1 screen, 30 FPS)** | `~0.43%` | `~132 MB` | `~56 MB` / `—` | `VideoDecode ~8.9%` |
| **Dual-1080p Video Shared Decoder** | `~0.47%` (*`-52%` vs unshared*) | `~152 MB` (`212 MB` peak) | Shared D3D11 texture | Hardware decode |
| **Live Dual-Screen (`1920×1080` + `1536×864`)**<br/>*Dynamic Island + Widgets + Live Video (`9` procs)* | **`~1.25%` avg** | **`~512 MB` PB / `~484 MB` WS**<br/>*(`Nimovay.exe` `~186–216 MB`, WebView2 `~300 MB`)* | **`~188 MB` / `~54 MB`** | `3D ~1.0–3.6%` · `Copy ~1.9–4.7%`<br/>`VideoDecode ~7.0–10.8%` |
| **Fullscreen / Game Auto-Pause** | `~0.08%` | Video & WASAPI suspended | Paused / minimal | `VideoDecode 0%` |

**Built-in Efficiency Highlights:**
- **Smart Notch Page Sleep:** Disabled notch views allocate zero timers, zero background polls, and zero DOM updates until re-enabled.
- **Shared Hardware Video Pipeline:** Dual-monitor video wallpapers share a single Media Foundation + D3D11 decoder (`-52%` CPU overhead) with immediate pause (`~0.08%` CPU) when any fullscreen/maximized app is active.
- **Demand-Routed Audio Visualizer:** High-frequency FFT spectrum frames (`island-audio-vis`) are routed only to visible windows that opt in — never broadcast to Dock, Rail, Control Center, or hidden overlays.
- **Low-Memory WebView2 Tuning:** `--renderer-process-limit=3`, `ICoreWebView2_19` low memory target for hidden idle overlays, auto-unload of hidden overlays after 45s, and bounded on-disk clipboard/music caches.

---

## Shortcuts & Build

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + Space` / `Ctrl + Alt + C` | Toggle **Quick Search** (`Ctrl+1..5`) / **Control Center** |
| `Ctrl + Shift + Space` / `Ctrl + ↑` | Toggle **App Grid** / **Window Overview (Virtual Desktops)** |
| `Alt + C` / `Alt + S` / `Ctrl + Alt + N` | Screen Color Picker / Capture Active Window / Quick Todo |

Build from source (**Windows 10/11 x64**, Node.js 18+, Rust Edition 2024, VS C++ Build Tools + Windows SDK `10.0.26100.0`):

```powershell
git clone https://github.com/ThanhDuy-Dev2006/Nimovay-Island.git && cd Nimovay-Island
npm install
$env:NIMOVAY_SKIP_LOCAL_ENV = "1"
npm run tauri build
```

> Public builds ship with zero embedded secrets. For Google Tasks & Google Calendar 2-way sync, import your own Desktop OAuth `client_secret.json` in **Settings**. YouTube Music streaming and word-synced karaoke run directly without login (optional account sign-in uses an isolated WebView2 window or Cookie import, stored DPAPI-encrypted on-device); SoundCloud login uses MotlySCL browser OAuth (`motlysuana.org`).

---

## Credits & References

- **Music Engine Reference:** **[MotlySCL](https://github.com/motly-suana/MotlySCL)** by **Motlysuana** — https://github.com/motly-suana/MotlySCL (`GPL-3.0`, [THIRD_PARTY_NOTICES_MOTLY.md](THIRD_PARTY_NOTICES_MOTLY.md) & [src/music-licenses.txt](src/music-licenses.txt)).
- **YouTube Music & Synced Karaoke Reference:** **[ytm-rs](https://github.com/grapedjuice/ytm-rs)** by **grapedjuice** — https://github.com/grapedjuice/ytm-rs (`GPL-3.0-only`, [src/music-licenses.txt](src/music-licenses.txt)).
- **Quick Look / Tools Reference:** **[PixelPerch](https://github.com/Rover1218/PixelPerch)** by **Rover1218** (`MIT`, [THIRD_PARTY_NOTICES_PIXELPERCH.md](THIRD_PARTY_NOTICES_PIXELPERCH.md)).
- **Taskbar Glass Notices:** [THIRD_PARTY_NOTICES_TASKBAR.md](THIRD_PARTY_NOTICES_TASKBAR.md) · **License:** [`GPL-3.0-only`](LICENSE).
- **Maintainer:** [ThanhDuy-Dev2006](https://github.com/ThanhDuy-Dev2006) · [Issues](https://github.com/ThanhDuy-Dev2006/Nimovay-Island/issues)
