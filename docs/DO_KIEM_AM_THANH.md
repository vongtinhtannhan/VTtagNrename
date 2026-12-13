# Báo cáo kiểm tra BPM và ReplayGain

Ngày 13/12/2026 · Windows · FFmpeg 9.0.1 · ebur128 0.1.11

## Phương pháp

Chạy trong thư mục app. Các bài thử tạo dữ liệu trong thư mục tạm. Không dùng thư viện nhạc cá nhân.

~~~powershell
$env:TAGRENAME_TEST_FFMPEG = (Get-Command ffmpeg).Source
cargo test --offline analysis:: -- --include-ignored --nocapture
~~~

FFmpeg tạo xung sin 880 Hz, dài 60 ms mỗi phách, 20 giây mỗi tệp, stereo 44,1 kHz. So sánh với bộ lọc ebur128=peak=sample của FFmpeg trên chính tệp đã mã hóa. Giá trị tham chiếu chỉ in một chữ số thập phân. Sai số dưới đây là chênh lệch so với số được in, không phải cam kết độ chính xác tuyệt đối.

| Định dạng | BPM gốc → đo | Tin cậy | LUFS đo / tham chiếu | Đỉnh dBFS đo / tham chiếu |
|---|---|---|---|---|
| MP3 | 60 → 60 | 100% | −19,880 / −19,9 | −10,481 / −10,5 |
| FLAC | 90 → 90 | 95% | −19,787 / −19,8 | −10,969 / −11,0 |
| M4A (AAC) | 120 → 120 | 100% | −19,446 / −19,5 | −9,982 / −10,0 |
| FLAC | 180 → 180 | 95% | −18,636 / −18,6 | −10,969 / −11,0 |

- Cả bốn tệp có mã băm BLAKE3 của luồng PCM f32le giống nhau trước khi duyệt, khi xem trước và sau khi lưu BPM cùng ReplayGain bài. Kiểm thử riêng ghi và đọc lại cả bốn trường ReplayGain cùng BPM trên MP3, FLAC và M4A.
- FLAC im lặng không có đề xuất. Hai đoạn nhịp 90 và 150 BPM nối tiếp trên đường bao năng lượng được đánh dấu nhịp thay đổi. Bộ thử tổng hợp không đại diện cho mọi bản thu thật, nhất là nhạc phức tạp, nhịp lệch và nhạc có đoạn đầu dài.
- Kiểm thử album kiểm tra thiếu bài, tổng số, loại khối quá nhỏ và giữ đỉnh lớn nhất. Chưa đối chiếu kết quả toàn album với phần mềm đo độc lập.
- Kiểm thử bộ nhớ đệm chạy lại trên tệp nguyên vẹn, kiểm tra mã băm thay đổi khi thay nội dung cùng kích thước và hủy khi đang đọc.

## Cách tính và giới hạn

1. Đọc các thông số có sẵn bằng Lofty. Đọc codec MP4 từ thuộc tính luồng và lớp MPEG từ khung đầu sau ID3v2. Kiểu bitrate MP3 dựa vào Info, Xing hoặc VBRI. Không suy ra kiểu từ bitrate trung bình. Ô chưa biết hiện dấu —, khi xuất bảng để trống.
2. Giải mã cục bộ bằng FFmpeg ở tần số gốc với một hoặc hai kênh. Một tiến trình giải mã tại một thời điểm, kênh truyền giới hạn ba khối. Không giữ PCM nguyên album trong RAM. Bộ nhớ đệm trong phiên giữ tối đa 512 kết quả theo BLAKE3 toàn tệp và phiên bản thuật toán. Đổi thẻ cũng làm mất hiệu lực kết quả cũ. Chạy lại vẫn cần đọc tệp để kiểm tra mã băm.
3. BPM dựa trên tự tương quan của phần tăng năng lượng, lấy mẫu đường bao 200 lần mỗi giây. Xét từng đoạn 10 giây trong 180 giây đầu, bỏ đoạn dưới 6 giây, tìm nhịp 50–240 BPM. Độ tin cậy là điểm tương quan có xét độ nhất quán giữa các đoạn có nhịp, không phải xác suất. Cho phép sửa thủ công. Không chọn sẵn nếu dưới 60% hoặc nhịp thay đổi.
4. Áp dụng [hướng dẫn đo EBU](https://tech.ebu.ch/docs/tech/tech3341.pdf) với [ebur128](https://docs.rs/ebur128/latest/ebur128/struct.EbuR128.html). Dùng khối 400 ms bước 100 ms, ngưỡng tuyệt đối −70 LUFS và tương đối −10 LU, gộp năng lượng theo khoảng 0,1 LU. Với album, gộp các khối trước khi áp ngưỡng tương đối. Mức chỉnh bằng −18 trừ độ lớn tích hợp theo [ReplayGain 2.0](https://wiki.hydrogenaudio.org/index.php?title=Revised_ReplayGain_specification). Đỉnh là trị tuyệt đối lớn nhất của mẫu đã giải mã, ghi theo tỉ lệ tuyến tính. Không đo true peak, không tự giới hạn mức chỉnh để tránh clipping.
5. Chỉ lưu sau khi duyệt. Các cặp gain và peak là dữ liệu thẻ, trình phát cần hỗ trợ ReplayGain. Nếu tệp thay đổi sau khi phân tích, cần phân tích lại.
