**简体中文** · [English](CONTRIBUTING.en.md)

# 贡献指南

感谢你愿意改进 JigSmith 治具匠。这个仓库的改动流程和代码约定如下。

## 环境

| 依赖 | 版本 |
|---|---|
| Rust | ≥ 1.100（stable，Windows 用 MSVC toolchain） |
| Node.js | ≥ 22 |
| WebView2 | Windows 10/11 自带 |

首次构建会编译 `solidcore` 几何内核，约 10–20 分钟；之后增量编译很快。

## 开发

```bash
npm ci
npm run tauri dev          # 开发模式（前端热更新）
```

只改前端时也可以 `npm run dev`，但 Tauri 的命令（读写 STEP、生成 STL）需要桌面壳。

## 检查

提交前请确认这一组命令通过（CI 会再跑一遍）：

```bash
cd src-tauri
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --release --lib
cd ..
npm run build
```

Windows 下如果 `esbuild` 报临时文件被拒，可以把 `TEMP`/`TMP` 指到一个可写目录再跑
`npm run build`。

## 提交信息

使用 [Conventional Commits](https://www.conventionalcommits.org/zh-hans/v1.0.0/)，
scope 说明见 [AGENTS.md](AGENTS.md#提交信息)。AI 参与的提交必须带 `Assisted-by`
footer。

## 分支与 PR

- 从 `master` 切分支，命名 `feat/...`、`fix/...`、`chore/...`；
- PR 描述写清：改了什么、为什么、怎么验证（贴命令输出或截图）；
- 涉及这些路径需要维护者 review：`.github/**`、`src-tauri/**`、依赖清单（见
  [CODEOWNERS](.github/CODEOWNERS)）；
- 不要为了过 CI 而放宽检查（例如给 `clippy` 加 `allow`、给审计加忽略），除非在 PR
  里说明原因并得到同意。

## 发布

1. 三处版本号同步修改：`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、
   `package.json`；
2. 提交、推送 `master`，等 CI 全绿；
3. 打 tag 并推送：

   ```bash
   git tag -a v0.1.0 -m "JigSmith 0.1.0"
   git push origin v0.1.0
   ```

4. `release.yml` 会校验 tag 与版本号一致，构建 Windows / Linux / macOS（arm64 + x64）
   安装包，生成 `SHA256SUMS.txt` 与构建来源证明，然后发布草稿 Release。

发布产物目前**未签名**：Windows SmartScreen 与 macOS Gatekeeper 会提示未知发布者。
下载后用 `sha256sum -c SHA256SUMS.txt` 与 `gh attestation verify <file> --repo kxgx/jigsmith`
核对来源。
