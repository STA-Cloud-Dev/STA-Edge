# Windows Authenticode and SignPath

The earlier 0.1.1 Windows application and Setup were unsigned Authenticode binaries. A separate STA Cloud self-signed development certificate has now been created for Windows signing. The existing `.exe.sig` files are Minisign signatures used by the Tauri updater; they do not supply a Windows Authenticode publisher identity.

SignPath can provide an Authenticode signing service. Its free open source route is subject to [SignPath Foundation eligibility and approval](https://signpath.org/terms), including an OSI-approved license, a maintained/released project, MFA and a public signing policy. The original project code now has an MIT LICENSE; dependencies retain their own licenses. See CODE_SIGNING_POLICY.md and PRIVACY.md. No SignPath account, Foundation certificate, approval or integration has been obtained.

## Local self-signed certificate

`create-authenticode.bat` creates an RSA-3072/SHA-256 code-signing certificate for STA Cloud in the current Windows user's Personal store. It retains an existing key on subsequent runs and refuses to replace a partial backup. It never installs a certificate into Trusted Root or Trusted Publishers.

The encrypted PFX, DPAPI-protected password, public certificate and public metadata are under `.private-signing/authenticode/`, excluded from Git and preserved by Clean.bat. Back up the directory privately. DPAPI password recovery is tied to the original Windows account/profile; prepare a separately protected portable recovery of the PFX password before changing accounts or reinstalling Windows. Never upload the PFX/password files to a Release.

`build-exe.bat` defaults to `-AuthenticodeMode Auto`: it uses a configured CA/signing command if present, otherwise uses the local self-signed key when available. `-AuthenticodeMode SelfSigned` selects the local key explicitly; `-AuthenticodeMode None` disables the signing hook. Existing cached binaries may already carry a signature; the None mode does not strip that signature. NoSetup builds explicitly sign the final app binary when using the local self-signed key.

Tauri calls the local signing script for its generated Windows artifacts before creating updater signatures. The script refuses to overwrite a different publisher's signature. Self-signed signatures can appear as `UnknownError` with CERT_E_UNTRUSTEDROOT (or `NotTrusted`) in Windows PowerShell; this is expected **untrusted-chain** status, not public trust. Other signature errors are rejected. A locally compiled test EXE was signed successfully; changing its bytes produced `HashMismatch`.

The development certificate expires after three years and is not timestamped by default. It does not remove SmartScreen warnings and is not a substitute for a publicly trusted CA/SignPath certificate. Do not ask normal end users to install it into their trusted root store.

A trusted Authenticode signature establishes publisher identity. It does not guarantee immediate removal of all download warnings: [Microsoft SmartScreen evaluates file and certificate reputation](https://learn.microsoft.com/en-us/windows/security/operating-system-security/virus-and-threat-protection/microsoft-defender-smartscreen/).

## Signing order

1. Build the application EXE and sign it with Authenticode.
2. Package that signed application into NSIS, including the appropriate signing of the uninstaller.
3. Authenticode-sign the final Setup EXE.
4. Generate the updater Minisign `.sig`, `latest.json` signature and SHA256 checksums from that **final signed Setup**, then upload the complete release assets.

Do not upload a Setup returned by SignPath alongside an old `.sig` or `latest.json`: Authenticode changes its bytes and invalidates those old hashes/signatures. Keep the existing updater private key and Android signing keystore. They are separate identities and are not replaced by SignPath.

For the Foundation route, plan a trusted CI build using the [official SignPath GitHub integration](https://docs.signpath.io/trusted-build-systems/github). Signing project/profile identifiers and credentials belong in the build service configuration and secrets store. Never commit credentials or private keys. Configure an approved artifact policy and signing profile before enabling signing in production.

## Product rename

The visible name is now STA Proxy Manager SSL. Windows and Android application IDs remain unchanged, along with Rust package/binary names, signing keys and updater release filenames. The existing updater expects those filenames, so retaining them permits older clients to download future releases. The Windows installer hook reuses the prior per-user install directory when the user selects the new default and removes the obsolete uninstall entry only after a successful install in that same directory. It never runs the old uninstaller or removes application data. The hook has been compile-checked; a real upgrade installation remains to be tested.
