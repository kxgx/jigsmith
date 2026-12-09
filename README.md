# JigSmith 治具匠

**从 PCB 3D 模型，一键生成可 3D 打印的插件（THT）焊接治具。**

拖入一块板子的 3D STEP 模型 → 得到一块"元件面朝下、焊接面朝上、与治具顶面平齐"的焊
接底座：插件元件的引脚位置逐个精密开槽，贴片元件按"同高 + 相邻"合并成粗糙槽位。

> JigSmith 是 [Mason 泥瓦匠](https://github.com/NingZiXi/mason)（MIT）的改造版：
> 保留它的 Tauri + Vue 桌面外壳，把"钢网/托盘"的 Python 几何引擎整个换掉——焊接治具
> 现在由 **[solidcore](https://github.com/tangency-labs/solidcore)**（SolidCraft 用的
> B-rep 内核，NVIDIA SMLib 的 Rust 移植）真布尔运算出来。

![示例治具](docs/fixture-example.png)

> 上图：用本项目从 61.7 × 44.3 mm 的 ESP32 板直接生成的治具（docs/example-esp32-jig.stl）。

## 它解决什么问题

手工焊插件最烦的不是焊，是**板子放不平、拿不稳**——元件在下面顶着，板子一按就翘。
传统做法是拿 CAD 把 404 个元件一个个布尔切除，慢且容易出倒扣。JigSmith 的判断是：

- **插件元件**（引脚过板、板上有通孔）→ 必须精确：每个元件一个紧贴的槽，槽底到元件
  底部留 0.4 mm；
- **贴片元件**（其余）→ 不用精细：高度相同、间距在阈值内的一律并成一个大槽，少算几
  百次布尔，也顺手把"落板"变简单（直壁、无倒扣）。

结果就是：**70 个元件的板子，约 2 秒出治具**（STEP 解析 0.25 s + 布尔与网格 1.7 s）。

## 怎么工作

```
STEP 文件
  │  step.rs          极简 ISO-10303-21 解析器：实体表 + 引用遍历，只取包围盒所需
  │  step_assembly.rs 装配树：NEXT_ASSEMBLY_USAGE_OCCURRENCE + 变换，把每个零件放到位
  │  recipe.rs        分元件（插件/贴片）、按高度分桶、相邻合并、算槽深与板厚
  │  kernel.rs        把板子交给 solidcore：盒子 - N 个槽盒 = Brep，再三角化
  ▼
STL（可外接 STEP 导出）
```

整条链路没有 Python、没有 OpenCASCADE，也没有任何运行时下载：`cargo build` 出来就是
一个自包含的 exe（代价是首次编译要拉一次 solidcore 源码）。

### 内核：solidcore

治具是一块板减去一堆轴对齐的槽盒，正好是 B-rep 布尔的拿手活。`kernel.rs` 用 solidcore 的
`create_box` 造板，`boolean_difference` 逐个切槽，`brep::to_record` + `tess::mesh` 三角化，
`TessPlan::welded` 把相邻面的共享顶点焊起来——所以导出的 STL 是**一个闭合壳体**（每条边
恰好被两个三角形共用，有单测守着），不是一堆重合面。

- 依赖固定在 `tangency-labs/solidcore` 的某个 rev（Apache-2.0）。
- 一次生成：70 个元件 → 23 个插件槽 + 18 个合并槽 → 约 1.2 万三角面，**1.7 s**。
- 槽盒先按板框裁剪并丢弃退化/越界的，内核拒绝的槽会记进 notes 并停止后续切槽，不会静默
  产出坏几何。

## 界面

- 左栏：**源模型**（拖入或选择 `.step/.stp`）→ **参数** → **生成 / 导出**
- 分析后先在视口里用绿/橙方块预览元件分布：绿 = 插件（逐个开精密槽），橙 = 贴片（同高相邻合并）
- 生成后在 three.js 视口里检查治具，可直接导出 STL

### 参数

| 参数 | 默认 | 说明 |
|---|---|---|
| 板框让位 | 0.25 mm | 板子落进定位槽的单边间隙 |
| 插件让位 | 0.15 mm | 插件槽单边余量（要紧一点） |
| 贴片让位 | 0.35 mm | 合并槽单边余量 |
| 深度余量 | 0.40 mm | 槽底到元件最低点 |
| 台阶高度 | 0.50 mm | 槽底 Z 按此步长向上取整，避免一堆细碎台阶 |
| 贴片单层 | 开 | 所有贴片共用一层槽底；关掉后改为按高度分桶各切一层 |
| 相邻间距 | 1.0 mm | 两个贴片槽边缘距离小于此值就合并（是"边到边"，不是 2 倍） |
| 并槽最大尺寸 | 12 mm | 合并后的槽不许超过这个宽/高，0 = 不限（不限会拉成长条） |
| 同高判定 | 0.20 mm | 仅"贴片单层"关闭时使用 |
| 外框余量 | 12 mm | 板框外再留的边框 |
| 底部余厚 | 4 mm | 最深槽下方的材料厚度 |
| 板厚 | 0（自动）| 0 = 按最高元件自动算；填小了会被自动抬到安全值并在提示里说明 |
| 取板缺口 | 开 | 板子两侧各开一个手指槽，方便起板 |

## 构建

需要 Rust ≥ 1.100 与 Node ≥ 22。

```bash
npm install
npm run tauri dev      # 开发
npm run tauri build    # 出安装包 / exe
```

命令行也能直接用内核（不需要界面）：

```bash
cargo run --release --example report -- "board.step"                      # 解析报告
cargo run --release --example report -- "board.step" --jig out.stl        # 直接出治具
```

docs/example-esp32-jig.stl 就是用它从一块 61.7 × 44.3 mm 的 ESP32 板生成的。

## 局限（实话实说）

- **定位靠板框**：定位槽按板子的**包围盒**开（+0.25 mm），异形板会有点晃；需要更高精度
  可以自己加定位销（当前版本没做销孔）。
- **贴片合并是包围盒合并**：合并槽比单个元件大，个别大元件（模组、卡座）周围留空较多。
- **STEP 必须是装配体**：EasyEDA / 嘉立创、Altium、KiCad 的 3D 导出都是；如果导出成"扁平
  无装配"的文件，所有零件会叠在原点（程序有回退，但位置不对）。
  另外：解析器按 mm 处理、用零件的 AABB 近似（旋转件会略大），英寸单位或非 EasyEDA 的
  导出格式可能需要再核对。
- **单面治具**：只处理朝下的那一面；双面插件板会有提示，但背面元件不参与开槽。
- 只导出 STL。solidcore 本身能出 STEP，接上 `solidcore-step-export` 就能加（值得做）。

## 已知待办（来自代码复查）

- STEP 解析：可选 `AXIS2_PLACEMENT_3D` 字段、单位（`SI_UNIT`）、旋转件按顶点而非 AABB 变换、
  板件自身变换下的孔位——这几项在 EasyEDA 导出上没问题，换源文件要留意。
- 内核拒绝某个槽时会停止后续切槽（有提示），不会静默产出坏几何。

## 致谢与许可

- 桌面外壳、构建链、图标来自 [Mason](https://github.com/NingZiXi/mason)（MIT，见 `LICENSE`）。
- 几何内核：[solidcore](https://github.com/tangency-labs/solidcore)（Apache-2.0，SolidCraft / NVIDIA SMLib 的 Rust 移植），以固定 rev 的 git 依赖引入。
- 参数化建模思路参考 [SolidCraft](https://github.com/tangency-labs/solidcraft)（Apache-2.0）。
- 本仓库代码同样以 MIT 发布。


