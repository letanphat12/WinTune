# WinTune

**Native Windows 10/11 system optimizer, bloatware cleaner, and OEM laptop hardware controller** — built with **WinUI 3 (.NET 8 / Windows App SDK)** and a **Rust (`wintune_core.dll`)** Win32/WMI/IOCTL backend.

- **Zero-Brick Safety Policy:** Mandatory Dry-Run junk preview, automatic Registry `.reg` snapshots, Windows System Restore Point prompts, core whitelists, and one-click atomic rollback.
- **No `WinRing0` / No Raw EC Writes:** Uses official vendor drivers (`\\.\EnergyDrv`, `\\.\ATKACPI`) and WMI/UEFI/NVAPI interfaces only — compatible with Windows Defender, anti-cheat engines, and HVCI/Memory Integrity.
- **Dynamic OEM Detection:** Automatically detects your laptop manufacturer at startup and only displays the matching brand tab (**Lenovo Legion / LOQ** or **ASUS ROG / TUF**).
- **3 Built-in Languages:** **Tiếng Việt** · **English** · **简体中文**

---

## Modules (v1.1.0)

### 1. Dashboard & Live Telemetry
- Real-time 1-second telemetry for **RAM** (In Use / Standby / Modified / Available), **CPU** usage & clock speed, **Disk I/O**, process count, and battery/charging status.
- **System Specifications** card and **First-Run Restore Point** reminder banner.
- Read-only **Quick Health Scan** (0–100 score with actionable diagnostics).

### 2. RAM & Memory Optimizer
- Safe Working Set trimming (`K32EmptyWorkingSet`) and optional Standby List purge (`NtSetSystemInformation`).
- Hard-coded protection for critical Windows processes (`csrss`, `lsass`, `svchost`, Defender, etc.).
- Configurable threshold-based **Auto-Clean**.

### 3. Startup, Services & Scheduled Tasks
- Manage `HKCU`/`HKLM` Run entries, Startup folders, curated Windows Services, and **14 curated telemetry/background Scheduled Tasks**.
- Risk labels (`Safe`, `Moderate`, `Advanced`), core protection whitelist, and full rollback support.

### 4. Deep Junk & Cache Cleaner
- Mandatory **Dry-Run** preview showing exact file counts and sizes before deletion.
- Covers Temp folders, Windows Update Download Cache, DirectX Shader Cache, Browser Caches (with running-browser warning), Recycle Bin, and Crash Dumps. Safely skips locked files.

### 5. Power & Smoothness Tweaks (21 Tweaks)
- `powercfg` Power Plan switcher + 3 one-click presets (**Office**, **Gaming**, **Windows Default**).
- **21 Registry tweaks** grouped into 4 categories: `Performance`, `Privacy`, `Win11 & UX`, and `Power & GPU`.
- **Per-App GPU Preference** editor (`DirectX UserGpuPreferences`).
- Gracefully handles tweaks whose parent Registry key does not yet exist on clean Windows installs, keeping rollback accurate (`Absent` → delete on undo).

### 6. Bloatware Remover (AppX / Store Apps)
- Curated bloatware filter, live search, confirmation dialog, and optional Restore Point creation.
- Hard-coded whitelist protecting Microsoft Store, Terminal, Defender, WebView2, codecs, and core system packages.

### 7. Dynamic Laptop & OEM Hardware Control
The sidebar OEM tab is **hidden by default** and appears automatically only on supported hardware:

- **Lenovo Legion / LOQ** *(modeled on `LenovoLegionToolkit`)*:
  - **Power:** Power Mode (`Quiet` / `Balanced` / `Performance` / `Custom`), Battery Charge Mode (`Normal` / `Conservation` / `Rapid Charge`), Battery Night Charge, Always-On USB, Instant Boot (`AC` / `USB-PD` / Both), Flip to Boot (Capability V2 / UEFI `FBSWIF`).
  - **Custom Mode Settings Window:** Named presets (Add / Rename / Delete), quick load from `Quiet` / `Balanced` / `Performance` / Firmware Default, dynamic **CPU & GPU** power/temperature limit sliders (`LENOVO_CAPABILITY_DATA_01` / `LENOVO_DISCRETE_DATA`), **10-point interactive Fan Curve** (`FanTable` 64-byte WMI buffer), and **Full Fan Speed** toggle with bearing-wear warning.
  - **Display:** Universal refresh rate switcher (Win32), Panel Overdrive, and Turn Off All Monitors.
  - **Graphics:** GPU Working Mode (`Hybrid` / `Hybrid-iGPU Only` / `Hybrid-Auto` / `dGPU Only`), live dGPU status & P-state (`nvidia-smi`), Restart dGPU / Kill dGPU Apps (protected-process aware), and **GPU Overclock** via `nvapi64.dll` (auto-resets to `0 MHz` when disabled or rejected).
  - **Other & Input Locks:** Microphone mute (Core Audio COM), White Keyboard Backlight (`Off` / `Low` / `High`), Panel Logo Light, Touchpad Lock, Fn Lock, and Windows Key Lock.
  - Warns automatically if Lenovo Vantage or Legion Zone services are running.

- **ASUS ROG / TUF** *(modeled on `G-Helper`)*:
  - Native `\\.\ATKACPI` control for Battery Charge Limit (40–100%), Performance Mode (`Silent` / `Balanced` / `Turbo`), GPU Eco Mode, Panel Overdrive, and universal display refresh rate switcher.

- **OEM Companion Hub:** Filtered strictly to your detected brand plus universal tools (`winget` one-click install from a hard-coded whitelist).

### 8. Safety Center & Atomic Rollback
- Manual & per-session **Windows System Restore Point** creation.
- Local JSON audit ledger and `.reg` backups stored under `%LOCALAPPDATA%\WinTuneStudio\backups\`.
- One-click rollback per individual action or entire session.

---

## Architecture

```text
WinTune.exe (WinUI 3 / .NET 8, Mica & Fluent 2)
   │  P/Invoke UTF-8 C ABI (wintune_init / wintune_invoke / wintune_free_string)
   ▼
wintune_core.dll (Rust)
   ├── src/core/             # UAC, paths, logging, health score, cancellation
   ├── src/adapters/windows/ # Telemetry, RAM, startup, services, tasks, cleaner,
   │                         # 21 tweaks, bloatware, powercfg, hardware (ASUS),
   │                         # lenovo (EnergyDrv / WMI / UEFI / COM / NVAPI)
   ├── src/safety/           # System Restore Point, registry backups, rollback ledger
   └── src/ffi.rs            # Panic-safe C ABI dispatcher
```

---

## Build from Source

### Prerequisites
- Rust toolchain (`x86_64-pc-windows-gnu` or MSVC)
- .NET 8 SDK (`net8.0-windows10.0.19041.0`)

### 1. Test & Build Rust Core (`wintune_core.dll`)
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

> **Tip:** Run `WinTune.exe` as **Administrator** for full access to Standby List purging, System Restore Points, Registry tweaks, and OEM driver controls (`EnergyDrv` / `ATKACPI` / `UEFI`).

---

## License

MIT License — see [LICENSE](LICENSE).
