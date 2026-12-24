# STA Proxy Manager SSL Android

Android uses the same React UI and Rust modules as Windows; it does not fork SSH/Caddy/Cloud logic. `apk/src-tauri/Cargo.toml` points its library to `windows/src-tauri/src/lib.rs`. The Android bridge in `plugins/sta-mobile` provides Android Keystore AES-GCM, Storage Access Framework key selection and a verified local APK installer.

MainActivity applies Android system bar, display cutout and keyboard insets to the native content root. The entire WebView, including fixed navigation, the Node selector and modal dialogs, stays inside that area. This handles Android 15+ edge-to-edge enforcement without hardcoded status/navigation bar heights. Device visual verification is still required.

## Build

Release signing explicitly enables V2 + V3 + V4, disables V1, and uses no rotated-key lineage (no V3.1). The original Android keystore remains unchanged. The exported `.apk.idsig` is checked against the final APK and added to SHA256SUMS-Android.txt; `.apk.sig` remains the updater signature. Normal installation does not require the V4 sidecar.

On Windows, Kotlin incremental compilation is disabled only for subprojects whose source directory is on a different drive from this Android project (for example the Tauri dependency in the C: Cargo cache versus a project on F:). This avoids Kotlin's different-roots cache serialization failure while preserving incremental compilation for same-drive app/plugin modules and Gradle output/configuration caching. The obsolete missing-ProGuard-file bypass has been removed because the included libraries provide their declared rule files. Tauri's legacy AGP DSL flags remain required; Java 8 and deprecated API warnings from upstream code are tracked separately rather than hidden globally.

Run `install-package.bat` to prepare Windows and Android tools, then `build-apk.bat`. The build also prepares missing tools automatically. Base prerequisites: Node/npm and Rust MSVC/rustup. The installer downloads portable 7-Zip, LLVM, Microsoft CRT/SDK, JDK 21, Android SDK 36, build-tools 36.0.0, platform-tools and NDK 27.2.12479018; adds rustfmt/clippy and the Rust Android target. No Visual Studio Build Tools required. Downloads use official publishers and checksum verification. Android SDK licenses are accepted during installation. Existing tools are reused. Set `JAVA_HOME`, `ANDROID_HOME` and `NDK_HOME`, or use the local `.tools` defaults. A configured JAVA_HOME must point to JDK 21. `scripts/build-android.ps1 -CheckOnly` verifies the prerequisites without downloading.

Use `install-package.bat -Platform Windows` or `-Platform Android` to select a platform. Default is both. `-NoPause` must be the first argument for unattended use. Log: `output/install-package.log`. The installer uses the shared build/clean lock and never changes signing keys. Node.js, Rust and Git Bash (used by shell tests) must already be installed. An Internet connection and several GB of disk space are needed on a fresh setup.

Use Android Studio SDK Manager, or official `sdkmanager`:

```text
sdkmanager "platform-tools" "platforms;android-36" "build-tools;36.0.0" "ndk;27.2.12479018"
```

On Windows without symlink privileges, the build automatically copies the compiled JNI library and packages it through Gradle. If Java reports `Unable to establish loopback connection`, the build can retry using the build-only TCP pipe provider (`-JavaTcpPipes` forces this mode). This does not enable Developer Mode or change Windows security settings. The provider is compiled from `scripts/java/StaTcpSelectorProvider.java`; it is never included in the APK.

The project is generated under `apk/src-tauri/gen/android` and includes release signing configuration. Build scripts do not uninstall an existing app or delete application data.

Outputs, after a successful build:

```text
output/STA-Proxy-Manager-Android-arm64-V0-1-0.apk
output/STA-Proxy-Manager-Android-arm64-V0-1-0.apk.sig
output/latest-android.json
output/android-build.log
```

The release keystore is generated once, under `.private-signing/android-release.jks`; its random password is protected in `android-release-password.dpapi` for the Windows build account. Keep both safe. Missing one of an existing pair stops the build rather than silently replacing the key. The updater signature uses the same Minisign key as the Windows release channel. Private keys/passwords never belong in Git or Releases.

## Version and updates

Run `check-version.bat`: 1 keeps, 2 changes both platforms, 0 exits. `verwindows.txt` and `verapk.txt` show the current version. Android versionCode is `major * 1000000 + minor * 1000 + patch`; each part is limited to 0–999. Increasing only display text without versionCode will not create an Android upgrade.

Upload the versioned APK, `.sig` and `latest-android.json` to the same GitHub release tag `v<version>` as Windows. The app downloads inside its private cache, verifies the Minisign signature, then checks package ID, Android signing certificate and increasing versionCode before opening the Android installer. No browser tab is required. Android may first ask the user to permit this app as an install source. The user must approve installation in Android; silent installation is not attempted.

The package ID is `vn.stacloud.proxymanager`. It must remain unchanged, along with signing keys, to install over the old version and preserve SQLite, connection profiles and Keystore entries. Do not uninstall first. This APK distribution is intended for direct GitHub distribution; Google Play update policy and store delivery are separate.

## Device-specific behavior

- Credential encryption: Android Keystore AES-256-GCM, random IV per operation. The key is not exported to Rust or Cloud.
- SSH key selection: Storage Access Framework; no all-storage permission.
- App Lock verifier stays device-local and is not part of Cloud snapshots.
- SSH writes/Certbot renewal run through the same recoverable VPS systemd tasks as Windows; Android background suspension does not control server-side recovery.
- Responsive navigation drawer and mobile layout; window dimensions are not constrained to the desktop minimum.

Build and device testing status is recorded in `docs/test-report.md`. Source code alone is not proof of an APK build or successful on-device update/data-retention test.
