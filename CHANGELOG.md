# Changelog

## 0.1.1

- Confirmed Certbot deletion with encrypted recovery backup, refusal of Caddy TLS references, stop/start verification and automatic recovery on failure.
- Android native insets for status/navigation bars, display cutouts and keyboard; keeps Node navigation and dialogs within the usable screen.

## 0.1.0 — Windows + Android

This initial-release work keeps version 0.1.0 for both platforms, as requested; prior development notes calling it 0.2 were not published as a release.

- Shared Rust/Tauri/React core, Windows EXE/NSIS and signed ARM64 Android APK.
- Node/SSH Keys, direct SSH trust/auth/inspection; Local/Cloud workspaces and secure device storage.
- Domain/Caddyfile span edits, preview/staging/checksums/atomic apply, encrypted verified backups and recovery.
- Caddy service tasks; Certbot issue/renew/force/dry-run; DNS-01 Cloudflare/wildcards with encrypted credentials and hooks.
- DNS/HTTP/HTTPS/redirect/IPv4/IPv6/TLS/backend health reports; Debian/Ubuntu package manager.
- Device-local App Lock with salted Argon2, idle lock, cooldown and backend gate.
- In-app Windows/APK downloads, signatures and native installer confirmation; stable IDs/keys and no uninstall/reset during updates.
- check-version.bat 1/2/0, synchronized Windows/APK manifests and npm/Cargo locks, ver*.txt and Android versionCode.
- Versioned output names, visible batch errors/pause, portable compilers/JDK/SDK build scripts.

See docs/progress.md and docs/test-report.md for remaining features and verification limits. No production VPS modifications, device-install test or GitHub Release publication was performed.
