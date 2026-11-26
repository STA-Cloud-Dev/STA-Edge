# Cập nhật Windows từ GitHub Releases

Ứng dụng 0.1.0 kiểm tra stable release tại:

https://github.com/STA-Cloud-Dev/STA-Edge/releases/

Lần mở app có một lượt kiểm tra nền; người dùng cũng có thể bấm **Check Update**. Không tải bộ cài khi mới kiểm tra. Khi có bản mới tương thích, app hiện phiên bản và release notes, hỏi người dùng có muốn cập nhật không. Chỉ sau khi người dùng đồng ý, app mới tải, xác minh chữ ký rồi khởi chạy NSIS ở chế độ passive. Tauri updater đóng app và yêu cầu bộ cài mở lại ứng dụng sau khi cài.

Không bỏ qua chữ ký hoặc chấp nhận URL do frontend cung cấp. Manifest phải cùng release/version, bộ cài phải từ repository STA-Cloud-Dev/STA-Edge, HTTPS, tên `STA-Proxy-Manager-Windows-x64-Setup-V0-1-0.exe`. Không hạ phiên bản, không chọn draft/prerelease. Nếu Workspace Cloud có pending hoặc editor chưa lưu, app chặn cài cập nhật.

## Chuẩn bị release

Chạy `build-exe.bat`. Tên file tự lấy version từ package.json và đối chiếu với Cargo/Tauri; 0.1.0 chuyển thành V0-1-0. Khi script báo thành công, thư mục `output` chứa:

```text
STA-Proxy-Manager-Windows-x64-V0-1-0.exe
STA-Proxy-Manager-Windows-x64-Setup-V0-1-0.exe
STA-Proxy-Manager-Windows-x64-Setup-V0-1-0.exe.sig
latest.json
SHA256SUMS.txt
```

Tạo GitHub Release với tag chính xác `v<version>`, ví dụ `v0.1.0`, trùng Cargo/package/Tauri version. Đính kèm các file trên; tối thiểu updater cần Setup EXE và `latest.json`. File `.sig` được dùng để tạo manifest và nên phát hành cùng bộ cài. Giữ nguyên tên file trong `output`, không dùng tên khác từ thư mục NSIS build trung gian.

Không có thao tác tự push, tạo tag hoặc phát hành GitHub Release trong phiên triển khai này. Nếu release không có manifest ký số hợp lệ, app sẽ báo lỗi thay vì tự chạy một EXE không xác minh được. Bản cũ chưa có updater, hoặc bản thử nghiệm có cùng version với bản mới, cần cài đè bằng Setup thủ công một lần; không gỡ app để giữ dữ liệu.

## Khóa ký

Public key nằm trong `windows/src-tauri/updater.pub` và được nhúng vào `tauri.conf.json`. Private key của kênh hiện tại được tạo một lần và bảo vệ bằng Windows DPAPI tại:

```text
%LOCALAPPDATA%\STACloud\STA-Edge\signing\updater.key.dpapi
```

Private key không nằm trong Git. Không tạo khóa thay thế cho các bản phát hành tiếp theo: người dùng hiện tại chỉ chấp nhận khóa tương ứng public key đã nhúng. Giữ bản sao an toàn; DPAPI chỉ giải mã được trong ngữ cảnh tài khoản Windows đã lưu.

Máy hiện tại có thêm bản sao **đã mã hóa DPAPI** trong `.private-signing/updater.key.dpapi` ở gốc project, để không phụ thuộc khả năng nhìn thấy thư mục AppData từ môi trường khởi chạy. Cả thư mục `.private-signing/` và mọi file `.dpapi` đều bị Git ignore. Không đưa thư mục này lên Git hoặc GitHub Release. Khi chuyển máy, cần cung cấp khóa gốc qua secret environment hoặc cơ chế sao lưu khóa phù hợp; sao chép DPAPI sang tài khoản/máy khác có thể không giải mã được.

Thứ tự chọn khóa: `TAURI_SIGNING_PRIVATE_KEY` trong environment; đường dẫn `-SigningKeyPath` được chỉ định; nếu không chỉ định thì `.private-signing/updater.key.dpapi` trong project, sau đó đường dẫn AppData ở trên. Đường dẫn chỉ định không tồn tại sẽ báo lỗi, không âm thầm dùng khóa khác. Không tự sinh hoặc thay khóa.

Build kiểm tra tồn tại/giải mã khóa ngay từ preflight; nếu thiếu, báo đường dẫn và tài khoản Windows trong `output/build-error.txt`, giữ cửa sổ `.bat` để xem. Có thể chỉ định khóa gốc bằng `-SigningKeyPath "C:\path\updater.key.dpapi"`. `-CheckOnly` kiểm tra điều kiện mà không build. Thiếu khóa không bị bỏ qua và không tự phát sinh khóa mới.

Build script nạp khóa sau bước cài dependency/test, chỉ giữ trong environment của tiến trình build và xóa biến khi xong. CI hoặc máy build khác có thể cung cấp `TAURI_SIGNING_PRIVATE_KEY` và `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` qua secret environment; script ưu tiên các biến đã cung cấp. Không đưa chúng vào repository, command line hay log. Nếu thiếu khóa, build release dừng với lỗi rõ ràng.

Chữ ký updater là chữ ký Minisign của gói cài, khác Authenticode. Bản hiện tại chưa ký Authenticode; Windows có thể hiển thị publisher chưa được xác thực.

## Kiểm tra

Test artifact `release_signature_matches_embedded_public_key` đọc Setup và `.sig` do build tạo, xác minh bằng public key nhúng và kiểm tra payload đã bị sửa phải bị từ chối. Test không chạy bộ cài. Việc tải/cài từ một GitHub release mới thực tế cần release có phiên bản lớn hơn bản app đang chạy.


Bản build ngày 26/11/2026 đã xác minh chữ ký của Setup thật bằng public key nhúng và thử sửa payload để xác nhận bị từ chối. Endpoint GitHub latest hiện trả 404 (chưa có stable release công khai tại lúc kiểm tra); không tự phát hành file lên GitHub.


Android dùng cùng GitHub Releases nhưng manifest riêng `latest-android.json`. APK được tải bên trong app và xác minh Minisign, version, package ID, certificate ký Android trước khi mở trình cài hệ thống. Xem `apk/README.md`. Không mở tab trình duyệt, không gỡ app hay xóa dữ liệu. Android vẫn yêu cầu quyền cài từ nguồn này và xác nhận của người dùng.
