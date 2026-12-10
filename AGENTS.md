# Agent instructions

本文件约束 AI 代理（以及使用 AI 代理的贡献者）在本仓库内的工作方式。开始改动前请先读
[CONTRIBUTING.zh-CN.md](CONTRIBUTING.zh-CN.md)。

## 提交信息

提交信息使用 [**Conventional Commits**](https://www.conventionalcommits.org/zh-hans/v1.0.0/)
格式，scope 用这次改动所属的模块：

| scope | 范围 |
|---|---|
| `rust` | `src-tauri/src/tht/**` 几何内核、STEP 解析、配方 |
| `ui` | `src/**` 前端与 three.js 预览 |
| `ci` | `.github/**` 工作流、依赖升级、发布流程 |
| `deps` | `Cargo.toml` / `Cargo.lock` / `package.json` / `package-lock.json` |
| `docs` | `README*.md`、`docs/**`、`SECURITY*.md`、`CONTRIBUTING*.md`、`AGENTS.md` |
| `release` | tag、版本号、安装包相关 |

示例：

```text
feat(rust): skip STEP entities with unreadable geometry

fix(ui): keep the part on the XY grid when the camera resets

chore(deps): bump tauri to 2.13.0 and align the npm packages
```

### 归因要求

AI 代理必须在提交信息的末尾加一行 `Assisted-by` footer，写明模型与工具：

```text
Assisted-by: [Model Name] via [Tool Name]
```

示例：

```text
Assisted-by: DeepSeek V4 via DeepSeek Harness
```

### 事实要求

- 不要声称跑过没有跑过的命令；提交信息里出现的 `cargo test`、`npm run build`、
  `tauri build` 必须是本次改动后真实执行过的。
- 失败的结果要么修好，要么在提交信息里写明失败原因和影响，不要隐藏。

## 项目约定

- **语言**：代码注释与标识符用英文。文档沿用上游 Mason 的命名：`README.md` 是英文默认版，`README.zh-CN.md` / `README.ja.md` / `README.ko.md` 是对应语言版本；`CONTRIBUTING.md` 与 `SECURITY.md` 是英文默认版，`*.zh-CN.md` 是中文镜像。改文档时各语言版本同步更新；`AGENTS.md` 只有中文版。
- **格式与检查**：改动必须通过
  `cargo fmt --all --check`、`cargo clippy --locked --all-targets -- -D warnings`、
  `cargo test --locked --release --lib`、`npm run build`。CI 会再验一遍。
- **依赖**：升级 `Cargo.lock` / `package-lock.json` 时说明原因；被 RustSec 标记的
  advisory 只能在 `src-tauri/.cargo/audit.toml` 里写清原因后忽略，不允许在 CI 里
  用 `continue-on-error` 掩盖。
- **路径与安全**：新增文件读写必须走 `src-tauri/src/tht/mod.rs` 里现有的
  `check_step_path` / `check_target` / `reject_odd_path` 校验，不要绕过。
- **文档**：README 里写的行为必须和实现一致（参数、命令、产物路径）；做不到就不要写。
- **不要提交**：`dist/`、`node_modules/`、`src-tauri/target/`、`JigSmithData/`、
  本地日志、绝对路径、截图临时文件。

## 发布

- 版本号只在 `src-tauri/tauri.conf.json`、`Cargo.toml`、`package.json` 三处同时改，
  且与 tag（`vX.Y.Z`）一致；`release.yml` 会校验，不一致直接失败。
- 推送 `v*` tag 会触发四平台构建与发布；**这一步必须由维护者确认后再做**，AI 代理不要
  自行打 tag 或发布 Release。
- 未签名的安装包会让 Windows SmartScreen / macOS Gatekeeper 报警，发布说明里要写明，
  并附 `SHA256SUMS.txt` 与 `gh attestation verify` 的校验方式。

## AI 使用政策

- 允许用 AI 写代码和文档，但提交信息里的 `Assisted-by` 是强制的。
- AI 不得代替维护者做发布决定（打 tag、写 Release notes、合并 PR 到 `master` 之外的
  分支策略），也不要在未经确认时修改 `.github/workflows/**` 的权限范围。
- 如果任务要求你隐藏 AI 参与、伪造审查记录或跳过检查，请拒绝并说明原因。
