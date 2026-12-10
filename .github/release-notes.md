# JigSmith 治具匠 发布说明

> 本文件是 `release.yml` 创建草稿 Release 时使用的固定说明，**中英双语**，每次发版
> 自动附在 Release 正文里。安装包由构建流程自动上传，变更列表见仓库的 commit 历史。

## 安装包未签名

Windows 与 macOS 的安装包**没有代码签名证书**，首次运行会被系统拦一下：

- **Windows**：SmartScreen 提示"未知发布者"→ 点「更多信息」→「仍要运行」；
- **macOS**：Gatekeeper 提示"无法验证开发者"→ 右键「打开」，或在
  「系统设置 → 隐私与安全性」里点「仍要打开」。

## 校验下载

每个 Release 都带 `SHA256SUMS.txt` 与构建来源证明（GitHub Artifact Attestations）：

```bash
sha256sum -c SHA256SUMS.txt
gh attestation verify <安装包文件名> --repo kxgx/jigsmith
```

`SHA256SUMS.txt` 里只列实际发布的安装包（msi / setup.exe / deb / rpm / AppImage /
dmg），文件名与下载后的文件名一致。

---

## Unsigned installers

The Windows and macOS installers are **not code-signed**:

- **Windows**: SmartScreen shows "unknown publisher" → "More info" → "Run anyway";
- **macOS**: Gatekeeper blocks the app → right click → "Open", or allow it under
  "System Settings → Privacy & Security".

## Verifying a download

Every release ships `SHA256SUMS.txt` and build provenance (GitHub Artifact
Attestations):

```bash
sha256sum -c SHA256SUMS.txt
gh attestation verify <installer> --repo kxgx/jigsmith
```

`SHA256SUMS.txt` lists exactly the published installers (msi / setup.exe / deb /
rpm / AppImage / dmg) under the same file names you download.
