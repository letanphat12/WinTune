# WinTune Studio — Đặc tả Kỹ thuật & Tính năng (SPEC.md)

## 1. Tầm nhìn & Nguyên tắc Cốt lõi
**WinTune Studio** là ứng dụng desktop tối ưu hiệu năng cho laptop Windows 10/11, được xây dựng theo 3 nguyên tắc:
1. **Hiệu quả đo lường được:** Chỉ dùng cơ chế chính thống của Windows (Win32 API, Registry, Powercfg, CIM/WMI, File System). Loại bỏ hoàn toàn mẹo ảo.
2. **UI/UX thương mại, không đơ:** Tauri v2 (Rust backend) + React/TypeScript/Tailwind CSS (Fluent Design Dark/Light), chiếm `< 80 MB` RAM khi chạy nền, mọi tác vụ nặng chạy bất đồng bộ có hủy ngang.
3. **An toàn tuyệt đối (Zero-Brick Policy):** Dry-run trước khi xóa/sửa, tự động tạo System Restore Point + `.reg` & JSON Snapshot, gắn nhãn rủi ro (`Safe` / `Moderate` / `Advanced`), và hoàn tác 1 chạm (`Atomic Rollback`).

---

## 2. Benchmark & Chắt lọc Tính năng từ Công cụ Uy tín

Đối chiếu từ: *ChrisTitusTech WinUtil, Winaero Tweaker, Optimizer, Microsoft PC Manager, Sysinternals Autoruns, ISLC / Mem Reduct*.

| Nhóm tính năng | Nguồn tham khảo | Quyết định | Lý do kỹ thuật |
| :--- | :--- | :---: | :--- |
| Dọn Working Set & Standby List theo ngưỡng | ISLC, Mem Reduct, PC Manager | **Giữ lại** | Dùng Win32 `EmptyWorkingSet` & `NtSetSystemInformation` giải phóng RAM đệm khi RAM trống thấp mà không giết app đang dùng. |
| Quick Health Scan & Telemetry thời gian thực | Microsoft PC Manager | **Giữ lại** | Đọc trực tiếp Win32 `GlobalMemoryStatusEx`, `GetSystemTimes`, pin/sạc, không tốn `< 1%` CPU. |
| Quản lý Startup đa nguồn (Registry + Folder + Scheduled Tasks) | Sysinternals Autoruns | **Giữ lại** | Startup không chỉ nằm ở `HKCU/HKLM Run`; quét đủ 3 nguồn mới tắt triệt để app khởi động chậm máy. |
| Quản lý Services kèm phân loại rủi ro & Whitelist | CTT WinUtil | **Giữ lại** | Chỉ cho phép chỉnh các service không thiết yếu; khóa cứng các service lõi Windows để chống lỗi boot/mạng. |
| Dọn Temp, Update Cache, Shader Cache, Browser Cache có Dry-run | Microsoft PC Manager | **Giữ lại** | Chỉ xóa rác thực sự có thể đo bằng MB/GB, xem trước danh sách và bỏ qua an toàn file đang khóa (`WinError 32`). |
| Power Plan (`powercfg`), MenuShowDelay, Animation, Game DVR, HAGS | CTT WinUtil, Winaero Tweaker, Optimizer | **Giữ lại** | Tác động trực tiếp độ mượt UI, độ trễ phản hồi và cân bằng nhiệt độ/pin cho laptop. |
| **Tắt Pagefile (Virtual Memory)** | Một số tool "tối ưu game" | **LOẠI BỎ** | Gây crash ứng dụng khi RAM vật lý đầy đột ngột, không làm Windows nhanh hơn. |
| **Registry Cleaner ("sửa lỗi Registry")** | Tool dọn rác đời cũ | **LOẠI BỎ** | Rủi ro hỏng liên kết COM/app rất cao trong khi hầu như không cải thiện tốc độ. |
| **Tắt Windows Defender / Firewall / Windows Update lõi** | Một số script cực đoan | **LOẠI BỎ** | Vi phạm an toàn bảo mật nghiêm trọng và dễ hỏng hệ điều hành khi cập nhật. |
| **Xóa thư mục `WinSxS` thủ công** | Mẹo truyền miệng | **LOẠI BỎ** | Làm hỏng Component Store, mất khả năng `sfc /scannow` và cập nhật Windows. |
| **Loop ép giải phóng Working Set mỗi 1–5 giây** | Tool RAM kém chất lượng | **LOẠI BỎ** | Ép app phải đọc lại trang nhớ từ SSD liên tục gây giật lag và hao pin; chỉ dọn khi vượt ngưỡng thực tế. |

---

## 3. Đặc tả 6 Module Chính

### Module 1: Dashboard & Live Telemetry (`module_dashboard`)
- **Cập nhật thời gian thực (chu kỳ 1000ms, `< 1%` CPU):**
  - RAM: `In Use`, `Standby` / `Cached`, `Modified`, `Available`, `Total`.
  - CPU: `% Usage`, `Clock Speed (MHz/GHz)`, `Logical/Physical Cores`.
  - Disk I/O: tốc độ đọc/ghi ước tính, dung lượng trống ổ hệ thống.
  - Tiến trình & Laptop Power: tổng số tiến trình đang chạy, % pin, trạng thái cắm sạc AC/DC.
- **Quick Health Scan:** Chấm điểm tối ưu `0–100` dựa trên 4 tiêu chí: RAM khả dụng, dung lượng rác có thể dọn, số mục Startup dư thừa, trạng thái Power Plan; gợi ý hành động an toàn 1 chạm.

### Module 2: RAM & Memory Optimizer (`module_memory`)
- **Win32 API chuẩn:**
  - Dọn Working Set: `EmptyWorkingSet` (qua `K32EmptyWorkingSet` / `OpenProcess` với `PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA`).
  - Dọn Standby List (yêu cầu quyền Admin + privilege `SeProfileSingleProcessPrivilege`): `NtSetSystemInformation(SystemMemoryListInformation = 80, MemoryPurgeStandbyList = 4)`.
- **Auto-Clean Threshold:** Cấu hình ngưỡng RAM trống (ví dụ `< 15%` hoặc `< 2048 MB`), khoảng nghỉ tối thiểu (`cooldown >= 30s`) để chống loop gây giật. Trả về lượng RAM giải phóng thực tế (`freed_mb = available_after - available_before`).
- **Top RAM Processes:** Liệt kê Top tiến trình tiêu tốn RAM, cho phép lọc ẩn tiến trình hệ thống.
  - **Hard-coded Protected Process Whitelist (Cấm kill/ép dọn):**
    `system`, `registry`, `smss.exe`, `csrss.exe`, `wininit.exe`, `services.exe`, `lsass.exe`, `lsaiso.exe`, `winlogon.exe`, `fontdrvhost.exe`, `dwm.exe`, `svchost.exe`, `audiodg.exe`, `msmpeng.exe`, `nissrv.exe`, `securityhealthservice.exe`, `memory compression`, `wintunestudio.exe`.

### Module 3: Startup & Services Manager (`module_startup_services`)
- **Startup Sources:**
  1. Registry: `HKCU\...\Run`, `HKCU\...\RunOnce`, `HKLM\...\Run`, `HKLM\...\RunOnce`, `WOW6432Node\...\Run`.
  2. Startup Folder: `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup` và `%ProgramData%\...\Startup`.
  3. Scheduled Tasks: quét các tác vụ người dùng/app phổ biến có trigger `AtLogon` / `AtStartup` (loại trừ `\Microsoft\Windows\*` lõi).
- **Windows Services Manager:**
  - Chuyển đổi `Automatic` / `Manual` / `Disabled` qua Win32 Service Control Manager / `sc.exe` / PowerShell CIM (kèm backup trạng thái cũ).
  - Bắt buộc gắn nhãn rủi ro: `Safe` (Xanh), `Moderate` (Vàng), `Advanced` (Đỏ) + mô tả tác động thực tế.
  - **Hard-coded Protected Service Whitelist (Cấm tắt/sửa):**
    `windefend`, `mpssvc`, `bfe`, `wscsvc`, `securityhealthservice`, `sense`, `dhcp`, `dnscache`, `nsi`, `netman`, `netprofm`, `wlanSvc`, `wlansvc`, `lanmanworkstation`, `audiosrv`, `audioendpointbuilder`, `plugplay`, `rpcss`, `rpcendpointmapper`, `dcomlaunch`, `lsm`, `samss`, `wuauserv`, `trustedinstaller`, `bits`, `cryptsvc`, `eventlog`, `schedule`, `profsvc`, `userManager`, `usermanager`, `power`, `brokerinfrastructure`, `systemeventsbroker`, `winmgmt`.

### Module 4: Junk & Cache Cleaner (`module_cleaner`)
- **Phân nhóm quét:**
  1. `windows_temp`: `%TEMP%` và `C:\Windows\Temp` (`Safe`).
  2. `windows_update_cache`: `C:\Windows\SoftwareDistribution\Download` (`Moderate` — yêu cầu Admin).
  3. `directx_shader_cache`: `%LOCALAPPDATA%\D3DSCache` (`Safe`).
  4. `browser_cache`: Chrome, Edge, Firefox cache directories (`Safe` — kiểm tra nếu trình duyệt đang chạy thì hiển thị cảnh báo nhắc đóng trình duyệt trước khi dọn).
  5. `recycle_bin`: Thùng rác Windows (`Moderate` — cảnh báo không thể hoàn tác file đã xóa vĩnh viễn).
  6. `crash_dumps_logs`: `%LOCALAPPDATA%\CrashDumps`, `C:\Windows\Minidump`, log cũ (`Safe`).
- **Dry-run bắt buộc:** Quét đếm chính xác `file_count`, `total_bytes`, danh sách file mẫu; người dùng tích chọn nhóm rồi mới bấm Dọn. Mọi lỗi `PermissionDenied` / `SharingViolation (WinError 32)` phải được bỏ qua an toàn, thống kê riêng `skipped_locked_count` và ghi log.

### Module 5: Power & Smoothness Tweaks (`module_tweaks`)
- **Power Plan (`powercfg`):** Liệt kê các plan hiện có, kích hoạt Balanced / High Performance / Ultimate Performance (chỉ bật nếu hỗ trợ hoặc duplicate GUID chuẩn `e9a42b02-d5df-448d-aa00-03f14749eb61` kèm lưu GUID cũ để rollback). Hỗ trợ gợi ý tối ưu cắm sạc AC vs dùng pin DC.
- **Registry Tweaks (tất cả đều có backup `.reg` + giá trị trước/sau):**
  - `MenuShowDelay` (`HKCU\Control Panel\Desktop`) — `Safe`
  - Hiệu ứng Animation / Transparency (`HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\EnableTransparency`, `VisualFXSetting`) — `Safe`
  - Widgets / Background Apps (`HKCU\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications\GlobalUserDisabled`) — `Safe`
  - Game DVR / Background Recording (`HKCU\System\GameConfigStore\GameDVR_Enabled`, `HKCU\Software\Microsoft\Windows\CurrentVersion\GameDVR\AppCaptureEnabled`) — `Moderate`
  - Hardware-Accelerated GPU Scheduling — HAGS (`HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers\HwSchMode`) — `Advanced` (yêu cầu khởi động lại máy & kiểm tra hỗ trợ phần cứng).
- **3 Preset 1 chạm:**
  1. **Laptop Văn Phòng (Mượt + Mát):** Balanced Power Plan, giảm `MenuShowDelay`, tắt Transparency/Background Apps không cần thiết.
  2. **Gaming / Đa nhiệm nặng:** High/Ultimate Performance khi cắm sạc, tắt Game DVR, giữ Animation tối thiểu, bật HAGS (nếu hỗ trợ).
  3. **Mặc định Windows:** Khôi phục toàn bộ giá trị mặc định chuẩn Windows.

### Module 6: Safety Center & Audit Log (`module_safety`)
- Tự động tạo **Windows System Restore Point** trước khi chạy batch tweak `Moderate`/`Advanced` (nếu System Restore bị tắt trên Windows, trả về cảnh báo rõ kèm hướng dẫn bật trong System Properties, không làm treo app).
- Lưu mọi thay đổi vào `%LOCALAPPDATA%\WinTuneStudio\backups\`:
  - `audit_ledger.json`: Danh sách phiên (`Session`) và thao tác (`ActionRecord`: trước/sau, mức rủi ro, trạng thái rollback).
  - `reg/*.reg`: Bản export Registry gốc trước khi sửa.
- Màn hình **History & Rollback:** Hoàn tác từng mục riêng lẻ hoặc hoàn tác toàn bộ một phiên theo thứ tự ngược (`reverse order`).

---

## 4. Quy chuẩn UI/UX Design System
- **Cửa sổ chính:** Tối thiểu `1100 × 700 px`, hỗ trợ resize mượt, HiDPI sharp.
- **Sidebar trái cố định (`220px`):** Logo WinTune Studio, 6 nút điều hướng có icon SVG mảnh, nút chuyển **Dark / Light Mode**, huy hiệu trạng thái **Administrator** (Xanh = Admin, Vàng = Standard User + nút **Restart as Admin**).
- **Bảng màu ngữ nghĩa (Fluent Design):**
  - Primary Accent: `#0EA5E9` / `#2563EB`
  - Success (`Safe`): `#16A34A`
  - Warning (`Moderate`): `#D97706`
  - Danger (`Advanced`): `#DC2626`
  - Dark Surface: `#0B1120` (bg), `#111827` (sidebar/card), `#1F2937` (border)
  - Light Surface: `#F8FAFC` (bg), `#FFFFFF` (card), `#E2E8F0` (border)
- **Trạng thái giao diện bắt buộc:** Empty State, Loading State (Progress Bar + nút Cancel), Error State (thông báo tiếng Việt + hướng dẫn khắc phục cụ thể), Confirm Modal trước mọi thay đổi `Moderate` / `Advanced`, Toast Notification phản hồi kết quả.
