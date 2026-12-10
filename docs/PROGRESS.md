# VXE Control — Nhật ký & Tiến độ Dự án

> **Quy ước cập nhật:** Mỗi khi bắt đầu hoặc hoàn thành một công việc/bước mới, cập nhật trạng thái checklist bên dưới và thêm một mục vào **Nhật ký thực hiện (Work Log)** kèm kết quả kiểm chứng thực tế.

---

## Tổng quan trạng thái

- **Giai đoạn hiện tại:** Hoàn tất Phase 4 trên cả Windows & Fedora Linux (chờ Phase 5: Remap/Macro, Profile & Đóng gói)
- **Kiến trúc đã chốt:** Rust + Tauri v2 + Vanilla HTML/CSS/JS (không cần Node.js)
- **Nền tảng mục tiêu:** Windows + Linux (Fedora)
- **Thiết bị test:** VXE R1 SE Plus — Wired (`3554:F58F`) & Dongle 2.4GHz (`373B:1085` thực tế / dự phòng `3554:F58E`)

---

## Checklist các giai đoạn

### Phase 0 — Khảo sát & Chốt Plan
- [x] Kiểm tra thiết bị VXE R1 SE Plus đang kết nối trên Windows (`VID_3554&PID_F58F`, các collection `COL01..COL06`)
- [x] Kiểm tra toolchain hiện có trên Windows (`winget`, Edge WebView2 `158.0.4370.45` có sẵn; Rust/MSVC chưa cài)
- [x] Chốt kiến trúc: **Tauri v2 + Vanilla HTML/CSS/JS** (Native Windows + Fedora)
- [x] Viết tài liệu mô tả (`docs/PROJECT_SPEC.md`) và tài liệu tiến độ (`docs/PROGRESS.md`)

### Phase 1 — Cài đặt Toolchain & Khởi tạo Workspace
- [x] Cài đặt Visual Studio C++ Build Tools (MSVC linker) trên Windows (`17.14.45`)
- [x] Cài đặt Rust (`rustup 1.29.3`, `cargo 1.100.1`, `rustc 1.100.1`) trên Windows
- [x] Cài đặt `tauri-cli` (`cargo install tauri-cli --version ^2` -> `v2.13.0`)
- [x] Tạo cấu trúc Rust workspace (`Cargo.toml`, `crates/vxe-protocol`, `crates/vxe-hid`, `crates/vxe-cli`, `src-tauri`, `ui`, `linux`)

### Phase 2 — Probe HID & Xác thực giao thức CompX (`0x3554`)
- [x] Viết lệnh `vxe-cli probe` liệt kê đầy đủ `Usage Page`, `Usage`, `Interface`, `Path` cho `3554:F58F`, `3554:F58E`, `373B:1085`
- [ ] Chạy probe trên chuột thật ở chế độ **Wired (`F58F`)**
- [x] Chạy probe trên chuột thật ở chế độ **Wireless 2.4GHz** (`373B:1085`, kênh `UsagePage 0xFF02`, `Usage 0x0002`, `ReportID 0x08`, 16-byte Input/Output)
- [x] Đối chiếu packet CompX và test lệnh **Read-only**: đọc % pin & trạng thái sạc (`0x04` + link `0x03` + version `0x12`)
- [x] Test lệnh **Read-only**: đọc cấu hình DPI, Polling Rate, Debounce, LOD, Sleep hiện tại (`0x08` GetEEPROM `0x00..0xC0`)

### Phase 3 — Core `vxe-protocol` & `vxe-hid`
- [x] Cài đặt codec packet, checksum, parse & serialize thông số trong `vxe-protocol`
- [x] Cài đặt auto-detect & auto-switch Wired (`F58F`) <-> 2.4GHz (`F58E` / `373B:1085`) trong `vxe-hid`
- [x] Xử lý trạng thái Sleep / Wake khi dùng 2.4GHz (cache pin gần nhất, tự sync lại khi wake)
- [x] Test ghi (Write `0x07`) & đọc lại xác nhận (`0x08` read-back verify) trên phần cứng (`set-debounce 5 -> 4` pass; các thông số khác cùng cơ chế diff `diff_eeprom_regions`)

### Phase 4 — Ứng dụng Tauri v2, System Tray & Giao diện Vanilla UI
- [x] Dựng khung Tauri v2 (`src-tauri`) kết nối với `vxe-hid` & `vxe-protocol`
- [x] System Tray: tooltip + menu hiển thị % pin & trạng thái sạc/sleep, menu Refresh/Open/Quit, đóng cửa sổ thu gọn xuống tray
- [x] Thiết kế & code giao diện `ui/` bằng Vanilla HTML/CSS/JS (Native Light/Dark theme)
- [x] Kết nối UI với backend: Dashboard Pin, DPI Stages + Color picker, Performance, Power (Sleep timer)
- [x] Test end-to-end trên cả Wired (`3554:F58F`) & Dongle 2.4GHz (`373B:1085`) *(Đã chạy đầy đủ trên 2.4GHz và tự động chuyển Wired USB-C / Charging khi cắm dây trên Fedora 45)*

### Phase 5 — Mở rộng (v2) & Đóng gói Windows / Fedora
- [ ] Remap nút chuột & Macro cơ bản (sau khi xác nhận cấu trúc packet keymap của SE+)
- [ ] Quản lý Profile & Reset mặc định
- [ ] Build bản release Windows (`.exe` / `.msi`)
- [ ] Chuẩn bị & kiểm tra cấu hình Fedora (`linux/70-vxe-r1.rules`, hướng dẫn/script build `.rpm` hoặc binary)

---

## Nhật ký thực hiện (Work Log)

### 2026-12-02 — Phiên #1: Thảo luận plan & khởi tạo tài liệu
- **Đã làm:**
  - Kiểm tra thiết bị đang cắm trên Windows: phát hiện `USB\VID_3554&PID_F58F` với các HID collection `MI_01&COL01..COL06` và `MI_02`.
  - Kiểm tra môi trường Windows: có sẵn `winget` và Edge WebView2 Runtime (`158.0.4370.45`); chưa có Rust, MSVC Build Tools, Node.js, Git.
  - Thống nhất với người dùng chọn kiến trúc **Tauri v2 + Vanilla HTML/CSS/JS (không cần Node.js)**, hướng tới hỗ trợ cả **Windows** và **Linux (Fedora)** cho cả dây (`F58F`) và dongle 2.4GHz (`F58E`).
  - Tạo [PROJECT_SPEC.md](./PROJECT_SPEC.md) và [PROGRESS.md](./PROGRESS.md) theo yêu cầu (chưa cài đặt phần mềm hay viết code).
- **Bước tiếp theo:**
  - Khi người dùng xác nhận bắt đầu **Phase 1**, tiến hành cài MSVC Build Tools + Rust (`rustup`) trên Windows và khởi tạo khung workspace tại `C:\Users\Tunkyo\.gemini\antigravity\scratch\vxe-control`.

### 2026-12-03 — Phiên #2: Cài toolchain, dựng workspace & Probe Dongle 2.4GHz đầu tiên
- **Đã làm:**
  - Cài đặt **Visual Studio Build Tools 2022 (`17.14.45`)** với workload C++ Desktop (`Microsoft.VisualStudio.Workload.VCTools`).
  - Cài đặt **Rust (`rustup 1.29.3`, `rustc 1.100.1`, `cargo 1.100.1`)** và **`tauri-cli v2.13.0`**.
  - Khởi tạo workspace tại [Cargo.toml](../Cargo.toml) gồm các crate [vxe-protocol](../crates/vxe-protocol/src/lib.rs), [vxe-hid](../crates/vxe-hid/src/lib.rs), [vxe-cli](../crates/vxe-cli/src/main.rs), ứng dụng [src-tauri](../src-tauri/src/lib.rs), giao diện [ui](../ui/index.html) và udev rule [linux/99-vxe-r1.rules](../linux/99-vxe-r1.rules).
  - Kiểm tra `cargo check --workspace` pass không lỗi.
  - Chạy `vxe-cli probe --all-vxe --descriptor` khi chuột đang dùng **Dongle 2.4GHz**:
    - Phát hiện thực tế là `VID 0x373B / PID 0x1085` (`Product: Wireless mouse -1k dongle`, `Vendor: CX`) gồm 7 HID endpoints.
    - Xác định kênh điều khiển vendor tại `MI_01&Col05` (`IF = 1`, `UsagePage = 0xFF02`, `Usage = 0x0002`), hỗ trợ **Input & Output `Report ID 0x08` dài 16 bytes payload** (17 bytes kèm Report ID).
    - Ngoài ra có `MI_01&Col02` (`UsagePage 0xFF03`, Input `0x02` 7 bytes) và `MI_01&Col06` (`UsagePage 0xFF04`, Feature `0x06` 7 bytes).
- **Bước tiếp theo:**
  - Cắm dây USB-C chạy lại `vxe-cli probe --all-vxe --descriptor` ở chế độ **Wired (`3554:F58F`)** để kiểm chứng Report Descriptor và đọc pin/cấu hình qua dây.
  - Chuẩn bị **Phase 3**: hoàn thiện codec ghi (Write EEPROM `0x07` + read-back verify), auto-switch Wired <-> 2.4GHz, và xử lý Sleep/Wake.

### 2026-12-03 — Phiên #3 (tiếp tục): Xác thực giao thức CompX Read-Only trên Dongle `373B:1085`
- **Đã làm:**
  - Triển khai codec 17-byte CompX (`Report ID 0x08`, checksum `sum mod 256 == 0x55`) và lệnh read-only trong [vxe-protocol](../crates/vxe-protocol/src/lib.rs), [vxe-hid](../crates/vxe-hid/src/lib.rs), và [vxe-cli](../crates/vxe-cli/src/main.rs).
  - Unit test `cargo test -p vxe-protocol`: 3/3 pass.
  - Test thực tế `vxe-cli battery --raw` trên dongle `373B:1085`:
    - `Battery: 95%` (`0x5F`), `Voltage: 4088 mV` (`0x0FF8`), `Wired: false`, `Charging: false`, `Mouse: Online (awake)` (`0x03`).
    - Firmware version (`0x12`): `03.15` (`08 12 00 00 00 02 03 15 ... 21`).
  - Test thực tế `vxe-cli config --dump-eeprom` (`0x08` GetEEPROM `0x00..0xC0`):
    - Mọi bản ghi checksum `0x55` trong EEPROM đều pass (`crc_ok=true`, `col_crc=true`).
    - `Polling Rate (0x00)`: `1000 Hz` (`0x01`).
    - `DPI Stages (0x02 / 0x04 / 0x0C..0x4B)`: `1` stage active, Stage 1 = `1900 DPI` (`0x25`, `(raw + 1) * 50`), LED `#00D5FF`.
    - `LOD (0x0A)`: `0x01`, `Debounce (0xA9)`: `4 ms` (`0x04`), `MotionSync (0xAB)`: `0x01`, `AngleSnap (0xAF)`: `0x01`, `RippleCtrl (0xB1)`: `0x01`, `SleepTime (0xB7)`: `0x1E` (`30`).

### 2026-12-04 — Phiên #4: Hoàn thiện Phase 3 (Write + Read-back, Sleep/Wake) & Phase 4 (UI + System Tray)
- **Đã làm:**
  - Hoàn thiện `vxe-protocol` (`SetEeprom 0x07`, giới hạn vùng an toàn `0x00..=0xBC`, mã hóa/giải mã DPI 50..18000 bước 50, diff chỉ ghi vùng thay đổi). Unit tests `cargo test --workspace`: **6 passed; 0 failed**.
  - Hoàn thiện `vxe-hid` (`VxeDeviceManager` tự động chuyển Wired <-> 2.4GHz, cache pin/config khi chuột Sleep và tự đồng bộ lại khi Wake, `write_eeprom_verified` đọc lại kiểm chứng sau ghi).
  - Bổ sung các lệnh ghi an toàn vào `vxe-cli` (`set-polling`, `set-dpi`, `set-dpi-stages`, `set-debounce`, `set-lod`, `set-sleep`, `set-sensor`) và test thực tế trên dongle `373B:1085` (`set-debounce 5` rồi khôi phục `4`, đều verify read-back thành công).
  - Hoàn thiện backend [src-tauri/src/lib.rs](../src-tauri/src/lib.rs) với background polling 3s, sự kiện `device-snapshot`, System Tray (tooltip % pin, Refresh/Open/Quit, đóng cửa sổ thu gọn xuống tray) và giao diện đầy đủ 4 tab tại [ui/index.html](../ui/index.html) / [ui/styles.css](../ui/styles.css) / [ui/app.js](../ui/app.js).
  - Build ứng dụng thành công bằng `cargo tauri build --debug --no-bundle` tại `target\debug\vxe-control.exe`.
- **Bước tiếp theo:**
  - Cắm dây USB-C để probe & test end-to-end chế độ **Wired (`3554:F58F`)** (tự động chuyển mode và hiển thị trạng thái sạc).
  - Tiến tới **Phase 5**: Remap nút chuột / Macro, quản lý Profile & đóng gói bản release Windows (`.exe` / `.msi`) và Fedora Linux.

### 2026-12-10 — Phiên #5: Đưa lên GitHub, dựng môi trường Fedora `toolbox` & xác thực Wired/2.4GHz trên Linux
- **Đã làm:**
  - Chuẩn hóa quyền file (`644`/`755`), cập nhật [.gitignore](../.gitignore), tạo [README.md](../README.md), khởi tạo Git nhánh `main` và push lên GitHub.
  - Thiết lập môi trường build cô lập trên **Fedora 45** bằng `toolbox` (`vxe-dev`) với WebKitGTK 4.1, GTK3, `libayatana-appindicator`, `systemd-devel`, `hidapi-devel`, Rust và `tauri-cli` đặt trong `/opt/rust` của container.
  - Sửa tên udev rule từ `99-vxe-r1.rules` thành [linux/70-vxe-r1.rules](../linux/70-vxe-r1.rules) (chạy trước `73-seat-late.rules`) để `TAG+="uaccess"` cấp ACL `/dev/hidraw*` cho user thường trên Fedora.
  - Chạy `vxe-cli` & `cargo tauri dev` trên Fedora 45: dữ liệu 2.4GHz (`373B:1085`) hiển thị đầy đủ, System Tray hoạt động bình thường, và tự động chuyển sang `Wired USB-C` / `Charging` khi cắm dây (`3554:F58F`).
  - Đổi nhãn `"Start with Windows"` trong [ui/index.html](../ui/index.html) và [ui/app.js](../ui/app.js) thành `"Launch at Startup"` cho phù hợp đa nền tảng.
- **Bước tiếp theo:**
  - Bắt đầu **Phase 5**: Remap nút chuột / Macro (probe cấu trúc EEPROM keymap của SE+), quản lý Profile & Reset mặc định, và đóng gói bản release Windows / Fedora (`.rpm` / binary).
