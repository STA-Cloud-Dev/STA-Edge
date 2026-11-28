# Báo cáo kiểm tra — Windows + Android 0.1.0

Ngày 26/11/2026. Tất cả artifact đợt này giữ version 0.1.0 theo yêu cầu chủ dự án.

## Kiểm tra bổ sung 27/11/2026 — xóa SSL và vùng an toàn Android

- Rust fmt/Clippy `-D warnings` pass; 51 tests pass, 4 opt-in tests ignored.
- 7 test xóa chứng chỉ mới dùng filesystem riêng, Certbot/systemctl/Caddy stubs và OpenSSL thật: thành công, chứng chỉ đang được dùng, khôi phục khi Certbot lỗi, stop/start lỗi, giữ dịch vụ vốn đã dừng và từ chối input không hợp lệ. Không thao tác trên VPS thật.
- Frontend: 9 tests pass; TypeScript/Vite build pass. Xóa yêu cầu xác nhận và cho phép hủy trước khi gọi backend.
- Gradle `:app:compileArm64ReleaseKotlin` pass cho xử lý system bar/cutout/IME insets; không chạy Rust build ở bước kiểm tra Kotlin này. Chưa kiểm tra bố cục trên thiết bị Android thật, chưa build lại bộ cài EXE/APK cho thay đổi này.

## Kiểm tra bổ sung 28/11/2026 — giấy phép và Authenticode tự ký

- Tạo chứng chỉ STA Cloud RSA-3072/SHA-256, khóa PFX có mật khẩu và password DPAPI trong `.private-signing/authenticode`. Chạy lại không thay khóa. Không import vào Trusted Root/Trusted Publishers.
- Ký thử EXE và PE có đuôi tạm như uninstaller NSIS; bản bị sửa byte báo HashMismatch. Windows báo UnknownError do CERT_E_UNTRUSTEDROOT đối với chứng chỉ tự ký, không được diễn giải là chữ ký CA tin cậy.
- Windows 0.1.2 release/Setup đóng gói và tự ký thành công; NSIS uninstaller được ký qua temporary PE. Plugin NSIS bên thứ ba không được ký lại bằng khóa STA Cloud. Bản ký updater cuối cùng và version binding được xác minh bằng public key nhúng; bytes bị sửa bị từ chối.
- Inventory có 926 thành phần (Cargo 691, npm 154, Android runtime 80, NSIS 1), 450 nội dung giấy phép/thông báo bản quyền deduplicate đã kiểm tra SHA-256. 115 bản ghi dùng khai báo upstream và văn bản SPDX thay cho file notice riêng trong package.
- Setup có thư mục legal; ZIP standalone chứa EXE đã ký và thông báo đi kèm. Kiểm tra tài liệu trong archive và checksum cuối cùng.
- Build đóng gói dùng `-SkipChecks` sau các kiểm tra chuyên biệt; frontend tests pass. Không báo chạy lại bộ Rust test/Clippy của phần ứng dụng trong lượt này, không chạy bộ cài trên máy thật và không build APK mới.

## Kết quả build ngày 26/11/2026

- Rust: cargo fmt/clippy -D warnings pass; 44 tests pass, 4 opt-in tests ignored trong suite mặc định.
- Frontend: TypeScript/Vite build pass, 8 tests pass, npm audit không báo vulnerability.
- Windows EXE và NSIS Setup build/ký thành công, có .sig/latest.json/SHA256SUMS.txt.
- Android ARM64 release APK build thành công; apksigner xác minh APK Signature Scheme v2, một certificate CN=STA Cloud; minSdk 26, target/compileSdk 36, versionName 0.1.0, versionCode 1000.
- APK có .sig và latest-android.json; APK/Windows updater signatures xác minh bằng public key nhúng, payload bị sửa một byte bị từ chối. Manifest và mọi SHA256 đã đối chiếu.
- APK chứa StaMobilePlugin, FileProvider và argument classes đúng tên sau R8, có thư viện Rust arm64-v8a; helper Java dành cho máy build không được đóng gói vào app.
- Menu version đã thử trên fixture: cập nhật cả hai nền tảng, npm/Cargo locks, plugin version và versionCode; giữ nguyên/thoát; input sai không sửa file.

## Phạm vi tests

Rust tests gồm Host Key trước xác thực, key ED25519 có passphrase, SSH EOF/stdout/stderr/exit-code; migration/DPAPI/Cloud snapshot; domain/IP/port/path/shell validation; lexer và comment preservation; template Caddyfile từng domain riêng có # và append không lặp separator; concurrent edit/lock; backup mã hóa có giải mã kiểm chứng; rollback/recovery; Certbot failures/no-change/dry-run/initially-stopped/deploy reload; Cloudflare token validation, encrypted storage, volatile runtime credentials và cleanup hooks; package allowlist/shell syntax; Argon2 App Lock/idle backend gate; DNS packet/parser checks.

Shell fixtures dùng Git Bash và stubs cho systemctl/ACME/certificate metadata, có OpenSSL thật cho mã hóa. Chúng không chứng minh systemd/recovery đã chạy trên VPS production.

Frontend tests kiểm tra confirmation trước Stop/Apply/package install/update, không download updater trước consent/không bypass signature failure, có thể dismiss/retry sau khi mở Android installer, và không render cấu hình khi app đang khóa.

## Công cụ build Android

JDK 21 portable, SDK 36, build-tools 36.0.0, NDK 27.2.12479018 và Rust aarch64-linux-android. File download đã đối chiếu checksum từ nguồn chính thức. Không cài Visual Studio Build Tools. Windows không cấp symlink nên JNI dùng ordinary-file copy. Gradle gặp AF_UNIX loopback lỗi; build-only Java TCP selector provider đã qua probe và giúp build thành công, không đổi chính sách Windows hay đưa helper vào APK.

## Chưa xác minh

- Chưa cài APK hoặc chạy upgrade giữ dữ liệu trên điện thoại/emulator thật; chưa thao tác File Picker/Keystore/installer permission qua UI thiết bị.
- Chưa chạy installer Windows hay update từ một GitHub Release mới thật. Endpoint latest chưa có stable release công khai ở lần kiểm tra trước.
- Chưa dùng token Cloudflare thật hoặc gửi ACME issuance thật; chưa install/update package, sửa config hay Restart/Renew trên VPS production, gồm JP01.
- Health check có unit/parser tests, chưa xác nhận toàn bộ report trên domain/VPS của người dùng. Kết quả phụ thuộc DNS/network/proxy/CDN và quyền SSH tại nơi chạy.
- MySQL/PostgreSQL fixture tests đã pass ở đợt trước; MariaDB dùng cùng driver MySQL nhưng chưa chạy server MariaDB riêng.

Data retention được triển khai bằng app/package ID ổn định, signing key ổn định, cài đè và không uninstall/reset DB; Android kiểm tra certificate/versionCode trước installer. Chưa có bằng chứng nâng cấp trên thiết bị thật nên không báo đây là phép thử end-to-end giữ dữ liệu.
