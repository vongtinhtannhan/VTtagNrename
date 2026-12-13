# VT Tag & Rename

Ứng dụng Windows để sửa thẻ nhạc và đổi tên tệp theo mẫu. Phiên bản hiện tại là **1.0.1**.

![Ảnh giao diện VT Tag & Rename](shots/vi.png)

## Tính năng

- Đọc và sửa thẻ của nhiều định dạng âm thanh, gồm ID3, Vorbis, MP4 và APE.
- Sửa thẻ hàng loạt, ảnh bìa và tên tệp theo mẫu.
- Lấy trường thẻ từ tên tệp và xem trước thay đổi trước khi áp dụng.
- Tra cứu album qua MusicBrainz và Cover Art Archive.
- Nhập, xuất bảng tính và làm việc với danh sách phát M3U.
- Hỗ trợ tiếng Việt và tiếng Anh.

## Cài đặt

Tải [bộ cài Windows phiên bản mới nhất](https://github.com/vongtinhtannhan/VTtagNrename/releases/latest/download/VT_TagRename_Setup_1.0.1.exe). Bộ cài cho phép tạo lối tắt Desktop và thêm lệnh mở thư mục từ menu chuột phải.

Xem [hướng dẫn sử dụng](docs/huong_dan.html) để biết thêm chi tiết.
Các ghi chú kỹ thuật được liệt kê trong [danh mục tài liệu](docs/README.md).

## Dựng từ mã nguồn

Cần cài Rust và Cargo. Từ thư mục dự án, chạy:

```powershell
cargo build --release
cargo run -- "D:\Music"
```

Để tạo bộ cài Windows, cài Inno Setup 6 rồi chạy `installer/build_installer.ps1` trong PowerShell.

## Giấy phép

Mã nguồn được cấp phép theo [MIT](LICENSE).
