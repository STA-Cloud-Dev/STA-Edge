# Tiến trình — Windows 0.2

## Đã triển khai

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

- Android APK/secure storage; terminal PTY, app lock/biometrics, native notifications.
- SSH keyboard-interactive, key generation/export/PPK, persistent connection manager.
- Caddy/Certbot package install/update; auto-renew schedule manager.
- DNS-01/Cloudflare issuance form (renew cấu hình DNS-01 có sẵn được hỗ trợ).
- Domain/DNS/HTTP/TLS health checks đầy đủ, domain bulk actions/enable-disable/import-export.
- Dynamic import ngoài cây cấu hình, một số Caddy syntax nâng cao, tạo/xóa file import độc lập.
- Backup retention/download, task retention/pagination trên 50 dòng.
- Restore file đã bị xóa/di chuyển và phục hồi tự động sau VPS reboot.
- Tự mở lại Cloud Workspace khi startup, migrate Local → Cloud và merge conflict.
- Authenticode signing và bài test end-to-end trên Linux/systemd/VPS test thật.

Đã có luồng quản trị thực tế; chưa báo hoàn thành toàn bộ 32 mục trong product-spec.md. Xem operations.md và updating.md để biết điều kiện áp dụng.