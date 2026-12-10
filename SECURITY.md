**简体中文** · [English](SECURITY.en.md)

# 安全策略

## 报告漏洞

请不要在公开 issue 里报告安全问题。用 GitHub 的
[私密漏洞报告](https://github.com/kxgx/jigsmith/security/advisories/new) 提交，
或在 issue 中先联系维护者（@kxgx）再转私密渠道。

请尽量提供：

- 受影响的版本（`JigSmith 治具匠` 的版本号或 commit）；
- 复现步骤或最小 STEP 文件；
- 影响范围（崩溃 / 内存 / 任意文件读写 / 代码执行）。

## 支持范围

| 版本 | 安全修复 |
|---|---|
| 最新 release | ✅ |
| `master` | ✅ |
| 更早的版本 | 视情况，通常只修最新版 |

## 已知的边界

- 应用读取用户选择的 STEP 文件、写入用户选择的 STL 路径；这两个入口都会做
  绝对路径、扩展名与特殊路径（网络路径 / 设备路径 / 保留设备名）检查。
- 预览 STL 写在应用数据目录（受限时回退到 `%TEMP%` 或 exe 同目录），并通过
  Tauri 的 asset 协议授权，不会把任意目录暴露给 webview。
- 依赖：Rust 侧用 RustSec advisory 数据库（push/PR 与每周定时各跑一次，GTK3/glib 的已知 advisory 在 CI 里显式忽略（`ignore: RUSTSEC-2024-0429`，注明原因与移除条件））；npm 与 GitHub Actions 的版本更新由 Dependabot 每周提 PR；`.github/workflows/ci.yml` 还会跑 CodeQL（前端）。
- 依赖变更审查（Dependency review）需要仓库开启 Dependency graph（Settings → Code security and analysis）。本仓库目前未开启，因此没有启用该 workflow；开启后可以加回 `actions/dependency-review-action`。
- 发布：tag 必须与三处版本号一致，产物带 SHA-256 清单与构建来源证明（`gh attestation verify`）。
- 未做代码签名：Windows SmartScreen / macOS Gatekeeper 会提示未知发布者，请用上面的 SHA-256 清单与 attestation 校验来源。



