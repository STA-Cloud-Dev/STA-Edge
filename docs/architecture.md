# Kiến trúc Windows/Android 0.1.0

## Thành phần

`windows/src`: React, TypeScript, Tailwind 4; thành phần Button/Dialog theo cấu trúc shadcn với Radix và CVA. Lucide icons, font Manrope có subset tiếng Việt được đóng gói offline. Frontend chỉ trình bày dữ liệu và gọi Tauri commands.

`windows/src-tauri/src`: Rust, Tokio, Russh, SQLite, SQLx, Serde và Tracing.

- `commands.rs`: ranh giới IPC; CRUD Node/Key, settings, logs.
- `security.rs`: kiểm tra đầu vào, shell quoting, Windows DPAPI.
- `ssh.rs`: host verification, xác thực và các tác vụ kiểm tra chỉ đọc.
- `database.rs`: SQLite và locks.
- `workspace.rs`: Cloud database, snapshot format v1, optimistic locking, switching Local/Cloud.
- `models.rs`: DTO/error; credential có zeroize khi drop.
- `caddy_parser.rs`: lexer/span edits giữ phần cấu hình không liên quan; form chỉ sửa block được nhận diện an toàn.
- `configuration.rs`: import graph, checksum, staging và preview/diff.
- `remote.rs`: SSH stdout/stderr/exit code, root/sudo qua stdin.
- `tasks.rs`: systemd transient tasks, atomic apply, verified encrypted backup, rollback/recovery.
- `certbot.rs`: renewal/issue, fingerprint comparison và recovery hooks.
- `management.rs`: RPC quản trị kiểm tra Node, preview token và confirmation.
- `updates.rs`: GitHub discovery, version/URL checks và signed Tauri updater sau xác nhận.

## Luồng SSH

Mỗi kiểm tra mở một session SSH có timeout và keepalive, xác minh SHA256 host fingerprint trước khi gửi credential, đọc dữ liệu có giới hạn rồi disconnect. Không có session “online” giả duy trì từ lần kiểm tra trước. UI hiển thị trạng thái tại lần kiểm tra cuối; không giám sát nền.

Host key chưa biết hoặc bị thay đổi bị từ chối. Backend lưu fingerprint quan sát được trong RAM. Lệnh trust chỉ chấp nhận fingerprint đã quan sát cho đúng host/port hiện tại. Không tin fingerprint tùy ý do frontend gửi. SSH credentials chưa được giải mã/gửi trước khi xác minh host.

Một kiểm tra overview dùng một script chỉ đọc, không `sudo`, không cài package, không đổi service. Caddyfile path được kiểm tra absolute/no traversal rồi quote an toàn khi truyền vào shell. Service name chỉ nhận tập ký tự cho phép. Raw output được giữ trong RAM và không đưa vào activity database.

## Database

Migration `001_initial.sql` chạy idempotent và ghi schema versions 1 và 2.

| Bảng | Nội dung |
|---|---|
| nodes | Metadata SSH, Caddy path, service, tags, enabled, timeout |
| ssh_keys | Tên, public key, fingerprint, thuật toán |
| secrets | DPAPI ciphertext của credential cục bộ hoặc phiên Cloud |
| known_hosts | Fingerprint theo host/port |
| activity_logs | Thông điệp cố định, tối đa 2.000 dòng; UI đọc 200 dòng mới nhất |
| app_settings | Theme/language |
| cloud_profiles | Profile kết nối Cloud riêng của thiết bị, payload DPAPI; không đồng bộ |
| schema_version | Phiên bản migration |

Các bảng Domain/Certificate/Backup/Task riêng chưa được tạo trước khi có module thực thi tương ứng.

## Cloud Workspaces

Bảng `sta_proxy_workspaces` dùng chung cho MySQL/MariaDB/PostgreSQL:

| Cột | Kiểu |
|---|---|
| workspace_id | VARCHAR(64), primary key |
| revision | BIGINT |
| payload | LONGTEXT trên MySQL/MariaDB, TEXT trên PostgreSQL |
| updated_at | VARCHAR(40), RFC3339 |

Payload JSON gồm format version, hàng metadata và credentials. Bản 0.2 xuất format 2 có Sudo Password, vẫn đọc format 1. Client cũ phải cập nhật trước khi đọc format mới để không làm mất trường mới. Theo yêu cầu chủ dự án, dữ liệu Cloud không mã hóa ở cấp ứng dụng. TLS chỉ bảo vệ kết nối, không bảo vệ payload khỏi người đọc database.

Cloud load vào SQLite in-memory. Secret được DPAPI mã hóa trong representation của phiên Windows; khi upload, secret được giải mã để các thiết bị khác có thể sử dụng payload chung. Chưa có Android secure-storage adapter.

Workspace mutex serialize chuyển Workspace, đồng bộ và commands đang chạy. Cập nhật Cloud dùng `UPDATE ... WHERE revision = expected`, tăng revision trong cùng statement. Không có cơ chế last-write-wins. Thất bại upload giữ dirty flag và dữ liệu trong RAM. Mỗi mutation tiếp theo bị chặn đến khi lưu hoặc bỏ pending. Nút Sync không âm thầm bỏ pending.

Tài khoản database không dùng URL chứa mật khẩu; SQLx connect options và bind parameters xử lý đầu vào. Pool giới hạn 2 kết nối và timeout 15 giây. Payload giới hạn 16 MiB. Chỉ các bảng whitelist trong snapshot được nhập, sau đó Node được validate trước khi dùng SSH. Không tự đồng bộ nội dung file Caddy trên VPS vào cache cấu hình có thể áp dụng lại.


## Shared mobile runtime

apk/src-tauri points at the same Rust lib.rs and windows/src React code. OS dependencies are cfg-gated: updater/rfd/DPAPI on Windows; custom sta-mobile plugin for Keystore, SAF and APK install on Android. Android has its own Tauri config, generated Gradle project and signed ARM64 build. No duplicate business core is maintained. The frontend uses responsive navigation and reads version from package metadata; check-version.bat edits both platform manifests/locks together.

Additional modules: health.rs (DNS wire/parser, HTTP/TLS, backend diagnostics), packages.rs (allowlisted remote package plans/tasks), app_lock.rs (local Argon2 verifier/idle/rate limit/backend gate), android_updates.rs (signed APK cache and native installer bridge). App Lock table/profile storage stay in the original device-local SQLite path even while the active Cloud workspace uses in-memory metadata.
