# WinTune Studio — Kiến trúc Hệ thống (ARCHITECTURE.md)

## 1. Lựa chọn Tech Stack & Lý do Chốt
**Quyết định: Lựa chọn A — Tauri v2 (Rust backend) + React + TypeScript + Tailwind CSS.**

| Tiêu chí | Tauri v2 (Rust + React/TS) | Lý do phù hợp trên máy hiện tại |
| :--- | :--- | :--- |
| **Ngôn ngữ lõi** | Rust (2021 edition) | Đáp ứng yêu cầu viết bằng Rust, an toàn bộ nhớ, không GC pause, FFI trực tiếp Win32 API qua `windows-sys`. |
| **Runtime hệ thống** | Edge WebView2 có sẵn trên Windows 10/11 | Đã kiểm chứng có sẵn `C:\Program Files (x86)\Microsoft\EdgeWebView\Application`; không phải nhúng Chromium nặng nề. |
| **Mức tiêu thụ RAM** | ~45–75 MB RAM khi chạy nền | Đạt mục tiêu `< 80 MB` RAM và cập nhật telemetry `< 1%` CPU. |
| **Đóng gói `.exe`** | Single portable `.exe` / NSIS installer | Biên dịch native bằng toolchain `x86_64-pc-windows-gnu` (cài user-space không cần UAC hay MSVC Build Tools). |

---

## 2. Cấu trúc Thư mục Dự án

```text
WinTuneStudio/
├── docs/
│   ├── SPEC.md                     # Đặc tả tính năng, whitelist, Design System
│   ├── ARCHITECTURE.md             # Tài liệu kiến trúc (file này)
│   └── MCP_TASKS.md                # Danh sách task T01–T11 giao cho Claude Code
├── src-tauri/                      # Rust Workspace / Core & Tauri Backend
│   ├── Cargo.toml                  # Crate `wintune_core` (lib) + Tauri binary
│   ├── tauri.conf.json             # Cấu hình cửa sổ 1100x700, HiDPI, bundle .exe
│   ├── src/
│   │   ├── lib.rs                  # Export modules & Tauri builder setup
│   │   ├── main.rs                 # Entrypoint desktop app
│   │   ├── core/                   # Domain models, logging, paths, UAC, cancellation
│   │   │   ├── mod.rs
│   │   │   ├── models.rs
│   │   │   ├── paths.rs
│   │   │   ├── logging.rs
│   │   │   ├── uac.rs
│   │   │   └── cancellation.rs
│   │   ├── safety/                 # Zero-Brick Policy: Backup, Snapshot, Rollback
│   │   │   ├── mod.rs
│   │   │   ├── ledger.rs           # Atomic JSON ledger (`audit_ledger.json`)
│   │   │   ├── registry_backup.rs  # Export & import `.reg` snapshots
│   │   │   ├── restore_point.rs    # System Restore Point (PowerShell/CIM)
│   │   │   └── manager.rs          # Transaction orchestrator + Reverse Rollback
│   │   ├── adapters/
│   │   │   ├── mod.rs
│   │   │   └── windows/            # Tách biệt FFI/Win32 sau các Trait
│   │   │       ├── mod.rs
│   │   │       ├── telemetry.rs    # CPU, RAM (InUse/Standby/Modified/Avail), Disk, Battery
│   │   │       ├── memory.rs       # EmptyWorkingSet, NtSetSystemInformation, Top processes
│   │   │       ├── startup.rs      # Registry Run, Startup folders, Scheduled Tasks
│   │   │       ├── services.rs     # Windows Services + Protected Whitelist
│   │   │       ├── cleaner.rs      # Dry-run scanner & Safe file deleter
│   │   │       └── tweaks.rs       # powercfg + Registry UI/Latency tweaks + 3 Presets
│   │   └── commands/               # Tauri IPC async commands (Phase 3)
│   └── tests/                      # Rust unit & mocked integration tests
├── src/                            # Frontend React + TypeScript + Tailwind CSS (Phase 3)
│   └── ui/
│       ├── theme/                  # Fluent Dark/Light CSS tokens & theme context
│       ├── components/             # Sidebar, AdminBadge, MetricCard, RiskTag, ConfirmModal, Toast
│       └── pages/                  # 6 màn hình chính
├── tests/                          # Frontend/E2E tests (Phase 3-4)
├── package.json
└── README.md
```

---

## 3. Kiến trúc Phân lớp & Quy tắc Phụ thuộc

```mermaid
flowchart TD
    UI["React + TS UI (src/ui)"] -->|Tauri IPC invoke & events| CMD["Tauri Commands (src-tauri/src/commands)"]
    CMD -->|Async tasks & CancellationToken| CORE["Core & Services (src-tauri/src/core)"]
    CMD --> SAFETY["Safety Manager (src-tauri/src/safety)"]
    SAFETY --> ADAPTER["Windows Adapters (src-tauri/src/adapters/windows)"]
    CORE --> ADAPTER
    ADAPTER -->|Win32 FFI / Registry / PowerShell| OS["Windows 10/11 OS"]
```

### Quy tắc bất biến:
1. **Trait Boundary cho toàn bộ thao tác OS:** Mọi giao tiếp Win32 FFI, Registry, Service Control, File Deletion, `powercfg`, System Restore đều nằm sau Rust `trait` (ví dụ `UacProvider`, `RegistryProvider`, `MemoryAdapter`, `ServiceAdapter`, `FileSystemAdapter`).
2. **Test 100% an toàn:** Mọi bài `cargo test` chạy qua Mock implementation — tuyệt đối không sửa Registry thật, không xóa file hệ thống thật, không gọi UAC thật khi chạy test.
3. **FFI Isolation:** `unsafe` chỉ được phép xuất hiện trong `src-tauri/src/core/uac.rs` và `src-tauri/src/adapters/windows/*`, luôn đi kèm comment `// SAFETY: ...`.

---

## 4. Luồng Dữ liệu, Đa luồng & Non-Blocking UX
- **Tokio Async + `spawn_blocking`:** Các Tauri command là `async fn`. Tác vụ đọc Registry/Win32/FS quét rác chạy trong `tokio::task::spawn_blocking` để không khóa event loop hay UI thread.
- **Hủy ngang (Cooperative Cancellation):** Mọi tác vụ dài (quét rác, dọn file, tạo Restore Point, chạy batch tweak) nhận `CancellationToken` (dựa trên `Arc<AtomicBool>`). Nút **Cancel** trên UI đặt cờ hủy và vòng lặp dừng an toàn ở ranh giới file/bước hiện tại.
- **Telemetry Throttling:** Một background task duy nhất emit sự kiện `telemetry://tick` mỗi `1000ms` khi ứng dụng đang mở, tái sử dụng buffer để CPU `< 1%`.

---

## 5. Kiến trúc Backup, Snapshot & Atomic Rollback
Dữ liệu an toàn lưu tại `%LOCALAPPDATA%\WinTuneStudio\backups\`:
1. **`audit_ledger.json` (Atomic Write):** Ghi qua file tạm `audit_ledger.json.tmp` rồi `std::fs::rename` đè lên file chính để chống hỏng dữ liệu nếu mất điện giữa chừng.
2. **Cấu trúc bản ghi:**
   - `SessionRecord`: `session_id` (UUID), `created_at`, `title`, `restore_point_created`, `restore_point_warning`, danh sách `actions`.
   - `ActionRecord`: `action_id`, `module`, `target` (Registry path / Service name / Power scheme), `action_type`, `risk_level`, `before_value`, `after_value`, `reg_backup_path`, `rolled_back` (`bool`), `rolled_back_at`.
3. **Quy trình Thực thi An toàn:**
   - Trước khi sửa Registry/Service/Power Plan mức `Moderate` hoặc `Advanced`: tạo snapshot `before_value` (và export `.reg` vào `backups/reg/<session>_<action>.reg`), tùy chọn tạo System Restore Point cho phiên.
   - Khi người dùng bấm **Undo** 1 mục: đọc `before_value` (hoặc import lại `.reg` / đặt lại Startup/Service/PowerPlan) và đánh dấu `rolled_back = true`.
   - Khi bấm **Rollback Session**: hoàn tác lần lượt từng `ActionRecord` chưa rollback theo **thứ tự ngược** (`rev()`), báo cáo rõ mục nào thành công / mục nào thất bại (không nuốt lỗi).
