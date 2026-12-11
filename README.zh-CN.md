<div align="center">

<img src="./public/logo.svg" height="64" alt="JigSmith logo" />

# JigSmith 治具匠

**从 PCB 3D 模型，一键生成可 3D 打印的插件（THT）焊接治具**
*STEP 装配解析 · B-rep 真实布尔 · three.js 实时预览 · 零云依赖*

[English](README.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [📝 更新日志](https://github.com/kxgx/jigsmith/releases) · [🐛 反馈问题](https://github.com/kxgx/jigsmith/issues) · [📄 许可证](./LICENSE) · [👤 作者](https://github.com/kxgx)

[![CI](https://github.com/kxgx/jigsmith/actions/workflows/ci.yml/badge.svg)](https://github.com/kxgx/jigsmith/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-3E7D62.svg)](./LICENSE)
[![Tauri 2](https://img.shields.io/badge/Tauri-2.x-24C8DB.svg)](https://tauri.app)
[![Vue 3](https://img.shields.io/badge/Vue-3-42b883.svg)](https://vuejs.org)
[![Rust](https://img.shields.io/badge/Rust-stable-DEA584.svg)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux-3E7D62)](#-快速开始)

</div>

---

## 📌 概述

JigSmith 治具匠是一款**从 PCB 的 3D STEP 模型生成插
件焊接治具**的桌面工具：把板子的整板 3D 模型拖进来，得到一块
「元件面朝下、焊接面朝上、与治具顶面平齐」的焊接底座。

它解决的问题很具体：手工焊插件最烦的不是焊，而是**板子放不平、拿不稳**——元件在下面
顶着，板子一按就翘。传统做法是在 CAD 里把几百个元件逐个布尔切除，慢且容易出倒扣；
JigSmith 换了个判断：

- **插件元件**（引脚过板，或板上有通孔压在它下面）→ 必须精确：每个元件一个紧贴的槽，
  槽底到元件底部留 0.4 mm；
- **贴片元件**（其余）→ 不用精细：同一层、间距在阈值内的一律并成一个大槽，既少算几
  百次布尔，也让「落板」变简单（直壁、无倒扣）。

一块 70 个元件的板子，**约 2 秒**出治具（STEP 解析 0.25 s + 布尔与网格 1.7 s），导出
的就是可切片打印的 STL。

> JigSmith 是 [Mason 泥瓦匠](https://github.com/NingZiXi/mason)（MIT）的改造版：保留它
> 的 Tauri 2 + Vue 3 桌面外壳，把「钢网 / 托盘」的 Python 几何引擎整个换掉，改由
> **[solidcore](https://github.com/tangency-labs/solidcore)**（SolidCraft 用的 B-rep 内
> 核、NVIDIA SMLib 的 Rust 移植）做真实布尔运算。

## ✨ 特性

### 插件精密槽

- 自动识别插件元件：**引脚穿过板体**（零件包围盒跨过板面）或**板上有通孔落在它的投影
  内**，两者任一成立即按插件处理；
- 每个插件元件独立开槽，单边让位默认 **0.15 mm**，槽底到元件最低点留 **0.40 mm**；
- 槽底 Z 按 **0.5 mm 台阶**向上取整，避免一堆 0.1 mm 的细碎台阶把板面切花。

### 贴片合并槽

- 同一层（「贴片单层」开启时所有贴片共用一层槽底）、边到边距离小于 **1.0 mm** 的贴片
  槽合并成一个大槽；
- 合并后的槽有尺寸上限（默认 **12 mm**），超出就断开，避免整板拉成长条；
- 关闭「贴片单层」后改为按高度分桶，每桶各切一层，适合高度差异大的板子。

### 真实 B-rep 内核

- 板体与每个槽都是 `solidcore` 的盒子，用 `boolean_difference` 真布尔切除，再
  `TessPlan::welded` 焊接成**单一闭合壳体**导出（单元测试按「每条边恰好被两个三角形共
  用」校验，见 `kernel.rs`）；
- 槽盒先按板框裁剪并丢弃退化、越界的，内核拒绝的槽会写进提示并停止后续切槽，不会静默
  产出坏几何；
- 依赖固定在 `solidcore` 的某个 rev，构建一次后完全离线可用。

### 界面与工程

- 三步工作流：**拖入 STEP → 调参数 → 生成 / 导出**，分析后先用绿 / 橙方块预览插件与
  贴片的分布，再生成实体；
- three.js 实时预览，网格与坐标轴对齐在零件底面（`Z = 0`）；
- 启动失败不再静默：日志写到 exe 同目录（其次 `%TEMP%`、`%LOCALAPPDATA%`），失败时弹
  原生消息框；
- WebView2 数据目录三级回退（`%LOCALAPPDATA%` → `%TEMP%` → exe 同目录 `JigSmithData`），
  受限令牌下也能启动；
- 参数可调：让位、深度余量、台阶高度、合并间距、合并上限、外框余量、外框圆角（0 = 直角）、
  底部余厚、板厚、取板缺口。

## 🖼️ 界面

![JigSmith 界面](docs/gui.png)

左侧是源模型、参数与操作，右侧是 three.js 视口；底部状态栏显示「插件元件 → 精密槽 /
贴片元件 → 合并槽 / 三角面数」。

## 🛠️ 快速开始

### 环境要求

| 依赖 | 版本 | 说明 |
|---|---|---|
| Rust | ≥ 1.100 | stable，MSVC toolchain（Windows） |
| Node.js | ≥ 22 | 构建前端 |
| WebView2 | 已安装 | Windows 10/11 通常自带 |

### 开发模式

```bash
npm ci
npm run tauri dev
```

### 打包

```bash
npm run tauri build            # 安装包 + exe
npm run tauri build -- --no-bundle   # 只要 exe
```

> 首次构建约 10–20 分钟（`solidcore` 是个完整的 B-rep 内核），之后增量编译很快。
> Windows 下未签名的 exe 会触发 SmartScreen「未知发布者」；本机开发可运行
> `scripts/sign-local.ps1` 用自签名证书签一次（每次重新构建后都要重签）。

### 命令行（不启动界面）

```bash
cd src-tauri
cargo run --release --example report -- "board.step"                 # 解析报告
cargo run --release --example report -- "board.step" --jig out.stl   # 直接出治具
```

## 📖 使用流程

1. **先插好元件**：在台面上把 THT 元件全部插进板子；
2. 打开 JigSmith，选择（或直接拖入）板子的 3D STEP 模型；
3. 看一眼分析结果：板框尺寸、实体数、元件数、插件 / 贴片数、板孔数；
4. 按需调参数（默认值适配大多数 1.6 mm 板）；
5. 点「生成治具」，在视口里检查槽位，再点「导出 STL」；
6. 板子翻转，对正定位槽落下——板面与治具顶面平齐；
7. 逐个焊插件引脚，最后从两侧的取板缺口起板。

## 🏗️ 技术架构

```
STEP 文件
  │  tht/step.rs           极简 ISO-10303-21 解析器：实体表 + 引用遍历，只取包围盒所需
  │  tht/step_assembly.rs  装配树：NEXT_ASSEMBLY_USAGE_OCCURRENCE + ITEM_DEFINED_TRANSFORMATION
  │  tht/recipe.rs         元件分组、插件 / 贴片判定、槽位合并、板厚计算
  │  tht/kernel.rs         板体 - N 个槽盒 = Brep（solidcore boolean_difference）→ 焊接网格
  │  tht/mod.rs            Tauri 命令、STEP 缓存、预览文件落盘（含受限令牌回退）
  ▼
STL
```

### 关键文件

| 文件 | 作用 |
|---|---|
| `src-tauri/src/tht/step.rs` | STEP 读取：实体表、引用遍历、包围盒 |
| `src-tauri/src/tht/step_assembly.rs` | 装配变换与实例分组 |
| `src-tauri/src/tht/recipe.rs` | 治具配方：谁开精密槽、谁合并、板厚多少 |
| `src-tauri/src/tht/kernel.rs` | solidcore 布尔 + 三角化 + 焊接 |
| `src-tauri/src/lib.rs` | 启动、崩溃日志、窗口与 WebView2 数据目录 |
| `src/App.vue` | 主界面与流程 |
| `src/components/StlViewer.vue` | three.js 预览（网格、坐标轴、相机取景） |

## 🧪 测试

```bash
cd src-tauri
cargo test --release --lib     # 28 个单元测试：解析上限、路径校验、参数、配方、布尔、壳体闭合
npm run build                  # 前端打包（vite）
```

## 📁 项目结构

```
jigsmith/
├─ src/                  Vue 3 界面（App.vue、components/、api.ts）
├─ src-tauri/
│  ├─ src/lib.rs         应用启动、日志、窗口
│  ├─ src/tht/           治具引擎（STEP → 配方 → solidcore → STL）
│  ├─ examples/report.rs 命令行示例
│  └─ tauri.conf.json    窗口、打包、asset 协议作用域
├─ docs/                 GUI 截图与示例治具
├─ scripts/              本机签名脚本
└─ public/、index.html   前端入口
```

## ❓ 常见问题

**Q：双击后没有任何窗口？**
A：先看 `exe 同目录的 jigsmith-startup.log`（其次 `%TEMP%\jigsmith-startup.log`）。如果连
日志都没有，多半是 SmartScreen / 杀软在进程创建前就拦了——点「更多信息 → 仍要运行」，
或运行 `scripts/sign-local.ps1` 自签名一次。

**Q：提示「未知发布者 / 未知签名」？**
A：exe 没有代码签名。Windows 对每个没有信誉记录的新构建都会拦一次；本机用
`scripts/sign-local.ps1`，对外发布需要购买 OV/EV 代码签名证书。

**Q：生成的槽怎么比元件大一圈？**
A：包围盒 + 单边让位的结果。插件让位默认 0.15 mm、贴片合并槽默认 0.35 mm，都能在参数
里改。

**Q：异形板（有缺口 / 圆角）定位会晃吗？**
A：定位槽按板子的**包围盒**开（+0.25 mm），异形板会有一定余量；需要更高精度可以自行
加定位销。

**Q：元件面判定反了怎么办？**
A：参数里「元件面」改为「元件在上 / 元件在下」即可强制指定；自动模式按元件包围盒中心的多数投票决定。

**Q：支持双面板吗？**
A：当前是单面治具：只处理朝下的那一面，另一面的元件会在「提示」里报数量。

## ⚠️ 已知局限

- 定位槽按板子包围盒开，异形板会略有余量；
- 贴片合并按包围盒合并，个别大元件（模组、卡座）周围留空较多；
- STEP 必须是**装配体**（EasyEDA / 嘉立创、Altium、KiCad 的 3D 导出都是）；解析器用零件 AABB 近似（旋转件会略大），英寸 / 米单位的文件会被直接拒绝；
- 只导出 STL。`solidcore` 本身能出 STEP，接上 `solidcore-step-export` 就能加。

## 📄 许可证

[MIT](./LICENSE)。桌面外壳与构建链来自
[Mason](https://github.com/NingZiXi/mason)（MIT），应用图标由 `public/logo.svg` 生成；几何内核是
[solidcore](https://github.com/tangency-labs/solidcore)（Apache-2.0），第三方声明见
[THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md)。

## 🙏 致谢

- [Mason 泥瓦匠](https://github.com/NingZiXi/mason) — 桌面外壳与构建链；
- 应用图标由本仓库的 `public/logo.svg` 生成；
- [solidcore](https://github.com/tangency-labs/solidcore) — B-rep 内核（NVIDIA SMLib 的
  Rust 移植，Apache-2.0）；
- [Tauri](https://tauri.app)、[Vue 3](https://vuejs.org)、[Element Plus](https://element-plus.org)、
  [three.js](https://threejs.org)。

<div align="center">

如果这个工具帮你省了几个小时，欢迎给个 ⭐

</div>
