# 第三方许可与声明

JigSmith 的源码以 [MIT](./LICENSE) 发布。桌面应用在构建时链接或打包了以下第三方组件，
它们的许可与归属如下。

## solidcore（Apache-2.0）

- 项目：<https://github.com/tangency-labs/solidcore>
- 引入方式：`src-tauri/Cargo.toml` 中的 git 依赖，固定 rev `b6e89bbb2dda722b326965d18612c846b8959a8b`
- 许可：Apache License 2.0

solidcore 是 **NVIDIA USD BRep** 中 SMLib / SM_API 的 Rust 移植（derivative work）。
上游的归属声明如下（摘自其 NOTICE / ATTRIBUTION）：

> USD BRep is Copyright (c) 2020-2026, NVIDIA CORPORATION & AFFILIATES. All rights
> reserved. NVIDIA-authored portions of this product are licensed under the Apache
> License, Version 2.0, except where otherwise noted.

solidcore 的 `NOTICE`、`ATTRIBUTION.md` 与 Apache-2.0 `LICENSE` 全文随仓库保存在
`src-tauri/resources/third_party/solidcore/`，打包时由 `tauri.conf.json` 的
`bundle.resources` 一并放进安装包（Apache-2.0 §4(d) 要求保留可读的归属副本）。

## Tauri 2（MIT 或 Apache-2.0）

<https://github.com/tauri-apps/tauri> — 桌面外壳与 WebView2 宿主。

## Vue 3（MIT）

<https://github.com/vuejs/core> — 界面框架。

## Element Plus（MIT）

<https://github.com/element-plus/element-plus> — 界面组件。

## three.js（MIT）

<https://github.com/mrdoob/three.js> — 3D 预览（STL 载入、OrbitControls）。

## Mason（MIT）

<https://github.com/NingZiXi/mason> — JigSmith 由它 fork 而来：桌面外壳、构建脚本、
`LICENSE` 原文沿用自 Mason，版权归其作者。应用图标由 `public/logo.svg` 生成，版权归本仓库。

