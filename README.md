# WinTune

**WinTune** is a native Windows 10/11 system optimization and safety-first tweaking utility built with **WinUI 3 (.NET 8 / Windows App SDK)** and a **Rust (`wintune_core.dll`)** Win32/WMI/Registry backend.

Built-in interface languages: **Tiếng Việt** · **English** · **简体中文**

## Core Modules

1. **Dashboard & Live Telemetry** — Real-time 1s monitoring (RAM breakdown, CPU usage & clock, Disk I/O, Battery/Power Plan) + read-only Quick Health Scan (0–100).
2. **RAM & Memory Optimizer** — Safe Working Set trimming (`K32EmptyWorkingSet`) and optional Standby List purge (`NtSetSystemInformation`), protected system process whitelist, and threshold-based Auto-Clean.
3. **Startup & Windows Services** — Manage HKCU/HKLM Run entries, Startup folders, Scheduled Tasks, and curated Windows Services with risk labels (`Safe`, `Moderate`, `Advanced`) and a hard-coded protection whitelist.
4. **Deep Junk & Cache Cleaner** — Mandatory Dry-Run preview before deletion (Temp, Windows Update Cache, DirectX Shader Cache, Browser Caches with running-browser detection, Recycle Bin, Crash Dumps), safely skipping locked files.
5. **Power & Smoothness Tweaks** — `powercfg` Power Plan switcher, 3 one-click presets (Office, Gaming, Windows Default), safe Registry tweaks (incl. NVIDIA Control Panel Telemetry), and Per-App GPU Preference (`UserGpuPreferences`).
6. **Safety Center & Atomic Rollback** — Windows System Restore Point creation, before/after JSON snapshots & `.reg` backups in `%LOCALAPPDATA%\WinTuneStudio\backups\`, and one-click per-action or full-session rollback.

## Architecture

```
WinTune.exe (WinUI 3 / .NET 8, Mica & Fluent 2)
   │  P/Invoke UTF-8 C ABI (wintune_init / wintune_invoke / wintune_free_string)
   ▼
wintune_core.dll (Rust)
   ├── src/core/             # UAC, paths, logging, health score, cancellation
   ├── src/adapters/windows/ # Win32 memory, telemetry, startup, services, cleaner, tweaks, powercfg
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
dotnet publish winui3/WinTuneStudio.WinUI/WinTuneStudio.WinUI.csproj -c Release -r win-x64 -p:Platform=x64 -o WinTune-v1.0
Copy-Item src-tauri/target/release/wintune_core.dll WinTune-v1.0/wintune_core.dll -Force
```

## License

MIT License — see [LICENSE](LICENSE).
