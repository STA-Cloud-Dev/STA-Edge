# STA native Android bridge

Native Kotlin integration for Android Keystore AES-GCM, Storage Access Framework SSH key import and local APK update installation. The Rust entry points are used by the shared backend; no unrestricted filesystem/shell API is exposed to the frontend.

The installer accepts only a verified APK path immediately inside the application's private `cache/sta-updates` directory, the same package ID/signing certificate and an increasing versionCode. Android's installer performs the final user-approved install; app data is not explicitly deleted or migrated away.

See `apk/README.md` for build/signing/release requirements and verification limits.
