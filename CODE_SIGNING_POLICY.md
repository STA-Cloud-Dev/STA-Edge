# Code signing policy

STA Cloud repository maintainers are responsible for source changes, review and release approval for STA Proxy Manager SSL. Only application artifacts built from this repository's reviewed source are eligible to be signed as STA Cloud releases. Do not re-sign third-party executables with the STA Cloud certificate.

## Current status

- Updater packages use the existing Minisign identity and detached `.sig` files.
- Android APKs use the existing Android release keystore and embedded APK signatures.
- A separate STA Cloud **self-signed development Authenticode** certificate is available locally for Windows EXE/Setup tests. It is not publicly trusted and does not establish a verified CA-backed publisher identity. No automatic trust-store changes are made.
- SignPath Foundation approval and a publicly trusted signing certificate have not been obtained. No sponsorship or signing service from SignPath Foundation is claimed.

Future SignPath/CA releases must use an approved signing policy/profile, MFA-protected maintainer accounts and verified CI provenance as required by the chosen service. Credentials and private keys belong in the build secret store, never in Git. Review changes to build/signing scripts with the same care as application code.

Sign Windows application/uninstaller/Setup artifacts before computing updater signatures and checksums. Changing a signed release artifact requires regenerating its detached updater signature and manifest. Signing does not remove every Windows SmartScreen or antivirus warning.

See [PRIVACY.md](PRIVACY.md), [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), and [docs/code-signing.md](docs/code-signing.md).
