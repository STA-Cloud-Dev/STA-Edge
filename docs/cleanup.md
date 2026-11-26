# Cleanup and signing backups

Run `Clean.bat`:

- **1** removes project build outputs, node_modules, dist, Rust targets, generated schemas, copied JNI libraries and Gradle/Kotlin caches.
- **2** also removes `.tools` and `.xwin-cache`. These hold downloaded compilers, SDK/NDK/JDK and download caches. Run `install-package.bat` to download them again, or start a build: each platform prepares its missing tools automatically. Node.js and Rust MSVC remain base prerequisites.
- **0** exits.

Both cleanup modes delete `output`, including installers, signatures, manifests, checksums and build logs. Upload or copy release artifacts first if needed. Source code, Git history, logos, version files, signing keys, environment files and local databases are preserved. Cleanup waits for builds using the shared project lock. Close development servers before cleaning dependencies. Linked targets are refused to prevent traversing outside the project.

Preview without deleting anything:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/clean.ps1 -WhatIf
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/clean.ps1 -Deep -WhatIf
```

## Back up privately

Keep the entire `.private-signing` directory in a private, access-controlled backup:

- `updater.key.dpapi`: original Windows/Android updater signing key, protected by Windows DPAPI.
- `android-release.jks`: Android release signing keystore.
- `android-release-password.dpapi`: keystore password, protected by Windows DPAPI.

Never attach these to GitHub Releases or commit them. DPAPI files are bound to the original Windows user context: copying them to cloud storage alone is not a portable recovery plan for a new machine or a reinstalled Windows account. Before migrating/reinstalling, arrange a separate portable backup of the original updater key and keystore password in a password manager or encrypted vault. Do not regenerate replacement release keys.

`.tools` and `.xwin-cache` can be recreated and do not need a confidential backup. They are already excluded from Git, as are node_modules/output/dist/target, so deleting them is not required before pushing source code.
