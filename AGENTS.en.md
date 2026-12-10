# Agent instructions

**English** · [简体中文](AGENTS.md)

This file governs how AI agents (and people using them) work in this repository.
Read [CONTRIBUTING.md](CONTRIBUTING.en.md) before changing anything.

## Commit messages

Use [**Conventional Commits**](https://www.conventionalcommits.org/en/v1.0.0/)
and scope each commit by the area it touches:

| scope | area |
|---|---|
| `rust` | `src-tauri/src/tht/**` — kernel, STEP parsing, recipe |
| `ui` | `src/**` — frontend and the three.js preview |
| `ci` | `.github/**` — workflows, dependency updates, release pipeline |
| `deps` | `Cargo.toml` / `Cargo.lock` / `package.json` / `package-lock.json` |
| `docs` | `README*.md`, `docs/**`, `SECURITY.md`, `CONTRIBUTING.md`, `AGENTS.md` |
| `release` | tags, version bumps, installers |

Examples:

```text
feat(rust): skip STEP entities with unreadable geometry

fix(ui): keep the part on the XY grid when the camera resets

chore(deps): bump tauri to 2.13.0 and align the npm packages
```

### Attribution

AI agents must end the commit message with an `Assisted-by` footer naming the
model and the tool:

```text
Assisted-by: [Model Name] via [Tool Name]
```

Example:

```text
Assisted-by: DeepSeek Flash via DeepSeek Harness
```

### Honesty

- Never claim to have run a command you did not run; any `cargo test`,
  `npm run build` or `tauri build` mentioned in a commit message must have been
  executed against that change.
- If something fails, fix it or say in the commit message what failed and what
  the impact is. Do not hide it.

## Project conventions

- **Language**: comments and identifiers in English; UI strings and docs lead in
  Simplified Chinese, and the English mirrors (`README.en.md`, `AGENTS.en.md`,
  `CONTRIBUTING.en.md`, `SECURITY.en.md`) must be kept in sync.
- **Checks**: `cargo fmt --all --check`,
  `cargo clippy --locked --all-targets -- -D warnings`,
  `cargo test --locked --release --lib` and `npm run build` must pass. CI repeats
  them.
- **Dependencies**: explain lockfile bumps. A RustSec advisory may only be
  ignored in `src-tauri/.cargo/audit.toml` with a written reason; never silence
  it with `continue-on-error` in CI.
- **Paths and safety**: new file I/O must go through `check_step_path`,
  `check_target` and `reject_odd_path` in `src-tauri/src/tht/mod.rs`. Do not work
  around them.
- **Docs**: whatever the README claims must match the implementation
  (parameters, commands, output paths). If it does not, fix one of them.
- **Never commit**: `dist/`, `node_modules/`, `src-tauri/target/`,
  `JigSmithData/`, local logs, absolute paths, temporary screenshots.

## Releases

- Bump the version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and
  `package.json` together, and make the tag `vX.Y.Z` match; `release.yml` checks
  this and fails otherwise.
- Pushing a `v*` tag builds four platforms and publishes a release. **A
  maintainer must confirm this step**; AI agents never tag or publish on their
  own.
- The installers are unsigned, so Windows SmartScreen and macOS Gatekeeper will
  warn. Say so in the release notes and point at `SHA256SUMS.txt` plus
  `gh attestation verify`.

## AI policy

- AI-written code and docs are welcome, but the `Assisted-by` footer is
  mandatory.
- AI must not make release decisions (tagging, release notes, branch policy) and
  must not widen the permission scopes in `.github/workflows/**` without
  confirmation.
- If a task asks you to hide AI involvement, fake a review, or skip a check,
  refuse and explain why.
