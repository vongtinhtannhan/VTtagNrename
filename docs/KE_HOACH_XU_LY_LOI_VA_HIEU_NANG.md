# Tag & Rename — kế hoạch xử lý lỗi và hiệu năng

Ngày rà soát 27/11/2026. Phạm vi gồm ứng dụng Rust trong `app/src` (26 tệp), cấu hình Cargo và bộ kiểm thử. Ưu tiên đầu tiên là bảo vệ tệp khi hoàn tác và xác định đúng bài trước khi ghi metadata hàng loạt.

## Kết quả triển khai ngày 27/11/2026

Các bảng “Đợt 1” và “Đợt 2” bên dưới ghi lại hiện trạng lúc rà soát ban đầu. Bảng sau ghi kết quả sau khi sửa.

| Mục | Thay đổi đã triển khai | Kiểm chứng |
|---|---|---|
| P1 · Hoàn tác đổi tên | Cả đổi tên và Undo dùng thao tác hệ điều hành từ chối ghi đè. Theo dõi thư mục thực sự tạo thành công, dọn từ trong ra ngoài, giữ các mục xung đột để thử lại và báo cả hai đường dẫn. | Tạo lại tệp ở tên cũ, đối chiếu byte cả hai tệp, bỏ xung đột rồi Undo. Kiểm tra thư mục có sẵn, thư mục mới nhiều cấp và đổi hoa/thường trên Windows. |
| P1 · Nhập bảng tính | Tạo chỉ mục tên và đường dẫn trong đúng phạm vi nhập. Chỉ ghi kết quả duy nhất, ưu tiên cột Path. Giữ hộp thoại mở khi có tên mơ hồ, thiếu đích hoặc lỗi ghi. | Xuất XLSX rồi nhập lại vào hai thư mục cùng chứa `01.mp3`. Khi chọn cả thư viện, cả hai tệp giữ nguyên. Khi chọn một bài, chỉ thẻ của bài đó thay đổi. |
| P1 · Phạm vi album | Phiên tra theo thư mục giữ đường dẫn thư mục. Đồng bộ danh sách theo thứ tự bảng trước khi dựng xem trước. Phiên tra theo vùng chọn tiếp tục theo vùng chọn. | Chọn bài thứ năm trong thư mục 10 bài. Tra theo thư mục giữ 10 bài và cho đúng thứ tự đảo sau khi sắp xếp. |
| P1 · Ảnh album và tác vụ sau ghi | Đổi bản phát hành sẽ xóa chi tiết, ảnh và cờ ghi cũ. Kết quả tải ảnh mang ID bản phát hành. Thẻ và ảnh nhúng được ghi chung trên bản sao. Tác vụ đổi tên tệp chỉ nhận các bài đã ghi thành công. Bỏ qua tác vụ đổi tên thư mục khi phiên ghi còn bài lỗi hoặc dư. | Kiểm tra xóa trạng thái ảnh, ghi một bài thành công, một bài chỉ đọc và tám bài dư. Đọc lại thẻ và kiểm tra tên tệp sau tác vụ. |
| P1 · Ghi nhiều bước | Ghi trên bản sao cùng ổ, đọc lại để kiểm tra cấu trúc, đồng bộ xuống đĩa rồi thay tệp. Trên Windows dùng `ReplaceFileW`. Tùy chọn giữ thời gian được áp trước khi thay. | Gây lỗi ngay sau khi đã ghi thẻ chính trên bản sao. So sánh từng byte và thời gian sửa của bản gốc MP3, FLAC và M4A. Luồng thành công được kiểm tra bằng cách đọc lại và Undo. |
| P2 · Hoàn tác thẻ | Giữ lại riêng các tệp Undo lỗi trong nhóm gốc. | Bỏ tạm một tệp khỏi đường dẫn, Undo nhóm hai bài, đưa tệp về và thử lại. |
| P2 · Bộ lọc | Lưu riêng mẫu lọc đang áp dụng và tập ẩn thủ công. Khi dựng lại danh sách, dùng mẫu hiện hành cho cả bài mới và bài vừa sửa. | Kiểm tra dòng mới, bỏ mẫu lọc và Show All. |
| P2 · Xem trước đổi tên | Xem trước và thực thi dùng chung kế hoạch đích, bao gồm hậu tố và xung đột. Khi có bản xem trước còn hiệu lực, thực thi đúng đích đã hiển thị. | Hai nguồn trùng đích báo lỗi. Tạo tệp chiếm đích sau khi xem trước, kiểm tra tệp mới và tệp nguồn đều nguyên vẹn. |
| P2 · Định dạng ảnh | Nhận dạng định dạng từ byte ảnh trước khi lưu ảnh thư mục ở cả bảng tra album và bảng ảnh. | Tạo PNG/JPEG, lưu lại, kiểm tra đuôi và nội dung byte. |
| P2 · Cấu hình | Giao diện thể hiện rõ padding ưu tiên theo KiB. Giá trị 1–2.000 được chuyển cho thư viện ghi thẻ. JSON được ghi qua tệp tạm, lỗi lưu trả về giao diện. | Lưu và đọc lại ở 64, 300, 2.000 KiB. Thử ghi khi tệp đích bị khóa độc quyền và khi đường dẫn sai. |

Các thao tác ghi thẻ hàng loạt qua `bulk_edit`, lấy thẻ từ tên tệp, ghi album, nhập và xuất bảng chạy trên luồng nền. Trong lúc xử lý, cửa sổ hiển thị tiến trình và tuần tự hóa thao tác để vùng chọn, thứ tự bài và nhóm Undo nhất quán. Stop và đổi thư mục phát tín hiệu hủy ngay trong vòng duyệt thư mục và trước khi đọc từng bài. Xuất CSV, TSV, HTML và XML ghi dần qua bộ đệm vào tệp tạm. Bảng xem trước giữ kết quả đếm, vùng chọn và danh sách đích đã tính.

**Chi phí khi ghi thẻ.** Thao tác cần đủ dung lượng tạm cho một bản sao của tệp đang xử lý. Thư viện trên ổ mạng hoặc chứa tệp âm thanh lớn có thể có thời gian ghi khác đáng kể so với bộ dữ liệu tổng hợp.

### Nghiệm thu trên Windows

#### Tra album trực tiếp với MusicBrainz

Bài kiểm thử release `regression::live_musicbrainz_album_write` dùng bản sao MP3 im lặng trong thư mục tạm. Bài test gọi các hàm tìm album, tải chi tiết, tải ảnh và ghi album của ứng dụng. Điều kiện đạt gồm đọc lại nghệ sĩ Radiohead, album OK Computer, bài Airbag và so sánh byte ảnh nhúng cùng ảnh thư mục với ảnh tải về.

Lượt đầu có bộ lọc năm 1997 trả về danh sách thiếu bản phát hành khớp điều kiện. Truy vấn chẩn đoán có năm từng nhận HTTP 503, còn truy vấn chỉ có tên album và nghệ sĩ nhận HTTP 200. Bài nghiệm thu dùng tên album và nghệ sĩ để kiểm tra luồng chính.

**Kết quả release: đạt trong 5,41 giây.** MusicBrainz trả về bản phát hành `6a09041b-0f79-3278-88d9-0552dd28d37f`. Cover Art Archive trả ảnh giải mã được, 500 × 492 px, 61.377 byte. Đọc lại bản sao MP3 xác nhận thẻ nghệ sĩ, album và tên bài. Ảnh nhúng và ảnh thư mục khớp từng byte với ảnh tải về. Phép thử gọi mã ứng dụng đã biên dịch tối ưu hóa. Các nút trên cửa sổ và truy vấn theo năm chưa được xác nhận trong lượt đạt.

```powershell
cargo test --release --locked --manifest-path app/Cargo.toml regression::live_musicbrainz_album_write -- --ignored --exact --nocapture
```

**29/29 kiểm thử chức năng đạt trên cả debug và release, 0 lỗi.** Hai benchmark được loại khỏi lượt chạy mặc định và đã chạy riêng thành công. Bộ test ban đầu có 17 ca, đợt triển khai bổ sung 12 ca hồi quy. Bản build release vẫn có cảnh báo về API egui cũ và mã chưa dùng.

Bản release đã build và chạy chế độ `--mode rename --screenshot` thành công. Ảnh chụp cho thấy danh sách tám bài, một bài được chọn, cột “Tên mới” khớp bản xem trước và nút “Đổi tên 1 tệp”. Bộ test kiểm tra F4 qua sự kiện bàn phím egui, bảng dịch tiếng Việt, tệp hỏng, M3U8 có tên tiếng Việt và nội dung được escape trong các định dạng xuất.

Ba mẫu âm thanh dài 0,12 giây trong `app/tests/fixtures` được tạo từ tín hiệu im lặng. Với biến môi trường `TAGRENAME_TEST_FFMPEG` trỏ tới FFmpeg, bài test giải mã từng mẫu trước/sau ghi và so sánh hash âm thanh. Cả ba định dạng cho kết quả trùng khớp. Luồng album dùng kết quả tra cứu mô phỏng để tái lập thứ tự bài, lỗi ghi và ảnh cũ. Chưa kiểm tra dịch vụ MusicBrainz trực tiếp hoặc chạy trên macOS/Linux.

### Số đo bản release

Đo trên Windows x64 với Rust 1.99.1, Cargo.lock của dự án và dữ liệu trong thư mục tạm. Mỗi kích thước chạy năm lượt. Cột thời gian cuộn là p95 của 100 khung hình egui ở 1.280 × 720 khi di chuyển vùng nhìn qua danh sách đã chọn toàn bộ. Số này đo xử lý UI trên CPU, chưa gồm khâu trình chiếu của GPU.

| Tác vụ | 1.000 bài | 10.000 bài |
|---|---:|---:|
| Lô bài đầu tiên xuất hiện, trung vị | 7,09 ms | 38,69 ms |
| Mở xong thư viện, trung vị | 197,38 ms | 2.897,75 ms |
| Luồng quét cuối cùng thoát sau Stop khi mở liên tiếp ba lần, trung vị | 0,10 ms | 1,58 ms |
| Khung hình khi cuộn, p95 | 4,29 ms | 5,35 ms |
| Chọn toàn bộ, trung vị | 0,026 ms | 0,268 ms |
| Đổi mẫu và tính lại xem trước lấy thẻ từ tên, trung vị | 2,83 ms | 40,64 ms |

Lượt mở đầu tiên sau khi tạo dữ liệu mất lần lượt 226 ms và 2.588 ms. Hệ điều hành quản lý page cache suốt phép đo, nên chưa xác định được thời gian đọc lạnh từ ổ đĩa. Ca Stop hủy ngay sau khi mở thư mục thứ ba. Một lần đọc tệp chậm đã bắt đầu vẫn có thể phải kết thúc trước khi worker nhận tín hiệu.

| Ghi thẻ hàng loạt | Thời gian chuẩn bị trên luồng UI, lớn nhất trong 5 lượt | Thời gian từ khi bắt đầu đến khi worker hoàn tất, trung vị | Kết quả mỗi lượt |
|---|---:|---:|---:|
| 100 bài | 0,267 ms | 2,98 giây | 100 thành công |
| 1.000 bài | 2,641 ms | 34,03 giây | 1.000 thành công |

Xuất CSV 1.000 hàng lời bài hát dài tạo **65.538.011 byte** trong **154,69 ms** (trung vị). Đo riêng bộ nhớ bằng năm tiến trình mới cho mỗi cách ghi trên cùng dữ liệu. Trung vị working set đỉnh giảm từ **72,11 MiB** khi tích lũy toàn bộ chuỗi xuống **8,22 MiB** khi ghi qua bộ đệm. Benchmark bộ nhớ tái tạo cách tích lũy CSV cũ trên dữ liệu không có dấu phân cách trong ô. Số đo không đại diện cho toàn bộ mức RAM của ứng dụng đang mở giao diện.

**Điểm còn đáng theo dõi.** Đổi mẫu trên 10.000 bài mất khoảng 41 ms. Ghi an toàn 1.000 tệp mất khoảng 34 giây dù phần chuẩn bị trên UI dưới 3 ms. Nên dùng hai số này làm mốc so sánh cho lần tối ưu tiếp theo. Tốc độ thực tế còn phụ thuộc kích thước tệp, ảnh nhúng và ổ đĩa.

### Chạy lại

Chạy từ thư mục gốc dự án. Hai benchmark có thuộc tính `#[ignore]` để bộ kiểm thử thường xuyên không phải tạo 10.000 tệp nhạc.

```powershell
cargo test --locked --manifest-path app/Cargo.toml
cargo test --release --locked --manifest-path app/Cargo.toml
cargo build --release --locked --manifest-path app/Cargo.toml
cargo test --release --locked --manifest-path app/Cargo.toml regression::library_performance -- --exact --ignored --nocapture
cargo test --release --locked --manifest-path app/Cargo.toml regression::long_lyrics_export_memory -- --exact --ignored
```

Để đối chiếu bộ nhớ, chạy riêng test cuối với `TAGRENAME_BASELINE_CSV=1` cho cách ghi cũ, rồi bỏ biến đó cho cách ghi mới. Đo PeakWorkingSet64 của tiến trình test, loại tiến trình Cargo và trình biên dịch.

## Kết quả kiểm tra trước khi triển khai kế hoạch

- Chạy `cargo test --locked --manifest-path app/Cargo.toml` từ thư mục dự án trước và sau ba thay đổi hiệu năng bên dưới. Cả hai lần đạt 17/17. Còn bốn cảnh báo biên dịch liên quan đến hai API egui cũ và các thành phần chưa dùng trong `track.rs`, `web.rs`.
- Bộ test hiện có kiểm tra xử lý chuỗi, bản dịch, danh mục lệnh, giao diện, thứ tự danh sách, trạng thái hoàn tác và xem trước. Các lỗi dưới đây được xác định bằng cách đối chiếu luồng gọi trong mã. Các kịch bản nghiệm thu là việc cần chạy tiếp trên bản sao dữ liệu.
- Chưa chạy phiên GUI tương tác, truy vấn MusicBrainz trực tiếp hay đo toàn luồng trên thư viện nhạc thật. Kết quả đo riêng bước sắp xếp nằm ở cuối báo cáo.

## Đợt 1 — bảo vệ dữ liệu trước khi phát hành

| Ưu tiên | Phát hiện và tác động | Cách xử lý | Ca nghiệm thu |
|---|---|---|---|
| P1 | `app.rs::undo_rename` gọi thẳng `fs::rename(now, before)`. Nếu tên cũ đã được một tệp khác sử dụng, nền tảng cho phép thay đích có thể ghi đè tệp đó. Hàm còn thử xóa thư mục cha của tệp vừa dời dù thư mục có thể đã tồn tại trước thao tác. | Dùng thao tác đổi tên có bảo đảm từ chối đích đã tồn tại, xử lý riêng đổi hoa/thường. Ghi lại đúng các thư mục được tạo. Giữ mục xung đột trong lịch sử để thử lại. | Đổi A thành B, tạo A mới rồi Undo. So sánh nội dung cả hai tệp. Undo khi đích là thư mục rỗng có sẵn phải giữ lại thư mục. |
| P1 | `dlg_misc.rs::run_import` dùng kết quả khớp đầu tiên khi XLSX chỉ có cột tên tệp. Hai thư mục cùng có `01.mp3` có thể dẫn đến ghi nhầm. Chế độ chỉ nhập vào vùng chọn kiểm tra vùng chọn sau khi đã lấy kết quả đầu tiên, nên cũng có thể bỏ sót bài đã chọn. | Lập chỉ mục đường dẫn và tên trong phạm vi nhập. Ưu tiên đường dẫn, chỉ chấp nhận tên khớp duy nhất. Trả riêng các dòng trùng, thiếu đích và lỗi ghi. | Nhập vào hai thư mục có tệp trùng tên. Khi chọn cả hai, dòng chỉ có tên phải được báo trùng. Khi chọn một, chỉ bài đó được sửa. |
| P1 | `ui_main.rs::cmd_web` lập danh sách cả thư mục cho lệnh tra album theo thư mục. Ngay khi vẽ, `web_ui.rs::album_panel` có thể thay danh sách này bằng vùng chọn hoặc bài đang focus. Tra theo độ dài vì thế có thể dùng cả album nhưng lúc ghi chỉ còn một bài. | Giữ nguồn danh sách của phiên tra cứu (thư mục hoặc vùng chọn). Dùng cùng danh sách có thứ tự cho truy vấn, xem trước và ghi. | Chọn riêng bài 5 trong thư mục 10 bài, mở lệnh tra theo thư mục. Kiểm tra cả 10 cặp bài–tệp trước và sau khi sắp xếp. |
| P1 | `web_ui.rs::web_poll` nhận chi tiết album mới nhưng vẫn giữ ảnh và cờ ghi ảnh của album trước. `write_web_album` bỏ qua lỗi ghi ảnh, còn tác vụ sau ghi nhận toàn bộ `d.files`, kể cả tệp ghi lỗi hoặc không có bài tương ứng. | Gắn ảnh và chi tiết với ID bản phát hành, bỏ dữ liệu cũ khi đổi album. Trả kết quả thẻ/ảnh cho từng tệp. Chỉ chạy tác vụ tiếp trên các tệp thành công thuộc ánh xạ đã duyệt. | Nạp album A kèm ảnh rồi nạp B. B không được nhận ảnh A. Thêm một tệp chỉ đọc và một tệp dư, xác nhận cả hai được loại khỏi tác vụ sau ghi. |
| P1 | `track.rs::save_fields` ghi thẻ chính trước bước đồng bộ ID3v1 hoặc phần bổ sung MP4. Nếu bước sau lỗi, tệp có thể đã thay đổi, timestamp chưa được khôi phục, còn `app.rs::save_changes` chỉ ghi lịch sử Undo khi toàn bộ hàm thành công. | Chuẩn bị bản ghi tạm cùng ổ, kiểm tra kết quả trước khi thay tệp gốc và bảo toàn thuộc tính tệp. Nếu có định dạng cần ghi tại chỗ, trả rõ trạng thái ghi một phần và giữ dữ liệu khôi phục. | Gây lỗi có kiểm soát ở bước ghi thứ hai trên bản sao MP3/MP4. So sánh thẻ, âm thanh, thời gian sửa và khả năng phục hồi. |

## Đợt 2 — kết quả hiển thị và khả năng thử lại

| Ưu tiên | Phát hiện trong mã | Xử lý và điều kiện đạt |
|---|---|---|
| P2 | `app.rs::undo_last` lấy cả nhóm hoàn tác thẻ ra khỏi lịch sử trước khi ghi. Tệp ghi lỗi chỉ còn trong thông báo. | Giữ các mục lỗi theo đúng thứ tự. Khóa một trong hai tệp, hoàn tác, mở khóa và thử lại. Lần hai chỉ xử lý tệp còn lại. |
| P2 | `app.rs::reload` xóa tập chỉ số bị ẩn nhưng giữ nội dung ô lọc. `poll_loading` thêm các lô mới mà không áp bộ lọc. | Tách các mục ẩn thủ công khỏi kết quả lọc. Áp mẫu hiện hành cho từng lô và cho bài vừa đổi thẻ. Sau Refresh, mọi dòng phải khớp mẫu đang hiển thị. |
| P2 | `ui_modes.rs::rename_preview` coi đích thuộc tập tệp nguồn là hợp lệ trong một số trường hợp. `app.rs::do_rename` xử lý lần lượt và `unique_target` có thể bỏ qua hoặc thêm hậu tố vào chính đích đó. | Dùng chung kế hoạch đích đã giải quyết xung đột cho bảng và thao tác ghi. Kiểm thử hoán đổi A/B, hai nguồn cùng đích và đích bị chiếm sau khi xem trước. |
| P2 | `web_ui.rs::write_web_album` luôn đặt đuôi ảnh thư mục là JPG dù ghi nguyên byte tải về. `ui_panels.rs` cũng có nhánh chép ảnh vào `folder.jpg`. | Chọn đuôi theo định dạng thật hoặc mã hóa sang JPEG. Mở lại ảnh PNG và JPEG bằng bộ đọc kiểm tra định dạng sau cả hai luồng. |
| P2 | `settings.rs::save_opts` giới hạn padding ở 64 KB sau khi UI cho nhập đến 2.000 KB. `Settings::save` ghi trực tiếp JSON và bỏ qua lỗi. | Làm rõ ý nghĩa ngưỡng trong UI và khi ghi. Lưu cấu hình qua tệp tạm, báo lỗi nếu thất bại. Thử các mốc 64, 300, 2.000 và thư mục cấu hình chỉ đọc. |

## Ba tối ưu đã áp dụng

| Vị trí | Thay đổi | Bằng chứng và đánh đổi |
|---|---|---|
| `ui_list.rs::file_list` | Mượn danh sách dòng và cấu hình khi vẽ bảng. | Loại hai lần clone mỗi lần vẽ, gồm cả đường dẫn ở các dòng thư mục. Bảng vẫn dùng cơ chế chỉ vẽ dòng trong vùng nhìn. Chưa đo thời gian khung hình. |
| `app.rs::reload` | Lưu khóa đường dẫn viết thường trong lúc sắp xếp. | Benchmark Rust tối ưu hóa trên Windows với 20.000 đường dẫn tổng hợp, 8 lượt xen kẽ thứ tự chạy, kết quả hai thuật toán bằng nhau từng lượt. Trung vị bước sort giảm từ **46,15 ms xuống 3,51 ms**. Số lần tạo khóa giảm từ 615.368 xuống 20.000. Đổi lại cần bộ nhớ tạm cho các khóa. |
| `web_ui.rs::write_web_album` | Đổi kích thước ảnh bìa một lần cho album và dùng lại bộ đệm cho các tệp. | Với N bài có ảnh cần đổi kích thước, số lần gọi bộ đổi ảnh giảm từ N xuống 1. Khi chuyển đổi lỗi vẫn dùng ảnh gốc. Mỗi tệp vẫn cần ghi thẻ riêng. |

Điều kiện phép đo sort: tên dạng `Music/Album_XXXX/Track_YYYYY.mp3`, sinh thư mục bằng `(i*7919)%967` và số bài bằng `(i*7907)%20000`. Chỉ tính thời gian sắp xếp trong bộ nhớ. Đọc ổ đĩa, giải mã thẻ và dựng giao diện cần đo riêng.

## Đợt 3 — đo hiệu năng toàn ứng dụng

1. **Mở và hủy quét thư viện.** Trong `app.rs::reload/collect_files`, yêu cầu hủy hiện làm mất receiver, nhưng luồng nền vẫn có thể duyệt hết thư mục và sort trước khi dừng ở lần gửi batch. Thêm tín hiệu hủy kiểm tra khi duyệt thư mục và trước bước sort/đọc thẻ. Đo thời gian đến dòng đầu, thời gian hoàn tất và lượng I/O còn lại sau Stop khi đổi liên tiếp ba thư mục.
2. **Cuộn, chọn và xem trước.** `display_files` clone bộ nhớ đệm, `selection` quét danh sách, còn `ui_modes.rs::preview_key` đưa danh sách chỉ số vào chuỗi mỗi lần kiểm tra. Đo thời gian khung hình p95 khi cuộn, chọn tất cả và đổi mẫu trên 1.000/10.000 bài. Nếu các hàm này chiếm đáng kể, dùng dữ liệu mượn, bộ đếm có sẵn và số phiên bản vùng chọn. Kiểm tra thứ tự sau sort, lọc và thu gọn thư mục.
3. **Ghi hàng loạt và nhập/xuất.** `bulk_edit`, ghi album và nhập XLSX chạy trên luồng UI. Thử 100/1.000 bài, đo khoảng lâu nhất UI ngừng phản hồi và thời gian tổng. Chuyển I/O dài sang worker theo từng tệp với kết quả và Undo theo thao tác. Với CSV/TSV/HTML/XML, `export.rs::export` tạo toàn bộ nội dung trong RAM. Đo mức RAM đỉnh trên bảng có lời bài hát dài trước khi chuyển sang ghi theo dòng vào tệp tạm.
4. **Nghiệm thu trên bản release.** Dùng cùng thư viện thử, cùng máy và cấu hình, tách lần đọc lạnh/ấm. Ghi trung vị ít nhất 5 lượt, p95 thời gian khung hình, RAM đỉnh và số tệp thành công/lỗi. Bao phủ MP3, FLAC, M4A, tên tiếng Việt, ảnh JPEG/PNG, tệp hỏng, thư mục chỉ đọc. Kiểm tra lại playlist M3U8, CSV/XLSX, phím tắt, bản dịch và tùy chọn sau khi khởi động lại. Điều kiện phát hành là các ca P1 đạt, dữ liệu ngoài vùng chọn còn nguyên và mọi lỗi ghi đều có danh sách tệp để thử lại.
