# WinTune

**WinTune** is a native Windows 10/11 system optimization, hardware control, and safety-first tweaking utility built with **WinUI 3 (.NET 8 / Windows App SDK)** and a **Rust (`wintune_core.dll`)** Win32/WMI/Registry/OEM-ACPI backend.

Built-in interface languages: **Tiếng Việt** · **English** · **简体中文**

## Core Modules (v1.1.0)

1. **Dashboard & Live Telemetry** — Real-time 1s monitoring (RAM breakdown, CPU usage & clock, Disk I/O, Battery/Power Plan), **System Specifications** card, **First-Run Restore Point** prompt, and read-only Quick Health Scan (0–100).
2. **RAM & Memory Optimizer** — Safe Working Set trimming (`K32EmptyWorkingSet`) and optional Standby List purge (`NtSetSystemInformation`), protected system process whitelist, and threshold-based Auto-Clean.
3. **Startup, Services & Scheduled Tasks** — Manage HKCU/HKLM Run entries, Startup folders, curated Windows Services, and **14 curated telemetry/background Scheduled Tasks** with risk labels (`Safe`, `Moderate`, `Advanced`), core protection whitelist, and rollback support.
4. **Deep Junk & Cache Cleaner** — Mandatory Dry-Run preview before deletion (Temp, Windows Update Cache, DirectX Shader Cache, Browser Caches with running-browser detection, Recycle Bin, Crash Dumps), safely skipping locked files.
5. **Power & Smoothness Tweaks (21 Tweaks)** — `powercfg` Power Plan switcher, 3 one-click presets (Office, Gaming, Windows Default), **21 Registry tweaks** grouped into 4 categories (`Performance`, `Privacy`, `Win11 & UX`, `Power & GPU`), and Per-App GPU Preference (`UserGpuPreferences`).
6. **Bloatware Remover (AppX / Store Apps)** — Selectively uninstall pre-installed UWP/Store bloatware with a recommended filter, confirmation modal, and a hard-coded whitelist protecting Store, Terminal, Defender, WebView2, and core Windows packages.
7. **Laptop & OEM Hardware Control** —
   - **Universal Display Refresh Rate switcher** (Win32 `EnumDisplaySettingsW` / `ChangeDisplaySettingsExW`).
   - **Lenovo Legion / LOQ native control** (`\\.\EnergyDrv` + `ROOT\WMI\LENOVO_GAMEZONE_DATA`): Battery charge mode (Normal / Conservation / Rapid Charge), Thermal mode (Quiet / Balanced / Performance), and Panel Overdrive.
   - **ASUS ROG / TUF native control** (`\\.\ATKACPI`): Battery charge limit (40–100%), Performance mode (Silent / Balanced / Turbo), GPU Eco Mode, and Panel Overdrive.
   - **OEM Alternative Hub**: One-click `winget` install for whitelisted open-source companion apps (`LenovoLegionToolkit`, `G-Helper`, `FanControl`, `Monitorian`, `Twinkle Tray`).
   - Zero `WinRing0` or raw EC writes — uses official OEM Windows drivers only.
8. **Safety Center & Atomic Rollback** — Windows System Restore Point creation, before/after JSON snapshots & `.reg` backups in `%LOCALAPPDATA%\WinTuneStudio\backups\`, and one-click per-action or full-session rollback.

## Architecture

```
WinTune.exe (WinUI 3 / .NET 8, Mica & Fluent 2)
   │  P/Invoke UTF-8 C ABI (wintune_init / wintune_invoke / wintune_free_string)
   ▼
wintune_core.dll (Rust)
   ├── src/core/             # UAC, paths, logging, health score, cancellation
   ├── src/adapters/windows/ # Win32 memory, telemetry, startup, services, tasks,
   │                         # cleaner, 21 tweaks, bloatware, powercfg, hardware/OEM
   ├── src/safety/           # System Restore Point, registry snapshots, atomic rollback ledger
   └── src/ffi.rs            # Panic-safe C ABI dispatcher
```

## Build from Source

### Prerequisites
- Rust toolchain (`x86_64-pc-windows-gnu` or MSVC)
- .NET 8 SDK (`net8.0-windows10.0.19041.0`)

### 1. Build & Test Rust Core (`wintune_core.dll`)
```powershell
cd src-tauri
cargo test --no-fail-fast
cargo build --release --lib
```

### 2. Publish WinUI 3 Desktop App
```powershell
dotnet publish winui3/WinTuneStudio.WinUI/WinTuneStudio.WinUI.csproj -c Release -r win-x64 -p:Platform=x64 -o WinTune-v1.1
Copy-Item src-tauri/target/release/wintune_core.dll WinTune-v1.1/wintune_core.dll -Force
```

## License

MIT License — see [LICENSE](LICENSE).
