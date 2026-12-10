# VXE Control — Tài liệu Mô tả & Kiến trúc Dự án

> **Trạng thái:** Đã chốt kiến trúc & kế hoạch (Chưa cài đặt toolchain / chưa viết code)  
> **Thư mục dự án:** `C:\Users\Tunkyo\.gemini\antigravity\scratch\vxe-control`  
> **Cập nhật lần cuối:** 2026-12-02

---

## 1. Mục tiêu dự án

Xây dựng ứng dụng desktop nhẹ, giao diện native để theo dõi và cấu hình chuột **VXE Dragonfly R1 SE Plus** trên cả **Windows** và **Linux (Fedora)**, hỗ trợ đầy đủ 2 chế độ kết nối:
- **Wired (Cắm dây USB-C):** `VID 0x3554` / `PID 0xF58F`
- **Wireless 2.4GHz (Dongle):** `VID 0x3554` / `PID 0xF58E` *(dự phòng thêm `373B:1085` nếu gặp dongle 1K biến thể khác)*

---

## 2. Kết quả khảo sát phần cứng & môi trường (2026-12-02)

### 2.1. Thiết bị thực tế đã phát hiện trên Windows
Khi cắm dây, thiết bị hiển thị dưới dạng USB Composite Device (`USB\VID_3554&PID_F58F`):
- `MI_00`: `USB Input Device`
- `MI_01`:
  - `COL01`, `COL02`, `COL05`, `COL06`: `HID-compliant vendor-defined device` *(kênh tiềm năng cho giao thức điều khiển/cấu hình)*
  - `COL03`: `HID-compliant consumer control device`
  - `COL04`: `HID-compliant system controller`
- `MI_02`: `HID-compliant mouse`

### 2.2. Môi trường phát triển hiện tại (Windows)
- **Đã có sẵn:** `winget.exe`, Microsoft Edge WebView2 Runtime (`158.0.4370.45`), PowerShell, `.NET Framework 4 csc.exe`.
- **Chưa cài đặt:** Rust (`rustup` / `cargo`), Visual Studio C++ Build Tools (MSVC linker), Node.js, Git.

---

## 3. Kiến trúc & Tech Stack đã chốt

| Thành phần | Công nghệ lựa chọn | Ghi chú |
| :--- | :--- | :--- |
| **App Shell & Backend** | **Rust + Tauri v2** | Cửa sổ app riêng (WebView2 trên Windows, WebKitGTK trên Fedora) + System Tray native. |
| **Frontend UI** | **Vanilla HTML / CSS / JavaScript (ES Modules)** | Không cần Node.js / bundler, bundle cực nhẹ, khởi động tức thì, dùng `system-ui` & `color-scheme: light dark` để tiệp với theme Windows/Fedora. |
| **Giao tiếp HID** | **`hidapi` (Rust crate)** | Dùng Win32 HID trên Windows và `hidraw` trên Fedora Linux. |
| **Quyền USB trên Linux** | **`udev` rule (`70-vxe-r1.rules`)** | Cấp quyền đọc/ghi cho user thường trên Fedora với `VID 3554` (`F58F`, `F58E`), không cần chạy app bằng `sudo`. |

---

## 4. Cấu trúc thư mục dự kiến

```text
vxe-control/
├── Cargo.toml                  # Rust workspace root
├── docs/
│   ├── PROJECT_SPEC.md         # Tài liệu mô tả & kiến trúc (file này)
│   └── PROGRESS.md             # Nhật ký & checklist tiến độ (cập nhật mỗi phiên làm việc)
├── crates/
│   ├── vxe-protocol/           # Codec gói tin CompX (0x3554), checksum, struct cấu hình
│   ├── vxe-hid/                # Quét thiết bị F58F/F58E, auto-reconnect, xử lý sleep/wake
│   └── vxe-cli/                # CLI probe & test đọc/ghi HID an toàn trước khi nối UI
├── src-tauri/                  # Tauri v2 backend, System Tray (% pin), Tauri commands/events
├── ui/                         # Vanilla HTML/CSS/JS (Dashboard, DPI, Performance, Keymap, Settings)
└── linux/
    └── 70-vxe-r1.rules         # udev rule cho Fedora
```

---

## 5. Phạm vi tính năng & Lộ trình

### 5.1. Phiên bản 1 (Cốt lõi)
1. **System Tray & Pin:**
   - Hiển thị trạng thái kết nối (Wired / 2.4GHz / Disconnected / Sleeping), % pin và trạng thái đang sạc.
   - Đóng cửa sổ sẽ thu nhỏ xuống System Tray để tiếp tục theo dõi pin nền.
   - Xử lý trạng thái **Sleep** ở chế độ 2.4GHz: giữ lại % pin đọc được gần nhất thay vì báo mất kết nối giả, tự đồng bộ lại khi chuột thức dậy.
2. **Quản lý DPI:**
   - Bật/tắt các mức DPI (stages), chỉnh giá trị từng mức (bước 50 DPI), đổi màu LED báo mức DPI.
3. **Hiệu năng (Performance):**
   - Polling Rate (`125 / 250 / 500 / 1000 Hz`).
   - Debounce time, Lift-off Distance (LOD), các tùy chọn cảm biến (Motion Sync / Ripple Control / Angle Snapping — chỉ bật những mục firmware SE+ thực sự hỗ trợ qua bước probe).
4. **Nguồn:**
   - Thời gian tự động ngủ (Sleep timeout).

### 5.2. Phiên bản 2 (Mở rộng & Đóng gói)
1. **Remap nút & Macro:** Đổi chức năng các nút chuột, gán phím tắt / macro cơ bản.
2. **Profile & Backup:** Lưu/chuyển nhanh nhiều profile cấu hình; nút Reset về mặc định.
3. **Đóng gói đa nền tảng:**
   - Windows: build `.exe` / installer (tùy chọn tự khởi động cùng Windows).
   - Fedora Linux: đóng gói binary / `.rpm` kèm hướng dẫn cài `udev` rule và lưu ý WebKitGTK (nếu chạy Wayland).

---

## 6. Nguyên tắc an toàn khi làm việc với HID

1. **Probe & Read-only trước:** Trước khi gửi bất kỳ lệnh ghi (write) nào làm thay đổi cấu hình EEPROM/RAM trên chuột, phải hoàn thành bước quét HID Descriptor (`Usage Page`, `Usage ID`, `Report ID`, kích thước report) và kiểm chứng các lệnh **đọc (read-only)** như đọc pin và đọc cấu hình hiện tại trên cả dây (`F58F`) và dongle (`F58E`).
2. **Không đoán byte mù:** Mọi `Report ID`, `Command ID`, offset payload và thuật toán checksum phải được đối chiếu từ tài liệu giao thức CompX (`0x3554`) và xác nhận bằng phản hồi thực tế từ chuột.
3. **Cập nhật tiến độ liên tục:** Mọi thay đổi, kết quả probe hoặc test thực tế đều được ghi lại vào [PROGRESS.md](./PROGRESS.md).
