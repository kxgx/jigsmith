<div align="center">

<img src="./public/logo.svg" height="64" alt="JigSmith logo" />

# JigSmith

**PCB の 3D モデルから、3D プリントできるスルーホールはんだ付け治具を生成**
*STEP アセンブリ解析 · 本物の B-rep ブール演算 · three.js ライブプレビュー · クラウド不要*

[English](README.md) · [简体中文](README.zh-CN.md) · [한국어](README.ko.md) · [🐛 Issues](https://github.com/kxgx/jigsmith/issues) · [📝 Releases](https://github.com/kxgx/jigsmith/releases) · [📄 ライセンス](./LICENSE)

[![CI](https://github.com/kxgx/jigsmith/actions/workflows/ci.yml/badge.svg)](https://github.com/kxgx/jigsmith/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-3E7D62.svg)](./LICENSE)
[![Tauri 2](https://img.shields.io/badge/Tauri-2.x-24C8DB.svg)](https://tauri.app)
[![Vue 3](https://img.shields.io/badge/Vue-3-42b883.svg)](https://vuejs.org)
[![Rust](https://img.shields.io/badge/Rust-stable-DEA584.svg)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux-3E7D62)](#-クイックスタート)

</div>

---

## 📌 概要

JigSmith は、**PCB の 3D STEP モデルからスルーホール（THT）はんだ付け治具を生成する**
デスクトップツールです。基板の 3D モデルをドラッグするだけで、部品面を下・はんだ面を上に
して、治具の天面と基板面が同一になるベースが得られます。

課題ははっきりしています。手はんだで面倒なのははんだ付けそのものではなく、**基板が
水平に置けず、押さえると傾く**ことです。下にある部品が突っ張るためです。CAD で数百個の
部品を 1 つずつブールカットするのは遅く、アンダーカットも起きがちです。JigSmith は
判定を変えます：

- **THT 部品**（ピンが基板を貫通、または部品の下に基板の穴がある）→ 正確に：部品ごとに
  密着したポケットを 1 つ、ポケット底から部品最低点まで 0.4 mm の余裕；
- **SMD 部品**（それ以外）→ 精密さは不要：同じ層でマージ間隔より近いものは大きな
  ポケットに統合。ブール演算が減り、基板の落とし込みも単純になります（ストレートな壁、
  アンダーカットなし）。

70 部品の基板で**約 2 秒**（STEP 解析 0.25 s + ブールとメッシュ 1.7 s）、スライサーに
渡せる STL を出力します。

> JigSmith は [Mason](https://github.com/NingZiXi/mason)（MIT）の改造版です。Tauri 2 +
> Vue 3 のシェルはそのままに、Python 製の「ステンシル／トレイ」幾何エンジンを
> **[solidcore](https://github.com/tangency-labs/solidcore)**（SolidCraft が使う B-rep
> カーネル、NVIDIA SMLib の Rust 移植）に置き換えて本物のブール演算を行います。

## ✨ 機能

### THT 部品の精密ポケット

- THT 部品を自動判定：**ピンが基板を貫通**（部品のバウンディングボックスが基板面を
  またぐ）または**部品の投影範囲内に基板の穴がある**、どちらかで THT 扱い；
- THT 部品ごとに独立したポケット、片側クリアランスは既定 **0.15 mm**、ポケット底から
  部品最低点まで **0.40 mm**；
- ポケット底の Z は **0.5 mm ステップ**で切り上げ、0.1 mm の細かい段差で表面が
  荒れるのを防ぎます。

### SMD 部品の統合ポケット

- 同じ層（「SMD 単一レベル」オンの場合は全 SMD が同じ底）で、辺と辺の距離が
  **1.0 mm** 未満の SMD ポケットを統合；
- 統合後のポケットにはサイズ上限（既定 **12 mm**）があり、長い溝になるのを防ぎます；
- 「SMD 単一レベル」をオフにすると高さごとにグループ化し、グループごとに底を切ります。
  高さの差が大きい基板に向きます。

### 本物の B-rep カーネル

- プレートと各ポケットは `solidcore` のボックスで、`boolean_difference` による本物の
  ブール演算を行い、`TessPlan::welded` で**単一の閉じたシェル**に溶接して出力します
  （単体テストが「すべての辺がちょうど 2 つの三角形に共有される」ことを検証、
  `kernel.rs` 参照）；
- ポケットのボックスは先にプレートでクリップし、退化・範囲外のものは捨てます。カーネルが
  拒否したポケットは通知に残して以降のカットを止め、壊れた形状を黙って出しません；
- 依存は `solidcore` の特定リビジョンに固定しており、一度ビルドすればオフラインで動きます。

### UI とエンジニアリング

- 3 ステップ：**STEP をドロップ → パラメータ調整 → 生成 / エクスポート**。解析後は
  緑／橙のボックスで THT と SMD の分布を確認してからソリッドを生成；
- three.js のライブプレビュー、グリッドと座標軸は部品の底面（Z = 0）に整列；
- 起動失敗を黙って終わらせません：ログを exe と同じフォルダ（次に `%TEMP%`、
  `%LOCALAPPDATA%`）に書き、失敗時はネイティブのメッセージボックスを表示；
- WebView2 のデータフォルダは 3 段フォールバック（`%LOCALAPPDATA%` → `%TEMP%` →
  exe 隣の `JigSmithData`）。制限されたトークンでも起動できます；
- パラメータはすべて調整可能：クリアランス、深さ余裕、ステップ、マージ間隔、マージ上限、
  リム、外側コーナー半径（0 = 直角）、底面厚、プレート厚、基板ノッチ。

## 🖼️ 画面

![JigSmith の画面](docs/gui.png)

左にソースモデル・パラメータ・操作、右に three.js のビューポート。ステータスバーに
「THT 部品 → 精密ポケット / SMD 部品 → 統合ポケット / 三角形数」が出ます。

## 🛠️ クイックスタート

### 必要環境

| 依存 | バージョン | 備考 |
|---|---|---|
| Rust | ≥ 1.100 | stable、Windows は MSVC ツールチェーン |
| Node.js | ≥ 22 | フロントエンドのビルド |
| WebView2 | インストール済み | Windows 10/11 は通常同梱 |

### 開発モード

```bash
npm ci
npm run tauri dev
```

### パッケージング

```bash
npm run tauri build                 # インストーラ + exe
npm run tauri build -- --no-bundle  # exe のみ
```

> 初回ビルドは 10〜20 分（`solidcore` は完全な B-rep カーネル）。以降のビルドは速いです。
> Windows では未署名の exe が SmartScreen の「不明な発行元」を出します。開発機では
> `scripts/sign-local.ps1` で自己署名してください（再ビルドのたびに必要）。

### コマンドライン（ウィンドウなし）

```bash
cd src-tauri
cargo run --release --example report -- "board.step"                 # 解析レポート
cargo run --release --example report -- "board.step" --jig out.stl   # 治具 STL
```

## 📖 使い方

1. **先に部品を挿す**：作業台で THT 部品をすべて基板に挿します；
2. JigSmith を開き、基板の 3D STEP モデルを選択（またはドロップ）；
3. 解析結果を確認：基板サイズ、ソリッド数、部品数、THT / SMD 数、穴数；
4. 必要ならパラメータを調整（既定値は 1.6 mm 基板の大半に合います）；
5. 「生成」を押し、ビューポートでポケットを確認して「STL をエクスポート」；
6. 基板を裏返し、位置決めポケットに合わせて落とす——基板面が治具天面と同一；
7. ピンを 1 本ずつはんだ付けし、最後に両側のノッチから基板を外します。

## 🏗️ アーキテクチャ

```
STEP ファイル
  │  tht/step.rs           最小限の ISO-10303-21 パーサ：エンティティ表 + 参照走査、バウンディングボックスのみ
  │  tht/step_assembly.rs  アセンブリツリー：NEXT_ASSEMBLY_USAGE_OCCURRENCE + ITEM_DEFINED_TRANSFORMATION
  │  tht/recipe.rs         部品のグループ化、THT/SMD 判定、ポケット統合、プレート厚
  │  tht/kernel.rs         プレート − N 個のポケット = Brep（solidcore boolean_difference）→ 溶接メッシュ
  │  tht/mod.rs            Tauri コマンド、STEP キャッシュ、プレビュー出力（制限トークン時のフォールバック付き）
  ▼
STL
```

### 主要ファイル

| ファイル | 役割 |
|---|---|
| `src-tauri/src/tht/step.rs` | STEP 読み込み：エンティティ表、参照走査、バウンディングボックス |
| `src-tauri/src/tht/step_assembly.rs` | アセンブリ変換とインスタンスのグループ化 |
| `src-tauri/src/tht/recipe.rs` | 治具レシピ：どの部品に精密ポケット、何を統合、プレート厚 |
| `src-tauri/src/tht/kernel.rs` | solidcore ブール + 三角形化 + 溶接 |
| `src-tauri/src/lib.rs` | 起動、クラッシュログ、ウィンドウと WebView2 データフォルダ |
| `src/App.vue` | メイン画面とフロー |
| `src/components/StlViewer.vue` | three.js プレビュー（グリッド、座標軸、カメラ） |

## 🧪 テスト

```bash
cd src-tauri
cargo test --release --lib     # 単体テスト 28 件：パーサ上限、パス検証、パラメータ、レシピ、ブール、閉シェル
npm run build                  # フロントエンドのビルド（vite）
```

## 📁 構成

```
jigsmith/
├─ src/                   Vue 3 UI（App.vue、components/、api.ts、i18n.ts）
├─ src-tauri/
│  ├─ src/lib.rs          起動、ログ、ウィンドウ
│  ├─ src/tht/            治具エンジン（STEP → レシピ → solidcore → STL）
│  ├─ examples/report.rs  CLI の例
│  └─ tauri.conf.json     ウィンドウ、バンドル、asset プロトコルのスコープ
├─ docs/                  スクリーンショットと治具の例
├─ scripts/               ローカル署名スクリプト
└─ public/、index.html    フロントエンドの入り口
```

## ❓ FAQ

**ダブルクリックしてもウィンドウが出ない。**
exe と同じフォルダの `jigsmith-startup.log`（次に `%TEMP%\jigsmith-startup.log`）を確認して
ください。ログも無い場合、SmartScreen やウイルス対策がプロセス起動前に止めています。
「詳細情報 → 実行」を選ぶか、`scripts/sign-local.ps1` を実行してください。

**「不明な発行元 / 不明な署名」と出る。**
コード署名がありません。Windows は実績のない新しいビルドを毎回止めます。ローカルでは
`scripts/sign-local.ps1`、公開リリースには OV/EV 証明書が必要です。

**ポケットが部品より一回り大きい。**
バウンディングボックス + 片側クリアランスの結果です。THT は既定 0.15 mm、統合 SMD は
0.35 mm で、どちらもパラメータで変更できます。

**異形基板（切り欠き・角丸）はガタつく？**
位置決めポケットは基板の**バウンディングボックス**（+0.25 mm）で開けるため、多少の余裕が
出ます。精度が必要ならダボピンを追加してください。

**部品面の判定が逆になる。**
パラメータの「部品面」を「部品が上 / 下」にすると強制できます。自動モードは部品の
バウンディングボックス中心の多数決です。

**両面基板は？**
現状は片面治具です。下向きの面だけを処理し、反対面の部品は通知に件数として出ます。

## ⚠️ 既知の制限

- 位置決めポケットは基板のバウンディングボックス基準のため、異形基板は余裕が残ります；
- SMD の統合はバウンディングボックス基準なので、大型部品（モジュール、コネクタ）の周りは
  余白が大きくなります；
- STEP は**アセンブリ**である必要があります（EasyEDA / JLCPCB、Altium、KiCad の 3D
  エクスポートはすべて該当）。部品は AABB 近似（回転した部品は少し大きめ）、インチ／
  メートル単位のファイルは拒否します；
- 出力は STL のみ。`solidcore` は STEP も書けるので、`solidcore-step-export` を繋げば
  追加できます。

## 📄 ライセンス

[MIT](./LICENSE)。デスクトップシェル、ビルドチェーン、アイコンは
[Mason](https://github.com/NingZiXi/mason)（MIT）、幾何カーネルは
[solidcore](https://github.com/tangency-labs/solidcore)（Apache-2.0）に由来します。
第三者通知は [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md)。

## 🙏 謝辞

- [Mason](https://github.com/NingZiXi/mason) — デスクトップシェルとビルドチェーン；
- アプリアイコンは `public/logo.svg` から生成；
- [solidcore](https://github.com/tangency-labs/solidcore) — B-rep カーネル（NVIDIA
  SMLib の Rust 移植、Apache-2.0）；
- [Tauri](https://tauri.app)、[Vue 3](https://vuejs.org)、
  [Element Plus](https://element-plus.org)、[three.js](https://threejs.org)。

<div align="center">

このツールで数時間節約できたら、⭐ をもらえると嬉しいです。

</div>
