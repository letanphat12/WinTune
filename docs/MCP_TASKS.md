# WinTune Studio — Danh sách Chia việc MCP (`docs/MCP_TASKS.md`)

Mọi task giao cho **Claude Code** qua MCP tuân thủ 4 phần bắt buộc: `Task ID & Goal`, `Target Files`, `Technical & Safety Constraints`, và `Definition of Done (DoD)`. Sau mỗi task, Antigravity thực hiện **Review Gate** và chạy test trước khi chuyển task tiếp theo.

---

## Phase 2 — Core Engine, Adapters & Safety Layer (Rust)

### T01 — Khởi tạo Khung Dự án Rust, Logging & Kiểm tra Quyền UAC
- **Task ID & Goal:** `T01` — Dựng crate `wintune_core` dưới `src-tauri/`, định nghĩa domain models dùng chung, quản lý thư mục `%LOCALAPPDATA%\WinTuneStudio`, hệ thống log xoay vòng UTF-8, phát hiện/khởi chạy lại với quyền UAC Administrator, và `CancellationToken`.
- **Target Files:** `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/src/core/{mod.rs,models.rs,paths.rs,logging.rs,uac.rs,cancellation.rs}`, `src-tauri/tests/t01_foundation.rs`.
- **Technical & Safety Constraints:** Dùng `thiserror` cho lỗi, `tracing` + `tracing-appender` xoay vòng file log hàng ngày, `windows-sys` (`IsUserAnAdmin` / `ShellExecuteW`) nằm sau trait `UacProvider` để mock 100% trong test; mọi `unsafe` phải có comment `// SAFETY:`.
- **Definition of Done (DoD):** `cargo test` pass 100%, 0 compiler warnings, test kiểm chứng đường dẫn backup/logs, log rotation, `MockUacProvider`, `CancellationToken`.

### T02 — Xây dựng Safety Layer (Restore Point, Registry Snapshot & Atomic Rollback)
- **Task ID & Goal:** `T02` — Cài đặt lớp an toàn Zero-Brick gồm quản lý phiên giao dịch (`audit_ledger.json`), backup/restore `.reg`, tạo Windows System Restore Point an toàn và hoàn tác 1 thao tác / toàn bộ phiên theo thứ tự ngược.
- **Target Files:** `src-tauri/src/safety/{mod.rs,ledger.rs,registry_backup.rs,restore_point.rs,manager.rs}`, `src-tauri/tests/t02_safety.rs`.
- **Technical & Safety Constraints:** Ghi JSON atomic qua temp file + rename; mọi lệnh PowerShell tạo Restore Point (`Checkpoint-Computer`) hoặc `reg.exe export/import` phải nằm sau trait để mock; xử lý mượt trường hợp Windows tắt System Restore (trả cảnh báo có hướng dẫn, không crash).
- **Definition of Done (DoD):** `cargo test` pass toàn bộ case tạo session, lưu snapshot, rollback 1 mục, rollback ngược toàn phiên và xử lý lỗi từng phần.

### T03 — Xây dựng Live Telemetry & RAM Optimizer
- **Task ID & Goal:** `T03` — Thu thập thông số thực thời gian thực (RAM In Use/Standby/Modified/Available, CPU, Disk I/O, số tiến trình, pin/sạc) và chức năng dọn Working Set / Standby List theo ngưỡng + danh sách Top tiến trình có Protected Whitelist.
- **Target Files:** `src-tauri/src/adapters/windows/{mod.rs,telemetry.rs,memory.rs}`, `src-tauri/src/core/health.rs`, `src-tauri/tests/t03_memory_telemetry.rs`.
- **Technical & Safety Constraints:** Dùng Win32 `GlobalMemoryStatusEx`, `NtQuerySystemInformation` / `GetPerformanceInfo`, `EmptyWorkingSet`, `NtSetSystemInformation` (kèm xin privilege `SeProfileSingleProcessPrivilege` / `SeIncreaseQuotaPrivilege`), kiểm tra `PROTECTED_PROCESSES` trước khi tác động tiến trình, có cooldown chống loop auto-clean.
- **Definition of Done (DoD):** `cargo test` pass các test whitelist tiến trình hệ thống, tính toán `freed_mb`, auto-clean threshold + cooldown, và Quick Health Score (0–100).

### T04 — Xây dựng Startup & Services Manager và Junk & Cache Cleaner
- **Task ID & Goal:** `T04` — Quét 3 nguồn Startup (Registry Run/RunOnce, Startup Folder, Scheduled Tasks), quản lý Windows Services có nhãn rủi ro & Protected Service Whitelist, và module dọn rác hỗ trợ Dry-run bắt buộc + bỏ qua file đang khóa.
- **Target Files:** `src-tauri/src/adapters/windows/{startup.rs,services.rs,cleaner.rs}`, `src-tauri/tests/t04_startup_services_cleaner.rs`.
- **Technical & Safety Constraints:** Khóa cứng `PROTECTED_SERVICES` không cho phép disable; mọi thao tác bật/tắt Startup & Service đi qua `SafetyManager` để ghi snapshot; `JunkCleaner` hỗ trợ `CancellationToken`, phát hiện trình duyệt đang chạy khi dọn Browser Cache, và ghi nhận file khóa (`PermissionDenied` / error 32) vào `skipped_locked`.
- **Definition of Done (DoD):** `cargo test` pass test bảo vệ whitelist, dry-run đếm file/byte chính xác, xử lý file bị khóa không crash, và hủy ngang giữa chừng.

### T05 — Xây dựng Power & Smoothness Tweaks
- **Task ID & Goal:** `T05` — Adapter quản lý Power Plan qua `powercfg`, Registry tweaks tăng độ mượt UI / giảm độ trễ (`MenuShowDelay`, `EnableTransparency`, `VisualFXSetting`, `BackgroundAccessApplications`, `GameDVR`, `HwSchMode`), và 3 Preset 1 chạm kèm hoàn tác.
- **Target Files:** `src-tauri/src/adapters/windows/tweaks.rs`, `src-tauri/tests/t05_tweaks.rs`.
- **Technical & Safety Constraints:** Mọi tweak phải gắn `RiskLevel` (`Safe`/`Moderate`/`Advanced`), sao lưu giá trị cũ qua `SafetyManager` trước khi áp dụng, kiểm tra điều kiện phần cứng/hỗ trợ cho HAGS & Ultimate Performance.
- **Definition of Done (DoD):** `cargo test` pass apply/rollback từng tweak và đủ 3 preset (Office Smooth, Gaming/Heavy, Windows Default).

### T06 — Kiểm thử Tích hợp Toàn bộ Backend (Mock Integration Suite)
- **Task ID & Goal:** `T06` — Rà soát và bổ sung bộ Integration Test end-to-end giả lập đủ 6 module: Quick Health Scan → Apply Tweak/Clean → Audit Ledger → Rollback toàn phiên.
- **Target Files:** `src-tauri/tests/t06_integration.rs`.
- **Technical & Safety Constraints:** 100% mock an toàn, không chạm Registry/FS thật ngoài thư mục tạm `tempfile`.
- **Definition of Done (DoD):** Toàn bộ `cargo test` (T01–T06) pass 100% với 0 warnings.

---

## Phase 3 — UI/UX & Full Integration (Tauri v2 + React/TS/Tailwind)

### T07 — Tauri IPC Commands & Thiết lập Frontend Design System
- **Task ID & Goal:** `T07` — Khởi tạo cấu hình Tauri v2 (`tauri.conf.json`, `main.rs`, `commands/*.rs`), dựng React + TypeScript + Tailwind CSS Design System (Dark/Light mode, Sidebar `220px`, Admin Badge + nút Restart as Admin, Metric Card, Risk Tag, Confirm Modal, Toast Notification).
- **Target Files:** `package.json`, `vite.config.ts`, `tailwind.config.ts`, `src-tauri/tauri.conf.json`, `src-tauri/src/main.rs`, `src-tauri/src/commands/*.rs`, `src/ui/theme/*`, `src/ui/components/*`.
- **Technical & Safety Constraints:** Cửa sổ tối thiểu `1100×700`, hỗ trợ resize & HiDPI, không dùng hiệu ứng nặng làm lag khi chạy nền, đầy đủ Empty/Loading/Error states.
- **Definition of Done (DoD):** `npm run build` và `cargo check` pass, giao diện khung hiển thị sắc nét ở cả Dark/Light mode.

### T08 — Xây dựng 6 Màn hình Hoàn chỉnh & Kết nối Backend Bất đồng bộ
- **Task ID & Goal:** `T08` — Hoàn thiện 6 trang (`DashboardPage`, `MemoryPage`, `StartupServicesPage`, `CleanerPage`, `TweaksPage`, `SafetyPage`) nối đầy đủ với Tauri async commands và luồng telemetry `1000ms`.
- **Target Files:** `src/ui/pages/*.tsx`, `src/ui/App.tsx`, `src/ui/api/tauriClient.ts`.
- **Technical & Safety Constraints:** Mọi tác vụ quét/dọn/tweak có Progress Bar + nút Cancel + Confirm Modal cho `Moderate`/`Advanced`; cảnh báo đóng trình duyệt khi chọn Browser Cache.
- **Definition of Done (DoD):** `tsc --noEmit`, `npm run build`, `cargo check` pass 0 lỗi.

### T09 — Tối ưu Trải nghiệm Trước/Sau & Biểu đồ Thời gian thực
- **Task ID & Goal:** `T09` — Hoàn thiện biểu đồ Live Telemetry mượt (`< 1%` CPU), thẻ so sánh kết quả trước/sau tối ưu (RAM giải phóng, dung lượng rác đã dọn, điểm Health Score tăng thêm) và hướng dẫn khắc phục lỗi quyền Admin / System Restore.
- **Target Files:** `src/ui/components/TelemetryChart.tsx`, `src/ui/components/BeforeAfterSummary.tsx`, `src/ui/pages/DashboardPage.tsx`, `src/ui/pages/SafetyPage.tsx`.
- **Technical & Safety Constraints:** Giới hạn ring buffer biểu đồ 60 điểm, tối ưu re-render React.
- **Definition of Done (DoD):** Kiểm thử UI trên Tauri dev / browser mock không có lỗi console hay giật khung hình.

---

## Phase 4 — Verification, Hardening & Packaging

### T10 — Edge-Case Hardening & Kiểm thử Chéo
- **Task ID & Goal:** `T10` — Kiểm tra và gia cố các tình huống biên: chạy dưới Standard User (không phải Admin), file bị khóa `WinError 32`, service không tồn tại trên Windows Home vs Pro, System Restore bị tắt, `powercfg` thiếu Ultimate Performance.
- **Target Files:** `src-tauri/src/adapters/windows/*.rs`, `src-tauri/tests/t10_edge_cases.rs`, `tests/ui_smoke.test.ts`.
- **Technical & Safety Constraints:** Không panic (`unwrap()` bị cấm trong production paths), mọi lỗi trả về mã lỗi có cấu trúc và thông điệp tiếng Việt thân thiện.
- **Definition of Done (DoD):** `cargo test` và frontend build/test pass 100%.

### T11 — Đóng gói `.exe` Độc lập & Hoàn thiện `README.md`
- **Task ID & Goal:** `T11` — Cấu hình `cargo tauri build` tạo file chạy `.exe` cho Windows, kiểm tra kích thước/RAM thực tế khi chạy và viết `README.md` hướng dẫn đầy đủ.
- **Target Files:** `src-tauri/tauri.conf.json`, `README.md`, `scripts/build_exe.ps1`.
- **Technical & Safety Constraints:** Kiểm tra binary build sạch, không lỗi runtime WebView2.
- **Definition of Done (DoD):** Build ra file `.exe` hoàn chỉnh và chạy kiểm chứng thành công.
