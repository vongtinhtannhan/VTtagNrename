# Kế hoạch thiết kế lại giao diện & điều hướng — Tag & Rename

Ngày: 2026-11-27 · Phạm vi: `app/src/ui_*.rs`, `dlg_*.rs`, `dialogs.rs`, `options_ui.rs`, `web_ui.rs`
Trạng thái: **kế hoạch** (chưa triển khai). Ảnh hiện trạng: `app/shots/vi.png`.

---

## 1. Hiện trạng — vì sao khó dùng

Đánh giá dựa trên mã nguồn và ảnh chụp giao diện hiện tại (1320×820).

| # | Vấn đề | Nơi trong mã | Ảnh hưởng |
|---|--------|--------------|-----------|
| 1 | **Thanh công cụ quá tải**: 25 nút biểu tượng + 6 nút chế độ lọc + 5 nút định dạng số bài trên *một* hàng `horizontal_wrapped` → luôn tràn thành 2 hàng; nhiều biểu tượng là ký tự Unicode mơ hồ (▬, 🗋, ⇅) hoặc không hiện được. | `ui_menus.rs::toolbars` | Người dùng không đoán được nút nào làm gì; phải rê chuột từng nút. |
| 2 | **Một lệnh – bốn chỗ, không nhất quán**: menu, thanh công cụ, menu chuột phải, phím tắt đều liệt kê lại; menu *Công cụ* trộn tra cứu mạng + số bài + ảnh bìa + đổi đuôi tệp. | `ui_menus.rs::menus/tools_menu`, `ui_list.rs` | Khó tìm, khó nhớ chỗ. |
| 3 | **Luồng việc chính bị giấu ở đáy**: 3 việc cốt lõi (Đổi tên / Sửa thẻ nhiều tệp / Lấy thẻ từ tên) nằm trong "thanh tùy chọn" dưới cùng (F4/Ctrl+F4/Shift+F4), cao 230px, có thể bị tắt bằng F8. | `ui_panels.rs::options_bar` | Người mới không biết app làm được gì. |
| 4 | **Hai mô hình chọn tệp**: "tô sáng" và "đánh dấu ô" (tùy chọn *Dùng ô đánh dấu*). Lệnh dùng tập này hay tập kia tùy chế độ; ghi chú trong giao diện phải giải thích "chọn (tức là đánh dấu)". | `app.rs::selection`, `ui_main.rs::handle_keys` | Lưu nhầm/không lưu vì chọn sai tập. |
| 5 | **Sửa thẻ ở 3 nơi**: cửa sổ *Sửa thẻ* (F5, nổi), cửa sổ *Sửa thẻ các tệp đã chọn* (Ctrl+F5), thẻ *Sửa thẻ nhiều tệp* ở đáy — mỗi nơi một bố cục. | `dlg_tag.rs`, `ui_panels.rs::multi_tab` | Trùng lặp, dễ lạc. |
| 6 | **Hộp thoại không chặn (non‑modal)**: bấm vào danh sách/cây thư mục khi đang mở hộp thoại vẫn được → trước đây gây crash (đã sửa bằng cách tự đóng hộp thoại khi danh sách đổi). | `egui::Window` ở mọi `dlg_*` | Trạng thái khó đoán. |
| 7 | **Panel ảnh bìa luôn chiếm 210px** bên phải kể cả khi không cần. | `ui_main.rs::draw` | Bảng tệp hẹp, cột bị cắt ("Năm" ở ảnh). |
| 8 | **Phím tắt lệch thói quen**: Ctrl+S = *phát nhạc* (không phải lưu), F2/F6 trùng, chức năng chính chỉ có phím F. | `ui_main.rs::handle_keys` | Người dùng bấm Ctrl+S để lưu → mở trình phát. |
| 9 | **Màu nền cả dòng** (xanh = có thẻ, hồng = không thẻ) gây nhiễu; bị tắt hoàn toàn ở giao diện tối. | `ui_list.rs` | Khó đọc, mất thông tin ở chế độ tối. |
| 10 | **Không có màn hình chào**: lần đầu chỉ có dòng chữ giữa màn hình. | `ui_list.rs::file_list` | Người mới không biết bắt đầu. |

## 2. Mục tiêu & nguyên tắc

1. **Một luồng rõ ràng**: *Chọn thư mục → chọn tệp → chọn việc (Sửa thẻ / Đổi tên / Lấy thẻ từ tên / Tra album) → xem trước → Áp dụng.*
2. **Mỗi lệnh có một "nhà" chính** (menu), các nơi khác chỉ là lối tắt.
3. **Xem trước ngay trong bảng** thay cho hộp thoại xem trước.
4. **Một mô hình chọn tệp**: tô sáng = đã chọn. Ô đánh dấu chỉ là cách hiển thị khác của cùng tập.
5. **Tiếng Việt mặc định**, nhãn có chữ (không chỉ biểu tượng), phím tắt theo thói quen Windows.
6. Không phá vỡ dữ liệu người dùng: `settings.json`, mẫu đổi tên, tác vụ giữ nguyên.

## 3. Bố cục mới (wireframe)

```
┌──────────────────────────────────────────────────────────────────────────────────┐
│ Tệp  Sửa  Xem  Thẻ  Ảnh bìa  Đổi tên  Danh sách phát  Công cụ  Trợ giúp          │ ← menu đã tổ chức lại
├──────────────────────────────────────────────────────────────────────────────────┤
│ [📂 Mở] [⟳]  C: › Music › Album A   [☐ Thư mục con]     🔍 [Tìm/lọc trong danh sách…]│ ← thanh điều hướng (1 hàng)
├──────────────────────────────────────────────────────────────────────────────────┤
│  ( Sửa thẻ | Đổi tên | Lấy thẻ từ tên | Tra album )        Đã chọn 12 tệp · Bỏ chọn │ ← chọn CHẾ ĐỘ + thanh vùng chọn
├───────────────┬───────────────────────────────────────────┬──────────────────────┤
│ ★ Yêu thích   │ ☐ Tên tệp          Nghệ sĩ   Tên bài  …   │  BẢNG KIỂM (Inspector)│
│ 🕘 Gần đây     │ ☑ 01 A - B.mp3     A         B            │  ┌──────────┐         │
│ ─────────     │ ☑ 02 A - C.mp3     A         C            │  │ ảnh bìa  │ Thay/Xóa │
│ 🖴 C:\         │   ⚠ untitled.mp3   —         —            │  └──────────┘         │
│  └ Music      │                                           │  Nghệ sĩ  [A        ] │
│    └ Album A  │  (chế độ Đổi tên: thêm cột "Tên mới"      │  Album    [(nhiều…) ] │
│               │   tô màu dòng sẽ đổi / lỗi)               │  Năm      [2019     ] │
│               │                                           │  …  [Thêm trường ▾]   │
│               │                                           │ ───────────────────── │
│               │                                           │ [Hoàn tác]  [💾 Lưu 12]│ ← nút chính theo chế độ
├───────────────┴───────────────────────────────────────────┴──────────────────────┤
│ Sẵn sàng · 120 tệp · 12 đã chọn · MP3 320 kbps 3:18                 [Ngôn ngữ ▾] │
└──────────────────────────────────────────────────────────────────────────────────┘
```

**Bảng kiểm (Inspector) bên phải thay đổi theo chế độ:**

| Chế độ | Nội dung panel phải | Cột thêm trong bảng | Nút chính |
|--------|--------------------|--------------------|-----------|
| Sửa thẻ | 1 tệp: mọi trường + ảnh bìa (thay cửa sổ F5). Nhiều tệp: giá trị chung, trường khác nhau hiện *(nhiều giá trị)*; sửa trường nào thì chỉ trường đó được ghi (thay Ctrl+F5 + thẻ "Sửa thẻ nhiều tệp"). | — (dòng có thay đổi chưa lưu in nghiêng + chấm) | **Lưu N tệp** (Ctrl+S) |
| Đổi tên | Mẫu tên + nút chèn biến, kiểu chữ, thay khoảng trắng, mẫu đã lưu. | **Tên mới** (xem trước trực tiếp; đỏ = lỗi/trùng/thiếu thẻ) | **Đổi tên N tệp** |
| Lấy thẻ từ tên | Mẫu phân tích + biến. | Các cột giá trị sẽ ghi | **Ghi thẻ N tệp** |
| Tra album | Ô tìm Nghệ sĩ/Album/Năm, danh sách album, ảnh bìa, trường sẽ ghi. | **Bài trong album** (ghép theo thứ tự) | **Ghi thông tin album** |

## 4. Tổ chức lại menu

| Menu | Gồm (lấy từ menu cũ) |
|------|----------------------|
| **Tệp** | Mở thư mục, Gần đây ▸, Yêu thích ▸, — , Phát tệp / Phát tệp đã chọn, Sao chép tới…, Di chuyển tới…, Xóa, — , Tùy chọn…, Thoát |
| **Sửa** | Chọn tất cả / Bỏ chọn / Đảo, Tìm…, Sao chép thẻ / Dán thẻ / Dán vào tệp đã chọn, Đưa tệp lên/xuống, **Hoàn tác** |
| **Xem** | Cây thư mục, Bảng kiểm, Thư mục con, Danh sách phẳng, Mở rộng/Thu gọn thư mục, Cột…, Sắp xếp ▸, Lọc theo loại thẻ ▸, Làm mới, Giao diện tối, Cỡ chữ, **Ngôn ngữ ▸** |
| **Thẻ** | Số bài ▸ (định dạng x/0x/00x/xx/xx, Tự điền), Chép/Hoán đổi trường…, Bỏ khoảng trắng ▸, Công cụ Nghệ sĩ ▸, Đồng bộ ID3v1↔ID3v2…, Xóa thẻ…, Danh sách thể loại… |
| **Ảnh bìa** | Gắn ảnh thư mục vào tệp, Trích ảnh ra thư mục, Xóa ảnh thư mục, Thu nhỏ ảnh (tệp/thư mục)… |
| **Đổi tên** | Chế độ Đổi tên, Đổi tên thư mục… (F7), Sửa tên tệp (F2), Tác vụ ▸ + Quản lý tác vụ…, Đổi đuôi .mp4→.m4a/.m4b |
| **Danh sách phát** | (giữ nguyên) |
| **Công cụ** | Tra album trên mạng / theo độ dài bài, Xuất/Nhập thẻ… |
| **Trợ giúp** | Phím tắt (F1), **Bảng lệnh (Ctrl+K)**, Giới thiệu |

Thanh công cụ còn **≤ 8 nút có chữ**: Mở · Làm mới · | · Thư mục con · | · Chế độ (4 nút phân đoạn) — các lệnh còn lại vào menu, menu chuột phải và **Bảng lệnh (Ctrl+K)**: ô tìm kiếm mọi lệnh bằng tiếng Việt (không dấu cũng tìm được: "doi ten" → "Đổi tên").

## 5. Phím tắt đề xuất

| Phím | Cũ | Mới |
|------|----|-----|
| Ctrl+S | Phát tệp đã chọn | **Lưu thẻ** (chế độ Sửa thẻ) / **Áp dụng** chế độ hiện tại |
| Ctrl+Enter | — | Áp dụng (Đổi tên / Ghi thẻ) |
| Ctrl+P | Phát tệp | Phát tệp đã chọn |
| F2 | Sửa tên tệp | (giữ) |
| F4 / Ctrl+F4 / Shift+F4 | Đổi thẻ dưới | Ctrl+1…4 chọn chế độ (giữ F4… làm bí danh) |
| Ctrl+K | — | Bảng lệnh |
| Ctrl+L | — | Ô địa chỉ / tìm |
| Esc | — | Đóng hộp thoại / bỏ thay đổi chưa lưu (có hỏi) |

⚠️ Đổi Ctrl+S là **thay đổi hành vi** — cần xác nhận với người dùng; có thể thêm tùy chọn "Phím tắt kiểu cũ".

## 6. Lộ trình triển khai

### Giai đoạn 0 — Sửa nhanh ✅ (xong 2026-11-27, ảnh: `app/shots/phase0.png`)
- [x] Thanh công cụ một hàng (`ui_menus.rs::toolbars`): Mở · Làm mới | Sửa thẻ · Sửa nhiều tệp · Đổi tên tệp · Đổi tên thư mục | Phát · Tra album · **⋯ Thêm** (`more_menu`); bên phải: Thư mục con · Phẳng · Lọc ▾ (`mode_combo`) · ⚙. Cửa sổ < 1150px chỉ hiện biểu tượng.
- [x] Màn hình chào (`ui_list.rs::welcome`): nút **Mở thư mục**, *Thư mục gần đây*, *Yêu thích*, gợi ý kéo‑thả; thư mục rỗng có nút "Tìm cả trong thư mục con".
- [x] Hộp thoại chặn (`ui_main.rs::blocking_dialog`): mọi panel bị `ui.disable()` (mờ, không bấm được) khi có hộp thoại mở, trừ Tìm/Phím tắt/Giới thiệu; kéo‑thả cũng bị bỏ qua.
- [x] Thanh vùng chọn (`ui_list.rs::selection_bar`): "Đã chọn N / M tệp" + Chọn tất cả / Bỏ chọn / Đảo + số tệp bị lọc ẩn.
- [x] Panel ảnh bìa tự ẩn khi cửa sổ < 1100px; có nút ✕ để ẩn.
- [x] Biểu tượng trạng thái ⊘ (không thẻ) và ↓ (bitrate thấp) ở cột đầu, cả giao diện tối; màu nền dòng mặc định tắt cho người dùng mới (`use_colors: false`).

### Giai đoạn 1 — Bảng kiểm ✅ (xong 2026-11-27, ảnh: `app/shots/phase1.png`)
- [x] Panel phải `ui_inspector.rs` (`App::insp`): 1 tệp ↔ nhiều tệp; trường khác nhau có dấu **≠** và để trống với gợi ý *(nhiều giá trị)*; chỉ trường đã sửa (chữ đậm, nút ↺ hoàn tác) được ghi — 1 tệp qua `save_changes`, nhiều tệp qua `multi_save` (có tùy chọn kiểu chữ trong menu ⋯).
- [x] Thay đổi chưa lưu **gắn với tệp đã sửa**: đổi vùng chọn thì panel giữ nguyên và hiện thanh "Lưu các thay đổi / Bỏ thay đổi" (có test `edits_stay_with_their_files`).
- [x] Đã xóa cửa sổ *Sửa thẻ* (F5), *Sửa thẻ các tệp đã chọn* (Ctrl+F5) và thẻ *Sửa thẻ nhiều tệp* ở thanh dưới. F5 / Enter / nhấp đúp / Ctrl+F5 / Ctrl+F4 nay mở Bảng kiểm và đặt con trỏ vào ô đầu. **Ctrl+Enter** = Lưu. ◀ ▶ = lưu rồi sang tệp trước/sau.
- [x] Ảnh bìa của tệp **luôn hiện ở đầu Bảng kiểm** (mọi thẻ); bấm vào ảnh để mở thẻ *Ảnh bìa* và sửa. Nhiều tệp: hiện ảnh của tệp đầu, có dấu ≠ nếu ảnh các tệp khác nhau (`ui_inspector.rs::inspector_cover`).
- [x] Ảnh bìa (tệp + thư mục) chuyển vào thẻ *Ảnh bìa* của panel (thay panel ảnh bìa cũ); nhiều tệp: gắn/xóa ảnh cho tất cả; kéo thả ảnh khi đang mở thẻ Ảnh bìa = gắn ảnh.
- [x] Một mô hình chọn: chỉ còn `highlighted`; ở chế độ ô đánh dấu, bấm vào dòng = bật/tắt dòng đó (không xóa các dòng đã chọn). Bỏ lệnh Ctrl+Alt+A/N.

### Giai đoạn 2 — Chế độ & xem trước trong bảng ✅ (xong 2026-11-27, ảnh: `app/shots/phase2_rename.png`, `phase2_album.png`)
- [x] Thanh chế độ trên bảng (`ui_modes.rs::mode_bar`): **✎ Sửa thẻ · Ab Đổi tên · ⇢ Lấy thẻ từ tên · 🌐 Tra album**; `Settings.mode: Mode` (lưu lại). Phím Ctrl+1…4; F5→Sửa thẻ, F4→Đổi tên, Shift+F4→Lấy thẻ, F9/F10→Tra album. **Ctrl+Enter** = nút chính của chế độ.
- [x] Panel phải đổi theo chế độ (`side_panel`): Sửa thẻ = Bảng kiểm; Đổi tên / Lấy thẻ = ô mẫu + lịch sử + Trình soạn mẫu, nút chèn biến, kiểu chữ, tóm tắt "N tệp sẽ…, M lỗi" và nút áp dụng; Tra album = toàn bộ cửa sổ tra cứu cũ (`web_ui.rs::album_panel`). Mỗi chế độ nhớ độ rộng panel riêng. F8 ẩn/hiện panel.
- [x] Cột xem trước "→ …" ngay sau cột đầu (`Preview`, cache theo khóa: chế độ + mẫu + tùy chọn + vùng chọn + `data_rev`): *Tên mới* (đỏ = không có thẻ / trùng tên trong vùng chọn / quá 259 ký tự; cam = đã có tệp, sẽ thêm (1)); các trường lấy từ tên (xám = giống thẻ hiện tại); *Bài trong album* (cam = lệch thời lượng > 5 giây). Rê chuột để xem lý do.
- [x] Đã bỏ thanh dưới (Đổi tên / Lấy thẻ), hộp thoại *Xem trước khi đổi tên* và *Lấy thẻ - Xem trước*, cửa sổ *Tra album*. Thứ tự ghép bài album = thứ tự trong danh sách (sắp xếp bảng để đổi), thay cho nút ▲▼.
- [x] Đối số `--mode tags|rename|parse|album` (dùng với `--screenshot`).

### Giai đoạn 3 — Khả năng khám phá & hiệu năng ✅ (xong 2026-11-27, ảnh: `app/shots/phase3_palette.png`)
- [x] **Một danh sách lệnh** `commands.rs` (`Cmd`, `Menu`, `all()`, `App::run_cmd`, `App::cmd_enabled`): menu, nút "⋯ Thêm" và Bảng lệnh đều dựng từ đây; lệnh không chạy được thì mờ đi.
- [x] **Bảng lệnh Ctrl+K**: gõ tên lệnh, **không cần dấu** ("doi ten" → "Đổi tên"), ↑ ↓ Enter Esc.
- [x] **Menu tổ chức lại** đúng mục 4: Tệp · Sửa · Xem · Thẻ · Ảnh bìa · Đổi tên · Danh sách phát · Công cụ · Trợ giúp (menu *Tùy chọn* và *Tác vụ đổi tên* cũ đã gộp vào Tệp/Xem/Đổi tên).
- [x] **Hoàn tác sửa thẻ**: mọi lần lưu thẻ (Bảng kiểm, lấy thẻ từ tên, tra album, công cụ số bài/hoán đổi/…) đều nhớ giá trị cũ; một thao tác trên nhiều tệp = một bước; giữ 30 bước. **Ctrl+Z** hoàn tác việc mới nhất, đổi tên hay sửa thẻ (`App::undo_last`).
- [x] **Phím tắt mới** (mục 5): Ctrl+S = lưu/áp dụng (như Ctrl+Enter), Ctrl+P = phát tệp đã chọn, Ctrl+K = bảng lệnh, Ctrl+L = ô địa chỉ. Tùy chọn **"Phím tắt kiểu cũ"** (trang Chung) giữ Ctrl+S = phát nhạc. Bảng F1 hiện đúng theo tùy chọn.
- [x] **Cache `display_files()`**: tính lại khi `rows_dirty`, còn lại dùng bản lưu (trước đây lọc + sắp xếp nhiều lần mỗi khung hình).
- [ ] Chưa làm: Esc để bỏ thay đổi; hoàn tác cho thay đổi ảnh bìa; hoàn tác sửa thẻ sau khi tệp đã bị đổi tên (đường dẫn cũ không còn).

## 7. Tiêu chí hoàn thành
- Người mới (không đọc hướng dẫn) đổi tên 10 tệp theo mẫu `%6 - %2` trong < 1 phút.
- Không còn thanh công cụ tràn 2 hàng ở 1280px; mọi nút đều có chữ hoặc chú thích tiếng Việt.
- Mọi lệnh tìm được bằng Ctrl+K; mỗi lệnh có đúng một vị trí trong menu.
- `cargo test` xanh (gồm test kiểm tra đủ bản dịch); không có hộp thoại nào cho phép thao tác làm lệch chỉ số tệp.

## 8. Rủi ro
- Đổi phím tắt quen thuộc (Ctrl+S, F4) → cung cấp bí danh và tùy chọn kiểu cũ.
- `settings.json` cũ: thêm trường mới với `#[serde(default)]` (đã dùng sẵn) để không mất cấu hình.
- egui không có modal sẵn cho `Window` → cần lớp phủ tự làm; kiểm tra kỹ phím tắt khi có lớp phủ.
