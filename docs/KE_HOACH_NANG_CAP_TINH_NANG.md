# Kế hoạch nâng cấp tính năng Tag & Rename

Ngày lập 12/12/2026 · Rust, egui/eframe · Ưu tiên Windows · Đã triển khai giai đoạn 1 và 2 trên Windows

**Mục tiêu đầu tiên** là giúp người dùng sửa hàng nghìn bài hát, biết chính xác tệp nào sẽ thay đổi và khôi phục được khi chọn nhầm. Hai giai đoạn đầu tạo thành bản phát hành đề xuất đầu tiên. Các giai đoạn sau dùng lại cơ chế xem trước, ghi và khôi phục này.

## 1. Phạm vi và thứ tự

| Giai đoạn | Kết quả người dùng nhận được | Phụ thuộc | Công dự kiến |
|---|---|---|---:|
| 1. An toàn dữ liệu | Tùy chọn đúng chức năng, làm lại, sao lưu và nhật ký | Kiểm kê đường ghi | 12–18 ngày |
| 2. Quản lý thư viện | So sánh trước khi ghi, tìm thiếu thẻ và bản trùng | Lịch sử và cơ chế ghi của GĐ1 | 10–15 ngày |
| 3. Tự động hóa | Regex, chuỗi thao tác, theo dõi thư mục | Xem trước của GĐ2 | 8–13 ngày |
| 4. Nhạc Việt | Chuyển mã, chuẩn hóa, xử lý tên và nghệ sĩ | Quy tắc của GĐ3 | 7–11 ngày |
| 5. Tra cứu | Nhận diện âm thanh, nguồn album, ảnh và lời | GĐ2, thử nghiệm giải mã chung với GĐ6 | 15–25 ngày |
| 6. Phân tích âm thanh | Thông số kỹ thuật, BPM, ReplayGain | Bộ giải mã, tác vụ nền và GĐ2 | 10–17 ngày |

Ước lượng sơ bộ cho một lập trình viên, gồm triển khai và kiểm thử, chưa gồm thời gian chờ cấp quyền dịch vụ. Tổng 62–99 ngày công, riêng hai giai đoạn đầu 22–33 ngày. Đo lại sau mốc 1.2 và sau thử nghiệm bộ giải mã. Có thể triển khai nhóm tra cứu sau GĐ2 nếu nhu cầu nhận diện nhạc cao hơn nhu cầu tự động hóa.

### Điểm xuất phát trước giai đoạn 1

- Đã có sửa thẻ hàng loạt, cột xem trước đổi tên và lấy thẻ từ tên, mẫu đổi tên tệp/thư mục, xuất nhập bảng tính, MusicBrainz, Cover Art Archive và chỉnh lời bài hát. Mở rộng các luồng hiện có.
- Đã có kiểm tra danh tính tệp khi hoàn tác, cập nhật đường dẫn sau di chuyển và bảo vệ đích khi chép. Giữ các bài kiểm thử này trong [regression.rs](../src/regression.rs).
- Trong [app.rs](../src/app.rs), lịch sử thẻ hiện giữ tối đa 30 nhóm, lịch sử đổi tên giữ một đợt. Tải lại thư mục xóa lịch sử trong bộ nhớ. Ghi thẻ qua bản sao tạm bảo vệ khỏi lỗi giữa chừng nhưng chưa cung cấp bản sao lưu sau khi đóng ứng dụng.
- Mốc kiểm thử gần nhất trên Windows là 40 bài đạt, 3 bài bỏ qua. Chạy lại trước khi thay đổi. Tham khảo [kế hoạch giao diện](KE_HOACH_GIAO_DIEN.md) và [kế hoạch xử lý lỗi, hiệu năng](KE_HOACH_XU_LY_LOI_VA_HIEU_NANG.md).

## 2. Giai đoạn 1 — An toàn dữ liệu

### Kết quả triển khai ngày 12/12/2026

Bản Windows đã có [lịch sử hai chiều](../src/history.rs), [sao lưu và nhật ký](../src/safety.rs), [màn hình khôi phục](../src/ui_safety.rs) và [hướng dẫn sử dụng](huong_dan.html#sao-luu). Ảnh chụp dùng dữ liệu minh họa ở [Tùy chọn](../shots/stage1-options.png), [Khôi phục](../shots/stage1-backups.png) và [Nhật ký](../shots/stage1-journal.png).

| Thao tác | Điểm xử lý | Ctrl+Z/Y | Sao lưu | Hủy và xử lý lỗi |
|---|---|---|---|---|
| Sửa trường, lấy thẻ từ tên, nhập bảng tính | `save_changes` → `save_with_cover` | Trường thẻ | Nguyên tệp | Dừng giữa các tệp. Nhật ký cho thử lại lượt sửa trường còn dữ liệu trong phiên |
| Tra album | `save_with_cover` | Trường thẻ | Nguyên tệp | Lỗi từng tệp. Chỉ áp tác vụ sau ghi cho mục thành công |
| Đặt, xóa hoặc đổi kích thước bìa nhúng | `guarded_edit` → `set_covers` | Không | Nguyên tệp | Dừng giữa các tệp trong đợt, xem lỗi trong nhật ký |
| Xóa thẻ, đồng bộ ID3 | `guarded_edit` → `remove_tags` hoặc `sync_id3` | Không | Nguyên tệp | Dừng giữa các tệp, bỏ qua nguồn không phù hợp |
| Đổi tên tệp | `do_rename`, `rename_one` | Có | Không | Dừng giữa các tệp, không ghi đè đích. Giữ mục hoàn tác lỗi để thử lại |
| Đổi tên thư mục hoặc phần mở rộng | `rename_folders`, `change_extension` | Chỉ cập nhật đường dẫn trong lịch sử | Không | Xử lý đồng bộ, xem lỗi hệ thống tệp trong nhật ký |
| Chép, di chuyển, đưa vào Thùng rác | `copy_move_files`, `delete_files` | Không | Không | Xác nhận trước, dừng giữa các tệp, báo lỗi từng mục |
| Khôi phục sau khi mở lại | `Review::load`, `apply_review` | Không | Theo tùy chọn, bắt buộc khi thay cả tệp | Từng tệp, đối chiếu nội dung lúc duyệt và trước lúc ghi |

**Phạm vi và mặc định**

- Sao lưu bật sẵn với hạn mức 4096 MiB. Mỗi lần ghi tạo bản sao toàn bộ tệp âm thanh, gồm cả ảnh nhúng và thẻ không ánh xạ được. BLAKE3 kiểm tra nội dung. Ảnh rời của thư mục nằm ngoài phạm vi. Các mục đủ 30 ngày được đánh dấu để dọn, chỉ xóa khi người dùng xác nhận. Hai ngưỡng đều điều chỉnh được.
- Tệp dữ liệu và bản ghi được lưu trong `Safety/backups-v1`, nhật ký ở `Safety/journal-v1`, bên cạnh cấu hình hoặc trong thư mục đã chọn. Thời gian UTC và mã đợt nằm trong nhật ký. Giá trị thẻ dùng cho Ctrl+Z/Y và thử lại chỉ giữ trong RAM. Tải lại thư mục xóa lịch sử phiên, vẫn giữ bản sao và nhật ký.
- Các trường cũ về ép ASCII và tên tệp đánh giá được giữ để đọc cấu hình cũ. Phần ghi tự xử lý Unicode. Đã xác minh khung TIT2 có tiếng Việt và Nhật được ghi UTF-16 trong ID3v2.3.
- Lệnh căn cột đo tối đa 80 dòng đầu tiên, giới hạn độ rộng 48–480 điểm. Chọn cả dòng mặc định bật cho cấu hình mới. Giữ lựa chọn đã có khi mở cấu hình cũ.

**Kiểm chứng trên Windows**

- Trước triển khai có 40 bài đạt. Sau triển khai có 52 bài đạt, 0 lỗi, 3 bài không chạy mặc định. Đã chạy riêng `library_performance` ở Release. Chưa chạy thử dịch vụ MusicBrainz thật và phép đo bộ nhớ xuất lời dài. Bản debug và Release biên dịch thành công với 4 cảnh báo.
- Đã thử thay tệp, đổi trường tại chỗ, khóa tệp bằng Windows, hủy giữa đợt, đổi ổ, tệp sao lưu hỏng, hết hạn mức, đường dẫn lưu không ghi được, gián đoạn trước khi công bố và mở lại trạng thái App. Đợt 10 tệp cho đúng 7 thành công, 2 lỗi, 1 bỏ qua. FFmpeg xác minh âm thanh sau phục hồi tiêu đề và ảnh nhúng.
- Thư viện MP3 mẫu, trung vị 5 lượt mở. Với 1.000 tệp, có dòng đầu sau 10,3 ms và đọc xong sau 171 ms. Với 10.000 tệp, tương ứng 24,3 ms và 1.564 ms. Bài đo dùng chế độ mẫu, tắt ghi bản sao và nhật ký. Không suy rộng thời gian lưu sang tệp nhạc thật. Chưa đối chiếu RAM cực đại và các mức DPI trên nhiều máy.

### 1.1. Rà soát tùy chọn và đường ghi

- [x] Lập bảng các thao tác ghi thẻ, bìa, đồng bộ ID3, xóa thẻ, nhập bảng tính, tra album, đổi tên và di chuyển. Với mỗi thao tác, ghi rõ hàm thực thi, khả năng hoàn tác, sao lưu, hủy và xử lý lỗi từng tệp.
- [x] Đối chiếu [options_ui.rs](../src/options_ui.rs), [settings.rs](../src/settings.rs), [track.rs](../src/track.rs) và [ui_list.rs](../src/ui_list.rs). Giữ chức năng đường kẻ bảng đã có.
- [x] Với `id3_always_unicode` và `id3_ascii`, thử ghi rồi đọc lại ID3v2 bằng tệp mẫu, kiểm tra cả mã hóa thực tế. Chuyển hai ô chọn mâu thuẫn thành một lựa chọn. Nếu thư viện không hỗ trợ chế độ nào, vô hiệu hóa và giải thích. Chặn chuyển ASCII gây mất dấu khi chưa được xác nhận.
- [x] Cho `full_row_select` điều khiển vùng bấm và tô sáng. Cho `auto_fit_columns` đo tiêu đề và mẫu dòng hiển thị khi mở thư mục hoặc đổi cột. Giữ chiều rộng chỉnh tay đến khi người dùng yêu cầu tự căn lại.
- [x] Xác định đầu ra của `review_file_name`. Nếu chưa có chức năng lưu bài đánh giá album, ẩn ô nhập và bảo toàn giá trị trong JSON cũ.

**Nghiệm thu** — Mỗi tùy chọn đang bật được đều có kết quả quan sát được. Đọc được cấu hình cũ, lưu và mở lại không mất giá trị. Thử với tiếng Việt, Nhật, tên dài, hai giao diện và cả hai cách chọn dòng.

### 1.2. Lịch sử hoàn tác và làm lại

- [x] Tách lịch sử sang mô-đun đề xuất `history.rs`. Mỗi thao tác có mã đợt, loại, thời gian, danh tính tệp, đường dẫn và giá trị trước/sau. Dùng mã đợt xuyên suốt tác vụ nền thay cho việc chỉ nhóm theo khung hình.
- [x] Hợp nhất thứ tự hoàn tác sửa thẻ và đổi tên. Đề xuất giữ 30 đợt gần nhất trong phiên. Nút hoàn tác ở chế độ đổi tên và Ctrl+Z phải thể hiện rõ tác vụ sắp hoàn tác.
- [x] Thêm Làm lại bằng Ctrl+Y sau khi kiểm tra xung đột với bộ phím cổ điển. Ưu tiên hoàn tác văn bản khi con trỏ đang ở ô nhập. Chỉ xóa nhánh làm lại khi có thay đổi mới thành công.
- [x] Kiểm tra cả danh tính lẫn trạng thái trường sắp ghi để phát hiện ứng dụng khác sửa tại chỗ. Cập nhật danh tính sau mỗi lần thay tệp thành công. Khi thất bại một phần, chỉ chuyển mục thành công sang chiều ngược lại, giữ mục lỗi để thử lại.
- [x] Phạm vi đầu tiên gồm sửa trường thẻ và đổi tên. Chép, xóa tệp và di chuyển độc lập chưa thuộc lịch sử hai chiều. Hiện rõ giới hạn này trước thao tác phá hủy.

**Nghiệm thu** — Sửa tiêu đề → đổi tên → sửa album → hoàn tác ba lần → làm lại ba lần. Kiểm tra thẻ và đường dẫn ở từng bước. Lặp với đích trùng, tệp mất, tệp bị thay thế, di chuyển khác ổ và một tệp bị khóa giữa đợt.

### 1.3. Sao lưu tự động và khôi phục sau khi đóng

- [x] Thêm mục Tùy chọn → Sao lưu. Đề xuất bật sao lưu trước khi sửa thẻ, cho chọn thư mục, dung lượng và số ngày lưu. Hiển thị dung lượng ước tính và chính sách dọn trước khi bật.
- [x] Lưu bản ghi có phiên bản định dạng, mã đợt, đường dẫn, dấu nhận diện nội dung, các trường gốc và ảnh liên quan. Với thao tác xóa toàn bộ thẻ hoặc dữ liệu không thể biểu diễn đầy đủ, dùng bản sao nguyên tệp hoặc thông báo rõ giới hạn trước khi tiếp tục.
- [x] Ghi dữ liệu vào tệp tạm, kiểm tra đọc lại, sau đó công bố bản sao. Nếu sao lưu bắt buộc thất bại, bỏ qua tệp tương ứng và báo nguyên nhân. Không dọn bản sao thuộc đợt đang chạy.
- [x] Thêm màn hình Khôi phục để lọc theo ngày, thư mục, đợt và tệp. So sánh bản lưu với hiện tại, cho chọn trường cần phục hồi. Khi không xác minh được tệp sau khi khởi động lại, yêu cầu người dùng đối chiếu trước khi ghi.

**Nghiệm thu** — Đóng và mở lại ứng dụng, phục hồi tiêu đề có dấu và ảnh bìa. Thử hết dung lượng, bản sao hỏng, thư mục chỉ đọc và đợt bị ngắt. Kiểm tra dữ liệu âm thanh không thay đổi sau khôi phục thẻ.

### 1.4. Nhật ký thao tác

- [x] Ghi cục bộ theo đợt và từng tệp với trạng thái đang chạy, thành công, bỏ qua, lỗi hoặc đã hủy. Tách nhật ký khỏi dữ liệu sao lưu. Không ghi khóa dịch vụ, ảnh nhị phân hoặc toàn bộ lời bài hát.
- [x] Cho lọc lỗi, mở thư mục chứa tệp, xuất CSV và thử lại riêng mục lỗi sau khi kiểm tra lại trạng thái. Khi mở lại, đánh dấu đợt dang dở để đối chiếu, không tự ghi tiếp.

**Nghiệm thu** — Với 10 tệp gồm 7 thành công, 2 lỗi và 1 bỏ qua, tổng đếm phải khớp. Thử lại chỉ chạm vào 2 tệp lỗi. Kiểm tra nhật ký và bản sao có thể dọn độc lập.

## 3. Giai đoạn 2 — Quản lý thư viện

### Kết quả triển khai ngày 13/12/2026

- [Duyệt thay đổi](../src/review.rs) nhận dữ liệu từ Bảng kiểm nhiều tệp, công cụ sửa hàng loạt, lấy thẻ từ tên, Excel/CSV và tra album. Bảng hiển thị giá trị sau quy tắc lưu. Người dùng chọn tệp, trường hoặc ảnh. Nút Áp dụng tính cả tệp đã chọn ngoài bộ lọc. Khi ghi, chương trình kiểm tra danh tính tệp, trường hiện tại và kết quả đọc lại bản tạm trước khi thay tệp gốc. Ghi một tệp trực tiếp từ Bảng kiểm vẫn theo luồng cũ.
- [Kiểm tra thư viện và tìm nhạc trùng](../src/library.rs) nằm trong Công cụ và Ctrl+K. Chạy trên vùng chọn, thư mục hiện tại hoặc cả cây thư mục. Quét chỉ đọc. Khi chọn nhóm thuộc thư mục con chưa tải, ứng dụng thêm những dòng đó vào danh sách, bỏ bộ lọc để hiện vùng chọn. Kết quả sau sửa trường được cập nhật từ các tệp vừa ghi. Khi di chuyển bản sao cần quét lại.
- Số bài được xét theo tên album, nghệ sĩ album (hoặc thư mục nếu thiếu) và đĩa. Chỉ suy ra khoảng trống trong phạm vi quét. Khi không có tổng số bài, không thể xác định các bài thiếu sau số cuối. Cấu hình đĩa đơn và podcast không dùng quy tắc đánh số album.
- Bản giống hệt được xác nhận bằng kích thước, BLAKE3 và đối chiếu byte. Bản có thể trùng dùng nghệ sĩ, tiêu đề đã chuẩn hóa và thời lượng lệch tối đa 2 giây theo mặc định. Chưa nhận diện bằng âm thanh. Các liên kết cứng phát hiện trong nhóm bị khóa di chuyển. Khi đưa bản sao sang thư mục khác, phải chọn bản giữ và xác nhận. Không thay tệp trùng tên ở đích.
- CSV nhập dùng UTF-8, dấu phẩy và khóa cột tiếng Anh như bản xuất. Ưu tiên Path, chỉ dùng File name khi không có đường dẫn. Bỏ qua mục mơ hồ. Nếu nhiều dòng cùng khớp một tệp, lấy dòng đầu và cảnh báo.
- Tài liệu [hướng dẫn](huong_dan.html#kiem-tra) và ảnh mẫu [duyệt thay đổi](../shots/stage2-review.png), [kiểm tra thư viện](../shots/stage2-library.png), [tìm nhạc trùng](../shots/stage2-duplicates.png).
- Kiểm thử Windows từ 52 lên 62 bài đạt, gồm hủy xem trước, bỏ trường tự điền, CSV có dấu nháy, thay tệp sau khi duyệt, ghi ảnh và tên bài, từ chối giá trị không ghi được, tuyển tập nhiều đĩa, liên kết cứng và đích trùng. Các bài về tra album dùng dữ liệu mẫu ngoại tuyến.

### 2.1. So sánh trước và sau

- [x] Tạo cấu trúc kế hoạch thay đổi chung cho sửa hàng loạt, nhập Excel/CSV, tra album và các quy tắc tương lai. Tính giá trị **sau khi áp dụng quy tắc lưu**. Phân biệt bỏ qua, xóa trường và thay giá trị.
- [x] Hiển thị bảng Tệp, Trường, Giá trị cũ, Giá trị mới, Cảnh báo. Cho lọc riêng thay đổi, bỏ chọn từng trường hoặc từng tệp, xem ảnh bìa cạnh nhau và tổng số tệp sẽ ghi.
- [x] Gắn kế hoạch với phiên bản dữ liệu, lựa chọn, thiết lập và danh tính tệp. Hủy hiệu lực khi dữ liệu thay đổi. Ghi đúng các mục đã duyệt qua luồng dùng chung của `App::save_changes` hoặc `save_with_cover`.

**Nghiệm thu** — Xem trước và hủy không đổi tệp. Bỏ chọn trường Album thì Album giữ nguyên sau khi lưu, kể cả khi có quy tắc tự điền. Đổi thư mục lúc đang xem không ghi sang thư mục mới.

### 2.2. Kiểm tra chất lượng thư viện

- [x] Thêm lệnh Kiểm tra thư viện với ba phạm vi gồm vùng chọn, thư mục và thư mục con. Cho chọn trường bắt buộc và quy tắc riêng cho album, đĩa đơn, podcast.
- [x] Phát hiện thiếu tiêu đề, nghệ sĩ, album, năm, ảnh bìa, số bài trùng hoặc khuyết theo album và số đĩa. Tách lỗi không đọc được tệp khỏi trường trống.
- [x] Nhóm kết quả theo lỗi và album. Bấm một nhóm để chọn các tệp tương ứng trong bảng chính. Đề xuất sửa qua bước 2.1 và quét lại riêng tệp vừa đổi.

**Nghiệm thu** — Dùng album hai đĩa đều có bài số 01, tuyển tập nhiều nghệ sĩ, podcast và tệp lỗi. Không báo trùng số giữa hai đĩa. Có thể xuất danh sách lỗi UTF-8.

### 2.3. Tìm nhạc trùng

- [x] Tách hai nhóm kết quả. Bản giống hệt được lọc theo kích thước, băm và đối chiếu byte. Bản có thể trùng được gợi ý theo nghệ sĩ, tiêu đề chuẩn hóa và khoảng lệch thời lượng cấu hình được.
- [x] Hiển thị đường dẫn, định dạng, bitrate, thời lượng, độ đầy đủ thẻ và ảnh. Phân biệt liên kết cứng với hai bản sao độc lập. Cho nghe thử và chọn bản giữ thủ công.
- [x] Cho chuyển bản người dùng chọn sang thư mục riêng bằng cơ chế chống ghi đè. Không tự xóa. Bổ sung so sánh bằng dấu vân tay âm thanh sau GĐ5.

**Nghiệm thu** — Thử bản sao y hệt, cùng bài khác thẻ, MP3 và FLAC cùng bài, bản live, remix và hai bài trùng tên. Chỉ nhóm giống từng byte được gắn nhãn giống hệt.

**Điều kiện phát hành đầu tiên** — Khôi phục sau khởi động lại đạt, xem trước khớp kết quả thực tế, quét thư viện không ghi dữ liệu, mọi lỗi từng tệp đều có thể tra cứu.

## 4. Giai đoạn 3 — Tự động hóa
### Kết quả triển khai ngày 13/12/2026

- [x] 3.1 — Tìm và thay thế văn bản hoặc Regex trong trường thẻ hoặc tên trước phần mở rộng. Hỗ trợ nhóm bắt, phân biệt hoa thường, xem trước và giới hạn kết quả 64 KiB.
- [x] 3.2 — Chuỗi bước có thứ tự, bật tắt, nhân bản và JSON phiên bản 1. Mẫu tệp cũ được chuyển thành bước cuối khi mô phỏng, mẫu thư mục chạy sau cùng. Xem trước kiểm tra trùng đích. Khi áp dụng, ghi thẻ gộp theo tệp rồi đổi tên. Lỗi giữa chừng không tự hoàn tác các thay đổi trước đó.
- [x] 3.3 — Tùy chọn quét nền sau mỗi 2 giây, so danh tính, dung lượng và thời gian sửa. Giữ vùng chọn, hoãn làm mới khi có bản nháp, bỏ qua tệp tạm. Có thể bỏ sót thay đổi nội dung nếu cả ba thuộc tính đều giữ nguyên. Dùng Làm mới thủ công khi cần.


| Mã | Hạng mục triển khai | Nghiệm thu |
|---|---|---|
| 3.1 | Thêm tìm và thay thế dạng văn bản hoặc Regex trong thẻ và phần tên trước đuôi tệp. Hỗ trợ nhóm bắt, phân biệt hoa thường, xem thử, báo mẫu sai và giới hạn kích thước kết quả. | Tách số thứ tự khỏi tên tiếng Việt, xử lý mẫu rỗng và mẫu sai, giữ nguyên đuôi tệp. |
| 3.2 | Mở rộng `RenameAction` thành chuỗi bước có thứ tự, bật/tắt, nhân bản, nhập/xuất JSON có phiên bản. Chuyển mẫu cũ sang bước tương đương. Mô phỏng toàn chuỗi trên dữ liệu tạm rồi kiểm tra trùng đích. | Chuỗi cắt khoảng trắng → sửa thẻ → đổi tên dùng thẻ mới. Hủy trước khi chạy không ghi. Hiển thị bước lỗi và các bước đã hoàn tất. |
| 3.3 | Theo dõi thư mục đang mở, gộp sự kiện liên tiếp, bỏ qua tệp tạm của ứng dụng, quét lại khi mất sự kiện. Bảo toàn vùng chọn theo danh tính tệp và cảnh báo nếu Bảng kiểm có sửa đổi chưa lưu. | Tạo, đổi tên, xóa tệp từ bên ngoài và lưu hàng loạt từ ứng dụng. Không lặp tải vô hạn, mất nội dung đang nhập hoặc ghi theo chỉ số cũ. |

Tách xử lý quy tắc khỏi giao diện trong `text.rs` và mô-đun mới nếu cần. Theo dõi thư mục là tùy chọn. Duy trì Làm mới thủ công cho ổ mạng hoặc nơi không hỗ trợ theo dõi.

## 5. Giai đoạn 4 — Xử lý nhạc Việt và tên đa ngôn ngữ

### Kết quả triển khai ngày 13/12/2026

Mở **Đổi tên → Quy tắc ngôn ngữ** hoặc thêm bước cùng tên vào tác vụ. Mỗi bước xử lý một trường hoặc phần tên tệp trước đuôi. Có thể lưu, nhập và xuất các bước qua JSON. Xem [hướng dẫn](huong_dan.html#ngon-ngu) và [ảnh giao diện](../shots/language.png).

- Nguồn VNI Windows hoặc TCVN3 do người dùng chọn. Đọc được văn bản hiển thị hoặc byte gốc ID3v1 của tên bài, nghệ sĩ, album và nhận xét. Không đoán được chữ hoa chỉ thể hiện bằng phông chữ. Đối chiếu bảng mã với [UConvert](https://github.com/anhskohbo/u-convert/blob/master/src/UConvert.php).
- Mỗi bộ ngôn ngữ có từ điển riêng, không kèm dữ liệu tên nghệ sĩ. Từ điển khớp toàn trường hoặc từng tên nghệ sĩ. Tách nghệ sĩ bằng dấu chấm phẩy, ghi phiên bản vào trường Grouping khi trống, chỉ bỏ hậu tố khớp chính xác.
- Đã kiểm thử 5 trường hợp trong bảng, kiểm tra tệp MP3 sau khi ghi, kiểm tra byte ID3v1 mẫu, ngoại lệ tên nhóm và nhãn phiên bản.


- [x] **4.1. Bảng mã** — Hỗ trợ chuyển VNI, TCVN3 sang Unicode khi có dữ liệu nguồn phù hợp. Phân biệt byte nguồn với văn bản đã bị giải mã sai. Cho chọn bảng mã và xem mẫu. Nếu dữ liệu đã bị thay bằng dấu hỏi, báo không đủ thông tin để khôi phục.
- [x] **4.2. Chuẩn hóa** — Chuẩn hóa NFC, khoảng trắng và dấu câu. Tạo tên tệp không dấu theo lựa chọn, gồm Đ/đ. Không tự bỏ dấu trong thẻ. Kiểm tra tên trùng sau khi chuyển.
- [x] **4.3. Nghệ sĩ và phiên bản** — Tách `ft.`, `feat.`, ` x `, `&` theo quy tắc bật riêng, giữ danh sách ngoại lệ tên nhóm. Phân loại Remix, Cover, Live, Karaoke, Beat. Chỉ bỏ hậu tố quảng cáo theo mẫu người dùng duyệt.
- [x] **4.4. Từ điển và bộ quy tắc** — Hỗ trợ cách viết tên riêng, viết hoa và gợi ý khôi phục dấu từ từ điển hoặc bản ghi đối chiếu. Cung cấp bộ quy tắc Việt, Hoa, Nhật, Hàn có thể chỉnh sửa. Giữ nguyên ký tự gốc khi thiếu quy tắc phù hợp.

| Dữ liệu thử | Kết quả mong đợi |
|---|---|
| Hai cách biểu diễn Unicode của cùng tên có dấu | Sau NFC cho cùng chuỗi, chạy lần hai không đổi |
| `Đường Về` và `Duong Ve` | Báo trùng nếu cả hai cùng thành `Duong Ve.mp3` |
| `A feat. B - Tên bài (Live)` | Tách được nghệ sĩ khách, giữ thông tin Live |
| `Earth, Wind & Fire` có trong ngoại lệ | Giữ nguyên tên nhóm |
| `son tung mtp` khi chưa có từ điển | Không tự suy đoán tên đúng |

## 6. Giai đoạn 5 — Nhận diện và tra cứu trực tuyến

### Kết quả triển khai ngày 13/12/2026

- **5.2a** — Đã thử tạo dấu vân tay cục bộ từ âm thanh tổng hợp MP3, FLAC, M4A. Đã thử phản hồi AcoustID mẫu và loại kết quả mơ hồ. Chưa xác minh yêu cầu thật bằng khóa ứng dụng.
- **5.2b** — Đã ghép và chỉnh tay theo tệp, đĩa, số bài và thời lượng. Đã kiểm thử trường hợp có bài thưởng, đổi cặp thủ công và đọc lại MP3 sau ghi. Thử truy vấn MusicBrainz thật gặp HTTP 503. Tạm hoãn Discogs do chưa xác nhận được quyền lưu thẻ lâu dài.
- **5.2c** — Đã tải danh sách và giải mã ảnh thật từ Cover Art Archive (538 × 545 px, 76.106 byte). Có thể chuyển ảnh, lưu riêng hoặc nhúng. Đã kiểm tra ảnh hỏng, PNG và đích trùng.
- **5.2d** — Đã kiểm thử đọc và xuất LRC UTF-8 có nhiều mốc, dòng sai và đích trùng. Chưa tích hợp nguồn lời trực tuyến do chưa xác nhận quyền lưu.

Xem [quyết định tích hợp và tài liệu nguồn](TICH_HOP_TRA_CUU.md), [hướng dẫn](huong_dan.html#nhan-dien), [bảng tra cứu](../shots/lookup.png) và [trình sửa LRC](../shots/lrc.png).

### 5.1. Chuẩn bị tích hợp

- [x] Tách giao diện nhà cung cấp khỏi [web.rs](../src/web.rs) và [web_ui.rs](../src/web_ui.rs). Chuẩn hóa kết quả thành album, bài, nguồn, định danh và lý do khớp. Giữ MusicBrainz và Cover Art Archive hoạt động trong suốt quá trình chuyển.
- [x] Trước khi tích hợp từng nguồn, xác minh điều kiện sử dụng, quyền lưu dữ liệu, hạn mức, cách cấp khóa và giấy phép phân phối thư viện. Ghi lại quyết định và nguồn tham khảo trong tài liệu kỹ thuật của từng tích hợp.
- [x] Thiết kế thời gian chờ, hủy, giới hạn truy vấn, bộ nhớ đệm theo chính sách nguồn và thử lại có giới hạn. Giữ khóa ngoài nhật ký và tệp cấu hình chia sẻ. Hiển thị dữ liệu sẽ gửi trước lần dùng đầu.

### 5.2. Tính năng và nghiệm thu

| Mã | Triển khai | Nghiệm thu |
|---|---|---|
| 5.2a | Thử bộ giải mã dùng chung với GĐ6, tạo dấu vân tay Chromaprint cục bộ, gửi dấu vân tay và thời lượng đến AcoustID khi được bật. | Không tải tệp âm thanh lên. Có thể bỏ qua kết quả mơ hồ, thiếu khóa hoặc định dạng không hỗ trợ. |
| 5.2b | Thêm tìm album từ Discogs nếu điều kiện dịch vụ phù hợp. Ghép theo đĩa, số bài và thời lượng, cho đổi cặp thủ công. | Album nhiều đĩa và bản có bài thưởng không làm lệch toàn bộ danh sách. Ghi rõ nguồn từng đề xuất. |
| 5.2c | Cho duyệt nhiều ảnh, xem độ phân giải, dung lượng và loại bìa. Kiểm tra định dạng thực, giới hạn kích thước giải mã và chọn nhúng hoặc lưu cạnh album. | Ảnh PNG giữ đúng định dạng, tệp hỏng không thay bìa cũ, tên đích trùng phải được xử lý rõ ràng. |
| 5.2d | Nhập, sửa và xuất LRC cục bộ. Tìm lời trực tuyến chỉ với nguồn cho phép sử dụng và lưu. Tách lời thường khỏi lời có mốc thời gian. | Đọc lại LRC UTF-8 có nhiều mốc, báo dòng sai, không tự ghi đè lời sẵn có. Nếu chưa có nguồn phù hợp, vẫn phát hành trình sửa LRC cục bộ. |

Dùng phản hồi mẫu để kiểm thử ngoại tuyến các trường hợp hết hạn mức, mất mạng, thông tin rỗng và dữ liệu lỗi. Tách kiểm thử dịch vụ thật khỏi bộ test mặc định.

## 7. Giai đoạn 6 — Phân tích âm thanh
### Kết quả ngày 13/12/2026

Mở **Công cụ → Phân tích BPM và ReplayGain**. Xem [hướng dẫn](huong_dan.html#phan-tich), [ảnh giao diện](../shots/analysis.png) và [báo cáo đo](DO_KIEM_AM_THANH.md). Chỉ ghi sau khi duyệt. Bộ nhớ đệm nằm trong RAM và tự hết hiệu lực khi đóng ứng dụng.


- [x] **6.1. Thông tin kỹ thuật** — Kiểm kê các cột sẵn có, chỉ bổ sung thông tin thiếu như codec, số kênh, tần số lấy mẫu, độ sâu bit và kiểu bitrate khi xác định được. Giá trị chưa biết hiển thị riêng.
- [x] **6.2. BPM** — Phân tích nền theo luồng, hiển thị BPM đề xuất và độ tin cậy, cho nghe thử và chỉnh nửa hoặc gấp đôi nhịp. Chỉ ghi trường BPM sau khi duyệt.
- [x] **6.3. ReplayGain** — Chọn phương pháp đo và quy ước ghi theo từng định dạng. Tính riêng theo bài và album, hiển thị gain và peak. Cảnh báo khi thiếu bài của album. Chỉ cập nhật thẻ, giữ nguyên mẫu âm thanh.
- [x] **6.4. Hiệu năng** — Dùng lại kết quả phân tích khi nội dung âm thanh và phiên bản thuật toán chưa đổi. Giới hạn số tác vụ đồng thời, hủy được giữa tệp dài và không nạp toàn bộ album vào RAM.

**Nghiệm thu** — Dùng nhịp tổng hợp 60, 90, 120, 180 BPM, bản im lặng và bản đổi nhịp. So sánh gain/peak với công cụ tham chiếu cùng phương pháp, ghi sai số trong báo cáo. Đối chiếu dữ liệu âm thanh giải mã trước và sau ghi. Tệp không hỗ trợ vẫn phải mở được trong danh sách.

## 8. Quy ước kỹ thuật áp dụng cho mọi giai đoạn

| Khu vực | Yêu cầu khi triển khai |
|---|---|
| Lệnh và phím tắt | Thêm vào `Cmd`, `all()`, `run_cmd`, `cmd_enabled` trong [commands.rs](../src/commands.rs). Đồng bộ `handle_keys` và `dialogs::shortcuts()`. Thử cả hai bộ phím. |
| Giao diện | Dùng màu và nút từ `theme`. Bổ sung `tr`, `trf`, `tr_any` và bản dịch trong `i18n_vi.rs`. Giữ khóa dữ liệu và tiêu đề xuất nhập bằng tiếng Anh. |
| Lựa chọn và xem trước | Dùng `selection()` hoặc `selection_or_focus()`. Cập nhật `rows_dirty`, `data_rev` qua `rebuild_rows` và `preview_key` khi cần. Dọn hộp thoại giữ chỉ số cũ bằng `close_index_dialogs()`. |
| Tác vụ nền | Dùng `file_job` cho đợt ghi và kênh `mpsc` cho quét/tra cứu. Tích hợp tiến độ với [ui_loading.rs](../src/ui_loading.rs). Loại kết quả về muộn từ thư mục cũ. Hủy phải báo chính xác số mục đã ghi. |
| Dữ liệu | Tái sử dụng [file_ops.rs](../src/file_ops.rs). Ghi qua lớp thao tác của App, tránh gọi trực tiếp hàm ghi thẻ từ giao diện. Giữ tương thích JSON bằng giá trị mặc định và kiểm thử chuyển phiên bản. |

### Ma trận kiểm thử và phát hành

- [ ] **Tệp** — Dùng thư mục tạm và bản sao mẫu MP3, FLAC, M4A. Bổ sung Ogg, APE và các biến thể ID3 khi có mẫu phù hợp. Không thử thao tác phá hủy trên thư viện thật.
- [ ] **Lỗi một phần** — Tệp chỉ đọc, bị khóa, đổi tên bên ngoài, đích trùng, hết dung lượng, hủy giữa chừng, mất mạng và mở thư mục giữa khung hình.
- [ ] **Giao diện** — Tiếng Việt/Anh, sáng/tối, đường dẫn dài, DPI 100% và 150%, bàn phím, Bảng kiểm còn thay đổi chưa lưu. Chụp và xem lại màn hình mới.
- [ ] **Hiệu năng** — Đo cùng bộ 1.000 và 10.000 dòng trước/sau. Ghi thời gian hiển thị đầu tiên, thời gian quét, RAM cực đại và độ trễ hủy. Phân biệt dữ liệu mô phỏng với tệp thật. Điều tra nếu chậm hơn mốc ban đầu trên 10% qua ba lần chạy cùng điều kiện.
- [ ] **Phát hành** — Cập nhật [hướng dẫn sử dụng](huong_dan.html), ghi giới hạn từng định dạng, cách khôi phục và cách tắt tính năng mới. Chỉ đánh dấu hoàn thành khi có kết quả kiểm thử tương ứng.

Chạy từ thư mục `app/` trên Windows.

```powershell
cargo test
cargo build
.\target\debug\tagrename.exe --mode tags --screenshot shots/check-tags.png
.\target\debug\tagrename.exe --mode rename --screenshot shots/check-rename.png
.\target\debug\tagrename.exe --palette --screenshot shots/check-palette.png
cargo build --release
```

### Đợt triển khai đầu tiên

1. Chạy lại bộ test, ghi mốc hiệu năng và lập bảng đường ghi theo mục 1.1.
2. Viết kiểm thử cho ba lần hoàn tác liên tiếp, sửa tại chỗ từ ứng dụng khác và lỗi một phần trước khi thay đổi lịch sử.
3. Làm mẫu lịch sử hai chiều cho sửa tiêu đề và đổi tên một tệp. Mở rộng sang nhiều tệp sau khi thử lại từng lỗi thành công.
4. Thử sao lưu và khôi phục một MP3 có bìa sau khi đóng ứng dụng. Đo dung lượng thực tế để chọn giới hạn mặc định.
5. Hoàn thiện tùy chọn, nhật ký và tài liệu. Đánh giá lại công dự kiến trước khi bắt đầu giao diện so sánh ở GĐ2.
