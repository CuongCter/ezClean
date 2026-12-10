# ezClean

Ứng dụng desktop cho Windows 10/11 viết bằng Rust (egui), dùng để quét, thống kê và dọn dẹp an toàn.

## Tính năng

| Tab | Chức năng |
|---|---|
| 🏠 Tổng quan | Dung lượng ổ đĩa, RAM, tổng rác, số app, mục khởi động, app chạy ngầm, dịch vụ, tác vụ hẹn giờ, kèm gợi ý |
| 🗑 Dọn dẹp | %TEMP%, Windows\Temp, Prefetch, cache Chrome / Edge / Cốc Cốc / Brave / Opera / Firefox, Thùng rác. Quét xong mới xoá, xem chi tiết và bỏ chọn từng file |
| 📦 Ứng dụng | App desktop (Win32/MSI) và Microsoft Store: tìm kiếm, lọc, sắp xếp theo tên/dung lượng/ngày cài. Gỡ bằng trình gỡ chính thức, sau đó quét thư mục còn sót |
| 🚀 Khởi động | Mục Registry Run và thư mục Startup. Bật/tắt giống Task Manager (qua khoá StartupApproved), luôn bật lại được |
| 📊 Tiến trình | Gộp theo tên, RAM/CPU, đánh dấu app **chạy ngầm** (không có cửa sổ). Có thể kết thúc tiến trình, nhưng tiến trình quan trọng của Windows bị khoá |
| 🔧 Dịch vụ | Dịch vụ của bên thứ ba (có tuỳ chọn hiện cả của Windows): dừng/chạy, đổi Tự động / Thủ công / Vô hiệu hoá |
| ⏰ Tác vụ hẹn giờ | Tác vụ của bên thứ ba trong Task Scheduler: bật/tắt |

## Cài đặt

Chỉ cần chạy `ezClean-Setup.exe`. Lần đầu mở, app hiện hộp thoại **Cài ezClean vào máy**:

- Chép app vào `%LOCALAPPDATA%\Programs\ezClean` (không cần quyền Admin)
- Tạo biểu tượng ở **Start Menu** và (tuỳ chọn) **Desktop**
- Đăng ký vào **Cài đặt › Ứng dụng**, gỡ như app bình thường (`ezClean.exe --uninstall`)

Chạy file setup của bản mới hơn sẽ hiện **Cập nhật & mở** để thay bản đã cài. Muốn dùng bản portable thì bấm **Chạy luôn, không cài**.

## Nguyên tắc an toàn

- Không đi theo symlink/junction. Chỉ xoá file **nằm trong** thư mục gốc của từng hạng mục (có kiểm tra lại trước khi xoá).
- Temp: giữ lại file mới hơn 24 giờ. File đang bị khoá thì tự bỏ qua.
- Cache trình duyệt: chỉ xoá thư mục Cache / Code Cache / GPUCache. **Không** đụng cookie, mật khẩu, lịch sử.
- Mọi thao tác xoá, gỡ, kết thúc tiến trình, đổi dịch vụ đều phải xác nhận trước.
- Quét phần sót sau khi gỡ: chỉ đề xuất thư mục trùng đúng tên app/nhà phát hành, có danh sách tên cấm (Windows, Microsoft, Common Files...) và không bao giờ đề xuất thư mục mà app khác vẫn đang dùng. Không xoá registry.
- Windows Temp, Prefetch, dịch vụ và mục khởi động toàn máy cần quyền Admin. Nút **"Chạy với quyền Admin"** sẽ khởi động lại app qua UAC.

## Build

Cần có:

- Rust (toolchain `stable-x86_64-pc-windows-msvc`)
- Visual Studio Build Tools, workload **Desktop development with C++**

```powershell
cargo build --release
```

File chạy nằm ở `target\release\ezclean.exe` (một file duy nhất, không cần cài đặt).

> Nếu đường dẫn thư mục dự án quá dài (trên 260 ký tự), hãy đặt `CARGO_TARGET_DIR` về một đường dẫn ngắn, ví dụ `C:\build\ezclean`.

## Cấu trúc mã nguồn

```
src/
  main.rs       – khởi tạo cửa sổ, icon
  app.rs        – toàn bộ giao diện (egui)
  cleaner.rs    – quét/dọn Temp, Prefetch, cache trình duyệt, Thùng rác
  apps.rs       – liệt kê/gỡ ứng dụng, quét phần sót
  startup.rs    – mục khởi động cùng Windows
  processes.rs  – tiến trình, phát hiện chạy ngầm
  services.rs   – Windows Services
  tasks.rs      – Scheduled Tasks
  install.rs    – tự cài đặt / gỡ cài đặt, shortcut, đăng ký Apps & features
  icon_art.rs   – vẽ icon (dùng cho cửa sổ và icon nhúng trong exe qua build.rs)
  sysmon.rs     – RAM, ổ đĩa, tiến trình qua Win32 API
  jobs.rs       – chạy tác vụ nền không làm treo giao diện
  util.rs       – tiện ích: PowerShell, UAC, đường dẫn, định dạng
```
