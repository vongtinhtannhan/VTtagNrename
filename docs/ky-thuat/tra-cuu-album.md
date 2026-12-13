# Tra cứu album và lời có mốc thời gian

Cập nhật ngày 13/12/2026. Đây là ghi chú triển khai và điều kiện dịch vụ tại thời điểm rà soát. Phát hành ứng dụng theo giấy phép mã nguồn mở không thay thế điều khoản riêng của từng dịch vụ API.

## Vòng đời truy vấn

- Lớp Provider trong [provider.rs](../../src/provider.rs) nhận truy vấn bằng văn bản, thời lượng hoặc dấu vân tay. Mã bản phát hành MusicBrainz liên kết album và ảnh. Kết quả AcoustID chỉ dùng để tìm bản phát hành. Người dùng quyết định ghép và ghi sau khi xem trước.
- Mỗi bảng mới cần đồng ý trước khi kết nối. F9 chuẩn bị truy vấn thời lượng. Trang tìm ảnh bằng trình duyệt là dịch vụ ngoài, chịu chính sách của trang người dùng chọn.
- Một lượt gọi cách lượt trước tối thiểu 1,1 giây trong tiến trình. Mỗi yêu cầu chờ tối đa 15 giây. Lỗi kết nối được thử lại một lần. HTTP 429 và 503 dừng để người dùng thử sau. Hủy chặn các bước tiếp theo và bỏ phản hồi đến muộn. Yêu cầu đã phát đi có thể còn chạy đến khi hết hạn.
- Lưu tối đa 8 phản hồi JSON GET, mỗi phản hồi tối đa 4 MiB trong RAM. Hết hạn sau 5 phút và dọn ở lượt tra tiếp theo. Không lưu đệm POST, khóa, PCM hay ảnh trên đĩa. Người dùng có thể chủ động lưu ảnh hoặc ghi thẻ.
- Ghép theo đĩa và số bài nếu thời lượng chênh tối đa 4 giây hoặc thiếu thời lượng. Sau đó thử thời lượng gần nhất trong 4 giây. Đồng hạng thì để trống. Có thể chỉnh tay, bỏ qua hoặc ghép theo thứ tự. Không dùng lại một bài cho nhiều tệp.

## MusicBrainz và Cover Art Archive

- [API MusicBrainz](https://musicbrainz.org/doc/MusicBrainz_API) cho phép tra cứu công khai không cần khóa. Dùng User-Agent riêng và tuân thủ [hạn mức](https://musicbrainz.org/doc/MusicBrainz_API/Rate_Limiting). [Giấy phép dữ liệu](https://musicbrainz.org/doc/About/Data_License) phân biệt dữ liệu lõi CC0 và dữ liệu bổ sung. Không phân phối lại bộ dữ liệu. Cần xem xét riêng dữ liệu bổ sung như thể loại khi xuất bản.
- [API Cover Art Archive](https://musicbrainz.org/doc/Cover_Art_Archive/API) trả danh sách theo mã bản phát hành, sau đó lấy từng ảnh bằng mã ảnh. Không cần khóa. Chủ động giới hạn như MusicBrainz. Chỉ tải tối đa 100 mục danh sách, không tải trước hàng loạt ảnh. [Quyền đối với ảnh](https://musicbrainz.org/doc/Cover_Art_Archive) thuộc chủ sở hữu tương ứng. Chỉ nhúng hoặc lưu ảnh khi có quyền. Chặn ghi đè bằng thao tác tạo mới. Ảnh gốc trong thư mục không phụ thuộc chuyển đổi JPEG khi nhúng.

## AcoustID và giải mã

- [Điều kiện và API](https://acoustid.org/webservice) giới hạn dịch vụ miễn phí cho mục đích phi thương mại, tối đa 3 yêu cầu/giây/người dùng. Nhà phát triển [đăng ký ứng dụng](https://acoustid.org/new-application), cấu hình khóa ứng dụng trong biến môi trường ACOUSTID_APP_KEY. Gửi khóa bằng tiêu đề Acoustid-App-Key, không đặt vào URL, nhật ký, JSON tác vụ hay cấu hình chung. Không cần khóa người dùng. Không gửi dữ liệu đóng góp.
- [Dữ liệu AcoustID](https://acoustid.org/database) có điều khoản riêng cho ánh xạ MusicBrainz. Chỉ dùng mã bản ghi để tra MusicBrainz. Không sao chép cơ sở dữ liệu. Nếu thiếu khóa, bỏ qua nhận diện. Ngưỡng điểm 0,80 và chênh lệch 0,05 là lựa chọn của ứng dụng, không phải cam kết độ chính xác.
- [FFmpeg](https://ffmpeg.org/legal.html) là chương trình cục bộ do người dùng cài, không đóng gói hoặc liên kết. Giấy phép phụ thuộc cấu hình bản dựng. Giải mã tệp đầu tiên tối đa 120 giây PCM mono 11025 Hz, 16 bit. Tắt giao thức mạng, chờ tối đa 40 giây. [rusty-chromaprint 0.3](https://github.com/darksv/rusty-chromaprint) dùng MIT, [base64](https://crates.io/crates/base64) dùng MIT hoặc Apache-2.0. Giữ thông báo bản quyền và giấy phép phụ thuộc khi phát hành. Chỉ gửi dấu vân tay nén cùng thời lượng đầy đủ qua HTTPS POST. Tệp ngắn hơn 8 giây bị bỏ qua.

## Nguồn tạm hoãn

- [Discogs](https://support.discogs.com/hc/en-us/articles/360009334593-API-Terms-of-Use) yêu cầu giới hạn lưu và độ mới khi hiển thị. Chưa xác nhận cách áp dụng cho thẻ lưu lâu dài và bản sao lưu. Không thực hiện yêu cầu, cấp token hay ghi dữ liệu Discogs. Chỉ xem xét lại sau khi xác nhận quyền lưu, yêu cầu ghi nguồn và hạn mức tương ứng.
- Chưa xác nhận quyền tìm, lưu và phân phối lời từ nhà cung cấp trực tuyến. Không kết nối nguồn lời. Trình sửa LRC chỉ dùng dữ liệu người dùng chọn, UTF-8 tối đa 2 MiB. Không ghi đè tệp và không chuyển mốc sang trường Lyrics.
