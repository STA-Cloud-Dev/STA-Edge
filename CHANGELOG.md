# Changelog

## 0.2.0 — 2026-11-26

- Tên EXE/Setup/.sig tự gắn Vmajor-minor-patch; manifest updater trỏ đúng tên versioned và từ chối tên/version không khớp.

- Thêm Domain add/edit/delete với span edits, Advanced Editor CodeMirror, diff và staging validation trên import graph.
- Thêm checksum/inventory conflict detection, remote flock, backup mã hóa có giải mã kiểm chứng, atomic apply và rollback.
- Thêm điều khiển dịch vụ Caddy, tác vụ systemd, Task Manager, reconnect/recovery và Backup Restore preview.
- Thêm Certbot list, single/all renew, Smart/Stop/Without-Stopping modes, Force/Dry Run, issue Standalone/Webroot và fingerprint verification.
- Thêm hook/recovery không phụ thuộc SSH, giữ trạng thái Caddy ban đầu và giữ hook Certbot có sẵn.
- Thêm Sudo Password, Cloud payload format 2 (đọc format 1), diagnostics SSH có mã lỗi và EOF/stdout/stderr/exit-code handling.
- Thêm GitHub Releases discovery, confirmation, signed NSIS updater, `.sig` và `latest.json`; private signing key bảo vệ bằng DPAPI.
- Mở rộng test Rust/shell fixtures/frontend; chưa chạy ghi trên VPS production hoặc cài update từ release mới thực tế.

## 0.1.0 — 2026-11-26

- Tạo source Windows Tauri 2/Rust, React/TypeScript, Tailwind/shadcn-style components, SQLite migrations.
- Sử dụng logo STA cho ứng dụng và EXE.
- Thêm Node Manager, nhập SSH Keys, DPAPI, Host Key verification và SSH inspection chỉ đọc.
- Thêm Dashboard, Caddy status, Caddyfile viewer, ports, Caddy log viewer, activity history, VI/EN và theme.
- Thêm Local/Cloud Workspace, MySQL/MariaDB/PostgreSQL, Save Cloud/Sync, revision conflict detection và profile kết nối DPAPI.
- Thêm build-exe.bat, compiler portable, output EXE/Setup và SHA256 khi build thành công.
- Thêm các test Rust, SSH loopback, database Cloud cô lập và frontend presentation tests.

Đây là nền tảng Windows đầu tiên; chưa bao gồm toàn bộ đặc tả trong docs/product-spec.md.
