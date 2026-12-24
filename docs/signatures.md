# Which signature is which?

Android release policy: V1 disabled; V2, V3 and V4 explicitly enabled. Keep the current keystore with no rotation lineage, so V3.1 is not used. These settings apply to newly built APKs; they do not modify previously generated packages or detached updater signatures.

The Android build exports `app.apk.idsig` alongside the final APK, includes it in SHA256SUMS-Android.txt and verifies the pair through the SDK ApkVerifier API. It uses `apksigner --v4-signing-enabled only` to generate the sidecar without changing the already-signed APK; a before/after SHA256 check enforces that invariant before creating the updater `.sig`. A plain CLI verification that is not given the sidecar can report V4=false even when a valid V4 file exists. The build-host Java verifier is compiled only when the user starts a build and is never included in the APK.

V4 supports incremental installs; normal APK installation and the current in-app updater still use V2/V3 plus the separate updater `.sig`. Upload the `.apk.idsig` as an additional release asset if publishing the incremental-install sidecar (11 assets when retaining the previous ten). Do not substitute it for `.apk.sig`.

| Layer | File | Purpose |
|---|---|---|
| Android app signing | Embedded inside the `.apk` | Android checks the app signer and package identity during installation/update. Uses the existing Android keystore. |
| App updater signing | Detached `.apk.sig` or `.exe.sig` | STA Proxy Manager SSL verifies the downloaded update with its pinned Minisign public key. Used for both Android and Windows. |
| Windows Authenticode | Embedded inside the Windows EXE/Setup | Windows checks the publisher signature and certificate chain. Uses the separate Authenticode certificate. |
| SHA-256 checksums | SHA256SUMS files | Detect changed bytes when compared with a trustworthy reference; a checksum by itself is not a publisher certificate. |

An `.apk.sig` file is **not** an Android v2/v3/v4 signature file. Android's APK scheme v2 is an embedded whole-file signature supported since Android 7.0; the project targets Android 8.0 and newer. APKs from the earlier verified build used v2. That does not make the updater `.sig` a “v2 signature”. Scheme v3 adds capabilities such as key rotation; its version number is unrelated to the updater signature format. No Android key rotation or keystore replacement is performed by creating the Windows certificate.

Windows self-signed Authenticode proves consistency against that local key but is not automatically trusted on other machines. Sign the final EXE/installer first, then generate the updater `.sig` and SHA256 checksums from those final bytes. See [code-signing.md](code-signing.md).

References: [Android APK v2](https://source.android.com/docs/security/features/apksigning/v2), [Android APK v3](https://source.android.com/docs/security/features/apksigning/v3), [Microsoft self-signed certificates](https://learn.microsoft.com/en-us/powershell/module/pki/new-selfsignedcertificate), [Tauri custom signing command](https://v2.tauri.app/reference/config/#windowsconfig).
