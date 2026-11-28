# STA Proxy Manager SSL

Ứng dụng Windows quản lý hạ tầng Caddy qua SSH, viết bằng Rust + Tauri 2 + React/TypeScript. Source Windows nằm trong `windows/`, Android trong `apk/`, dùng chung Rust/React. Dùng icon gốc trong `logo/`.

## Version Windows / Android

Mở `check-version.bat` để xem phiên bản hiện tại: 1 giữ nguyên, 2 đổi đồng thời các file cấu hình và versionCode, 0 thoát. `verwindows.txt` / `verapk.txt` chỉ chứa version hiện tại. Phiên bản trong giao diện, bao gồm Về ứng dụng, đọc trực tiếp từ package metadata. Xem [versioning](docs/versioning.md).

## Windows code signing

Chạy `create-authenticode.bat` để tạo chứng chỉ Authenticode tự ký riêng cho STA Cloud; build Windows tự dùng khóa này khi có sẵn. Chứng chỉ tự ký chưa được Windows tin cậy công khai và không bảo đảm hết cảnh báo SmartScreen. `.sig` là chữ ký updater riêng, dùng cả Windows và Android. Xem [hướng dẫn ký](docs/code-signing.md) và [phân biệt chữ ký](docs/signatures.md). Chưa có chứng chỉ CA/SignPath Foundation được kích hoạt.

## Giấy phép và quyền riêng tư

Mã gốc của STA Cloud dùng [MIT License](LICENSE). Thư viện bên thứ ba giữ giấy phép riêng: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), [licenses/manifest.json](licenses/manifest.json) và [SOURCE_CODE.md](SOURCE_CODE.md). Giấy phép và thông báo được cấu hình đóng gói cùng ứng dụng. Xem [PRIVACY.md](PRIVACY.md) và [CODE_SIGNING_POLICY.md](CODE_SIGNING_POLICY.md).

Build Windows xuất thêm ZIP gồm EXE độc lập và thư mục `legal/`. Khi phân phối bản chạy độc lập, dùng ZIP này để giữ các giấy phép đi kèm. Bộ cài cũng chứa các tài liệu giấy phép trong thư mục `legal`.

## Build EXE

Chạy từ thư mục dự án:

```bat
build-exe.bat
```

Kết quả sau khi build thành công:

```text
output/STA-Proxy-Manager-Windows-x64-V0-1-0.exe
output/STA-Proxy-Manager-Windows-x64-Setup-V0-1-0.exe
output/STA-Proxy-Manager-Windows-x64-Setup-V0-1-0.exe.sig
output/latest.json
output/SHA256SUMS.txt
output/build.log
```

`build-exe.bat -NoSetup` chỉ build EXE ứng dụng. `-SkipChecks` bỏ kiểm tra trước build khi đang phát triển; mặc định chạy format, Clippy, Rust tests, frontend tests và npm audit.

Nhấp đúp `build-exe.bat` sẽ giữ cửa sổ ở cuối đến khi bấm phím, kể cả khi lỗi. Log đầy đủ ở `output/build.log`; lỗi có thêm `output/build-error.txt` và giai đoạn lỗi trong `output/build-state.json`. Build tự kiểm tra version/khóa ký trước khi cài dependency. Tauri tự chạy `npm run build` qua `beforeBuildCommand` trước khi biên dịch Rust/EXE, không cần chạy riêng.

`build-exe.bat -CheckOnly` chỉ kiểm tra điều kiện/version/khóa ký, không build. Dùng `build-exe.bat -NoPause ...` khi gọi tự động (đặt `-NoPause` đầu tiên). `-SigningKeyPath "C:\path\updater.key.dpapi"` chọn file khóa DPAPI gốc; vẫn phải chạy bằng tài khoản Windows giải mã được khóa đó.

Build release cần khóa ký updater của đúng kênh; xem docs/updating.md. Bộ test shell yêu cầu Git Bash. Các tài nguyên test đều nằm riêng trong .tools/qa.

Cần Node.js 22.12+ hoặc bản mới tương thích Vite, Rust stable MSVC, WebView2 và Git Bash cho shell tests. Cài Rust bằng rustup từ [rustup.rs](https://rustup.rs). Chạy `install-package.bat` để tự chuẩn bị rustfmt/clippy, bộ công cụ Windows và Android (JDK/SDK/NDK). Có thể chọn `-Platform Windows` hoặc `-Platform Android`; mặc định cài cả hai. Bộ build cũng tự chuẩn bị công cụ còn thiếu. Log nằm trong `output/install-package.log`. Nếu Cargo chưa có trong PATH, script tự tìm `%USERPROFILE%\.cargo\bin`.

**Không yêu cầu cài Visual Studio Build Tools.** Bộ build dùng LLVM portable + Microsoft CRT/Windows SDK từ các nguồn chính thức, đặt riêng trong `.tools/`. `scripts/setup-portable.ps1` tải và giải nén các thành phần này; không chạy trình cài LLVM hoặc sửa thiết lập hệ thống. Lần chuẩn bị đầu cần Internet; install-package.bat tự chuẩn bị 7-Zip portable nếu máy chưa có. Microsoft SDK/CRT có điều khoản cấp phép được xwin chấp nhận khi chuẩn bị. WebView2 cần để chạy app; Setup NSIS có bootstrapper WebView2.

## Chức năng bản Windows 0.1.0

- Dashboard từ dữ liệu thật, không có dữ liệu mẫu trong Release.
- Node: thêm/sửa/xóa/nhân bản metadata, tìm kiếm, lọc, bật/tắt kết nối.
- SSH password hoặc SSH key OpenSSH/PEM, bao gồm passphrase nếu thư viện hỗ trợ.
- Kiểm tra Host Key trước xác thực; lần đầu phải duyệt fingerprint. Khi fingerprint đổi, nhập lại hostname để xác nhận thay thế.
- SSH Keys riêng: nhập file qua hộp chọn Windows hoặc dán nội dung, kiểm tra key/passphrase, fingerprint/public key, sao chép public key, chặn xóa key đang được Node sử dụng.
- Đọc OS/kernel, identity, CPU cores/load, RAM, disk, uptime, IP nội bộ, Caddy/Certbot version, trạng thái Caddy, timer Certbot và ports qua SSH.
- Thêm/sửa/xóa Domain; Advanced Editor có syntax highlighting, tìm/replace, undo/redo và completion.
- Preview diff, validate import graph, checksum locking, backup mã hóa/kiểm chứng, atomic apply, Reload/Restart và rollback.
- Điều khiển Caddy Start/Stop/Reload/Restart/Enable/Disable với xác nhận.
- SSL/Certbot: list, Renew single/all, Force, Dry Run, Issue Standalone/Webroot; recovery bằng systemd task độc lập SSH.
- Task Manager, truy vấn sau reconnect, Recovery, Backup & Restore.
- Check Update: GitHub Releases, hỏi trước khi tải, xác minh chữ ký và chạy Setup.
- Lịch sử cục bộ, dark/light/system theme, tiếng Việt/English.
- Workspace Local hoặc Cloud: MySQL, MariaDB (cùng driver MySQL), PostgreSQL. Lưu tự động sau thay đổi, Save Cloud, nút Đồng bộ, kiểm tra revision chống ghi đè.

Cloud Workspace dùng cùng database và Workspace ID để chia sẻ giữa các thiết bị. Bản này là Windows; Android dùng chung Rust/React, có project trong `apk`; xem hướng dẫn build và trạng thái kiểm chứng. Cấu trúc payload Cloud có version để bản Android sau này có thể dùng chung.

## Workspace

Bấm thẻ Workspace ở sidebar. Chọn Local hoặc Cloud.

**Local:** SQLite trong `%LOCALAPPDATA%\vn.stacloud.proxy-manager\sta-proxy-manager.db`. Credential mã hóa Windows DPAPI, chỉ tài khoản Windows lưu nó mới giải mã được.

**Cloud:** nhập engine, host, port, database name, username, password và Workspace ID. Database phải tồn tại; tài khoản cần quyền CREATE, SELECT, INSERT, UPDATE trên bảng `sta_proxy_workspaces`. Không nhập URL phpMyAdmin; app kết nối trực tiếp database, nên server phải cho phép thiết bị kết nối. Không tự mở firewall hay chỉnh cấu hình database.

Cloud mặc định xác minh TLS và hostname chứng chỉ database. Chỉ tắt TLS nếu đã chọn sử dụng kết nối không TLS; bài test nội bộ dùng loopback không TLS. Không bỏ qua lỗi chứng chỉ âm thầm.

Theo lựa chọn của chủ dự án, payload Cloud **không mã hóa** và bao gồm mật khẩu SSH, private key/passphrase đã nhập. Người có quyền đọc database đọc được các giá trị này. Cloud data làm việc nằm trong SQLite in-memory; không sao chép vào Local Workspace. Có tùy chọn nhớ kết nối Workspace trên thiết bị bằng profile mã hóa DPAPI; mở lại app và chọn profile đã lưu. Profile kết nối không đồng bộ sang database Cloud.

Mỗi sửa đổi tự Save Cloud với optimistic locking. Nút **Đồng bộ** tải phiên bản database về. Nếu thiết bị khác đã sửa, app yêu cầu đồng bộ trước khi ghi. Nếu mất mạng khi lưu, app giữ thay đổi trong RAM và báo pending: thử Save Cloud lại, hoặc xác nhận bỏ thay đổi để tải bản Cloud. Không tự merge hay ghi đè. App chặn đóng bình thường khi đang có tác vụ/Cloud pending; tắt tiến trình, tắt máy hoặc crash vẫn mất dữ liệu chưa lưu trong RAM.

Kết nối Cloud không tự tải cấu hình Local lên: Workspace Cloud mới bắt đầu rỗng, Workspace có sẵn tải dữ liệu đã lưu. Không xóa Local khi chuyển sang Cloud.

## Android APK

Chạy `build-apk.bat`; xem [hướng dẫn Android](apk/README.md). Cập nhật tải trong app và mở Android installer, không mở browser. Giữ package ID/khóa ký để giữ database và Keystore; không gỡ app trước khi update. Source cùng version 0.1.0 với Windows.

## Tài liệu và giới hạn

- [Thao tác quản trị và giới hạn](docs/operations.md)
- [Phát hành và cập nhật ký số](docs/updating.md)
- [Kiến trúc và database](docs/architecture.md)
- [Bảo mật](docs/security.md)
- [Báo cáo kiểm tra](docs/test-report.md)
- [Tiến trình và phần tiếp theo](docs/progress.md)

Bản 0.1.0 mở các luồng quản trị thực tế, chưa hoàn thành toàn bộ 32 mục đặc tả. Đã thêm Android project/bridge, cấp mới DNS-01 Cloudflare, DNS/HTTP/HTTPS/TLS checks, Debian/Ubuntu package install/update và App Lock. Terminal PTY, auto-renew schedule manager và các giới hạn nâng cao vẫn trong lộ trình. Có giới hạn an toàn cho import graph và cú pháp Caddy nâng cao. Chưa thực hiện ghi cấu hình hoặc Renew trên VPS production của người dùng.


## Android APK

Chạy `build-apk.bat`. Điều kiện SDK/JDK/NDK, ký APK và update giữ dữ liệu: [apk/README.md](apk/README.md). Đầu ra `output/STA-Proxy-Manager-Android-arm64-V0-1-0.apk`, `.sig`, `latest-android.json`. Không bật Developer Mode Windows khi dùng fallback copy thư viện.

## Tính năng bổ sung 0.1.0

Có Cloudflare DNS-01/wildcard issuance, DNS/HTTP/HTTPS/TLS health reports, Package Manager Debian/Ubuntu và App Lock. Domain mới dùng từng block riêng với dòng `#`, indent hai dấu cách theo mẫu chủ dự án. Không tự chuyển lại cấu trúc file cấu hình cũ.
