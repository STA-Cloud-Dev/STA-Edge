# Bảo mật

## Đã triển khai

- SSH Host Key verification và duyệt fingerprint; đổi key cần xác nhận hostname.
- Không gửi password/key trước khi chấp nhận Host Key.
- Local credentials mã hóa DPAPI theo tài khoản Windows; không lưu plaintext vào SQLite Local.
- Zeroize dữ liệu credential và các buffer serialized/decrypted khi drop trong Rust, trong phạm vi các kiểu đã bảo vệ; không tuyên bố xóa hết mọi bản sao trong bộ nhớ JS/driver/runtime.
- Kiểm tra hostname/IP, port, timeout, username, service name, Caddy path và kích thước input/output.
- Tham số SQL được bind; table names chỉ từ whitelist cố định.
- Không shell/filesystem plugin cho frontend; File Picker chỉ cho nhập file được người dùng chọn.
- CSP giới hạn script/font/network; không CDN, analytics hay telemetry trong app.
- Luồng quản trị đã xác nhận có thể dùng root/sudo; password chỉ gửi qua stdin. Không tự chỉnh sudoers, cài/update package, mở firewall hay thay VPS credential. Chỉ dọn file tạm thuộc đúng task đã tạo.
- Không ghi raw SSH stdout/stderr vào activity database. Remote logs/Caddyfile được trình bày dạng text qua React, không render HTML.
- Cloud revision CAS, pending-state checks và chặn đóng bình thường khi đang có thao tác/pending.
- Config preview tokens có hạn, so checksum graph/inventory, lock chung trên VPS, staging validate và atomic rename. Failed reload không tự restart cấu hình mới.
- Backup mã hóa và giải mã kiểm chứng trước khi ghi live config. Task folder 0700, key backup 0600. Rollback/recovery độc lập với kết nối SSH.
- Certbot không lưu hook tạm của STA vào renewal config; hook directory có sẵn được giữ. Stop chỉ diễn ra trong pre-hook của đúng task, có validate trước Stop.
- Updater chỉ nhận release ổn định từ repository đã ghim, hỏi trước download/install, xác minh Minisign bằng public key nhúng và từ chối thay đổi chưa lưu.

## Cloud không mã hóa payload

Chủ dự án đã chọn lưu trực tiếp để các thiết bị dùng chung database đọc lại được toàn bộ cấu hình. Payload chứa credential SSH, private key và passphrase nếu có. Quyền database là ranh giới bảo vệ; mật khẩu database không tạo mã hóa cho dữ liệu đã lưu. TLS mặc định xác minh chứng chỉ và hostname, có tùy chọn tắt rõ ràng. Không có thêm mật khẩu Workspace.

Thông tin kết nối database chỉ sống trong phiên nếu không chọn nhớ kết nối. Khi nhớ, profile được lưu riêng trong SQLite Local với credential mã hóa DPAPI; không đưa profile vào payload Cloud. App không tự tạo database, tài khoản, firewall rule hoặc thay đổi quyền server. Người dùng cung cấp database đã cấu hình remote access. phpMyAdmin là công cụ quản trị, không phải endpoint database của ứng dụng.

## Giới hạn hiện tại

- Có App Lock PIN/password/Argon2 và backend gate; chưa có Windows Hello/biometrics hoặc terminal/private-key export.
- Chưa có kiểm tra end-to-end trên VPS của người dùng hoặc Android.
- Cloud account có quyền đọc bảng được xem là được tin cậy. Bất kỳ ai có cùng database account và Workspace ID có thể đọc/sửa cùng Workspace.
- Khi force-kill/crash/tắt máy, pending Cloud trong RAM không được phục hồi từ disk.
- Chưa ký Authenticode; icon/publisher metadata không thay thế code signing.


Android dùng Keystore AES-256-GCM thay DPAPI, không export key ra Rust. APK updater xác minh Minisign/version, package ID, certificate Android và versionCode, chỉ mở installer cho file trong cache riêng đã kiểm tra. Không mở browser/uninstall/clear data. Quyền cài nguồn ngoài và xác nhận installer do Android quyết định. Token Cloudflare được mã hóa trên VPS và file plaintext ở /run volatile chỉ dùng trong tác vụ. Package install/update chỉ allowlist, OS được hỗ trợ và có confirmation.
