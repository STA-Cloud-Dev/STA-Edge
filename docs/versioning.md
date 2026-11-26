# Version Windows và Android

Phiên bản hiện tại cho cả hai nền tảng là **0.1.0**. Thay đổi chức năng trong đợt này không tự tăng phiên bản theo yêu cầu chủ dự án.

Mở `check-version.bat`:

```text
Windows: 0.1.0
Android: 0.1.0
1 - Keep current version
2 - Change Windows + Android version
0 - Exit
```

Chọn 2 rồi nhập phiên bản như `0.1.1`. Script tự sửa:

- `windows/package.json`, `windows/package-lock.json` (root package).
- `windows/src-tauri/Cargo.toml`, `windows/src-tauri/tauri.conf.json`.
- `apk/package.json`, lockfile nếu có.
- `apk/src-tauri/Cargo.toml`, `apk/src-tauri/tauri.conf.json` và `bundle.android.versionCode`.
- Version của plugin Android nội bộ và `verwindows.txt`, `verapk.txt`.

Hai file `ver*.txt` chỉ chứa số version để đọc nhanh; dùng menu để thay đổi đồng bộ thay vì sửa riêng một file. UI đọc version từ package metadata, không hardcode tên phiên bản.

Chế độ lệnh:

```powershell
powershell -NoProfile -File scripts/version.ps1 -ShowOnly
powershell -NoProfile -File scripts/version.ps1 -Version 0.1.1
```

Version chỉ gồm `major.minor.patch`, mỗi phần 0–999, không leading zero. Android versionCode được tính `major*1000000+minor*1000+patch`, phải lớn hơn 0. Để updater đề nghị nâng cấp, version mới phải lớn hơn version đã cài. Windows/App ID, Android package ID và khóa ký phải được giữ ổn định; không gỡ ứng dụng trước khi cập nhật nếu muốn giữ dữ liệu.

Tên artifact tự lấy version:

```text
STA-Proxy-Manager-Windows-x64-V0-1-0.exe
STA-Proxy-Manager-Windows-x64-Setup-V0-1-0.exe
STA-Proxy-Manager-Android-arm64-V0-1-0.apk
```

Windows và Android có manifest updater riêng (`latest.json`, `latest-android.json`) trong cùng GitHub release `v<version>`. Thay đổi version không tự build, tạo tag, push hay publish Release.

Đã kiểm tra script bằng fixture riêng: cập nhật Windows/APK/Cargo/npm lock/versionCode; giữ nguyên/thoát menu; nhập version không hợp lệ không thay đổi file nào. Script hỗ trợ Windows PowerShell 5 và xử lý npm lockfile có key package rỗng thông qua Node.js.
