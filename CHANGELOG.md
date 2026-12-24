# Changelog

## 0.1.3 — build maintenance

- Enable Android release V4 explicitly alongside V2/V3; export and verify the matching `.apk.idsig` and include its checksum.
- Disable Kotlin incremental compilation for the Android project to avoid cross-drive cache failures. Use the Gradle-produced V4 signature directly.
- Remove the obsolete missing-ProGuard-rule bypass; isolate required Android 8 compatibility API suppressions.
- Clarify self-signed Authenticode trust messages. Changes in this section have not yet been build-tested.

## 0.1.2

- Added MIT licensing, third-party copyright/license inventory, source-availability and privacy/signing policies; packages include legal notices.
- Added an independent self-signed Windows Authenticode identity and build hook. EXE/Setup/uninstaller are signed before updater signatures are generated; no public CA trust or SignPath approval is claimed.

- Added MIT licensing for original project code, dependency license/source notices, privacy and signing policies.
- Added a separate local self-signed Authenticode certificate workflow and Windows signing hook before updater signatures are generated. No public CA trust or SignPath approval is claimed.

- Refreshed dark/light interface with semantic colored icons, clearer overview cards, touch feedback and reduced-motion support.
- Removed the hardcoded About version; UI versions now share package metadata.
- Renamed the visible product to STA Proxy Manager SSL while retaining application IDs, signing keys and updater asset names. Added a Windows per-user installer migration hook.
- Documented current unsigned Authenticode status and the proposed SignPath signing sequence.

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
