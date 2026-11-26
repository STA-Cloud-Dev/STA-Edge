# Báo cáo kiểm tra — Windows 0.2

Ngày: 26/11/2026. Windows x64, Rust 1.100.0 MSVC, Node 26.12.1. LLVM portable + Microsoft CRT/SDK; không cài Visual Studio Build Tools.

## Kết quả source trước build Release

| Kiểm tra | Kết quả |
|---|---|
| cargo fmt --all -- --check | Pass sau định dạng |
| cargo clippy --all-targets -- -D warnings | Pass |
| Rust suite mặc định | 33 pass, 0 fail, 4 ignored |
| MySQL/PostgreSQL Cloud fixture tests (chạy riêng) | 2 pass |
| Frontend build TypeScript/Vite | Pass |
| Frontend tests | 5 pass |
| npm audit | 0 vulnerabilities |

Bốn test mặc định ignored gồm hai Cloud fixtures, chẩn đoán saved Node do người dùng chỉ định, và xác minh chữ ký artifact sau build. Hai test Cloud đã chạy riêng trên MySQL 8.4.3/PostgreSQL 18 với datadir cô lập dưới .tools/qa, bind loopback. Không dùng database production.

## Phạm vi đã kiểm tra

- Domain/upstream validation, shell quoting, path traversal/command injection và IPv6.
- Lexer Caddy giữ nested blocks, comment, quoted string, placeholder; edit giữ comment và byte không liên quan.
- DPAPI, migration idempotency, Cloud snapshot format compatibility, encrypted connection profiles và revision CAS.
- SSH TCP loopback thật: không gửi credential trước khi trust Host Key; từ chối host key thay đổi; password/key ED25519 có passphrase; EOF/stdout/stderr/exit code.
- Shell script fixtures: config validate lỗi không ghi; concurrent edit không ghi đè; node lock bận không ghi; backup AES có kiểm tra giải mã; backup tool trả zero nhưng không tạo file vẫn bị chặn; reload lỗi rollback; recovery sau khi controller mất kết nối.
- Certbot fixtures: renew lỗi vẫn restore Caddy, không đến hạn không Stop, Caddy ban đầu dừng vẫn dừng, DNS mode không Stop, deploy reload, start fail thành Critical, recovery không chạy lại Renew, dry-run phân biệt với gia hạn thật, hook scope/dọn dẹp và giữ user hooks.
- Frontend: không gọi Stop trước xác nhận; không Apply Domain trước validated preview; không tải updater trước đồng ý và không bypass lỗi chữ ký.
- Updater: semantic version, chặn downgrade/prerelease, chặn HTTP và URL ngoài repository.

Các shell fixture chạy bằng Git Bash; systemctl, Certbot/ACME và một phần OpenSSL certificate metadata được stub riêng trong test. Mã hóa/decode backup dùng OpenSSL thật trong fixture. Đây không phải bằng chứng đã chạy recovery trên Linux/systemd thật.

Một lần chạy song song từng không thấy file backup sau khi command báo thành công, nhưng ca chạy riêng pass. Đã bổ sung guard bắt buộc kiểm tra file mã hóa tồn tại, giải mã và so nội dung trước live write, cùng test tool trả zero không tạo backup. Suite sau thay đổi pass toàn bộ; nguyên nhân biến động môi trường fixture Windows chưa được khẳng định là lỗi production.

## Giới hạn

- Chưa ghi cấu hình, điều khiển service hoặc Renew trên VPS production, bao gồm JP01.
- Chưa chạy systemd end-to-end trên Linux thật, chưa gửi ACME issuance thật.
- MariaDB dùng cùng SQLx MySQL driver; chưa chạy server MariaDB riêng.
- Chưa thử TLS certificate của database riêng, Android, Windows ARM64 hoặc máy Windows sạch không WebView2.
- Chưa thực hiện cập nhật từ một release GitHub mới và chạy installer thật; kiểm tra chữ ký artifact không đồng nghĩa đã chạy cài đặt.
- Debug test link có cảnh báo LNK4099 do không tải Microsoft PDB; Release suppress mã cảnh báo này.

## Artifact — đã xác minh

Kết quả build cuối ở output/build-state.json và output/build.log. SHA256SUMS.txt liệt kê artifact sau khi script thành công. Test chữ ký artifact được chạy riêng sau build, xác minh public key nhúng và từ chối byte đã bị sửa.

Build Windows 0.2.0 đã thành công bằng build-exe.bat với đầy đủ checks. EXE 15.757.312 byte; Setup 5.338.175 byte. File .sig và latest.json tồn tại. Test chữ ký trên Setup thật pass, payload sửa một byte bị từ chối; manifest signature/BOM/version và mọi SHA256 trong SHA256SUMS.txt đã đối chiếu khớp. Tổng 36 test Rust đã chạy pass qua suite mặc định, hai Cloud fixtures và một artifact test; một test chẩn đoán Node vẫn để opt-in. Frontend 5 test pass. Không chạy installer hoặc can thiệp app cũ đang mở.
