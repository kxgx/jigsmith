# Security policy

**English** · [简体中文](SECURITY.md)

## Reporting a vulnerability

Please do not report security issues in a public issue. Use GitHub's
[private vulnerability report](https://github.com/kxgx/jigsmith/security/advisories/new),
or contact the maintainer (@kxgx) first and move to a private channel.

Where possible include:

- the affected version (JigSmith release or commit);
- reproduction steps or a minimal STEP file;
- the impact (crash / memory / arbitrary file read-write / code execution).

## Supported versions

| Version | Security fixes |
|---|---|
| latest release | ✅ |
| `master` | ✅ |
| older versions | case by case; usually only the latest |

## Known boundaries

- The app reads a STEP file the user picks and writes an STL path the user picks;
  both entry points check that the path is absolute, has the right extension and
  is not a network, device or reserved Windows path.
- The preview STL is written to the app data directory (falling back to `%TEMP%`
  or the exe folder when restricted) and exposed through Tauri's asset protocol;
  no arbitrary directory is handed to the webview.
- Dependencies: the Rust side is checked against the RustSec advisory database on
  every push/PR and weekly. Accepted advisories live in
  `src-tauri/.cargo/audit.toml` with a written reason. npm and GitHub Actions
  version updates come from Dependabot, and CI also runs CodeQL on the frontend.
- Releases: the tag must match the three version fields, and the artifacts ship
  with a SHA-256 manifest and build provenance (`gh attestation verify`).
- The installers are not code-signed: Windows SmartScreen and macOS Gatekeeper
  will warn about an unknown publisher. Verify the source with the SHA-256
  manifest and the attestation.
