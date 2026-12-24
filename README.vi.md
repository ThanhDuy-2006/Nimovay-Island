<div align="center">

<img src="src/assets/island-logo.png" width="96" height="96" alt="Nimovay Logo" />

# Nimovay

**Đảo nổi, Widget Kính lỏng, Lịch Âm/Google Calendar, Trình phát nhạc bản địa & Shell Windows 10 / 11**

[![Phiên bản](https://img.shields.io/badge/phi%C3%AAn%20b%E1%BA%A3n-1.0.3-0a84ff?style=for-the-badge)](https://github.com/ThanhDuy-Dev2006/Nimovay-Island/releases/tag/v1.0.3)
[![Trang giới thiệu](https://img.shields.io/badge/Trang%20gi%E1%BB%9Bi%20thi%E1%BB%87u-Xem%20t%C3%ADnh%20n%C4%83ng-10b981?style=for-the-badge)](https://thanhduy-dev2006.github.io/Nimovay-Island/)
[![Nền tảng](https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078d4?style=for-the-badge&logo=windows)](https://github.com/ThanhDuy-Dev2006/Nimovay-Island)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-ffc131?style=for-the-badge&logo=tauri&logoColor=111)](https://v2.tauri.app/)
[![Giấy phép](https://img.shields.io/badge/Gi%E1%BA%A5y%20ph%C3%A9p-GPL--3.0--only-6366f1?style=for-the-badge)](LICENSE)

<p>
  <a href="README.md">English</a> &nbsp;·&nbsp; <strong>Tiếng Việt</strong> &nbsp;·&nbsp; <a href="https://thanhduy-dev2006.github.io/Nimovay-Island/"><strong>Trang giới thiệu sản phẩm</strong></a>
</p>

<br />

<img src="docs/screenshots/hero-desktop.png" width="100%" alt="Giao diện Desktop Nimovay — Đảo nổi, Widget Kính lỏng & Thanh ứng dụng nổi" />

</div>

---

## Tải về nhanh

| Gói phát hành | Liên kết tải trực tiếp | Ghi chú |
| :--- | :--- | :--- |
| **Bộ cài đặt Windows x64** | [**Nimovay_1.0.3_x64-setup.exe**](https://github.com/ThanhDuy-Dev2006/Nimovay-Island/releases/latest/download/Nimovay_1.0.3_x64-setup.exe) | Khuyên dùng — cài đặt NSIS đầy đủ Start Menu & DLL Kính Taskbar |
| **Bản chạy ngay Portable** | [**Nimovay.exe**](https://github.com/ThanhDuy-Dev2006/Nimovay-Island/releases/latest/download/Nimovay.exe) | Mở dùng ngay không cần cài ([Chi tiết & mã SHA-256](https://github.com/ThanhDuy-Dev2006/Nimovay-Island/releases/tag/v1.0.3)) |

> [!NOTE]
> Bản mã nguồn mở chưa ký số — nếu Windows SmartScreen hiện cảnh báo, chọn **More info → Run anyway**.

---

## Giao diện thực tế

<table>
  <tr>
    <td width="50%" align="center">
      <strong>Đảo nổi &amp; Linh vật tương tác</strong><br />
      <img src="docs/screenshots/dynamic-island.png" width="100%" alt="Đảo nổi Nimovay ở trạng thái thu gọn và mở rộng" />
    </td>
    <td width="50%" align="center">
      <strong>Trung tâm điều khiển Kính lỏng &amp; Thanh ứng dụng nổi</strong><br />
      <img src="docs/screenshots/control-center-dock.png" width="100%" alt="Control Center và Floating Dock Liquid Glass" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>Nimovay Music Studio</strong><br />
      <img src="docs/screenshots/music-studio.png" width="100%" alt="Trình phát nhạc Nimovay Music Studio" />
    </td>
    <td width="50%" align="center">
      <strong>Cài đặt &amp; Quản lý chủ đề Desktop</strong><br />
      <img src="docs/screenshots/settings-dashboard.png" width="100%" alt="Giao diện Cài đặt Nimovay" />
    </td>
  </tr>
</table>

<details>
<summary><strong>4 Bộ chủ đề tích hợp sẵn (Rừng Xanh · Saiya · Robot · Pastel Bloom)</strong></summary>
<br />
<table>
  <tr>
    <td width="25%" align="center"><img src="src/themes/rung_xanh/preview.jpg" width="100%" alt="Chủ đề Rừng Xanh" /><br /><sub>Rừng Xanh</sub></td>
    <td width="25%" align="center"><img src="src/themes/goku/preview.jpg" width="100%" alt="Chủ đề Saiya" /><br /><sub>Saiya</sub></td>
    <td width="25%" align="center"><img src="src/themes/robot/preview.jpg" width="100%" alt="Chủ đề Robot" /><br /><sub>Robot</sub></td>
    <td width="25%" align="center"><img src="src/themes/pastel_bloom/preview.jpg" width="100%" alt="Chủ đề Pastel Bloom" /><br /><sub>Pastel Bloom</sub></td>
  </tr>
</table>
</details>

---

## Tính năng chính (`v1.0.3`)

- **Mới trong `v1.0.3` (Ổn định khởi động/Taskbar, Zero-Secret & Dự phòng đám mây kép):**
  - **Giữ nguyên Tự khởi động cùng Windows khi nâng cấp:** Bộ cài NSIS giữ lại `HKCU\...\Run\Nimovay` và `StartupApproved` khi cài đè nâng cấp (`$UpdateMode <> 1`), đồng thời tự sửa đường dẫn `.exe` cũ khi mở app.
  - **Ổn định Ẩn Taskbar & Kính Taskbar:** Phục hồi ngay khi thoát toàn màn hình, tự bật lại khi Windows xóa cờ `ABS_AUTOHIDE`, áp dụng trực tiếp từ Cài đặt chống xung đột, ghi đĩa ngay các tùy chọn hệ thống và thêm nút tắt nhanh *Ưu tiên hiệu năng*.
  - **Binary không chứa secret & dự phòng kép Cloudflare Workers:** `build.rs` không bao giờ nhúng khóa bí mật vào app. OAuth Google Tasks/Calendar và AI Copilot tự động chuyển đổi Primary → Backup Cloudflare Workers (đa model Gemini + tìm web thời gian thực).
- **Công cụ nhanh, Hi-Fi UI & Chống giật lag toàn diện:**
  - **Xem nhanh `Space` (Quick Look), Chuyển đổi tệp offline, Kéo thả OLE 2 chiều & Chụp màn hình tích hợp:** Nhấn `Space` trong File Explorer/Desktop để xem nhanh ảnh/văn bản/thumbnail không cướp focus, chuyển định dạng Ảnh/Âm thanh/Video/PDF offline ngay trên Khay tệp, kéo thả OLE `DoDragDrop` 2 chiều và chụp vùng/cửa sổ/toàn màn hình vào Clipboard + Khay tệp.
  - **Giữ màn hình sáng (Keep Awake) & Widget nhẹ luôn hoạt động khi Fullscreen:** Giữ màn hình/hệ thống tỉnh táo qua `SetThreadExecutionState` kèm hẹn giờ tắt (`30/60/120` phút) và tự tạm dừng khi pin yếu (`<= 20%`); các widget Thời gian, Lịch & Checklist/Ghi chú liên kết Google Tasks (`memo_checklist`, `notes_glass`) tiếp tục hoạt động ngay cả khi mở app toàn màn hình.
  - **Giao diện Settings & Music Hi-Fi, Làm mềm vòng lặp Video GPU & Kiến trúc Async chống lag:** Thẻ đổi Hình nền riêng không làm mất widget hiện tại, Music Hi-Fi than ấm/kem/cam đồng kèm bìa lớn & thao tác playlist trực tiếp, pha trộn GPU 160ms làm mềm khớp lặp video nền, cùng hàng đợi Semaphore thumbnail & tối ưu WebView2 (`--renderer-process-limit=3`).

- **Đảo nổi (`11` Chế độ + Ngủ thông minh):** Nhạc & Lời đồng bộ, Hôm nay & Lịch biểu, Thời tiết GPS (`13` hiệu ứng trời), Tiện ích Đôi, Pomodoro, Nhắc uống nước, Khay tệp & Clipboard (Chữ / Mã màu `#RRGGBB` / Ảnh / QR), Việc cần làm & Google Tasks, Giờ cầu nguyện và Trợ lý AI.
  - Vỏ SVG tai thỏ uốn cong chữ S hoặc viên thuốc `999px` (`55%–150%`), chế độ gọn `Capsule Idle`, hệ thống biểu cảm linh vật 5 tầng (chạm/nháy đúp & đồng bộ đa màn), tự ngủ hoàn toàn trang đang tắt (`0` timer/polling nền), thu gọn chiều rộng khi tắt sóng nhạc, chấm báo Camera/Mic và hỗ trợ đa màn hình (`notch_2..4`).
- **Bộ giao diện Kính lỏng (`16` Widget + Control Center + Thanh ứng dụng nổi):**
  - `16` **Widget Kính lỏng** (`glass_strip` 4-trong-1, `weather_hero`, `prayer_times` thiên văn offline, `notes_glass`, `vinyl_media`, `water_ring`, `calendar_agenda`...) + `3` bố cục mẫu, chỉnh độ đậm nền `0%–100%` (trong suốt `0%`) & `12` bộ phối màu.
  - **Trung tâm điều khiển:** `24` nút điều khiển thật (Wi-Fi, Bluetooth âm thanh, Hotspot, Chiếu màn hình, Độ sáng WMI/DDC/Gamma, Mixer âm lượng từng app WASAPI, **Yên lặng Nimovay**), tùy chỉnh bố cục v2 và tùy chọn **Acrylic Windows 11 thật** (`quickPanelNativeAcrylic`).
  - **Thanh ứng dụng nổi (Deck):** Thanh ứng dụng bo `24px` đồng bộ ghim Taskbar Windows, Downloads Stack, Thùng rác và cụm trạng thái gọn bên phải (Wi-Fi, Âm lượng, Tìm kiếm, Pin, Giờ/Ngày, CPU/RAM tùy chọn) theo từng màn hình.
- **Lịch Âm/Dương Việt Nam & Đồng bộ 2 chiều Google Calendar + Tasks:** Lịch Âm múi giờ UTC+7 (`smart_calendar`, tháng nhuận & tiết khí), tự động đồng bộ 2 chiều Google Calendar (mở app, bật màn hình, mỗi 90s & ngay khi sửa, chống OOM & chống trùng sự kiện), cùng sửa/hoàn thành Google Tasks trực tiếp ngay trên Widget Desktop & Đảo nổi.
- **Nimovay Music Studio Workbench:** Trang cài đặt âm nhạc chia tab, đồ thị Equalizer 10 dải, hồ sơ nghệ sĩ, nhớ vị trí *Tiếp tục nghe* độc lập từng bài qua khởi động lại, màn Đang phát kèm lời bấm-để-tua, khám phá SoundCloud, cache đĩa 128 MB và tự chuyển nguồn `"auto"` giữa Nimovay Music và trình duyệt/ứng dụng Windows.
- **Desktop Widgets (`49+` loại, `13` lựa chọn) & Hình nền Video đa màn hình:** `33` widget cổ điển/không khung + `16` widget Kính lỏng, `4` chủ đề trọn bộ + `9` bộ sưu tập chỉ widget đồng bộ 2 màn không đổi hình nền, chọn nhiều widget sửa cỡ `S/M/L`/màu/độ đậm hàng loạt có hoàn tác, khóa lớp `HWND_BOTTOM`, hình nền ảnh tĩnh (`IDesktopWallpaper`) hoặc **video D3D11/Media Foundation** dùng chung bộ giải mã & tự dừng tức thì khi mở app toàn màn hình.
- **Kính Taskbar (`TapHost.v3`), Ẩn Taskbar an toàn đa màn & Cập nhật ký số:** `4` kiểu Kính Taskbar tự phục hồi sau tắt/bật màn hình, `3` chế độ ẩn Taskbar gồm **Ẩn hoàn toàn · an toàn đa màn** (tránh lỗi hộp thoại AppBar Windows 11 khi ngắt màn hình rời), trình cập nhật trong app xác minh Ed25519 + SHA-256 (tách Portable rollback & NSIS), **Quick Search** (`Ctrl+1..5`), **Rail**, **App Grid**, **Overview**, **Scene**, **4 Góc nóng**, gửi tệp Wi-Fi QR, CSP chặn `eval`, DPAPI & PKCE `S256`.

---

## Thông số tiêu thụ tài nguyên (RAM / CPU / GPU)

Đo thực tế trên toàn cây tiến trình (**Intel Core i5-12450HX · 20 GB RAM · Intel UHD + RTX 3050 6GB · Windows 11 Build 26300**):

| Chế độ hoạt động | CPU (Hệ thống) | RAM (Private Bytes / Working Set) | GPU VRAM (Dedicated / Shared) | GPU Engine |
| :--- | :--- | :--- | :--- | :--- |
| **Chế độ nghỉ / Ảnh tĩnh (Nimovay + Widgets)** | `~0.3% – 0.5%` | `~196 – 225 MB` | `~20 MB` / `—` | `VideoDecode 0%` |
| **Đang phát nhạc (Nimovay Music bản địa)** | `~0.6%` (`0.2%` khi dừng) | `~200 – 240 MB` | `~20 MB` / `—` | `VideoDecode 0%` |
| **Giải mã Video 1080p (1 màn hình, 30 FPS)** | `~0.43%` | `~132 MB` | `~56 MB` / `—` | `VideoDecode ~8.9%` |
| **Video 1080p 2 màn (Shared Decoder)** | `~0.47%` (*giảm `52%` CPU*) | `~152 MB` (đỉnh `212 MB`) | Dùng chung texture D3D11 | Giải mã phần cứng |
| **Chạy thực tế 2 màn (`1920×1080` + `1536×864`)**<br/>*Đảo nổi + Widgets + Hình nền Video (`9` tiến trình)* | **`~1.25%` TB** | **`~512 MB` PB / `~484 MB` WS**<br/>*(`Nimovay.exe` `~186–216 MB`, WebView2 `~300 MB`)* | **`~188 MB` / `~54 MB`** | `3D ~1.0–3.6%` · `Copy ~1.9–4.7%`<br/>`VideoDecode ~7.0–10.8%` |
| **Tự nghỉ khi Fullscreen / Chơi Game** | `~0.08%` | Tạm dừng Video & WASAPI | Tạm dừng giải mã | `VideoDecode 0%` |

**Cơ chế tối ưu tài nguyên tích hợp:**
- **Ngủ thông minh từng trang tai thỏ:** Trang nào tắt sẽ không tạo timer, không polling nền, không nạp file dữ liệu và không render DOM (`0%` tài nguyên nền).
- **Giải mã Video phần cứng dùng chung:** Khi chạy hình nền động đa màn hình, chỉ dùng 1 pipeline Media Foundation + D3D11 (`-52%` CPU so với giải mã rời) và tự ngắt xuống `~0.08%` CPU ngay khi mở app toàn màn hình/phóng đại.
- **Định tuyến phổ âm thanh theo nhu cầu:** Gói phổ nhạc tần số cao (`island-audio-vis`) chỉ gửi tới các cửa sổ đang bật hiển thị, bỏ qua Dock, Rail, Control Center và các lớp phủ đang ẩn.
- **Tối ưu RAM WebView2 sâu:** Cấu hình renderer hợp lý (`--renderer-process-limit=3`), mức nhớ thấp `ICoreWebView2_19` cho cửa sổ ẩn khi nghỉ, tự dọn overlay ẩn sau 45s và cache đĩa có giới hạn.

---

## Phím tắt & Biên dịch

| Tổ hợp phím | Chức năng |
| :--- | :--- |
| `Ctrl + Space` / `Ctrl + Alt + C` | Bật/tắt **Quick Search** (`Ctrl+1..5`) / **Trung tâm điều khiển** |
| `Ctrl + Shift + Space` / `Ctrl + ↑` | Bật/tắt **App Grid** / **Tổng quan cửa sổ (Virtual Desktops)** |
| `Alt + C` / `Alt + S` / `Ctrl + Alt + N` | Hút màu màn hình / Chụp cửa sổ hiện tại / Thêm nhanh Việc cần làm |

Tự biên dịch từ mã nguồn (**Windows 10/11 x64**, Node.js 18+, Rust Edition 2024, VS C++ Build Tools + Windows SDK `10.0.26100.0`):

```powershell
git clone https://github.com/ThanhDuy-Dev2006/Nimovay-Island.git && cd Nimovay-Island
npm install
$env:NIMOVAY_SKIP_LOCAL_ENV = "1"
npm run tauri build
```

> Bản công khai không nhúng khóa OAuth. Để đồng bộ Google Tasks & Google Calendar 2 chiều, nạp tệp `client_secret.json` của bạn trong **Cài đặt**. YouTube Music và karaoke đồng bộ từng từ chạy trực tiếp không cần đăng nhập (tuỳ chọn đăng nhập YouTube Music mở cửa sổ WebView2 cách ly hoặc dán Cookie, lưu mã hóa DPAPI trên máy); đăng nhập SoundCloud dùng luồng trình duyệt MotlySCL OAuth (`motlysuana.org`).

---

## Tham khảo & Ghi công

- Tham khảo ứng dụng nhạc **[MotlySCL](https://github.com/motly-suana/MotlySCL)** của tác giả **Motlysuana** — https://github.com/motly-suana/MotlySCL (`GPL-3.0`, [THIRD_PARTY_NOTICES_MOTLY.md](THIRD_PARTY_NOTICES_MOTLY.md) & [src/music-licenses.txt](src/music-licenses.txt)).
- Tham khảo YouTube Music & Karaoke đồng bộ từng từ **[ytm-rs](https://github.com/grapedjuice/ytm-rs)** của tác giả **grapedjuice** — https://github.com/grapedjuice/ytm-rs (`GPL-3.0-only`, [src/music-licenses.txt](src/music-licenses.txt)).
- Tham khảo công cụ Quick Look / Chuyển đổi tệp **[PixelPerch](https://github.com/Rover1218/PixelPerch)** của tác giả **Rover1218** (`MIT`, [THIRD_PARTY_NOTICES_PIXELPERCH.md](THIRD_PARTY_NOTICES_PIXELPERCH.md)).
- Ghi công Kính Taskbar: [THIRD_PARTY_NOTICES_TASKBAR.md](THIRD_PARTY_NOTICES_TASKBAR.md) · **Giấy phép:** [`GPL-3.0-only`](LICENSE).
- Tác giả & bảo trì: [ThanhDuy-Dev2006](https://github.com/ThanhDuy-Dev2006) · [Báo lỗi / Đề xuất](https://github.com/ThanhDuy-Dev2006/Nimovay-Island/issues)
