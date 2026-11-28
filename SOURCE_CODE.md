# Source availability

The original STA Proxy Manager SSL source is in https://github.com/STA-Cloud-Dev/STA-Edge under the MIT License. Use the source/tag corresponding to the installed release; version files and lockfiles identify the selected dependencies.

Third-party source remains under its respective upstream license. `licenses/manifest.json` records each component's exact name/version, license declaration and source URL. Cargo source archives are available through `https://crates.io/api/v1/crates/<name>/<version>/download`; npm source archives are the exact package tarballs; Android sources are published through the corresponding Google Maven or Maven Central coordinates. Build/development tools retain their own source and license terms and are not included as application libraries.

## MPL-2.0 components

The dependency inventory includes MPL-2.0 components such as cssparser, selectors, dtoa-short, option-ext and lightningcss. Their exact versions and source archive URLs are in the manifest and THIRD_PARTY_NOTICES.md. These dependencies are used without source modifications in this project. Their covered source files remain under MPL-2.0; the application's MIT license does not replace that license. Obtain the matching upstream source from the recorded archive URL. A downstream release that changes covered files must preserve those notices and provide the changed covered source as required by MPL-2.0.

## Regenerating notices

1. Install the locked frontend dependencies with `npm ci` in `windows`.
2. Export `cargo metadata --locked --format-version 1` for `windows/src-tauri/Cargo.toml` and `apk/src-tauri/Cargo.toml` to `.tools/licenses-windows.json` and `.tools/licenses-android.json`.
3. Run the Gradle `:app:staLicenseInventory` task with `scripts/licenses-android.init.gradle`, setting `STA_LICENSE_INVENTORY` to `.tools/licenses-android-runtime.json`. This resolves the runtime component graph without compiling or installing the application.
4. Run `node scripts/licenses.cjs`. It preserves upstream license/notice files, records exact versions and supplements missing standalone license files using publisher POM declarations and canonical SPDX texts. Review the generated changes whenever dependency versions change.

The inventory includes optional operating-system and build/test dependencies; not every listed library is present in each distributed binary. It is an attribution/source-availability record, not a certification of third-party legal compliance.

### Exact MPL component source links

| Component | Version | Source archive |
|---|---|---|
| cssparser-macros | 0.7.1 | https://crates.io/api/v1/crates/cssparser-macros/0.7.1/download |
| cssparser | 0.37.0 | https://crates.io/api/v1/crates/cssparser/0.37.0/download |
| cssparser | 0.38.0 | https://crates.io/api/v1/crates/cssparser/0.38.0/download |
| dtoa-short | 0.3.5 | https://crates.io/api/v1/crates/dtoa-short/0.3.5/download |
| option-ext | 0.2.0 | https://crates.io/api/v1/crates/option-ext/0.2.0/download |
| selectors | 0.38.0 | https://crates.io/api/v1/crates/selectors/0.38.0/download |
| selectors | 0.41.0 | https://crates.io/api/v1/crates/selectors/0.41.0/download |
| lightningcss-win32-x64-msvc | 1.33.0 | https://registry.npmjs.org/lightningcss-win32-x64-msvc/-/lightningcss-win32-x64-msvc-1.33.0.tgz |
| lightningcss | 1.33.0 | https://registry.npmjs.org/lightningcss/-/lightningcss-1.33.0.tgz |
