# Contributing

**English** · [简体中文](CONTRIBUTING.md)

Thanks for improving JigSmith. Here is how changes and releases work in this
repository.

## Requirements

| Dependency | Version |
|---|---|
| Rust | ≥ 1.100 (stable; MSVC toolchain on Windows) |
| Node.js | ≥ 22 |
| WebView2 | ships with Windows 10/11 |

The first build compiles the `solidcore` geometry kernel and takes 10–20 minutes;
incremental builds are fast.

## Development

```bash
npm ci
npm run tauri dev          # development, with frontend hot reload
```

Frontend-only work can use `npm run dev`, but the Tauri commands (reading STEP,
writing STL) need the desktop shell.

## Checks

Before pushing, make sure this set passes (CI runs it again):

```bash
cd src-tauri
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --release --lib
cd ..
npm run build
```

On Windows, if `esbuild` fails to delete a temp file, point `TEMP`/`TMP` at a
writable directory before `npm run build`.

## Commit messages

[Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/); the
scopes are listed in [AGENTS.en.md](AGENTS.en.md#commit-messages). AI-assisted
commits must carry an `Assisted-by` footer.

## Branches and PRs

- Branch off `master`, name it `feat/...`, `fix/...` or `chore/...`;
- Describe the change, the reason and how you verified it (command output or a
  screenshot);
- These paths need a maintainer review: `.github/**`, `src-tauri/**` and the
  dependency manifests (see [CODEOWNERS](.github/CODEOWNERS));
- Do not loosen checks to make CI pass (adding `allow` to clippy, ignoring
  advisories, …) unless the PR explains why and a maintainer agrees.

## Release

1. Bump the version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and
   `package.json`;
2. Push to `master` and wait for CI to be green;
3. Tag and push:

   ```bash
   git tag -a v0.1.0 -m "JigSmith 0.1.0"
   git push origin v0.1.0
   ```

4. `release.yml` verifies that the tag matches the versions, builds Windows /
   Linux / macOS (arm64 and x64) installers, writes `SHA256SUMS.txt`, attests the
   build provenance and publishes a draft release.

The installers are **unsigned**: Windows SmartScreen and macOS Gatekeeper will
warn. Verify downloads with `sha256sum -c SHA256SUMS.txt` and
`gh attestation verify <file> --repo kxgx/jigsmith`.
