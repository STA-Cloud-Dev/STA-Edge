# STA Proxy Manager SSL interface refresh

## Design direction

Industrial control room: a deep navy workspace with cyan highlights, a narrow colored navigation rail and restrained surface depth. Keep the existing management flows and Manrope typography so desktop and Android retain a familiar structure. The semantic icon colors form the visual anchor: blue for infrastructure, cyan for networking, green for SSL/health and amber for keys/packages/backups.

DFII assessment: impact 4, context fit 5, feasibility 5, performance 5, consistency risk 4; score 15. No new UI or animation dependencies were added.

## Design system

- Typography: existing locally bundled Manrope Variable, tabular metric numbers and monospace technical values.
- Colors: shared CSS variables for dark/light surfaces and semantic accents; color is paired with icons, labels and status text.
- Spacing: compact navigation, generous overview heading, consistent rounded panels and clearer icon containers.
- Motion: 140–180 ms transform/color feedback and a short heading entrance. No new looping decorative animation or global blur. The existing reduced-motion override disables animations and transitions.

## Version and identity

`windows/src/version.ts` exports the version from `windows/package.json` and the display name from the Windows Tauri config. About, footer, sidebar, App Lock, localization and update screens use those values. The About badge no longer contains a hardcoded version. `check-version.bat` continues to synchronize both platforms; there is no need to edit UI text after changing the version.

Both Tauri product/window names, HTML title and Android launcher labels now use STA Proxy Manager SSL. Application identifiers, credentials, signing keys and release filenames are preserved for existing installations/update clients. The Windows NSIS hook migrates the old per-user installer registration when reusing its install folder. Actual installation-upgrade verification remains outstanding.

## Verification — 28 November 2026

The release version is 0.1.2 on both platforms (Android versionCode 1002), as directed by the maintainer. The browser review was repeated after that version change and displayed v0.1.2 in About without editing UI strings.

- 10 frontend tests pass, including an App-level regression test for the About version and name.
- TypeScript/Vite build passes; dependency installation reported zero vulnerabilities.
- An isolated version-tool fixture successfully propagated version 9.8.7 and Android versionCode 9008007 without changing branding/IDs. Invalid input changed no fixture files.
- Playwright reviewed desktop and a 393 px phone viewport, dark/light themes, mobile navigation, About metadata, reduced motion, absence of horizontal overflow and page errors.
- Screenshots are under `.tools/ui-qa/screenshots`; browser preview uses an empty inventory and never connects to a VPS.
- NSIS hooks compiled in a standalone harness; the harness was not installed. A Windows 0.1.2 self-signed release package was subsequently built during the licensing/signing work; see test-report.md. No Android device-level installation/upgrade test is claimed.

See [code-signing.md](code-signing.md) for the Authenticode check and the proposed SignPath signing order.
