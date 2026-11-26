# Tiến trình — Windows + Android 0.1.0

## Đã triển khai

- Android ARM64 project/Keystore/file picker/in-app APK installer, signed APK build.
- Cloudflare DNS-01/wildcard issuance với token mã hóa trên VPS và credential runtime trong /run.
- DNS A/AAAA/CNAME/TXT/NS/CAA từ ba resolver + TCP fallback, HTTP/HTTPS/redirect, IPv4/6, TLS 1.2/1.3/chain/hostname/expiry/backend.
- Debian/Ubuntu package install/update sau xác nhận, encrypted config backup.
- App Lock PIN/password + Argon2, idle lock, backend IPC gate, cooldown.
- Menu check-version.bat 1/2/0 cập nhật Windows/APK/versionCode, npm/Cargo locks.

- Source Windows Rust/Tauri 2 + React/TypeScript; dùng logo STA.
- Node CRUD, SSH Keys, DPAPI, SSH Host Key verification, password/key/passphrase, Sudo Password.
- Workspace Local/Cloud MySQL/MariaDB/PostgreSQL, Save Cloud/Sync/CAS và profile DPAPI.
- Dashboard/SSH inventory, ports, Caddy logs, activity history, VI/EN và theme.
- Domain Add/Edit/Delete; Caddyfile import graph, lossless span edits cho block đơn giản.
- CodeMirror Advanced Editor, syntax highlight, line numbers, search/replace, undo/redo, completion, format, dirty guards.
- Validate staging, diff/confirmation, checksum/inventory lock, encrypted verified backup, atomic apply, Reload/Restart và rollback.
- Caddy Start/Stop/Reload/Restart/Enable/Disable/Validate.
- Certbot list, Renew single/all, Force, Dry Run, Smart/Stop/Without-Stopping; issue HTTP-01 Standalone/Webroot.
- Remote systemd tasks/recovery sau mất SSH, Task Manager, logs và backup restore preview.
- GitHub Releases updater có chữ ký, hỏi trước download/install, block unsaved changes.
- build-exe.bat xuất EXE/Setup/.sig/latest.json/SHA256 vào output khi build thành công.

## Giới hạn / phần tiếp theo

- Kiểm thử cài/nâng cấp thật trên Android; terminal PTY, biometrics, native notifications.
- SSH keyboard-interactive, key generation/export/PPK, persistent connection manager.
- Auto-renew schedule manager; install/update cho hệ phân phối ngoài Debian/Ubuntu hoặc package snap/pip/custom.
- DNS provider khác Cloudflare cho cấp mới (renew các provider đã cấu hình được hỗ trợ).
- Domain bulk actions/enable-disable/import-export; các phép kiểm tra DNSSEC/legacy TLS ngoài health checks hiện tại.
- Dynamic import ngoài cây cấu hình, một số Caddy syntax nâng cao, tạo/xóa file import độc lập.
- Backup retention/download, task retention/pagination trên 50 dòng.
- Restore file đã bị xóa/di chuyển và phục hồi tự động sau VPS reboot.
- Tự mở lại Cloud Workspace khi startup, migrate Local → Cloud và merge conflict.
- Authenticode signing và bài test end-to-end trên Linux/systemd/VPS test thật.

Đã có luồng quản trị thực tế; chưa báo hoàn thành toàn bộ 32 mục trong product-spec.md. Xem operations.md và updating.md để biết điều kiện áp dụng.