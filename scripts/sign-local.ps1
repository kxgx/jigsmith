# 给本地构建的 jigsmith.exe 签一个自签名证书，消掉"未知发布者/未知签名"提示。
#
# 用法：右键"用 PowerShell 运行"，或：
#   powershell -ExecutionPolicy Bypass -File scripts\sign-local.ps1
#
# 脚本只做三件事：
#   1. 在当前用户证书库里建一个代码签名证书（CN=JigSmith Local Build）；
#   2. 把它导入"当前用户 → 受信任的根证书颁发机构 / 受信任的发布者"（Windows 会弹一次确认框，点"是"）；
#   3. 给 src-tauri\target\release\jigsmith.exe 签名。
#
# 注意：
#   * 只影响当前 Windows 用户，不需要管理员；
#   * 每次重新构建 exe 后都要重新跑一次（新文件没有签名）；
#   * 撤销：Remove-Item Cert:\CurrentUser\Root\<指纹> 与 Cert:\CurrentUser\My\<指纹>；
#   * 对外分发不要用自签名证书——那要买 OV/EV 代码签名证书。

param(
  [string]$Exe = (Join-Path $PSScriptRoot '..\src-tauri\target\release\jigsmith.exe'),
  [string]$Subject = 'CN=JigSmith Local Build'
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path $Exe)) { throw "找不到 $Exe，先构建一次 (npm run tauri build -- --no-bundle)" }

$cert = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert |
        Where-Object { $_.Subject -eq $Subject } | Select-Object -First 1

if (-not $cert) {
  Write-Host "创建代码签名证书 $Subject ..."
  $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject $Subject `
    -FriendlyName 'JigSmith local build signing' -CertStoreLocation Cert:\CurrentUser\My `
    -KeyUsage DigitalSignature -KeyExportPolicy Exportable -NotAfter (Get-Date).AddYears(3)
}

$cerPath = Join-Path $env:TEMP 'jigsmith-codesign.cer'
Export-Certificate -Cert $cert -FilePath $cerPath | Out-Null

foreach ($store in 'Root', 'TrustedPublisher') {
  $target = "Cert:\CurrentUser\$store"
  if (-not (Get-ChildItem $target | Where-Object Thumbprint -eq $cert.Thumbprint)) {
    Write-Host "导入到 $store （Windows 可能弹确认框）..."
    Import-Certificate -FilePath $cerPath -CertStoreLocation $target | Out-Null
  }
}
Remove-Item $cerPath -ErrorAction SilentlyContinue

Write-Host "签名 $Exe ..."
$sig = Set-AuthenticodeSignature -FilePath $Exe -Certificate $cert
Write-Host ("结果: {0}  发布者: {1}" -f $sig.Status, $cert.Subject)
Write-Host ("证书指纹: {0}" -f $cert.Thumbprint)
